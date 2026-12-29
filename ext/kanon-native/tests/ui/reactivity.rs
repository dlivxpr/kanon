//! Reactivity integration tests for ticket #38: live accent token propagation,
//! reactive hover state styles, and `linked_signal` draft/selection resets.

use std::path::PathBuf;
use std::time::SystemTime;

use kanon_native::domain::{FixedClock, LocalDate, LocalDateTime, LocalTime, NewTask, Workspace};
use kanon_native::{AppProps, LegacyApp};
use nsh_core::{Checked, Color};
use nsh_core::platform::{ColorScheme, Idiom, Os};
use nsh_engine::{EngineConfig, Environment, Points, Root, Size};
use nsh_testing::Headless;

struct Fixture {
    path: PathBuf,
    _dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("create isolated reactivity test dir");
        Self {
            path: dir.path().join("workspace.sqlite3"),
            _dir: dir,
        }
    }

    fn seed(&self, now: &str, f: impl FnOnce(&mut Workspace)) {
        let mut ws = Workspace::open(&self.path, FixedClock::at(at(now))).expect("open workspace");
        f(&mut ws);
    }

    fn start(&self, now: &str) -> Headless {
        let path = self.path.to_string_lossy().into_owned();
        Headless::start(EngineConfig {
            viewport: Size::new(Points(1280.0), Points(800.0)),
            clock: nsh_engine::Clock::manual(wall_time(now)),
            environment: Environment {
                os: Os::MacOs,
                idiom: Idiom::Desktop,
                color_scheme: ColorScheme::Light,
                reduce_motion: true,
                ..Environment::default()
            },
            ..EngineConfig::new(
                Root::new::<LegacyApp>(move || AppProps {
                    workspace_path: Some(path.clone()).into(),
                    fixed_now: None.into(),
                })
                .tokens(
                    nsh_base::Theme::from_json(include_str!("../../../../theme.json"))
                        .expect("theme.json")
                        .into_tokens(),
                ),
            )
        })
        .expect("start headless workbench")
    }
}

fn at(value: &str) -> LocalDateTime {
    LocalDateTime::parse(value).unwrap()
}

fn date(value: &str) -> LocalDate {
    LocalDate::parse(value).unwrap()
}

fn time(value: &str) -> LocalTime {
    LocalTime::parse(value).unwrap()
}

fn wall_time(value: &str) -> SystemTime {
    let local = at(value);
    let d = time::Date::from_calendar_date(
        local.date.year,
        local.date.month.try_into().unwrap(),
        local.date.day,
    )
    .unwrap();
    let t = time::Time::from_hms(local.time.hour, local.time.minute, 0).unwrap();
    let dt = time::PrimitiveDateTime::new(d, t).assume_utc();
    let secs = dt.unix_timestamp();
    if secs >= 0 {
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs as u64)
    } else {
        std::time::SystemTime::UNIX_EPOCH
    }
}

