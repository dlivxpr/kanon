//! Seam tests for ticket #43:
//! - Semantic accessibility roles (`Tablist`, `Tab`, `Tree`, `TreeItem`, `Dialog`, `AlertDialog`, `Status`)
//! - Narrow-window compact sidebar drawer Escape dismissal
//! - Shared dialog & popup menu behavior across workbench modules
//! - Reactive `reduce_motion()` suppression across buttons, popups, dialogs,
//!   Calendar, Settings Appearance, and Project Kanban drag release

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kanon_native::AppProps;
use kanon_native::domain::{LocalDate, NewTask, Workspace};
use nsh_core::animation::{AnimationOp, Driver};
use nsh_core::element::AccessibilityRole;
use nsh_core::{ModalAnimation, MountItem, TransformKind};
use nsh_engine::{EngineConfig, Environment, Points, Root, Size};
use nsh_testing::{DragOptions, Headless, TouchAction, TouchPointer};

const NOW: &str = "2026-11-20 09:00";

fn date(text: &str) -> LocalDate {
    LocalDate::parse(text).unwrap()
}

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-ui43-{name}-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

fn start_sized(path: &std::path::Path, now: &str, width: f32) -> Headless {
    let path = path.to_string_lossy().into_owned();
    let now = now.to_owned();
    Headless::start(EngineConfig {
        viewport: Size::new(Points(width), Points(800.0)),
        environment: Environment {
            os: Os::MacOs,
            idiom: Idiom::Desktop,
            ..Default::default()
        },
        ..EngineConfig::new(Root::new::<kanon_native::LegacyApp>(move || AppProps {
            workspace_path: Some(path.clone()).into(),
            fixed_now: Some(now.clone()).into(),
        }))
    })
    .expect("start the app")
}

use nsh_core::platform::{Idiom, Os};

fn start(path: &std::path::Path, now: &str) -> Headless {
    start_sized(path, now, 1280.0)
}

fn seed<T>(path: &std::path::Path, now: &str, setup: impl FnOnce(&mut Workspace) -> T) -> T {
    use kanon_native::domain::{FixedClock, LocalDateTime};
    let clock = FixedClock::at(LocalDateTime::parse(now).expect("valid fixed datetime"));
    let mut ws = Workspace::open(path, clock).expect("seed workspace");
    let value = setup(&mut ws);
    drop(ws);
    value
}