#[test]
fn live_accent_switch_repaints_already_mounted_controls() -> Result<(), String> {
    let fx = Fixture::new();
    let now = "2026-11-20 09:00";
    fx.seed(now, |ws| {
        ws.create_task(&NewTask {
            title: "昨日截止事项".into(),
            due_date: Some(date("2026-11-19")),
            ..Default::default()
        })
        .unwrap();
    });

    let mut app = fx.start(now);
    // Open Settings and bring back the Task Overview panel so `context-pane`
    // (holding the overdue badge and primary capture button) stays mounted
    // continuously across the accent change.
    app.wait_for("id:nav-设置")?;
    app.press("id:nav-设置")?;
    app.press("label:外观")?;
    app.wait_for("label:语雀绿")?;
    app.press("id:inbox-badge")?;
    app.wait_for("id:context-pane >> text:逾期 >> nth=1")?;

    // Initially coral (#ff4f4f / soft #fdece9 / ink #b92e2d).
    let coral = Color(0xff4f4fff);
    let coral_soft = 0xfdece9ff_u32;
    let coral_ink = Color(0xb92e2dff);
    let green = Color(0x00b96bff);
    let green_soft = 0xe4f6edff_u32;
    let green_ink = Color(0x0a7646ff);
    let cobalt = Color(0x3b82f6ff);
    let cobalt_soft = 0xeaf1fbff_u32;
    let cobalt_ink = Color(0x325fa5ff);

    assert_eq!(
        app.screen()
            .span_style("id:context-pane >> text:逾期 >> nth=1")?
            .color,
        coral,
        "overdue badge text starts as coral accent"
    );
    assert_eq!(
        app.screen()
            .view_style("id:context-pane >> label:添加任务")?
            .and_then(|s| s.background_color),
        Some(coral.0),
        "primary button starts with coral accent background"
    );
    assert_eq!(
        app.screen().span_style("label:外观 >> text:外观")?.color,
        coral_ink,
        "active settings tab starts with coral accent_ink"
    );

    // Switch main accent to green in Settings without remounting context-pane.
    app.press("label:语雀绿")?;

    // Already-mounted overdue badge, primary button, and active tab indicator update immediately.
    app.wait_until(
        "mounted controls update to green accent",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .span_style("id:context-pane >> text:逾期 >> nth=1")
                .is_ok_and(|s| s.color == green)
                && screen
                    .view_style("id:context-pane >> label:添加任务")
                    .ok()
                    .flatten()
                    .and_then(|s| s.background_color)
                    == Some(green.0)
                && screen
                    .span_style("label:外观 >> text:外观")
                    .is_ok_and(|s| s.color == green_ink)
        },
    )?;

    // Open Task Detail in context-pane while staying on Settings Appearance,
    // then switch accent to cobalt and verify live chip + button + tab updates.
    app.press("id:context-pane >> label:打开任务 昨日截止事项")?;
    app.wait_for("id:context-pane >> label:待办")?;
    assert_eq!(
        app.screen()
            .view_style("id:context-pane >> label:待办")?
            .and_then(|s| s.background_color),
        Some(green_soft),
        "selected status chip starts with green accent_soft"
    );
    assert_eq!(
        app.screen()
            .view_style("id:context-pane >> label:待办")?
            .map(|s| s.border_colors[0]),
        Some(green.0),
        "selected status chip border starts with green accent"
    );

    app.press("label:钴蓝")?;
    app.wait_until(
        "mounted task detail chip and settings tab update to cobalt accent",
        std::time::Duration::from_secs(2),
        |screen| {
            let chip = screen
                .view_style("id:context-pane >> label:待办")
                .ok()
                .flatten();
            chip.as_ref().and_then(|s| s.background_color) == Some(cobalt_soft)
                && chip.as_ref().map(|s| s.border_colors[0]) == Some(cobalt.0)
                && screen
                    .span_style("id:context-pane >> label:待办 >> text:待办")
                    .is_ok_and(|s| s.color == cobalt)
                && screen
                    .span_style("label:外观 >> text:外观")
                    .is_ok_and(|s| s.color == cobalt_ink)
        },
    )?;
    let _ = coral_soft;

    Ok(())
}

#[test]
fn hover_styles_follow_live_selection_in_today_and_quick_notes() -> Result<(), String> {
    let fx = Fixture::new();
    let now = "2026-11-20 09:00";
    let mut app = fx.start(now);

    // 1. Today date strip: 2026-11-20 starts selected, 2026-11-21 starts unselected.
    app.wait_for("label:选择 2026-11-21")?;
    let control_bg = 0xeef0e9ff_u32;
    let accent_coral = 0xff4f4fff_u32;

    // Select 2026-11-21, leaving 2026-11-20 unselected.
    app.press("label:选择 2026-11-21")?;
    app.wait_until(
        "2026-11-21 becomes selected with accent background",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .view_style("label:选择 2026-11-21")
                .ok()
                .flatten()
                .and_then(|s| s.background_color)
                == Some(accent_coral)
        },
    )?;

    // Hovering the newly-selected cell must NOT revert to control_bg, and hovering the
    // newly-unselected 2026-11-20 cell MUST show control_bg.
    app.hover("label:选择 2026-11-21")?;
    assert_eq!(
        app.screen()
            .view_style("label:选择 2026-11-21")?
            .and_then(|s| s.background_color),
        Some(accent_coral),
        "hovering a newly-selected Today date cell preserves accent background"
    );
    app.hover("label:选择 2026-11-20")?;
    assert_eq!(
        app.screen()
            .view_style("label:选择 2026-11-20")?
            .and_then(|s| s.background_color),
        Some(control_bg),
        "hovering a newly-unselected Today date cell applies control_bg hover"
    );

    // 2. Quick Notes layout switch (`segmented_control` Track): 时间流 starts active, 网格 starts inactive.
    app.press("id:nav-小记")?;
    app.wait_for("label:网格")?;

    app.press("label:网格")?;
    app.wait_until(
        "网格 layout tab becomes selected",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .accessibility_state("label:网格")
                .is_ok_and(|s| s.selected)
        },
    )?;

    app.hover("label:网格")?;
    let active_hover_bg = app.screen().view_style("label:网格")?.and_then(|s| s.background_color);
    assert!(
        active_hover_bg.is_none_or(|c| c & 0xff == 0),
        "hovering active 网格 layout tab must not apply inactive hover wash (got {active_hover_bg:?})"
    );
    app.hover("label:时间流")?;
    let inactive_hover_bg = app
        .screen()
        .view_style("label:时间流")?
        .and_then(|s| s.background_color);
    assert!(
        inactive_hover_bg.is_some_and(|c| (c >> 8) == 0xe5e8df && (c & 0xff) > 0),
        "hovering newly-inactive 时间流 layout tab applies control_hover wash (got {inactive_hover_bg:?})"
    );

    Ok(())
}

#[test]
fn task_detail_date_time_linked_signals_sync_external_updates_and_edits() -> Result<(), String> {
    let fx = Fixture::new();
    let now = "2026-11-20 09:00";
    fx.seed(now, |ws| {
        ws.create_task(&NewTask {
            title: "昨日待办".into(),
            scheduled_date: Some(date("2026-11-19")),
            scheduled_time: Some(time("09:30")),
            due_date: Some(date("2026-11-22")),
            due_time: Some(time("18:00")),
            ..Default::default()
        })
        .unwrap();
    });

    let mut app = fx.start(now);
    app.wait_for("id:carryover")?;
    app.press("label:展开结转任务")?;
    app.wait_for("label:打开任务 昨日待办")?;
    app.press("label:打开任务 昨日待办")?;

    let scheduled = "label:排期日";
    let scheduled_time = "label:排期时间";
    app.wait_for(scheduled)?;
    assert_eq!(app.screen().input_text(scheduled)?, Some("2026-11-19"));
    assert_eq!(app.screen().input_text(scheduled_time)?, Some("09:30"));

    // Edit time directly and verify it commits cleanly without stale oscillation.
    app.clear(scheduled_time)?;
    app.type_text(scheduled_time, "14:15")?;
    assert_eq!(app.screen().input_text(scheduled_time)?, Some("14:15"));

    // Type an uncommitted partial draft in Scheduled Date, then trigger an external
    // write via Carryover (`移至今天`): linked_signal must reset the stale draft
    // to the newly committed date (`2026-11-20`).
    app.clear(scheduled)?;
    app.type_text(scheduled, "2026-11-")?;
    assert_eq!(app.screen().input_text(scheduled)?, Some("2026-11-"));

    app.press("id:carryover")?;
    app.wait_until(
        "scheduled date draft resets to today after external carryover",
        std::time::Duration::from_secs(2),
        |screen| screen.input_text(scheduled).ok().flatten() == Some("2026-11-20"),
    )?;
    assert_eq!(
        app.screen().input_text(scheduled_time)?,
        Some(""),
        "carryover clears scheduled_time and time_draft linked_signal resets to empty"
    );
    assert_eq!(app.screen().input_text("label:截止时间")?, Some("18:00"));

    Ok(())
}

fn open_doc(app: &mut Headless, book: &str, title: &str) -> Result<(), String> {
    app.wait_for("id:nav-知识库")?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press(&format!("打开知识库 {book}"))?;
    app.wait_for("id:catalog-tree")?;
    app.press(&format!("id:catalog-tree >> text:{title}"))?;
    app.wait_for("编辑")?;
    Ok(())
}

#[test]
fn document_insert_menu_selection_resets_via_linked_signal_on_query_change() -> Result<(), String> {
    let fx = Fixture::new();
    let now = "2026-11-20 09:00";
    fx.seed(now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_document(book.id, None, "草稿").unwrap();
    });

    let mut app = fx.start(now);
    open_doc(&mut app, "手册", "草稿")?;
    app.press("编辑")?;
    app.wait_for("label:插入卡片")?;

    // 1. Toolbar insert popover: step down to 二级标题, then filter query resets selection to 0.
    app.press("label:插入卡片")?;
    app.wait_for("label:搜索插入内容")?;
    assert!(app.screen().accessibility_state("label:一级标题")?.selected);
    app.press_key("down")?;
    app.wait_until(
        "toolbar insert selection steps to 二级标题",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .accessibility_state("label:二级标题")
                .is_ok_and(|s| s.selected)
        },
    )?;
    app.type_text("label:搜索插入内容", "h")?;
    app.wait_until(
        "toolbar insert selection resets to first match after query change",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .accessibility_state("label:一级标题")
                .is_ok_and(|s| s.selected)
        },
    )?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索插入内容", std::time::Duration::from_secs(2))?;

    // 2. Slash caret menu: open with `/`, step down to 二级标题, then typing `h` resets to 0.
    app.type_text("label:文档正文", "/")?;
    app.wait_for("label:一级标题")?;
    app.press_key("down")?;
    app.wait_until(
        "slash menu selection steps to 二级标题",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .accessibility_state("label:二级标题")
                .is_ok_and(|s| s.selected)
        },
    )?;
    app.type_text("label:文档正文", "h")?;
    app.wait_until(
        "slash menu selection resets to 一级标题 after query change",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .accessibility_state("label:一级标题")
                .is_ok_and(|s| s.selected)
        },
    )?;

    Ok(())
}