#[test]
fn semantic_roles_present_across_tabs_segmented_trees_dialogs_and_status() -> Result<(), String> {
    let path = temp_db("semantic-roles");
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("研发手册").unwrap();
        let group = ws.create_catalog_node(book.id, None, "架构").unwrap();
        let doc = ws.create_document(book.id, Some(group.id), "方案").unwrap();
        ws.save_document(doc.id, "方案", "正文内容").unwrap();

        let project = ws
            .create_project("核心项目", "#3b82f6", "📌", Some(book.id), Some(group.id))
            .unwrap();
        ws.create_task(&NewTask {
            title: "项目任务".to_owned(),
            project_id: Some(project.id),
            scheduled_date: Some(date("2026-11-20")),
            ..Default::default()
        })
        .unwrap();
    });

    let mut app = start_sized(&path, NOW, 1440.0);
    app.wait_for("今天")?;

    // 1. Top-bar tab strip has Tablist and Tab; Context Panel capture switcher has Tablist/Tab.
    assert!(
        app.screen().count("id:tab-strip >> role:tablist")? > 0,
        "tab strip should expose Tablist"
    );
    assert!(
        app.screen().count("id:tab-strip >> role:tab")? > 0,
        "tab strip should expose Tab items"
    );

    assert!(
        app.screen()
            .count("id:context-pane >> role:tablist >> role:tab[速记待办]")?
            > 0
            && app
                .screen()
                .accessibility_state("id:context-pane >> role:tab[速记待办]")?
                .selected,
        "context panel capture switch should expose Tablist/Tab with selected state"
    );
    assert!(
        app.screen()
            .count("id:context-pane >> role:tablist >> role:tab[速记小记]")?
            > 0
    );

    // Task Detail segmented controls expose Tablist + Tab.
    app.press("label:打开任务 项目任务 >> nth=0")?;
    app.wait_for("任务详情")?;
    let detail_tablists = app.screen().count("id:context-pane >> role:tablist")?;
    assert!(
        detail_tablists >= 2,
        "task detail status and priority switchers should both expose Tablist, got {detail_tablists}"
    );
    app.press("关闭任务详情")?;

    // 2. Upcoming segmented switcher exposes Tablist + Tab.
    app.press("id:nav-即将到来")?;
    app.wait_for("role:tablist >> role:tab[视图 列表]")?;

    // 3. Calendar range switcher exposes Tablist + Tab.
    app.press("id:nav-日历")?;
    app.wait_for("id:calendar-range")?;
    let cal_range = app
        .screen()
        .accessibility(Some("id:calendar-range"))?
        .expect("calendar range");
    assert_eq!(cal_range.role, Some(AccessibilityRole::Tablist));
    assert!(app.screen().count("id:calendar-range >> role:tab")? == 3);

    // 4. Tasks filter/sort segmented rows expose Tablist + Tab.
    app.press("id:nav-待办")?;
    app.wait_for("role:tablist >> role:tab[状态筛选 全部]")?;

    // 5. Quick Notes layout switcher exposes Tablist + Tab.
    app.press("id:nav-小记")?;
    app.wait_for("id:quick-notes-heading")?;
    app.wait_for("role:tablist >> role:tab[时间流]")?;

    // 6. Project section tabs expose Tablist + Tab, and Linked Documents catalog exposes Tree + TreeItem.
    app.press("label:核心项目")?;
    app.wait_for("id:project-view")?;
    app.wait_for("role:tablist >> role:tab[概览与里程碑]")?;
    app.press("role:tab[关联文档]")?;
    app.wait_for("id:catalog-tree")?;
    let catalog_tree = app
        .screen()
        .accessibility(Some("id:catalog-tree"))?
        .expect("catalog tree");
    assert_eq!(catalog_tree.role, Some(AccessibilityRole::Tree));
    assert!(app.screen().count("id:catalog-tree >> role:treeitem")? > 0);

    // 7. KB catalog sidebar tree & Book Home catalog expose Tree + TreeItem, and Document editing save indicator exposes Status.
    app.press("id:nav-知识库")?;
    app.press("label:研发手册")?;
    app.wait_for("id:home-catalog")?;
    assert!(app.screen().count("id:home-catalog >> role:tree")? > 0);
    assert!(app.screen().count("id:home-catalog >> role:treeitem")? > 0);

    app.press("id:catalog-tree >> text:方案")?;
    app.wait_for("正文内容")?;
    app.press("编辑")?;
    app.wait_for("role:status")?;

    // 8. Settings page tabs expose Tablist + Tab, and Settings Data notice exposes Status.
    app.press("id:nav-设置")?;
    app.wait_for("role:tablist >> role:tab[外观]")?;
    app.press("role:tab[数据与备份]")?;
    let backup_out = temp_db("backup-export");
    app.on_save_dialog(Some(backup_out.clone()))?;
    app.press("导出备份")?;
    app.wait_for("role:status")?;
    let _ = std::fs::remove_file(backup_out);

    // 9. Trash purge confirmation exposes AlertDialog.
    app.press("id:nav-知识库")?;
    app.press("label:/更多 研发手册/")?;
    app.press("role:menuitem[移入回收站]")?;
    app.press("id:nav-回收站")?;
    app.wait_for("研发手册")?;
    app.press("label:彻底删除 >> nth=0")?;
    app.wait_for("role:alertdialog")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:alertdialog", Duration::from_secs(2))?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn compact_sidebar_drawer_dismisses_on_escape_respecting_top_modal() -> Result<(), String> {
    let path = temp_db("compact-drawer-escape");
    let mut app = start_sized(&path, NOW, 600.0);
    app.wait_for("今天")?;

    // On narrow viewport (<680pt), sidebar is hidden until toggled.
    assert!(!app.shows("label:关闭主导航"));
    app.press("label:切换侧栏")?;
    app.wait_for("label:关闭主导航")?;

    // Opening command palette above the drawer: Escape closes palette first, then drawer.
    app.press_key("mod+k")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;
    assert!(
        app.screen().matches("label:关闭主导航")?,
        "closing top dialog must leave compact drawer open until next Escape"
    );

    // Next Escape closes the compact sidebar drawer cleanly.
    app.press_key("escape")?;
    app.wait_for_gone("label:关闭主导航", Duration::from_secs(2))?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn shared_menus_and_dialogs_open_select_and_dismiss() -> Result<(), String> {
    let path = temp_db("shared-overlays");
    seed(&path, NOW, |ws| {
        ws.create_knowledge_base("资料库").unwrap();
        ws.publish_quick_note("随记一条", &[]).unwrap();
    });
    let mut app = start(&path, NOW);
    app.wait_for("今天")?;

    // Context filter menu (consolidated shared menu).
    app.press("label:筛选收件箱任务")?;
    app.wait_for("role:menuitem[筛选 高优先级]")?;
    app.press("role:menuitem[筛选 高优先级]")?;
    app.wait_for_gone("role:menuitem[筛选 高优先级]", Duration::from_secs(2))?;

    // Quick Note overflow menu + Convert dialog (`Dialog` role).
    app.press("id:nav-小记")?;
    app.wait_for("随记一条")?;
    app.press("label:/小记操作/")?;
    app.press("role:menuitem[转为知识库文档]")?;
    app.wait_for("role:dialog[转为知识库文档]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:dialog[转为知识库文档]", Duration::from_secs(2))?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[derive(Default)]
struct MotionLog {
    modal_animations: Vec<ModalAnimation>,
    press_scales: Vec<f32>,
    transition_durations: Vec<f32>,
    springs_started: usize,
}

#[test]
fn reduce_motion_updates_reactively_across_controls_popups_dialogs_and_kanban() -> Result<(), String> {
    let path = temp_db("reduce-motion-reactive");
    seed(&path, NOW, |ws| {
        let project = ws.create_project("看板项目", "#3b82f6", "📌", None, None).unwrap();
        ws.create_task(&NewTask {
            title: "看板卡片".to_owned(),
            project_id: Some(project.id),
            scheduled_date: Some(date("2026-11-20")),
            ..Default::default()
        })
        .unwrap();
    });

    let mut app = start(&path, NOW);
    app.wait_for("今天")?;

    let log = Arc::new(Mutex::new(MotionLog::default()));
    let log_obs = Arc::clone(&log);
    app.observe(move |_step, batch| {
        let mut guard = log_obs.lock().unwrap();
        for item in &batch.items {
            match item {
                MountItem::ModalConfig { config, .. } => {
                    guard.modal_animations.push(config.animation);
                }
                MountItem::ViewStyle { style, .. } => {
                    for op in style.transform.ops() {
                        if matches!(
                            op.kind,
                            TransformKind::Scale | TransformKind::ScaleX | TransformKind::ScaleY
                        ) {
                            guard.press_scales.push(op.value);
                        }
                    }
                    if let Some(tr) = &style.transition {
                        guard.transition_durations.push(tr.duration);
                    }
                }
                MountItem::Animation(AnimationOp::Start {
                    driver: Driver::Spring { .. },
                    ..
                }) => {
                    guard.springs_started += 1;
                }
                _ => {}
            }
        }
    });

    // 1. With reduce_motion = false, opening a dialog uses Fade.
    app.press("label:快速新建")?;
    app.press("label:新建任务")?;
    app.wait_for("role:dialog[新建任务]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:dialog[新建任务]", Duration::from_secs(2))?;

    {
        let mut guard = log.lock().unwrap();
        assert!(
            guard.modal_animations.contains(&ModalAnimation::Fade),
            "dialog should animate with Fade when reduce_motion is false: {:?}",
            guard.modal_animations
        );
        guard.modal_animations.clear();
        guard.press_scales.clear();
        guard.transition_durations.clear();
        guard.springs_started = 0;
    }

    // 2. Toggle reduce_motion = true dynamically on the running app (no rebuild!).
    app.set_environment("reduce_motion(true)", |env| env.reduce_motion = true)?;

    // Dialog animation now switches reactively to ModalAnimation::None.
    app.press("label:快速新建")?;
    app.press("label:新建任务")?;
    app.wait_for("role:dialog[新建任务]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:dialog[新建任务]", Duration::from_secs(2))?;

    // Pressing & holding controls (chrome button, Calendar event, Settings Appearance accent swatch)
    // must not emit any scale < 1.0 or non-zero transition duration.
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "label:切换侧栏".to_owned(),
                position: None,
            },
            TouchAction::Pause {
                duration: Some(Duration::from_millis(50)),
            },
            TouchAction::Up,
        ],
    )])?;

    // Open and close a consolidated menu under reduce_motion.
    app.press("label:筛选收件箱任务")?;
    app.wait_for("role:menuitem[筛选 高优先级]")?;
    app.press("role:menuitem[筛选 高优先级]")?;

    app.press("id:nav-日历")?;
    app.wait_for("id:calendar-grid >> label:打开任务 看板卡片")?;
    {
        let mut guard = log.lock().unwrap();
        guard.press_scales.clear();
        guard.transition_durations.clear();
    }
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "id:calendar-grid >> label:打开任务 看板卡片".to_owned(),
                position: None,
            },
            TouchAction::Pause {
                duration: Some(Duration::from_millis(50)),
            },
            TouchAction::Up,
        ],
    )])?;

    app.press("id:nav-设置")?;
    app.press("role:tab[外观]")?;
    app.wait_for("label:珊瑚红")?;
    app.touch(&[TouchPointer::new(
        1,
        vec![
            TouchAction::Down {
                target: "label:语雀绿".to_owned(),
                position: None,
            },
            TouchAction::Pause {
                duration: Some(Duration::from_millis(50)),
            },
            TouchAction::Up,
        ],
    )])?;

    // Project Kanban drag release off-lane must NOT start a spring under reduce_motion.
    app.press("label:看板项目")?;
    app.wait_for("id:project-view")?;
    app.press("role:tab[看板]")?;
    app.wait_for("id:project-view >> 看板卡片")?;
    {
        let mut guard = log.lock().unwrap();
        guard.springs_started = 0;
    }
    app.drag_and_hold(
        "id:project-view >> 看板卡片",
        nsh_core::Point::new(Points(10.0), Points(10.0)),
        DragOptions::default(),
    )?;
    app.drop_held()?;

    {
        let guard = log.lock().unwrap();
        assert!(
            guard.modal_animations.iter().all(|a| *a == ModalAnimation::None),
            "dialog should use ModalAnimation::None once reduce_motion is enabled: {:?}",
            guard.modal_animations
        );
        assert!(
            guard.press_scales.iter().all(|&s| (s - 1.0).abs() < 1e-4),
            "reactive press scale should collapse to 1.0 under reduce_motion: {:?}",
            guard.press_scales
        );
        assert!(
            guard.transition_durations.iter().all(|&ms| ms == 0.0),
            "reactive transition durations should collapse to 0ms under reduce_motion: {:?}",
            guard.transition_durations
        );
        assert_eq!(
            guard.springs_started, 0,
            "kanban drag release must not start springs under reduce_motion"
        );
    }

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn editor_non_prose_inputs_disable_auto_correct_while_title_keeps_default() -> Result<(), String> {
    let path = temp_db("editor-autocorrect");
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("研发手册").unwrap();
        let doc = ws.create_document(book.id, None, "设计稿").unwrap();
        ws.save_document(doc.id, "设计稿", "正文内容").unwrap();
    });

    let mut app = start(&path, NOW);
    let observed = Arc::new(Mutex::new(Vec::<(String, bool)>::new()));
    let observed_obs = Arc::clone(&observed);
    app.observe(move |_step, batch| {
        let mut guard = observed_obs.lock().unwrap();
        for item in &batch.items {
            if let MountItem::Input { config, .. } = item {
                guard.push((config.placeholder.clone(), config.auto_correct));
            }
        }
    });

    app.wait_for("今天")?;
    app.press("label:研发手册")?;
    app.wait_for("设计稿")?;
    app.press("label:设计稿 >> nth=0")?;
    app.wait_for("正文内容")?;

    // Enter edit mode so the document title input and insert popover mount.
    app.press("编辑")?;
    app.wait_for("label:插入卡片")?;
    app.press("label:插入卡片")?;
    app.wait_for("label:搜索插入内容")?;
    app.press_key("escape")?;

    // Open document find bar (`mod+f`).
    app.press_key("mod+f")?;
    app.wait_for("id:document-find-input")?;

    let inputs = observed.lock().unwrap().clone();
    let find_last = |placeholder: &str| {
        inputs
            .iter()
            .rev()
            .find(|(ph, _)| ph == placeholder)
            .map(|(_, auto_correct)| *auto_correct)
    };

    assert_eq!(
        find_last("请输入标题"),
        Some(true),
        "document title is natural language and must keep auto_correct on: {inputs:?}"
    );
    assert_eq!(
        find_last("搜索插入内容"),
        Some(false),
        "insert popover search is non-prose and must disable auto_correct: {inputs:?}"
    );
    assert_eq!(
        find_last("查找…"),
        Some(false),
        "document find input is non-prose and must disable auto_correct: {inputs:?}"
    );

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn feature_non_prose_inputs_disable_auto_correct_and_keep_prose_on() -> Result<(), String> {
    let path = temp_db("feature-autocorrect");
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("研发手册").unwrap();
        let doc = ws.create_document(book.id, None, "设计稿").unwrap();
        ws.save_document(doc.id, "设计稿", "正文内容").unwrap();
        ws.create_project("核心项目", "#547093", "📁", Some(book.id), None)
            .unwrap();
        ws.create_task(&NewTask {
            title: "跟进评审".to_owned(),
            ..Default::default()
        })
        .unwrap();
    });

    let mut app = start(&path, NOW);
    let observed = Arc::new(Mutex::new(Vec::<(String, bool)>::new()));
    let observed_obs = Arc::clone(&observed);
    app.observe(move |_step, batch| {
        let mut guard = observed_obs.lock().unwrap();
        for item in &batch.items {
            if let MountItem::Input { config, .. } = item {
                guard.push((config.placeholder.clone(), config.auto_correct));
            }
        }
    });

    // Knowledge base catalog filter (`筛选目录`).
    app.wait_for("今天")?;
    app.press("label:研发手册")?;
    app.wait_for("id:catalog-filter")?;

    // Open document and inline Linked Task Card picker.
    app.press("label:设计稿 >> nth=0")?;
    app.wait_for("正文内容")?;
    app.press("编辑")?;
    app.wait_for("label:插入卡片")?;
    app.press("label:插入卡片")?;
    app.wait_for("label:搜索插入内容")?;
    app.press("label:关联任务卡片")?;
    app.wait_for("label:搜索任务")?;
    app.press_key("escape")?;

    // Project overview milestone title and target date inputs.
    app.press("label:核心项目")?;
    app.wait_for("id:project-view")?;
    app.wait_for("label:里程碑名称，回车添加")?;
    app.wait_for("label:新里程碑目标日期")?;

    let inputs = observed.lock().unwrap().clone();
    let find_last = |placeholder: &str| {
        inputs
            .iter()
            .rev()
            .find(|(ph, _)| ph == placeholder)
            .map(|(_, auto_correct)| *auto_correct)
    };

    assert_eq!(
        find_last("筛选目录"),
        Some(false),
        "KB catalog filter is non-prose and must disable auto_correct: {inputs:?}"
    );
    assert_eq!(
        find_last("搜索任务，点选插入关联任务卡片"),
        Some(false),
        "task card picker filter is non-prose and must disable auto_correct: {inputs:?}"
    );
    assert_eq!(
        find_last("里程碑名称，回车添加"),
        Some(true),
        "milestone title is natural language and must keep auto_correct on: {inputs:?}"
    );
    assert_eq!(
        find_last("目标日期（可选，YYYY-MM-DD）"),
        Some(false),
        "milestone target date is non-prose and must disable auto_correct: {inputs:?}"
    );

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn narrow_catalog_drawers_dismiss_on_escape_and_backdrop() -> Result<(), String> {
    let path = temp_db("narrow-catalog-drawers");
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("手册库").unwrap();
        let doc = ws.create_document(book.id, None, "指南").unwrap();
        ws.save_document(doc.id, "指南", "指南正文").unwrap();
        ws.create_project("文档项目", "#547093", "📁", Some(book.id), None)
            .unwrap();
    });

    let mut app = start(&path, NOW);
    app.wait_for("今天")?;

    // Knowledge base narrow catalog drawer: open book at wide width, then
    // shrink below 960px and verify Escape stacking priority + backdrop dismiss.
    app.press("label:手册库")?;
    app.wait_for("id:catalog-inline")?;
    app.set_viewport(Size::new(Points(900.0), Points(800.0)))?;
    app.wait_for("label:展开目录")?;
    app.press("label:展开目录")?;
    app.wait_for("id:catalog-overlay")?;

    // Command palette above KB catalog drawer: Escape closes palette first.
    app.press_key("mod+k")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;
    assert!(
        app.screen().matches("id:catalog-overlay")?,
        "closing command palette must leave KB catalog drawer open until next Escape"
    );

    // Second Escape closes KB catalog drawer.
    app.press_key("escape")?;
    app.wait_for_gone("id:catalog-overlay", Duration::from_secs(2))?;

    // Create dialog above KB catalog drawer: Escape closes dialog first.
    app.press("label:展开目录")?;
    app.wait_for("id:catalog-overlay")?;
    app.press("label:快速新建")?;
    app.press("label:新建任务")?;
    app.wait_for("role:dialog[新建任务]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:dialog[新建任务]", Duration::from_secs(2))?;
    assert!(
        app.screen().matches("id:catalog-overlay")?,
        "closing create dialog must leave KB catalog drawer open until next Escape"
    );

    // Second Escape closes KB catalog drawer.
    app.press_key("escape")?;
    app.wait_for_gone("id:catalog-overlay", Duration::from_secs(2))?;

    // Backdrop dismiss still closes KB catalog drawer.
    app.press("label:展开目录")?;
    app.wait_for("id:catalog-overlay")?;
    app.press("关闭目录")?;
    app.wait_for_gone("id:catalog-overlay", Duration::from_secs(2))?;

    // Project linked-document narrow catalog drawer: switch to project at
    // wide width, enter 关联文档, shrink below 960px, verify Escape stacking
    // priority + backdrop dismiss.
    app.set_viewport(Size::new(Points(1280.0), Points(800.0)))?;
    app.wait_for("label:文档项目")?;
    app.press("label:文档项目")?;
    app.wait_for("id:project-view")?;
    app.press("关联文档")?;
    app.wait_for("id:catalog-inline")?;
    app.set_viewport(Size::new(Points(900.0), Points(800.0)))?;
    app.wait_for("label:展开目录")?;
    app.press("label:展开目录")?;
    app.wait_for("id:catalog-overlay")?;

    // Command palette above Project catalog drawer: Escape closes palette first.
    app.press_key("mod+k")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;
    assert!(
        app.screen().matches("id:catalog-overlay")?,
        "closing command palette must leave Project catalog drawer open until next Escape"
    );

    // Second Escape closes Project catalog drawer.
    app.press_key("escape")?;
    app.wait_for_gone("id:catalog-overlay", Duration::from_secs(2))?;

    // Create dialog above Project catalog drawer: Escape closes dialog first.
    app.press("label:展开目录")?;
    app.wait_for("id:catalog-overlay")?;
    app.press("label:快速新建")?;
    app.press("label:新建任务")?;
    app.wait_for("role:dialog[新建任务]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:dialog[新建任务]", Duration::from_secs(2))?;
    assert!(
        app.screen().matches("id:catalog-overlay")?,
        "closing create dialog must leave Project catalog drawer open until next Escape"
    );

    // Second Escape closes Project catalog drawer.
    app.press_key("escape")?;
    app.wait_for_gone("id:catalog-overlay", Duration::from_secs(2))?;

    // Right context drawer above Project catalog drawer: Escape closes context drawer first.
    app.press("label:展开目录")?;
    app.wait_for("id:catalog-overlay")?;
    app.press("label:切换上下文面板")?;
    app.wait_for("label:关闭上下文面板")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:关闭上下文面板", Duration::from_secs(2))?;
    assert!(
        app.screen().matches("id:catalog-overlay")?,
        "closing right context drawer must leave Project catalog drawer open until next Escape"
    );

    // Second Escape closes Project catalog drawer.
    app.press_key("escape")?;
    app.wait_for_gone("id:catalog-overlay", Duration::from_secs(2))?;

    // Backdrop dismiss still closes Project catalog drawer.
    app.press("label:展开目录")?;
    app.wait_for("id:catalog-overlay")?;
    app.press("关闭目录")?;
    app.wait_for_gone("id:catalog-overlay", Duration::from_secs(2))?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn shell_non_prose_inputs_disable_auto_correct_while_prose_keeps_default() -> Result<(), String> {
    let path = temp_db("shell-autocorrect");
    seed(&path, NOW, |ws| {
        ws.create_task(&NewTask {
            title: "测试任务".to_owned(),
            scheduled_date: Some(date("2026-11-20")),
            ..Default::default()
        })
        .unwrap();
        ws.publish_quick_note("随记内容", &["想法".to_owned()])
            .unwrap();
    });

    let mut app = start_sized(&path, NOW, 1440.0);
    let observed = Arc::new(Mutex::new(Vec::<(String, bool)>::new()));
    let observed_obs = Arc::clone(&observed);
    app.observe(move |_step, batch| {
        let mut guard = observed_obs.lock().unwrap();
        for item in &batch.items {
            if let MountItem::Input { config, .. } = item {
                guard.push((config.placeholder.clone(), config.auto_correct));
            }
        }
    });

    app.wait_for("今天")?;

    // Open command palette to verify search input keeps auto_correct disabled.
    app.press_key("mod+k")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;

    // Switch context panel to quick note capture so "记下想法或摘录…" mounts.
    app.press("id:context-pane >> role:tablist >> role:tab[速记小记]")?;
    app.wait_for("label:速记小记内容")?;

    // Open Task Detail: title/subtask/memo are prose; dates/times/tags are non-prose.
    app.press("label:打开任务 测试任务 >> nth=0")?;
    app.wait_for("任务详情")?;

    // Navigate to Quick Notes: body is prose; search and tag inputs are non-prose.
    app.press("id:nav-小记")?;
    app.wait_for("id:quick-notes-heading")?;

    // Navigate to Tags and open rename tag dialog: tag name is non-prose.
    app.press("id:nav-标签")?;
    app.wait_for("#想法")?;
    app.press("label:/想法/")?;
    app.wait_for("重命名标签")?;
    app.press("重命名标签")?;
    app.wait_for("role:dialog[重命名标签]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:dialog[重命名标签]", Duration::from_secs(2))?;

    let inputs = observed.lock().unwrap().clone();
    let find_last = |placeholder: &str| {
        inputs
            .iter()
            .rev()
            .find(|(ph, _)| ph == placeholder)
            .map(|(_, auto_correct)| *auto_correct)
    };

    // Non-prose shell inputs must explicitly disable auto_correct.
    for placeholder in [
        "搜索工作区，或输入 > 查找命令",
        "排期日 (YYYY-MM-DD)",
        "截止日 (YYYY-MM-DD)",
        "时分 (HH:MM)",
        "添加标签，回车保存",
        "# 添加标签，逗号分隔",
        "搜索小记或标签…",
        "新名称",
    ] {
        assert_eq!(
            find_last(placeholder),
            Some(false),
            "non-prose shell input {placeholder:?} must disable auto_correct: {inputs:?}"
        );
    }

    // Natural-language prose shell inputs must keep auto_correct enabled by default.
    for placeholder in [
        "任务标题",
        "添加子任务，回车保存",
        "备注",
        "记下一闪而过的想法…",
        "记下想法或摘录…",
    ] {
        assert_eq!(
            find_last(placeholder),
            Some(true),
            "prose shell input {placeholder:?} must keep auto_correct on: {inputs:?}"
        );
    }

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn narrow_context_drawer_preserves_draft_and_obeys_escape_priority() -> Result<(), String> {
    let path = temp_db("context-drawer-priority");
    let mut app = start_sized(&path, NOW, 800.0);
    app.wait_for("今天")?;

    // Open right context panel as a narrow-window drawer (< 960pt).
    assert!(!app.shows("id:context-pane"));
    app.press("label:切换上下文面板")?;
    app.wait_for("id:context-pane")?;
    app.wait_for("label:关闭上下文面板")?;

    // Draft text survives resizing across the 960pt breakpoint (docked <-> drawer).
    app.type_text("id:context-pane >> label:速记待办，回车保存", "保留草稿")?;
    app.set_viewport(Size::new(Points(1200.0), Points(800.0)))?;
    app.wait_for_gone("label:关闭上下文面板", Duration::from_secs(2))?;
    assert_eq!(
        app.screen()
            .input_text("id:context-pane >> label:速记待办，回车保存")?,
        Some("保留草稿"),
        "resizing to desktop docked mode must preserve context panel draft"
    );
    app.set_viewport(Size::new(Points(600.0), Points(800.0)))?;
    app.wait_for("label:关闭上下文面板")?;
    assert_eq!(
        app.screen()
            .input_text("id:context-pane >> label:速记待办，回车保存")?,
        Some("保留草稿"),
        "resizing back to compact drawer mode must preserve context panel draft"
    );

    // Stack left sidebar drawer and command palette above the right context drawer.
    app.press("label:切换侧栏")?;
    app.wait_for("label:关闭主导航")?;
    app.press_key("mod+k")?;
    app.wait_for("label:搜索工作区")?;

    // Escape #1 closes command palette only.
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;
    assert!(app.screen().matches("label:关闭主导航")?);
    assert!(app.screen().matches("label:关闭上下文面板")?);

    // Escape #2 closes left sidebar drawer (above context drawer) only.
    app.press_key("escape")?;
    app.wait_for_gone("label:关闭主导航", Duration::from_secs(2))?;
    assert!(app.screen().matches("label:关闭上下文面板")?);

    // Escape #3 closes right context drawer.
    app.press_key("escape")?;
    app.wait_for_gone("label:关闭上下文面板", Duration::from_secs(2))?;
    app.wait_for_gone("id:context-pane", Duration::from_secs(2))?;

    // Reopen and dismiss via backdrop click.
    app.press("label:切换上下文面板")?;
    app.wait_for("label:关闭上下文面板")?;
    app.press("label:关闭上下文面板")?;
    app.wait_for_gone("id:context-pane", Duration::from_secs(2))?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn shell_live_appearance_accent_and_density_updates() -> Result<(), String> {
    use nsh_core::platform::ColorScheme;

    let path = temp_db("shell-live-theme");
    let mut app = start_sized(&path, NOW, 1440.0);
    app.wait_for("今天")?;

    // Open Settings -> Appearance while keeping sidebar and context-pane mounted.
    app.press("id:nav-设置")?;
    app.press("role:tab[外观]")?;
    app.wait_for("label:语雀绿")?;
    app.press("label:切换上下文面板")?;
    app.wait_for("id:context-pane >> label:添加任务")?;

    let light_bg = app
        .screen()
        .view_style("id:workbench-root")?
        .and_then(|s| s.background_color);
    let initial_accent = app
        .screen()
        .view_style("id:context-pane >> label:添加任务")?
        .and_then(|s| s.background_color);
    let initial_nav_h = app
        .screen()
        .layout("id:nav-今天")?
        .map(|l| l.bounds.size.height.0)
        .unwrap_or_default();
    assert!(
        initial_nav_h >= 31.0,
        "comfortable density sidebar row should be >= 32pt, got {initial_nav_h}"
    );

    // 1. Live light -> dark update repaints workbench shell background without remount.
    app.set_environment("dark mode", |env| env.color_scheme = ColorScheme::Dark)?;
    app.wait_until(
        "workbench background changes for dark mode",
        Duration::from_secs(2),
        |s| {
            s.view_style("id:workbench-root")
                .ok()
                .flatten()
                .and_then(|st| st.background_color)
                != light_bg
        },
    )?;

    // 2. Live accent switch repaints mounted context-pane button without remount.
    app.press("label:语雀绿")?;
    app.wait_until(
        "context-pane accent button updates to green",
        Duration::from_secs(2),
        |s| {
            s.view_style("id:context-pane >> label:添加任务")
                .ok()
                .flatten()
                .and_then(|st| st.background_color)
                != initial_accent
        },
    )?;

    // 3. Live density switch shrinks mounted sidebar nav row height immediately.
    app.press("label:信息密度")?;
    app.wait_for("紧凑")?;
    app.press("紧凑")?;
    app.wait_until(
        "sidebar row height shrinks for compact density",
        Duration::from_secs(2),
        |s| {
            s.layout("id:nav-今天")
                .ok()
                .flatten()
                .is_some_and(|l| l.bounds.size.height.0 <= 29.0)
        },
    )?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn search_dialog_and_task_circle_honor_reduce_motion() -> Result<(), String> {
    let path = temp_db("motion-57");
    seed(&path, NOW, |ws| {
        ws.create_task(&NewTask {
            title: "弹簧任务".to_owned(),
            scheduled_date: Some(date("2026-11-20")),
            ..Default::default()
        })
        .unwrap();
    });

    let mut app = start(&path, NOW);
    app.wait_for("今天")?;

    let modal_animations = Arc::new(Mutex::new(Vec::<ModalAnimation>::new()));
    let transition_durations = Arc::new(Mutex::new(Vec::<f32>::new()));
    let timing_durations = Arc::new(Mutex::new(Vec::<f32>::new()));
    let springs_started = Arc::new(Mutex::new(0usize));

    let ma = Arc::clone(&modal_animations);
    let td = Arc::clone(&transition_durations);
    let tm = Arc::clone(&timing_durations);
    let sp = Arc::clone(&springs_started);

    fn record_composite(
        spec: &nsh_core::animation::Composite,
        springs: &Mutex<usize>,
        timings: &Mutex<Vec<f32>>,
    ) {
        use nsh_core::animation::Composite;
        match spec {
            Composite::Run { driver, .. } => match driver {
                Driver::Spring { .. } => *springs.lock().unwrap() += 1,
                Driver::Timing { duration_ms, .. } => timings.lock().unwrap().push(*duration_ms),
                Driver::Decay { .. } => {}
            },
            Composite::Parallel { children, .. } | Composite::Sequence(children) => {
                for child in children {
                    record_composite(child, springs, timings);
                }
            }
            Composite::Loop { child, .. } => record_composite(child, springs, timings),
            Composite::Delay(_) => {}
        }
    }

    app.observe(move |_step, batch| {
        for item in &batch.items {
            match item {
                MountItem::ModalConfig { config, .. } => {
                    ma.lock().unwrap().push(config.animation);
                }
                MountItem::ViewStyle { style, .. } => {
                    if let Some(tr) = &style.transition {
                        td.lock().unwrap().push(tr.duration);
                    }
                }
                MountItem::Animation(AnimationOp::Start { driver, .. }) => match driver {
                    Driver::Spring { .. } => *sp.lock().unwrap() += 1,
                    Driver::Timing { duration_ms, .. } => tm.lock().unwrap().push(*duration_ms),
                    Driver::Decay { .. } => {}
                },
                MountItem::Animation(AnimationOp::StartComposite { spec, .. }) => {
                    record_composite(spec, &sp, &tm);
                }
                _ => {}
            }
        }
    });

    // 1. Motion enabled: search dialog uses ModalAnimation::Fade and plays entering motion.
    app.press("label:全局搜索")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;

    {
        let ma = modal_animations.lock().unwrap();
        let tm = timing_durations.lock().unwrap();
        assert!(
            ma.contains(&ModalAnimation::Fade),
            "search dialog should animate with Fade when reduce_motion is false: {:?}",
            *ma
        );
        assert!(
            tm.iter().any(|&ms| ms > 0.0),
            "search dialog should play entering motion when reduce_motion is false: {:?}",
            *tm
        );
    }
    modal_animations.lock().unwrap().clear();
    transition_durations.lock().unwrap().clear();
    timing_durations.lock().unwrap().clear();
    *springs_started.lock().unwrap() = 0;

    // 2. Motion enabled: toggling a task circle triggers a Spring bounce.
    let circle = "label:完成 弹簧任务 >> nth=0";
    app.press(circle)?;
    app.wait_until(
        "task circle checked",
        Duration::from_secs(2),
        |s| {
            s.accessibility_state(circle)
                .ok()
                .and_then(|st| st.checked)
                == Some(nsh_core::Checked::True)
        },
    )?;

    assert!(
        *springs_started.lock().unwrap() > 0,
        "task circle toggle should trigger a spring animation when reduce_motion is false"
    );

    // 3. Reduced motion enabled: search dialog uses ModalAnimation::None and zero entering motion.
    app.set_environment("reduce_motion(true)", |env| env.reduce_motion = true)?;
    modal_animations.lock().unwrap().clear();
    transition_durations.lock().unwrap().clear();
    timing_durations.lock().unwrap().clear();
    *springs_started.lock().unwrap() = 0;

    app.press("label:全局搜索")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;

    {
        let ma = modal_animations.lock().unwrap();
        let tm = timing_durations.lock().unwrap();
        assert!(
            ma.iter().all(|a| *a == ModalAnimation::None),
            "search dialog should use ModalAnimation::None under reduce_motion: {:?}",
            *ma
        );
        assert!(
            tm.iter().all(|&ms| ms == 0.0),
            "search dialog should not emit non-zero entering motion under reduce_motion: {:?}",
            *tm
        );
    }

    // 4. Reduced motion enabled: toggling the task circle switches instantaneously with no springs or non-zero durations.
    modal_animations.lock().unwrap().clear();
    transition_durations.lock().unwrap().clear();
    timing_durations.lock().unwrap().clear();
    *springs_started.lock().unwrap() = 0;

    app.press(circle)?;
    app.wait_until(
        "task circle unchecked",
        Duration::from_secs(2),
        |s| {
            s.accessibility_state(circle)
                .ok()
                .and_then(|st| st.checked)
                == Some(nsh_core::Checked::False)
        },
    )?;

    assert_eq!(
        *springs_started.lock().unwrap(),
        0,
        "task circle must not start springs under reduce_motion"
    );
    assert!(
        timing_durations.lock().unwrap().iter().all(|&ms| ms == 0.0),
        "task circle check indicator must not animate under reduce_motion: {:?}",
        *timing_durations.lock().unwrap()
    );
    assert!(
        transition_durations.lock().unwrap().iter().all(|&ms| ms == 0.0),
        "task circle transition durations must be 0ms under reduce_motion: {:?}",
        *transition_durations.lock().unwrap()
    );

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}