#[test]
fn document_reading_mode_syncs_external_commits_and_keeps_in_place_checklist() -> Result<(), String> {
    let fx = Fixture::new();
    let now = "2026-11-20 09:00";
    fx.seed(now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        let doc = ws.create_document(book.id, None, "方案").unwrap();
        ws.save_document(doc.id, "方案", "- [ ] 初始清单").unwrap();
    });

    let mut app = fx.start(now);
    open_doc(&mut app, "手册", "方案")?;
    app.press("在新标签页打开")?;
    app.wait_for("编辑")?;

    // Toggle checklist in-place in Tab 2.
    app.press("清单项")?;
    assert_eq!(
        app.screen().accessibility_state("清单项")?.checked,
        Some(Checked::True)
    );

    // Tab 1 (reading mode) must sync to the updated body from Tab 2's checklist commit.
    app.press("label:标签页 方案 >> nth=0")?;
    app.wait_until(
        "reading Tab 1 syncs checklist toggle from Tab 2",
        std::time::Duration::from_secs(2),
        |screen| {
            screen
                .accessibility_state("清单项")
                .is_ok_and(|s| s.checked == Some(Checked::True))
        },
    )?;

    // Edit in Tab 2 and commit, then switch back to Tab 1 reading mode.
    app.press("label:标签页 方案 >> nth=1")?;
    app.press("编辑")?;
    app.wait_for("完成")?;
    app.type_text("label:文档正文", "补充正文")?;
    app.press("完成")?;
    app.wait_for("编辑")?;

    app.press("label:标签页 方案 >> nth=0")?;
    app.wait_for("补充正文初始清单")?;

    Ok(())
}

#[test]
fn task_row_updates_linked_document_and_tag_chips_reactively() -> Result<(), String> {
    use kanon_native::domain::task_card_marker;
    let fx = Fixture::new();
    let now = "2026-11-20 09:00";
    fx.seed(now, |ws| {
        let task = ws
            .create_task(&NewTask {
                title: "细粒度行更新".into(),
                scheduled_date: Some(date("2026-11-20")),
                ..Default::default()
            })
            .unwrap();
        let tag = ws.ensure_tag("初始标签").unwrap();
        ws.attach_tag(task.task.id, tag.id).unwrap();
        let book = ws.create_knowledge_base("资料").unwrap();
        let doc = ws.create_document(book.id, None, "初始文档").unwrap();
        let marker = task_card_marker(task.task.id);
        ws.update_document_body_and_references(doc.id, "初始文档", &marker, None)
            .unwrap();
    });

    let mut app = fx.start(now);
    app.wait_for("id:today-task-list >> label:关联文档 初始文档")?;
    app.wait_for("id:today-task-list >> text:#初始标签")?;

    // Open Task Detail: add a second tag, remove the first tag, verify live chip updates.
    app.press("id:today-task-list >> label:打开任务 细粒度行更新")?;
    app.wait_for("label:新标签")?;
    app.type_text("label:新标签", "追加标签")?;
    app.press_key("enter")?;
    app.wait_for("id:today-task-list >> text:#追加标签")?;
    app.wait_for("id:today-task-list >> text:#初始标签")?;

    app.press("label:移除标签 初始标签")?;
    app.wait_for_gone(
        "id:today-task-list >> text:#初始标签",
        std::time::Duration::from_secs(2),
    )?;
    app.wait_for("id:today-task-list >> text:#追加标签")?;

    // Open the linked document in a new tab, rename it, then return to Today
    // and verify the row's linked-Document trigger updated and navigates cleanly.
    app.press("id:today-task-list >> label:关联文档 初始文档")?;
    app.wait_for("编辑")?;
    app.press("编辑")?;
    app.clear("label:文档标题")?;
    app.type_text("label:文档标题", "已改名文档")?;
    app.press("完成")?;
    app.wait_for("编辑")?;

    app.press("id:nav-今天")?;
    app.wait_for("id:today-task-list >> label:关联文档 已改名文档")?;
    assert!(!app.shows("id:today-task-list >> label:关联文档 初始文档"));
    app.press("id:today-task-list >> label:关联文档 已改名文档")?;
    app.wait_for("编辑")?;
    app.wait_for("已改名文档")?;

    Ok(())
}
