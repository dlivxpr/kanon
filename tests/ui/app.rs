//! The app-level seam: the real Rust root driven headlessly, verifying
//! the end-to-end Today flow — create, schedule, complete, edit dates —
//! and that every bit of it survives an app restart against the same
//! SQLite workspace.

use std::path::PathBuf;
use std::time::Duration;

use nsh_app_kanon::AppProps;
use nsh_app_kanon::domain::{LocalDate, LocalTime};
use nsh_core::Checked;
use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn date(text: &str) -> LocalDate {
    LocalDate::parse(text).unwrap()
}

fn time(text: &str) -> LocalTime {
    LocalTime::parse(text).unwrap()
}

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-app-test-{name}-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

fn start(path: &std::path::Path, now: &str) -> Headless {
    start_sized(path, now, 1280.0)
}

/// Whether the circle of `label` currently reads as checked.
fn circle_checked(app: &Headless, label: &str) -> bool {
    matches!(
        app.screen()
            .accessibility_state(label)
            .expect("the circle's state")
            .checked,
        Some(Checked::True)
    )
}

fn visible_texts(app: &Headless) -> Vec<String> {
    app.screen()
        .texts()
        .iter()
        .map(|text| (*text).to_owned())
        .collect()
}

#[test]
fn workspace_open_explains_when_a_newer_kanon_is_required() -> Result<(), String> {
    let path = temp_db("future-workspace");
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("PRAGMA application_id = 0x4b414e4f; PRAGMA user_version = 42;")
        .unwrap();
    conn.close().unwrap();
    let before = std::fs::read(&path).unwrap();

    let mut app = start(&path, "2026-11-20 09:00");
    app.wait_for_within(
        "text:此工作区需要更新版本的 Kanon（文件格式 42）。请更新 Kanon 后重试。",
        Duration::from_secs(2),
    )?;
    assert!(!app.shows("今天"));
    drop(app);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn creating_scheduling_completing_and_editing_a_task_survives_restart() -> Result<(), String> {
    let path = temp_db("restart");
    let mut app = start(&path, "2026-11-20 09:00");

    // Kanon opens on Today.
    app.wait_for("今天")?;
    app.wait_for("id:date-strip")?;

    // Quick-add a task for today.
    app.type_text("text:添加任务，回车保存到所选日期", "写周报")?;
    app.press("id:quick-add")?;
    app.wait_for("写周报")?;

    // Its detail opens in the right context panel; give it a due date in
    // the past so the overdue badge lights up.
    app.wait_for("任务详情")?;
    app.type_text("text:截止日 (YYYY-MM-DD)", "2026-11-19")?;
    app.wait_for("逾期")?;

    // The quick circle toggles strictly done ↔ todo.
    app.press("完成 写周报 >> nth=0")?;
    assert!(
        circle_checked(&app, "完成 写周报 >> nth=0"),
        "the circle reads as done"
    );
    // A done task is no longer overdue (the predicate counts active only).
    app.wait_for_gone("逾期", Duration::from_secs(2))?;

    // Close the panel and collapse the sidebar; both persist.
    app.press("切换上下文面板")?;
    app.wait_for_gone("任务速览", Duration::from_secs(2))?;
    app.press("切换侧栏")?;
    assert!(
        !visible_texts(&app).iter().any(|text| text == "知识库"),
        "the expanded sidebar's labels disappear when it collapses"
    );
    drop(app);

    // Restart against the same workspace.
    let mut app = start(&path, "2026-11-20 09:30");
    app.wait_for("今天")?;
    app.wait_for("写周报")?;
    app.wait_for("截止 2026-11-19")?;

    // The preference state persisted: no expanded-sidebar labels, no panel.
    assert!(
        !visible_texts(&app).iter().any(|text| text == "知识库"),
        "sidebar stays collapsed across restart"
    );
    assert!(!app.shows("任务速览"), "panel stays closed across restart");
    assert!(
        circle_checked(&app, "完成 写周报 >> nth=0"),
        "completion survived the restart"
    );

    // The task's completion persisted too.
    app.press("打开任务 写周报")?;
    app.wait_for("已完成")?;

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn rapid_consecutive_today_quick_adds_finalize_composition_and_clear_the_draft(
) -> Result<(), String> {
    let path = temp_db("quick-add-ime");
    let now = "2026-11-20 09:00";
    let mut app = start(&path, now);
    app.wait_for("id:date-strip")?;
    let field = "label:添加任务，回车保存到所选日期";

    // First entry: the IME still composes when the commit button fires.
    app.clear_commands();
    app.type_text(field, "第一项任务")?;
    app.compose(field, "ren")?;
    app.press("id:quick-add")?;
    app.wait_for("第一项任务")?;
    let commit_count = |app: &Headless| {
        app.screen()
            .commands()
            .iter()
            .filter(|(_, command)| command == &nsh_core::Command::CommitComposition)
            .count()
    };
    assert_eq!(
        commit_count(&app),
        1,
        "submitting through the button finalizes an active IME composition once"
    );
    assert_eq!(
        app.screen().input_text(field)?,
        Some(""),
        "the quick-add field clears for the next entry"
    );
    // Creating a task opened its detail; put it away for the next entry.
    app.press("关闭任务详情")?;

    // Second entry straight through Enter, back to back.
    app.clear_commands();
    app.type_text(field, "第二项任务")?;
    app.compose(field, "di")?;
    app.submit(field)?;
    app.wait_for("text:第二项任务")?;
    assert_eq!(
        commit_count(&app),
        1,
        "Enter commits the active IME composition exactly once"
    );
    assert_eq!(
        app.screen().input_text(field)?,
        Some(""),
        "the field stays clean after an Enter submit"
    );
    drop(app);

    // Both tasks persisted against the workspace.
    let mut app = start(&path, now);
    app.wait_for("id:date-strip")?;
    app.wait_for("第一项任务")?;
    app.wait_for("第二项任务")?;
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn today_view_toggles_the_circle_strictly_between_done_and_todo() -> Result<(), String> {
    let path = temp_db("circle");
    let mut app = start(&path, "2026-11-20 09:00");
    app.wait_for("今天")?;
    app.type_text("text:添加任务，回车保存到所选日期", "买牛奶")?;
    app.press("id:quick-add")?;
    app.wait_for("买牛奶")?;

    // Creating a task opened its detail; close the panel for one circle.
    app.press("关闭任务详情")?;
    app.press("切换上下文面板")?;

    app.press("完成 买牛奶")?;
    assert!(circle_checked(&app, "完成 买牛奶"), "todo → done");
    app.press("打开任务 买牛奶")?;
    app.wait_for("已完成")?;
    app.press("关闭任务详情")?;
    app.press("切换上下文面板")?;

    app.press("完成 买牛奶")?;
    assert!(!circle_checked(&app, "完成 买牛奶"), "done → todo again");
    app.press("打开任务 买牛奶")?;
    app.wait_for("任务详情")?;

    let _ = std::fs::remove_file(path);
    Ok(())
}

// ---------------------------------------------------------------------
// Knowledge Base flows (issue #5)
// ---------------------------------------------------------------------

fn start_sized(path: &std::path::Path, now: &str, width: f32) -> Headless {
    start_sized_with_clock(path, now, width, nsh_engine::Clock::system())
}

/// The desktop-shaped variant of [`start`]: a mouse, so the right-click
/// edit menu a desktop shows can open and be chosen from.
fn start_desktop(path: &std::path::Path, now: &str) -> Headless {
    let path = path.to_string_lossy().into_owned();
    let now = now.to_owned();
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        clock: nsh_engine::Clock::system(),
        environment: nsh_engine::Environment {
            os: nsh_core::platform::Os::Windows,
            idiom: nsh_core::platform::Idiom::Desktop,
            // These tests assert the settled state, not intermediate animation frames.
            reduce_motion: true,
            ..Default::default()
        },
        ..EngineConfig::new(Root::new::<nsh_app_kanon::App>(move || AppProps {
            workspace_path: Some(path.clone()).into(),
            fixed_now: Some(now.clone()).into(),
        }))
    })
    .expect("start the app")
}

/// The labels of the context menu the app shows, for assertions.
fn menu_labels(app: &Headless) -> Vec<String> {
    app.menu()
        .expect("a context menu is open")
        .into_iter()
        .map(|entry| entry.label)
        .collect()
}

fn start_sized_with_clock(
    path: &std::path::Path,
    now: &str,
    width: f32,
    clock: nsh_engine::Clock,
) -> Headless {
    let path = path.to_string_lossy().into_owned();
    let now = now.to_owned();
    Headless::start(EngineConfig {
        viewport: Size::new(Points(width), Points(800.0)),
        clock,
        environment: nsh_engine::Environment {
            // These tests assert the settled state, not intermediate animation frames.
            reduce_motion: true,
            ..Default::default()
        },
        ..EngineConfig::new(Root::new::<nsh_app_kanon::App>(move || AppProps {
            workspace_path: Some(path.clone()).into(),
            fixed_now: Some(now.clone()).into(),
        }))
    })
    .expect("start the app")
}

/// The catalog tree's scoped match helpers.
fn tree_shows(app: &Headless, text: &str) -> bool {
    app.screen()
        .matches(&format!("id:catalog-tree >> text:{text}"))
        .unwrap_or(false)
}

/// Creates a book through the shelf and lands on its book home.
fn create_book(app: &mut Headless, name: &str) -> Result<(), String> {
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("书架是空的")
        .or_else(|_| app.wait_for("全部知识库"))?;
    app.press("text:新建知识库")?;
    app.type_text("text:知识库名称，回车创建", name)?;
    app.press("id:kb-create")?;
    app.wait_for("这本知识库还没有简介。")?;
    Ok(())
}

/// Creates a top-level document through the catalog's top `+`.
fn create_top_document(app: &mut Headless, title: &str) -> Result<(), String> {
    app.press("id:catalog-new")?;
    app.wait_for("在顶部新建文档")?;
    app.press("在顶部新建文档")?;
    app.type_text("text:在目录顶部新建文档，回车创建", title)?;
    app.press_key("enter")?;
    app.wait_for(&format!("id:catalog-tree >> text:{title}"))?;
    Ok(())
}

#[test]
fn kb_shelf_creates_opens_and_edits_a_book() -> Result<(), String> {
    let path = temp_db("kb-crud");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);

    create_book(&mut app, "产品手册")?;
    // The creation landed on the book home with live (empty) stats.
    app.wait_for("产品手册")?;
    app.wait_for("0 篇文档 · 0 字")?;

    // Edit the name and description inline.
    app.press("编辑信息")?;
    app.clear("label:名称")?;
    app.type_text("label:名称", "产品手册 v2")?;
    app.clear("label:简介")?;
    app.type_text("label:简介", "对外发布的版本")?;
    app.press("id:kb-edit-save")?;
    app.wait_for("产品手册 v2")?;
    app.wait_for("对外发布的版本")?;

    // Favorite it; the shelf lists it under 常用.
    app.press("收藏本书")?;
    app.press("id:nav-知识库")?;
    app.wait_for("常用知识库")?;
    app.wait_for("产品手册 v2")?;
    app.wait_for("0 篇文档 · 0 字")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

/// Seeds a workspace file through the domain facade, so a UI test starts
/// from a deterministic world without driving dozens of interactions.
/// Returns the closure's value for the caller's assertions.
fn seed<T>(
    path: &std::path::Path,
    now: &str,
    setup: impl FnOnce(&mut nsh_app_kanon::domain::Workspace) -> T,
) -> T {
    use nsh_app_kanon::domain::{FixedClock, LocalDateTime, Workspace};
    let clock = FixedClock::at(LocalDateTime::parse(now).expect("valid fixed datetime"));
    let mut ws = Workspace::open(path, clock).expect("seed workspace");
    let value = setup(&mut ws);
    drop(ws);
    value
}

fn count_text(app: &Headless, needle: &str) -> usize {
    let mut count = 0;
    for text in app.screen().texts() {
        if text == needle {
            count += 1;
        }
    }
    count
}

#[test]
fn inbox_badge_counts_strict_inbox_tasks_and_triage_updates_it() -> Result<(), String> {
    use nsh_app_kanon::domain::NewTask;
    let path = temp_db("inbox-badge");
    seed(&path, "2026-11-20 09:00", |ws| {
        ws.create_task(&NewTask {
            title: "收集甲".to_owned(),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "收集乙".to_owned(),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "今日事".to_owned(),
            scheduled_date: Some(date("2026-11-20")),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "仅截止".to_owned(),
            due_date: Some(date("2026-11-21")),
            ..Default::default()
        })
        .unwrap();
    });
    let mut app = start(&path, "2026-11-20 09:00");
    app.wait_for("今天")?;
    // Only the two strict Inbox tasks count: scheduled and due-only rows do not.
    app.wait_for("label:收件箱 2 项任务")?;

    // Triage one through the Task Detail: a Scheduled Date removes it immediately.
    app.press("打开任务 收集甲")?;
    app.wait_for("任务详情")?;
    app.type_text("label:排期日", "2026-11-20")?;
    app.wait_for("label:收件箱 1 项任务")?;

    // Triaging the second via a Due Date empties the badge.
    app.press("关闭任务详情")?;
    app.press("打开任务 收集乙")?;
    app.wait_for("任务详情")?;
    app.type_text("label:截止日", "2026-11-22")?;
    app.wait_for("label:收件箱 0 项任务")?;

    let _ = std::fs::remove_file(path);
    Ok(())
}
#[test]
fn completing_the_only_task_leaves_no_inbox_items_and_the_detail_stays_open() -> Result<(), String>
{
    let path = temp_db("detail-after-last-task");
    seed(&path, "2026-11-20 09:00", |ws| {
        ws.create_task(&nsh_app_kanon::domain::NewTask {
            title: "唯一的任务".to_owned(),
            ..Default::default()
        })
        .unwrap();
    });
    let mut app = start(&path, "2026-11-20 09:00");
    app.wait_for("今天")?;
    app.wait_for("label:收件箱 1 项任务")?;
    app.press("label:收件箱 1 项任务")?;
    app.wait_for("打开任务 唯一的任务")?;
    app.press("label:打开任务 唯一的任务 >> nth=0")?;
    app.wait_for("任务详情")?;
    app.press("已完成")?;
    app.wait_for("label:收件箱 0 项任务")?;
    // The completed task still renders in the detail editor.
    app.wait_for("label:完成 唯一的任务")?;
    app.wait_for("已完成")?;
    app.press("label:关闭任务详情")?;
    app.wait_for("暂无符合条件的任务。")?;
    Ok(())
}

#[test]
fn assigning_a_project_from_task_detail_empties_the_inbox_and_milestones_follow()
-> Result<(), String> {
    use nsh_app_kanon::domain::NewTask;
    let path = temp_db("project-assign-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let project = ws
            .create_project("Kanon", "#547093", "🚀", None, None)
            .expect("project");
        ws.create_milestone(project.id, "首发", None)
            .expect("milestone");
        ws.create_task(&NewTask {
            title: "整理发票".to_owned(),
            ..Default::default()
        })
        .unwrap();
    });
    let mut app = start(&path, "2026-11-20 09:00");
    app.wait_for("今天")?;
    app.wait_for("label:收件箱 1 项任务")?;

    // Assign the Project from Task Detail: the Task leaves the Inbox
    // (issue #4), and the Project's Milestones become selectable.
    app.press("打开任务 整理发票")?;
    app.wait_for("任务详情")?;
    app.wait_for("选择 Kanon")?;
    app.press("选择 Kanon")?;
    app.wait_for("label:收件箱 0 项任务")?;
    app.wait_for("选择 首发")?;
    app.press("选择 首发")?;

    // The assignments survive a restart.
    drop(app);
    let mut app = start(&path, "2026-11-20 09:30");
    app.wait_for("今天")?;
    app.press("id:sidebar-project >> nth=0")?;
    app.wait_for("id:project-view")?;
    app.press("任务列表")?;
    app.wait_for("打开任务 整理发票")?;
    app.press("打开任务 整理发票")?;
    app.wait_for("任务详情")?;
    app.wait_for("选择 首发")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn catalog_inserts_at_the_top_nests_children_and_filters() -> Result<(), String> {
    let path = temp_db("kb-catalog");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "目录规则")?;

    // Top `+` inserts at the TOP of the level: newest first.
    create_top_document(&mut app, "甲")?;
    create_top_document(&mut app, "乙")?;
    create_top_document(&mut app, "丙")?;
    let texts = visible_texts(&app);
    let at = |needle: &str| texts.iter().position(|t| t == needle).expect("present");
    assert!(
        at("丙") < at("乙") && at("乙") < at("甲"),
        "top insertion keeps newest first: {texts:?}"
    );

    // A top-level group; child creation nests under it, also at the top.
    app.press("id:catalog-new")?;
    app.wait_for("在顶部新建分组")?;
    app.press("在顶部新建分组")?;
    app.type_text("text:在目录顶部新建分组，回车创建", "分组一")?;
    app.press_key("enter")?;
    app.wait_for("id:catalog-tree >> text:分组一")?;

    app.press("新建子文档 >> nth=0")?; // 分组一's row action
    app.type_text("text:在「分组一」下新建文档，回车创建", "子一")?;
    app.press_key("enter")?;
    app.wait_for("id:catalog-tree >> text:子一")?;
    app.press("新建子文档 >> nth=0")?;
    app.type_text("text:在「分组一」下新建文档，回车创建", "子二")?;
    app.press_key("enter")?;
    app.wait_for("id:catalog-tree >> text:子二")?;
    let texts = visible_texts(&app);
    let at = |needle: &str| texts.iter().position(|t| t == needle).expect("present");
    assert!(
        at("分组一") < at("子二") && at("子二") < at("子一"),
        "children nest at the top: {texts:?}"
    );

    // Deeper nodes start collapsed by design, so the header offers
    // 全部展开 first; collapse-all then hides the children, expand-all
    // brings them back.
    app.press("全部展开")?;
    assert!(
        tree_shows(&app, "子一"),
        "children visible under the expanded group"
    );
    app.press("全部收起")?;
    assert!(!tree_shows(&app, "子一"), "collapsed subtree hidden");
    app.press("全部展开")?;
    assert!(tree_shows(&app, "子一"), "expanded subtree visible");

    // In-book filtering keeps only the matching rows.
    app.type_text("text:筛选目录", "丙")?;
    assert!(tree_shows(&app, "丙"));
    assert!(!tree_shows(&app, "甲"), "filtered out");
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn tasks_view_groups_without_duplicates_and_filters_and_sorts() -> Result<(), String> {
    use nsh_app_kanon::domain::{NewTask, Priority, TaskPatch, TaskStatus};
    let path = temp_db("tasks-view");
    seed(&path, "2026-11-20 09:00", |ws| {
        // Overdue wins over Today on the same row.
        ws.create_task(&NewTask {
            title: "逾今日".to_owned(),
            scheduled_date: Some(date("2026-11-20")),
            due_date: Some(date("2026-11-19")),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "进行事".to_owned(),
            status: Some(TaskStatus::Doing),
            scheduled_date: Some(date("2026-11-20")),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "将来".to_owned(),
            scheduled_date: Some(date("2026-11-22")),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "收进".to_owned(),
            ..Default::default()
        })
        .unwrap();
        // Creation order is the reverse of the priority order.
        ws.create_task(&NewTask {
            title: "低优".to_owned(),
            priority: Some(Priority::Low),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "高优".to_owned(),
            priority: Some(Priority::High),
            ..Default::default()
        })
        .unwrap();
        let project = ws
            .create_project("网站建设", "#547093", "🌐", None, None)
            .unwrap();
        ws.create_task(&NewTask {
            title: "项内".to_owned(),
            project_id: Some(project.id),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "仅截止".to_owned(),
            due_date: Some(date("2026-11-21")),
            ..Default::default()
        })
        .unwrap();
        let done = ws
            .create_task(&NewTask {
                title: "做完".to_owned(),
                ..Default::default()
            })
            .unwrap()
            .task
            .id;
        ws.update_task(
            done,
            &TaskPatch {
                status: Some(TaskStatus::Done),
                ..Default::default()
            },
        )
        .unwrap();
        let cancelled = ws
            .create_task(&NewTask {
                title: "取消".to_owned(),
                ..Default::default()
            })
            .unwrap()
            .task
            .id;
        ws.update_task(
            cancelled,
            &TaskPatch {
                status: Some(TaskStatus::Cancelled),
                ..Default::default()
            },
        )
        .unwrap();
    });
    let mut app = start(&path, "2026-11-20 09:00");
    app.wait_for("今天")?;
    // Count rows on the Tasks view itself, without the overview panel.
    app.press("切换上下文面板")?;
    app.press("id:nav-待办")?;
    for group in [
        "逾期",
        "今天",
        "即将到来",
        "收件箱",
        "未排期",
        "已完成",
        "已取消",
    ] {
        app.wait_for(&format!("id:tasks-list >> text:{group}"))?;
    }

    // Mutual exclusion: every Task appears in exactly one group.
    let titles = [
        "逾今日",
        "进行事",
        "将来",
        "收进",
        "低优",
        "高优",
        "项内",
        "仅截止",
        "做完",
        "取消",
    ];
    for title in titles {
        assert_eq!(
            count_text(&app, title),
            1,
            "{title} must appear exactly once across all groups"
        );
    }

    // Status filter narrows every group to 进行中 rows.
    app.press("label:状态筛选 进行中")?;
    assert!(app.shows("进行事"));
    assert!(
        !app.shows("逾今日"),
        "todo rows hide under the 进行中 filter"
    );
    assert!(!app.shows("做完"), "done rows hide under the 进行中 filter");
    app.press("label:状态筛选 全部")?;
    assert!(app.shows("逾今日"));

    // Project filter narrows to the one project-bound row.
    app.press("label:项目筛选 网站建设")?;
    assert!(app.shows("项内"));
    assert!(
        !app.shows("收进"),
        "project-less rows hide under a Project filter"
    );
    app.press("label:项目筛选 全部")?;

    // Sorting by priority re-orders the inbox rows (creation was 低优, 高优).
    let texts = visible_texts(&app);
    let low_at = texts.iter().position(|text| text == "低优").unwrap();
    let high_at = texts.iter().position(|text| text == "高优").unwrap();
    assert!(low_at < high_at, "manual order keeps creation order");
    app.press("label:排序方式 优先级")?;
    let texts = visible_texts(&app);
    let low_at = texts.iter().position(|text| text == "低优").unwrap();
    let high_at = texts.iter().position(|text| text == "高优").unwrap();
    assert!(high_at < low_at, "priority sort lists 高优 before 低优");

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn catalog_locates_the_current_document() -> Result<(), String> {
    let path = temp_db("kb-locate");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "定位规则")?;
    create_top_document(&mut app, "甲")?;
    app.press("id:catalog-new")?;
    app.wait_for("在顶部新建分组")?;
    app.press("在顶部新建分组")?;
    app.type_text("text:在目录顶部新建分组，回车创建", "分组一")?;
    app.press_key("enter")?;
    app.wait_for("id:catalog-tree >> text:分组一")?;
    app.press("新建子文档 >> nth=0")?;
    app.type_text("text:在「分组一」下新建文档，回车创建", "子文档")?;
    app.press_key("enter")?;
    app.wait_for("id:catalog-tree >> text:子文档")?;

    // Open the child document; its row highlights in the catalog.
    app.press("id:catalog-tree >> text:子文档")?;
    app.wait_for("子文档")?;
    app.wait_for("\u{200b}正文为空")?;

    // Collapse its group: the row disappears…
    app.press("收起 分组一")?;
    assert!(
        !tree_shows(&app, "子文档"),
        "row hidden under the collapsed group"
    );

    // …and locate-current expands the chain back to it.
    app.press("定位当前文档")?;
    assert!(
        tree_shows(&app, "子文档"),
        "locate expanded the chain to the current document"
    );

    app.press("id:catalog-tree >> label:节点菜单 >> nth=0")?;
    app.press("role:menuitem[重命名]")?;
    app.clear("label:重命名，回车确认")?;
    app.type_text("label:重命名，回车确认", "改名后的分组")?;
    app.press_key("enter")?;
    app.wait_for("id:catalog-tree >> label:改名后的分组")?;
    assert!(tree_shows(&app, "子文档"), "renaming preserves children");

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn collapsing_a_catalog_node_keeps_the_caret_for_reexpanding() -> Result<(), String> {
    let path = temp_db("catalog-reexpand-ui");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "折叠规则")?;
    create_top_document(&mut app, "父文档")?;

    // Nest a child under it.
    app.press("新建子文档 >> nth=0")?;
    app.type_text("text:在「父文档」下新建文档，回车创建", "子文档")?;
    app.press("id:catalog-create")?;
    app.wait_for("id:catalog-tree >> text:子文档")?;

    // Collapse: the child hides but the caret must stay — otherwise the
    // node can never re-expand.
    app.press("收起 父文档")?;
    app.wait_for_gone("id:catalog-tree >> text:子文档", Duration::from_secs(2))?;
    app.wait_for("展开 父文档")?;

    // Re-expand: the child comes back.
    app.press("展开 父文档")?;
    app.wait_for("id:catalog-tree >> text:子文档")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn catalog_menu_reorders_and_reparents_without_cycles() -> Result<(), String> {
    let path = temp_db("kb-move-ui");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "移动规则")?;
    create_top_document(&mut app, "甲")?;
    create_top_document(&mut app, "乙")?;

    // 下移 乙 below 甲.
    app.press("节点菜单 >> nth=0")?;
    app.wait_for("移到目录顶层")?;
    app.press("下移")?;
    app.wait_until("甲 before 乙", Duration::from_secs(5), |screen| {
        let texts = screen.texts();
        matches!((texts.iter().position(|t| *t == "甲"), texts.iter().position(|t| *t == "乙")), (Some(a), Some(b)) if a < b)
    })?;

    // 移到目录顶层 puts the first node at the root top.
    app.press("节点菜单 >> nth=1")?;
    app.wait_for("移到目录顶层")?;
    app.press("移到目录顶层")?;
    app.wait_until("乙 before 甲", Duration::from_secs(5), |screen| {
        let texts = screen.texts();
        matches!((texts.iter().position(|t| *t == "乙"), texts.iter().position(|t| *t == "甲")), (Some(a), Some(b)) if a < b)
    })?;

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn trash_and_restore_a_knowledge_base() -> Result<(), String> {
    let path = temp_db("kb-trash-ui");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "临时库")?;
    create_top_document(&mut app, "库内文档")?;

    // Trash it from the shelf.
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 临时库")?;
    app.press("更多 临时库")?;
    app.wait_for("移入回收站")?;
    app.press("移入回收站")?;
    app.wait_for_gone("打开知识库 临时库", Duration::from_secs(2))?;

    // The tab that showed the book fell back to the shelf.
    app.wait_for("书架是空的")?;

    // Restore it from the Trash screen.
    app.press("id:nav-回收站")?;
    app.wait_for("临时库")?;
    app.wait_for("库内文档")?;
    app.wait_for("请先恢复知识库")?;
    app.press("恢复 >> nth=0")?;
    app.wait_for_gone("恢复", Duration::from_secs(2))?;
    app.wait_for_gone("请先恢复知识库", Duration::from_secs(2))?;
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 临时库")?;

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn knowledge_base_flow_survives_restart() -> Result<(), String> {
    let path = temp_db("kb-restart");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "持久化")?;
    create_top_document(&mut app, "甲")?;
    create_top_document(&mut app, "乙")?;
    app.press("id:catalog-new")?;
    app.wait_for("在顶部新建分组")?;
    app.press("在顶部新建分组")?;
    app.type_text("text:在目录顶部新建分组，回车创建", "分组一")?;
    app.press("id:catalog-create")?;
    app.press("新建子文档 >> nth=0")?;
    app.type_text("text:在「分组一」下新建文档，回车创建", "子文档")?;
    app.press("id:catalog-create")?;
    app.press("收藏本书")?;
    // The child node starts collapsed by design: expand everything
    // first, then collapse it all — the state that must persist.
    app.press("全部展开")?;
    app.press("全部收起")?;
    drop(app);

    // Restart against the same workspace: shelf, tree, favorites and
    // expansion state all come back from SQLite.
    let mut app = start_sized(&path, "2026-11-20 09:30", 1440.0);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("常用知识库")?;
    app.wait_for("打开知识库 持久化")?;
    app.wait_for("3 篇文档 · 0 字")?;

    // The favorite shows in both 常用 and 全部知识库; open the first.
    app.press("打开知识库 持久化 >> nth=0")?;
    app.wait_for("持久化")?;
    // The collapse-all state persisted: the group hides its child.
    assert!(tree_shows(&app, "分组一"), "root nodes stay visible");
    assert!(
        !tree_shows(&app, "子文档"),
        "collapsed subtree stayed collapsed across restart"
    );
    // …until expanded again.
    app.press("全部展开")?;
    assert!(tree_shows(&app, "子文档"), "expand-all after restart");
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn carryover_preserves_due_after_a_clock_transition() -> Result<(), String> {
    use nsh_app_kanon::domain::NewTask;
    let path = temp_db("carryover-due");
    seed(&path, "2026-11-20 09:00", |ws| {
        ws.create_task(&NewTask {
            title: "结转甲".to_owned(),
            scheduled_date: Some(date("2026-11-19")),
            scheduled_time: Some(time("07:45")),
            due_date: Some(date("2026-11-24")),
            due_time: Some(time("18:30")),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "结转乙".to_owned(),
            scheduled_date: Some(date("2026-11-19")),
            ..Default::default()
        })
        .unwrap();
    });

    let mut app = start(&path, "2026-11-20 09:00");
    app.wait_for("今天")?;
    app.wait_for("id:carryover")?;
    app.press("id:carryover")?;
    app.wait_for("结转甲")?;
    app.wait_for("截止 2026-11-24 18:30")?;
    assert!(
        !app.shows("07:45"),
        "the stale scheduled time-of-day is cleared"
    );
    drop(app);

    // A new day starts: the carried tasks are past-scheduled again, and
    // Carryover still leaves the Due Date/Time untouched.
    let mut app = start(&path, "2026-11-21 08:00");
    app.wait_for("今天")?;
    app.wait_for("id:carryover")?;
    app.press("id:carryover")?;
    app.wait_for("结转甲")?;
    app.wait_for("结转乙")?;
    app.wait_for("截止 2026-11-24 18:30")?;
    assert!(
        !app.shows("07:45"),
        "scheduled time-of-day stays cleared across the transition"
    );

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn responsive_rules_collapse_sidebar_and_overlay_catalog() -> Result<(), String> {
    let path = temp_db("kb-responsive");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "响应式")?;

    // Wide: outer sidebar expanded, catalog inline. (「即将到来」 only
    // exists as a sidebar label, unlike 「今天」 which the open tab also
    // shows in the tab strip.)
    assert!(app.shows("即将到来"), "sidebar labels at 1440 px");
    assert!(app.screen().matches("id:catalog-inline").unwrap_or(false));
    app.press("label:收起目录")?;
    app.wait_for_gone("id:catalog-inline", Duration::from_secs(2))?;
    app.wait_for("这本知识库还没有简介。")?;
    app.press("label:展开目录")?;
    app.wait_for("id:catalog-inline")?;

    // 960–1439: the outer sidebar auto-collapses to the icon rail; the
    // catalog stays inline.
    app.set_viewport(Size::new(Points(1280.0), Points(800.0)))?;
    app.wait_for_gone("text:即将到来", Duration::from_secs(2))?;
    assert!(
        app.screen().matches("id:catalog-inline").unwrap_or(false),
        "catalog stays inline at 1280 px"
    );

    // < 960: the catalog turns into an overlay drawer; the main pane
    // keeps its width (the book home is still fully visible).
    app.set_viewport(Size::new(Points(900.0), Points(800.0)))?;
    app.wait_for("响应式")?;
    assert!(
        !app.screen().matches("id:catalog-inline").unwrap_or(false),
        "no inline catalog at 900 px"
    );
    assert!(
        app.shows("这本知识库还没有简介。"),
        "main pane keeps its content"
    );
    app.press("label:展开目录")?;
    app.wait_for("id:catalog-overlay")?;
    app.press("关闭目录")?;
    app.wait_for_gone("id:catalog-overlay", Duration::from_secs(2))?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn upcoming_view_switches_between_list_and_board_with_due_indicators() -> Result<(), String> {
    use nsh_app_kanon::domain::NewTask;
    let path = temp_db("upcoming");
    seed(&path, "2026-11-20 09:00", |ws| {
        ws.create_task(&NewTask {
            title: "明日事".to_owned(),
            scheduled_date: Some(date("2026-11-21")),
            due_date: Some(date("2026-11-22")),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "后日事".to_owned(),
            scheduled_date: Some(date("2026-11-22")),
            ..Default::default()
        })
        .unwrap();
        ws.create_task(&NewTask {
            title: "周五事".to_owned(),
            scheduled_date: Some(date("2026-11-27")),
            ..Default::default()
        })
        .unwrap();
    });
    let heading = LocalDate::parse("2026-11-21").unwrap().long_label();

    let mut app = start(&path, "2026-11-20 09:00");
    app.wait_for("今天")?;
    app.press("id:nav-即将到来")?;

    // 列表 mode: day sections with the Due indicator inline.
    app.wait_for("id:upcoming-list")?;
    app.wait_for(&heading)?;
    assert!(app.shows("明日事"));
    assert!(app.shows("后日事"));
    assert!(app.shows("周五事"));
    app.wait_for("截止 2026-11-22")?;

    // 看板 mode: one column per day, same rows and Due indicators.
    app.press("label:视图 看板")?;
    app.wait_for("id:upcoming-board")?;
    app.wait_for(&heading)?;
    assert!(app.shows("明日事"));
    assert!(app.shows("截止 2026-11-22"));

    // Back to 列表.
    app.press("label:视图 列表")?;
    app.wait_for("id:upcoming-list")?;

    let _ = std::fs::remove_file(path);
    Ok(())
}

// ---------------------------------------------------------------------
// Document reading/editing (issue #6): read/edit switching, checklist
// isolation, auto-save across restart, revision restore, and the
// single-editor lock across tabs.
// ---------------------------------------------------------------------

/// Seeds one book with one document and opens its reading view.
fn open_seeded_document(app: &mut Headless, title: &str) -> Result<(), String> {
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press(&format!("id:catalog-tree >> text:{title}"))?;
    app.wait_for("编辑")?;
    Ok(())
}

const QUIT_TEST_NOW: &str = "2026-11-20 09:00";

fn start_desktop_for_quit(path: &std::path::Path, os: nsh_core::platform::Os) -> Headless {
    let manifest: serde_json::Value = serde_json::from_str(include_str!("../../nsh.json")).unwrap();
    let workspace_path = path.to_string_lossy().into_owned();
    let root = Root::new::<nsh_app_kanon::App>(move || AppProps {
        workspace_path: Some(workspace_path.clone()).into(),
        fixed_now: Some(QUIT_TEST_NOW.to_owned()).into(),
    })
    .capabilities(nsh_core::access::Capabilities::from_json(&manifest["capabilities"]).unwrap())
    .application(
        nsh_core::desktop::ApplicationOptions::from_json(&manifest["application"]).unwrap(),
    )
    .main_window(nsh_core::desktop::MainWindowOptions::from_json(&manifest["window"]).unwrap());
    let mut config = EngineConfig::new(root);
    config.environment.os = os;
    config.environment.reduce_motion = true;
    config.viewport = Size::new(Points(1440.0), Points(800.0));
    config.clock = nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH);
    Headless::start(config).expect("start the desktop workbench")
}

fn seed_quit_documents(path: &std::path::Path) -> (i64, i64) {
    seed(path, QUIT_TEST_NOW, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_project("修订项目", "#547093", "", Some(book.id), None)
            .unwrap();
        let standalone = ws.create_document(book.id, None, "独立文档").unwrap();
        let project = ws.create_document(book.id, None, "项目文档").unwrap();
        ws.save_document(standalone.id, "独立文档", "独立原文").unwrap();
        ws.save_document(project.id, "项目文档", "项目原文").unwrap();
        (standalone.id, project.id)
    })
}

fn open_quit_project_document(app: &mut Headless, title: &str) -> Result<(), String> {
    app.press("id:sidebar-project")?;
    app.wait_for("id:project-view")?;
    app.press("关联文档")?;
    app.press(&format!("id:catalog-tree >> text:{title}"))?;
    app.wait_for("编辑")
}

#[test]
fn desktop_quit_saves_every_draft_after_close_and_reopen() -> Result<(), String> {
    use nsh_core::platform::Os;
    for os in [Os::MacOs, Os::Windows] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("workspace.sqlite3");
        let (standalone, project) = seed_quit_documents(&path);
        let mut app = start_desktop_for_quit(&path, os);
        open_seeded_document(&mut app, "独立文档")?;
        app.press("编辑")?;
        app.press_window_close("main")?;
        assert!(!app.window_state("main")?.expect("retained window").visible);
        assert!(!app.quit());
        app.reopen()?;
        assert!(app.window_state("main")?.expect("reopened window").visible);
        app.type_text("label:文档标题", "定稿")?;
        app.type_text("label:文档正文", "独立补充")?;

        app.press("新建标签页")?;
        open_quit_project_document(&mut app, "项目文档")?;
        app.press("编辑")?;
        app.type_text("label:文档标题", "发布版")?;
        app.type_text("label:文档正文", "项目补充")?;

        // The manual clock keeps both drafts ahead of the autosave deadline.
        seed(&path, QUIT_TEST_NOW, |ws| {
            assert_eq!(ws.document(standalone).unwrap().unwrap().body, "独立原文");
            assert_eq!(ws.document(project).unwrap().unwrap().body, "项目原文");
        });
        app.quit_request()?;
        assert!(app.quit());
        // Headless records Quit without tearing down the mount. A successful
        // flush should have closed the foreground editor and released ownership.
        assert!(!app.shows("完成"), "successful Quit leaves no active editor");
        drop(app);

        let mut reopened = start_desktop_for_quit(&path, os);
        open_seeded_document(&mut reopened, "独立文档定稿")?;
        reopened.wait_for("独立补充独立原文")?;
        open_quit_project_document(&mut reopened, "项目文档发布版")?;
        reopened.wait_for("项目补充项目原文")?;
    }
    Ok(())
}

#[test]
fn desktop_quit_waits_for_confirmed_composition() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.sqlite3");
    let (standalone, project) = seed_quit_documents(&path);
    let os = nsh_core::platform::Os::Windows;
    let mut app = start_desktop_for_quit(&path, os);
    open_seeded_document(&mut app, "独立文档")?;
    app.press("编辑")?;
    app.type_text("label:文档正文", "独立补充")?;

    app.press("新建标签页")?;
    open_quit_project_document(&mut app, "项目文档")?;
    app.press("编辑")?;
    app.type_text("label:文档正文", "项目补充")?;
    app.compose("label:文档标题", "gou si")?;

    app.quit_request()?;
    assert!(!app.quit());
    assert!(!app.screen().enabled("完成")?, "composition is still active");
    app.wait_for("项目补充项目原文")?;
    seed(&path, QUIT_TEST_NOW, |ws| {
        assert_eq!(ws.document(standalone).unwrap().unwrap().body, "独立原文");
        let project = ws.document(project).unwrap().unwrap();
        assert_eq!(project.title, "项目文档");
        assert_eq!(project.body, "项目原文");
    });

    // Typing the confirmed characters ends the marked input in Headless.
    app.type_text("label:文档标题", "构思")?;
    app.quit_request()?;
    assert!(app.quit());
    drop(app);

    let mut reopened = start_desktop_for_quit(&path, os);
    open_seeded_document(&mut reopened, "独立文档")?;
    reopened.wait_for("独立补充独立原文")?;
    open_quit_project_document(&mut reopened, "项目文档构思")?;
    reopened.wait_for("项目补充项目原文")
}

#[test]
fn desktop_quit_focuses_the_conflicting_draft_and_retries_after_resolution() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.sqlite3");
    let (standalone, project) = seed_quit_documents(&path);
    let os = nsh_core::platform::Os::Windows;
    let mut app = start_desktop_for_quit(&path, os);
    open_seeded_document(&mut app, "独立文档")?;
    app.press("编辑")?;
    app.type_text("label:文档标题", "定稿")?;
    app.type_text("label:文档正文", "独立补充")?;

    app.press("新建标签页")?;
    open_quit_project_document(&mut app, "项目文档")?;
    app.press("编辑")?;
    app.type_text("label:文档标题", "草稿")?;
    app.type_text("label:文档正文", "项目补充")?;
    seed(&path, QUIT_TEST_NOW, |ws| {
        ws.save_document(project, "外部标题", "外部正文").unwrap();
    });
    app.press("label:标签页 独立文档")?;
    app.press_window_close("main")?;
    assert!(!app.window_state("main")?.unwrap().visible);

    app.quit_request()?;
    assert!(!app.quit());
    assert!(app.window_state("main")?.unwrap().visible);
    app.wait_for("id:project-view")?;
    app.wait_for("版本冲突 · 草稿已保留")?;
    app.wait_for("text:项目文档草稿")?;
    app.wait_for("项目补充项目原文")?;
    seed(&path, QUIT_TEST_NOW, |ws| {
        let saved = ws.document(standalone).unwrap().unwrap();
        assert_eq!(saved.title, "独立文档定稿");
        assert_eq!(saved.body.trim(), "独立补充独立原文");
        let external = ws.document(project).unwrap().unwrap();
        assert_eq!(external.title, "外部标题");
        assert_eq!(external.body, "外部正文");
    });

    app.press("label:标签页 独立文档定稿")?;
    app.wait_for("完成")?;
    app.type_text("label:文档正文", "二次补充")?;
    app.quit_request()?;
    assert!(!app.quit(), "retrying Quit cannot overwrite a conflict");
    app.wait_for("处理冲突…")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("用草稿覆盖".to_owned()));
    app.press("处理冲突…")?;
    app.wait_for("已自动保存")?;
    app.quit_request()?;
    assert!(app.quit());
    drop(app);

    let mut reopened = start_desktop_for_quit(&path, os);
    open_seeded_document(&mut reopened, "独立文档定稿")?;
    reopened.wait_for("二次补充独立补充独立原文")?;
    open_quit_project_document(&mut reopened, "项目文档草稿")?;
    reopened.wait_for("项目补充项目原文")
}

#[test]
fn document_reading_editing_and_auto_save_survive_restart() -> Result<(), String> {
    let path = temp_db("doc-autosave");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "周报").expect("doc");
        ws.save_document(doc.id, "周报", "# 本周\n\n- [ ] 收尾")
            .expect("seed body");
    });
    let mut app = start(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "周报")?;

    // Reading mode: the committed body, its word count, and no toolbar.
    app.wait_for("本周")?;
    app.wait_for("4 字")?;
    app.wait_for_gone("完成", Duration::from_secs(2))?;

    // Editing mode via the primary button; typing commits continuously.
    app.press("编辑")?;
    app.wait_for("完成")?;
    app.type_text("label:文档正文", "新增进展")?;
    app.wait_for("已自动保存")?;

    // Finish hands the lock back and returns to reading mode.
    app.press("完成")?;
    app.wait_for("编辑")?;

    // Restart against the same workspace: the auto-saved body is back.
    drop(app);
    let mut app = start(&path, "2026-11-20 09:30");
    open_seeded_document(&mut app, "周报")?;
    app.wait_for("新增进展本周")?;
    app.wait_for("8 字")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn bullet_and_ordered_lists_render_edit_and_persist() -> Result<(), String> {
    let path = temp_db("doc-lists");
    let document_id = seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "清单").expect("doc");
        ws.save_document(doc.id, "清单", "- 牛奶\n- 面包\n\n1. 第一\n2. 第二")
            .expect("seed body");
        doc.id
    });
    let mut app = start(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "清单")?;

    // Reading mode renders both lists, markers included.
    app.wait_for("牛奶")?;
    app.wait_for("第二")?;
    assert!(app.screen().shows("•"), "the bullet marker renders");
    assert!(
        visible_texts(&app).iter().any(|text| text == "1."),
        "the ordered marker renders"
    );

    // Editing mode: the caret starts at the document's top, before the
    // first item's text. Typing then pressing Enter splits the item —
    // the new item keeps the typed text and the original follows it.
    app.press("编辑")?;
    app.wait_for("完成")?;
    app.type_text("label:文档正文", "鸡蛋")?;
    app.press_key("enter")?;
    app.wait_for("鸡蛋")?;

    // Clicking into the last ordered item and pressing Enter continues
    // its numbering; typing fills the new item.
    app.press("text:第二")?;
    app.press_key("end")?;
    app.press_key("enter")?;
    app.type_text("label:文档正文", "第三")?;
    app.wait_for("第三")?;
    assert_eq!(count_text(&app, "•"), 3, "three bullet markers render");
    assert!(
        visible_texts(&app).iter().any(|text| text == "3."),
        "the ordered list continued with a third marker"
    );

    // Finish editing; the auto-save commits before the restart.
    app.press("完成")?;
    app.wait_for("编辑")?;
    drop(app);

    // The committed body is still list markdown: new items joined their
    // lists instead of degrading to plain paragraphs.
    use nsh_app_kanon::domain::{FixedClock, LocalDateTime, Workspace};
    let clock = FixedClock::at(LocalDateTime::parse("2026-11-20 09:30").expect("valid datetime"));
    let ws = Workspace::open(&path, clock).expect("reopen the workspace");
    let body = ws
        .document(document_id)
        .expect("read the document")
        .expect("the document persists")
        .body;
    assert!(
        body.contains("- 鸡蛋") && body.contains("- 牛奶") && body.contains("- 面包"),
        "the bullet list persisted as markdown dashes: {body}"
    );
    assert!(
        body.contains("1. 第一") && body.contains("2. 第二") && body.contains("3. 第三"),
        "the ordered list persisted with its numbers: {body}"
    );

    // A restarted session reopens the same lists.
    let mut app = start(&path, "2026-11-20 09:30");
    open_seeded_document(&mut app, "清单")?;
    app.wait_for("鸡蛋")?;
    app.wait_for("第三")?;
    assert!(app.screen().shows("•"), "the markers render after the restart");
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn document_edit_menu_works_in_editing_mode_and_keeps_reading_invariants() -> Result<(), String> {
    let path = temp_db("doc-edit-menu");
    let document_id = seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "周报").expect("doc");
        let task = ws
            .create_task(&nsh_app_kanon::domain::NewTask {
                title: "写周报".to_owned(),
                ..Default::default()
            })
            .expect("task")
            .task;
        ws.save_document(
            doc.id,
            "周报",
            &format!(
                "- 牛奶\n- [ ] 买面包\n\n{}",
                nsh_app_kanon::domain::task_card_marker(task.id)
            ),
        )
        .expect("seed body");
        doc.id
    });
    let mut app = start_desktop(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "周报")?;

    // Reading mode renders the checklist and the card alongside the list.
    app.wait_for("牛奶")?;
    app.wait_for("打开任务 写周报")?;
    assert!(
        app.screen()
            .accessibility_state("清单项")
            .expect("the checkbox state")
            .checked
            .is_none_or(|checked| checked != Checked::True),
        "the seeded checklist item starts unchecked"
    );

    // Editing mode: the built-in edit menu pastes, selects all, and copies.
    app.press("编辑")?;
    app.wait_for("完成")?;
    app.set_clipboard(Some("黄油".to_owned()));
    app.right_click("text:牛奶")?;
    assert_eq!(
        menu_labels(&app),
        ["Paste", "Select All"],
        "a bare caret with clipboard offers Paste and Select All"
    );
    app.choose_menu_item("Select All")?;
    app.right_click("text:牛奶")?;
    assert_eq!(
        menu_labels(&app),
        ["Cut", "Copy", "Paste"],
        "the whole document selected offers Cut, Copy and Paste"
    );
    app.choose_menu_item("Copy")?;
    let copied = app
        .screen()
        .clipboard()
        .expect("Copy writes the clipboard")
        .to_owned();
    assert!(copied.contains("牛奶"), "the clipboard holds the body: {copied}");
    assert!(copied.contains("买面包"), "checklist text copies too: {copied}");

    // Paste: a seeded clipboard lands at the caret, inside the list item.
    app.set_clipboard(Some("黄油".to_owned()));
    app.press("text:牛奶")?;
    app.press_key("end")?;
    app.right_click("text:牛奶")?;
    assert_eq!(
        menu_labels(&app),
        ["Paste", "Select All"],
        "a bare caret with clipboard offers Paste and Select All"
    );
    app.choose_menu_item("Paste")?;
    app.wait_for("牛奶黄油")?;

    // The Checklist Item and the Linked Task Card sit untouched next to
    // the pasted text; finishing commits the edit.
    app.wait_for("打开任务 写周报")?;
    app.press("完成")?;
    app.wait_for("编辑")?;
    drop(app);

    // The committed body kept every construct: the pasted text joined the
    // bullet item, the checklist box survived, and the card marker is
    // still the archive form of the Linked Task Card.
    use nsh_app_kanon::domain::{FixedClock, LocalDateTime, Workspace};
    let clock = FixedClock::at(LocalDateTime::parse("2026-11-20 09:30").expect("valid datetime"));
    let ws = Workspace::open(&path, clock).expect("reopen the workspace");
    let body = ws
        .document(document_id)
        .expect("read the document")
        .expect("the document persists")
        .body;
    assert!(body.contains("牛奶黄油"), "the paste persisted in place: {body}");
    assert!(body.contains("- [ ] 买面包"), "the checklist item persisted: {body}");
    let task_marker = body
        .lines()
        .find(|line| line.contains('@'))
        .expect("the Linked Task Card's marker survives as archive text");
    assert!(
        nsh_app_kanon::domain::parse_task_card_marker(task_marker).is_some(),
        "the card line still parses as a task card marker: {task_marker}"
    );

    // A restart reopens the same document, card and checklist included.
    let mut app = start_desktop(&path, "2026-11-20 09:30");
    open_seeded_document(&mut app, "周报")?;
    app.wait_for("牛奶黄油")?;
    app.wait_for("打开任务 写周报")?;
    assert!(
        !matches!(
            app.screen()
                .accessibility_state("清单项")
                .expect("the checkbox state")
                .checked,
            Some(Checked::True)
        ),
        "the checklist item stays unchecked"
    );
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn document_edit_menu_works_in_reading_mode_without_rebuilding_the_session() -> Result<(), String> {
    let path = temp_db("doc-reading-edit-menu");
    let document_id = seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "周报").expect("doc");
        let task = ws
            .create_task(&nsh_app_kanon::domain::NewTask {
                title: "写周报".to_owned(),
                ..Default::default()
            })
            .expect("task")
            .task;
        ws.save_document(
            doc.id,
            "周报",
            &format!(
                "- 牛奶\n- [ ] 买面包\n\n{}",
                nsh_app_kanon::domain::task_card_marker(task.id)
            ),
        )
        .expect("seed body");
        doc.id
    });
    let mut app = start_desktop(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "周报")?;
    app.wait_for("牛奶")?;
    app.wait_for("打开任务 写周报")?;

    // Right-clicking reading text focuses the session and places a bare
    // caret: a read-only caret offers Select All (nothing selected to Copy).
    app.right_click("text:牛奶")?;
    assert_eq!(
        menu_labels(&app),
        ["Select All"],
        "reading mode right-click opens the native read-only edit menu"
    );
    app.close_menu()?;

    // Extending the caret into a partial selection offers Copy + Select All.
    app.press_key("shift+home")?;
    app.right_click("text:牛奶")?;
    assert_eq!(
        menu_labels(&app),
        ["Copy", "Select All"],
        "a partial reading selection offers Copy and Select All"
    );
    app.choose_menu_item("Select All")?;
    app.right_click("text:牛奶")?;
    assert_eq!(
        menu_labels(&app),
        ["Copy"],
        "selecting all in reading mode leaves Copy without Select All"
    );
    app.choose_menu_item("Copy")?;
    let copied = app
        .screen()
        .clipboard()
        .expect("Copy writes the clipboard")
        .to_owned();
    assert!(copied.contains("牛奶"), "reading Copy includes list text: {copied}");
    assert!(copied.contains("买面包"), "reading Copy includes checklist text: {copied}");

    // Right-clicking/selecting only moved the caret: it neither switched to
    // editing nor wrote a new Document version.
    assert!(app.shows("编辑"), "still in reading mode");
    assert!(!app.shows("完成"), "no editing chrome appeared");
    let (before_title, before_body, before_version) = seed(&path, "2026-11-20 09:00", |ws| {
        let doc = ws.document(document_id).unwrap().expect("document persists");
        (doc.title, doc.body, doc.version)
    });
    assert_eq!(before_title, "周报");
    assert_eq!(before_body, "- 牛奶\n- [ ] 买面包\n\n@task(1)");
    assert_eq!(before_version, 1, "focusing/selecting in reading mode never saves");

    // Reading invariants: the checklist toggles in place without creating a
    // Task, and the Linked Task Card stays live.
    app.press("清单项")?;
    assert!(
        matches!(
            app.screen()
                .accessibility_state("清单项")
                .expect("the checkbox state")
                .checked,
            Some(Checked::True)
        ),
        "the reading checklist still toggles after right-clicking"
    );
    app.wait_for("label:收件箱 1 项任务")?;
    app.press("打开任务 写周报")?;
    app.wait_for("任务详情")?;

    drop(app);
    use nsh_app_kanon::domain::{FixedClock, LocalDateTime, Workspace};
    let ws = Workspace::open(
        &path,
        FixedClock::at(LocalDateTime::parse("2026-11-20 09:00").unwrap()),
    )
    .expect("reopen workspace");
    let doc = ws.document(document_id).unwrap().expect("document persists");
    assert_eq!(doc.title, "周报");
    assert!(doc.body.contains("- [x] 买面包"), "only the checklist toggle wrote: {}", doc.body);
    drop(ws);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn reading_checklist_toggle_stays_inside_the_document() -> Result<(), String> {
    let path = temp_db("doc-checklist");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "采购").expect("doc");
        ws.save_document(doc.id, "采购", "- [ ] 买牛奶")
            .expect("seed body");
    });
    let mut app = start(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "采购")?;

    // Toggling a reading-mode Checklist Item checks it…
    assert!(
        !matches!(
            app.screen()
                .accessibility_state("清单项")
                .expect("the checkbox state")
                .checked,
            Some(Checked::True)
        ),
        "the seeded item starts unchecked"
    );
    app.press("清单项")?;
    assert!(
        matches!(
            app.screen()
                .accessibility_state("清单项")
                .expect("the checkbox state")
                .checked,
            Some(Checked::True)
        ),
        "reading mode toggles the item in place"
    );

    // …and never creates a global Task (ADR-0002): the Inbox badge stays empty.
    app.wait_for("label:收件箱 0 项任务")?;

    // The toggle is committed: it survives a restart.
    drop(app);
    let mut app = start(&path, "2026-11-20 09:30");
    open_seeded_document(&mut app, "采购")?;
    assert!(
        matches!(
            app.screen()
                .accessibility_state("清单项")
                .expect("the checkbox state")
                .checked,
            Some(Checked::True)
        ),
        "the toggle persisted"
    );
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn single_editor_lock_focuses_the_editing_tab_and_locks_readers() -> Result<(), String> {
    let path = temp_db("doc-lock");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "方案").expect("doc");
        ws.save_document(doc.id, "方案", "- [ ] 锁定项")
            .expect("seed body");
    });
    let mut app = start(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "方案")?;

    // Tab 2 opens the same document for reading.
    app.press("在新标签页打开")?;
    app.wait_for("编辑")?;

    // Tab 1 takes the edit lock.
    // The editor holds keyboard focus, so mod+N never reaches the app:
    // switch tabs through the strip chips (both read 标签页 方案).
    app.press("label:标签页 方案 >> nth=0")?;
    app.wait_for("编辑")?;
    app.press("编辑")?;
    app.wait_for("完成")?;

    // Tab 2 reads the same document: it sees the lock banner.
    app.press("label:标签页 方案 >> nth=1")?;
    app.wait_for("此文档正在其他标签页编辑 · 清单项已锁定")?;

    // Requesting Edit from tab 2 focuses the editing tab instead.
    app.press("编辑")?;
    app.wait_for("完成")?;
    app.wait_for_gone(
        "此文档正在其他标签页编辑 · 清单项已锁定",
        Duration::from_secs(2),
    )?;

    // Back on tab 2 (mod+2): the banner is back, and its jump prompt
    // returns focus to the editor tab.
    app.press("label:标签页 方案 >> nth=1")?;
    app.wait_for("此文档正在其他标签页编辑 · 清单项已锁定")?;
    app.press("跳到编辑标签")?;
    app.wait_for("完成")?;
    app.wait_for_gone(
        "此文档正在其他标签页编辑 · 清单项已锁定",
        Duration::from_secs(2),
    )?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn named_version_before_autosave_restores_title_and_body_after_restart() -> Result<(), String> {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().join("workspace.sqlite3");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        let doc = ws.create_document(book.id, None, "文案").unwrap();
        ws.save_document(doc.id, "文案", "初稿").unwrap().id
    });
    let mut app = start_sized_with_clock(
        &path,
        now,
        1280.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    open_seeded_document(&mut app, "文案")?;
    app.press("编辑")?;
    app.press("本地历史版本")?;
    app.type_text("label:文档标题", "定稿")?;
    app.type_text("label:文档正文", "第二版")?;
    app.type_text("text:命名当前版本，如「评审版」", "评审稿")?;
    let stored = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!((stored.title.as_str(), stored.body.as_str()), ("文案", "初稿"));
    app.press("保存版本")?;
    app.wait_for("评审稿")?;
    drop(app);

    seed(&path, now, |ws| ws.save_document(id, "现行标题", "现行正文").unwrap());
    let mut app = start(&path, now);
    open_seeded_document(&mut app, "现行标题")?;
    app.press("本地历史版本")?;
    app.press("恢复 评审稿")?;
    drop(app);

    let mut app = start(&path, now);
    open_seeded_document(&mut app, "文案定稿")?;
    app.wait_for("第二版初稿")?;
    Ok(())
}

#[test]
fn named_version_retries_the_confirmed_draft_after_either_write_fails() -> Result<(), String> {
    for (event, table, condition) in [
        ("UPDATE", "documents", "NEW.title = '文案定稿'"),
        ("INSERT", "document_revisions", "NEW.name = '评审稿'"),
    ] {
        let fixture = tempfile::tempdir().unwrap();
        let path = fixture.path().join("workspace.sqlite3");
        let now = "2026-11-20 09:00";
        let id = seed(&path, now, |ws| {
            let book = ws.create_knowledge_base("手册").unwrap();
            let doc = ws.create_document(book.id, None, "文案").unwrap();
            ws.save_document(doc.id, "文案", "初稿").unwrap().id
        });
        let mut app = start_sized_with_clock(
            &path,
            now,
            1280.0,
            nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
        );
        open_seeded_document(&mut app, "文案")?;
        let fault = rusqlite::Connection::open(&path).unwrap();
        fault
            .execute_batch(&format!(
                "CREATE TRIGGER reject_write BEFORE {event} ON {table} WHEN {condition} 
                 BEGIN SELECT RAISE(ABORT, 'write rejected'); END;"
            ))
            .unwrap();
        app.press("编辑")?;
        app.press("本地历史版本")?;
        app.type_text("label:文档标题", "定稿")?;
        app.type_text("label:文档正文", "第二版")?;
        app.type_text("text:命名当前版本，如「评审版」", "评审稿")?;
        app.press("保存版本")?;
        app.wait_for("版本未保存。草稿和名称已保留，请重试。")?;
        assert_eq!(app.screen().input_text("label:版本名称")?, Some("评审稿"));
        app.wait_for("第二版初稿")?;
        seed(&path, now, |ws| {
            let document = ws.document(id).unwrap().unwrap();
            assert_eq!(document.title, "文案");
            assert_eq!(document.body, "初稿");
            assert!(ws.document_revisions(id).unwrap().is_empty());
        });

        app.press("新建标签页")?;
        app.press("label:标签页 文案")?;
        app.press("本地历史版本")?;
        assert_eq!(app.screen().input_text("label:版本名称")?, Some("评审稿"));
        app.type_text("label:文档标题", "补记")?;
        fault.execute_batch("DROP TRIGGER reject_write").unwrap();
        app.press("保存版本")?;
        app.wait_for("text:命名当前版本，如「评审版」")?;
        assert_eq!(app.screen().input_text("label:文档标题")?, Some("文案定稿补记"));
        app.press("完成")?;
        drop(app);
        seed(&path, now, |ws| {
            assert_eq!(ws.document(id).unwrap().unwrap().title, "文案定稿补记");
            let versions = ws.document_revisions(id).unwrap();
            let mut named = versions.iter().filter(|v| v.name.as_deref() == Some("评审稿"));
            let revision = named.next().expect("named revision");
            assert_eq!(revision.title, "文案定稿");
            assert_eq!(revision.body.trim(), "第二版初稿");
            assert!(named.next().is_none());
        });
    }
    Ok(())
}

#[test]
fn named_version_reader_saves_committed_text_and_routes_dirty_text_to_its_editor()
-> Result<(), String> {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().join("workspace.sqlite3");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        let doc = ws.create_document(book.id, None, "文案").unwrap();
        ws.save_document(doc.id, "文案", "初稿").unwrap().id
    });
    let mut app = start_sized_with_clock(
        &path,
        now,
        1280.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    open_seeded_document(&mut app, "文案")?;
    app.press("在新标签页打开")?;
    app.press("label:标签页 文案 >> nth=0")?;
    app.press("编辑")?;
    app.press("label:标签页 文案 >> nth=1")?;
    app.press("本地历史版本")?;
    app.type_text("text:命名当前版本，如「评审版」", "阅读稿")?;
    app.press("保存版本")?;
    app.wait_for("恢复 阅读稿")?;
    app.press("label:标签页 文案 >> nth=0")?;
    app.type_text("label:文档正文", "待确认")?;
    app.press("label:标签页 文案 >> nth=1")?;
    if !app.shows("保存版本") {
        app.press("本地历史版本")?;
    }
    app.type_text("text:命名当前版本，如「评审版」", "编辑稿")?;
    app.press("保存版本")?;
    app.wait_for("完成")?;
    assert_eq!(app.screen().input_text("label:版本名称")?, Some("编辑稿"));
    seed(&path, now, |ws| {
        let revision = ws.document_revisions(id).unwrap().pop().unwrap();
        assert_eq!(revision.name.as_deref(), Some("阅读稿"));
        assert_eq!(revision.body, "初稿");
        assert_eq!(ws.document_revisions(id).unwrap().len(), 1);
    });
    app.press("保存版本")?;
    drop(app);
    seed(&path, now, |ws| {
        let revision = ws.document_revisions(id).unwrap().remove(0);
        assert_eq!(revision.name.as_deref(), Some("编辑稿"));
        assert_eq!(revision.body.trim(), "待确认初稿");
    });
    Ok(())
}

#[test]
fn naming_the_committed_document_in_a_reader_satisfies_its_pending_checkpoint() -> Result<(), String> {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().join("workspace.sqlite3");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_document(book.id, None, "文案").unwrap().id
    });
    let mut app = start_sized_with_clock(
        &path,
        now,
        1280.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    open_seeded_document(&mut app, "文案")?;
    app.press("在新标签页打开")?;
    app.press("label:标签页 文案 >> nth=0")?;
    app.press("编辑")?;
    app.type_text("label:文档正文", "待评审正文")?;
    app.fast_forward(Duration::from_millis(600))?;
    seed(&path, now, |ws| {
        assert_eq!(ws.document(id).unwrap().unwrap().body.trim(), "待评审正文");
        assert!(ws.document_revisions(id).unwrap().is_empty());
    });

    app.press("label:标签页 文案 >> nth=1")?;
    app.press("本地历史版本")?;
    app.type_text("label:版本名称", "评审稿")?;
    app.press("保存版本")?;
    app.wait_for("恢复 评审稿")?;
    app.fast_forward(Duration::from_secs(10))?;

    seed(&path, now, |ws| {
        let revisions = ws.document_revisions(id).unwrap();
        assert_eq!(
            revisions.len(),
            1,
            "the named revision already records that edit"
        );
        assert_eq!(revisions[0].name.as_deref(), Some("评审稿"));
        assert_eq!(revisions[0].body.trim(), "待评审正文");
    });

    app.press("label:标签页 文案 >> nth=0")?;
    app.type_text("label:文档正文", "改订")?;
    app.fast_forward(Duration::from_secs(10))?;
    drop(app);

    seed(&path, now, |ws| {
        let revisions = ws.document_revisions(id).unwrap();
        let saved = ws.document(id).unwrap().unwrap();
        assert_eq!(revisions.len(), 2);
        assert_eq!(revisions[0].name, None);
        assert!(saved.body.contains("改订"));
        assert_eq!(revisions[0].body, saved.body);
        assert_eq!(revisions[1].body.trim(), "待评审正文");
    });
    Ok(())
}

#[test]
fn named_version_requires_a_new_overwrite_decision_if_a_second_writer_wins()
-> Result<(), String> {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().join("workspace.sqlite3");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        let doc = ws.create_document(book.id, None, "文案").unwrap();
        ws.save_document(doc.id, "文案", "初稿").unwrap().id
    });
    let mut app = start_sized_with_clock(
        &path,
        now,
        1280.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    open_seeded_document(&mut app, "文案")?;
    app.press("编辑")?;
    app.press("本地历史版本")?;
    app.type_text("label:文档标题", "定稿")?;
    app.type_text("label:文档正文", "第二版")?;
    app.type_text("text:命名当前版本，如「评审版」", "评审稿")?;
    seed(&path, now, |ws| ws.save_document(id, "外部标题", "外部正文").unwrap());
    app.press("保存版本")?;
    app.wait_for("版本冲突 · 草稿已保留")?;

    // The request is already confirmed when the conflict dialog opens.
    // A real second Workspace advances the version before the overwrite runs.
    let writer_path = path.clone();
    app.on_dialog(move |_| {
        seed(&writer_path, now, |ws| {
            ws.save_document(id, "外部第二版", "并发写入").unwrap();
        });
        nsh_testing::DialogAnswer::Press("用草稿覆盖".to_owned())
    });
    app.press("处理冲突…")?;
    app.wait_for("版本冲突 · 草稿已保留")?;
    assert_eq!(app.screen().input_text("label:版本名称")?, Some("评审稿"));
    seed(&path, now, |ws| {
        assert_eq!(ws.document(id).unwrap().unwrap().body, "并发写入");
        assert!(ws.document_revisions(id).unwrap().is_empty());
    });

    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("用草稿覆盖".to_owned()));
    app.press("处理冲突…")?;
    app.wait_for("评审稿")?;
    app.wait_for("text:命名当前版本，如「评审版」")?;
    drop(app);
    seed(&path, now, |ws| {
        let revisions = ws.document_revisions(id).unwrap();
        assert_eq!(revisions.len(), 1);
        assert_eq!(revisions[0].name.as_deref(), Some("评审稿"));
        assert_eq!(revisions[0].title, "文案定稿");
        assert_eq!(revisions[0].body.trim(), "第二版初稿");
    });
    Ok(())
}

// ---------------------------------------------------------------------
// Issue #7: Checklist → Task promotion, Linked Task Card live sync,
// `@` mentions and backlinks.
// ---------------------------------------------------------------------

#[test]
fn checklist_item_promotes_to_a_linked_task_card_and_undo_keeps_the_task() -> Result<(), String> {
    let path = temp_db("promote-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "周报").expect("doc");
        ws.save_document(doc.id, "周报", "- [ ] 写周报")
            .expect("seed body");
    });
    let mut app = start(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "周报")?;

    // Editing mode: the caret starts inside the only Checklist Item, so
    // the promotion chooser opens and targets it.
    app.press("编辑")?;
    app.wait_for("完成")?;
    app.wait_for("转为任务")?;
    app.press("转为任务")?;
    app.wait_for("新任务存入")?;
    app.press("role:button[收件箱]")?;

    // The Linked Task Card renders the created Task live; the Inbox
    // badge counts it.
    app.wait_for("打开任务 写周报")?;
    assert!(
        !circle_checked(&app, "完成 写周报"),
        "the card starts unchecked"
    );
    app.wait_for("label:收件箱 1 项任务")?;

    // Editor Undo after the promotion: the card reverts to a Checklist
    // Item, the reference index drops it — and the Task survives.
    app.press("撤销")?;
    app.wait_for_gone("打开任务 写周报", Duration::from_secs(2))?;
    app.wait_for("label:收件箱 1 项任务")?;

    // Finish, restart: the checklist body persisted and the Task is
    // still in the Inbox.
    app.press("完成")?;
    app.wait_for("编辑")?;
    drop(app);
    let mut app = start(&path, "2026-11-20 09:30");
    open_seeded_document(&mut app, "周报")?;
    app.wait_for("写周报")?;
    app.wait_for("label:收件箱 1 项任务")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn linked_task_card_syncs_from_today_detail_and_survives_restart() -> Result<(), String> {
    let path = temp_db("card-sync-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "周报").expect("doc");
        let task = ws
            .create_task(&nsh_app_kanon::domain::NewTask {
                title: "写周报".to_owned(),
                scheduled_date: Some(date("2026-11-20")),
                ..Default::default()
            })
            .expect("task")
            .task;
        ws.save_document(
            doc.id,
            "周报",
            &format!(
                "{}\n\n- [ ] 普通项",
                nsh_app_kanon::domain::task_card_marker(task.id)
            ),
        )
        .expect("seed body");
    });
    let mut app = start(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "周报")?;
    app.wait_for("打开任务 写周报")?;

    // Pin the document tab so the sidebar opens Today in its own tab.
    app.press("固定标签页 >> nth=0")?;

    // Toggle the Task from its Document card…
    app.press("完成 写周报")?;
    assert!(circle_checked(&app, "完成 写周报"), "the card shows done");

    // …Today reflects the same single source of truth…
    app.press("id:nav-今天")?;
    app.wait_for("id:date-strip")?;
    app.press("完成 写周报 >> nth=0")?;
    app.press("label:标签页 周报 >> nth=0")?;
    assert!(
        !circle_checked(&app, "完成 写周报"),
        "the card follows Today's toggle back to todo"
    );

    // …and a Task Detail edit (a rename) reaches the card immediately.
    app.press("打开任务 写周报")?;
    app.wait_for("任务详情")?;
    app.clear("label:任务标题")?;
    app.type_text("label:任务标题", "写周报 v2")?;
    app.wait_for("写周报 v2")?;
    assert!(
        visible_texts(&app).iter().any(|text| text == "写周报 v2"),
        "the card re-renders the renamed title"
    );

    // The whole state survives a restart.
    drop(app);
    let mut app = start(&path, "2026-11-20 09:30");
    open_seeded_document(&mut app, "周报")?;
    app.wait_for("写周报 v2")?;
    app.wait_for("label:收件箱 0 项任务")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn reading_tab_card_stays_checkable_while_another_tab_edits() -> Result<(), String> {
    let path = temp_db("card-lock-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "方案").expect("doc");
        let task = ws
            .create_task(&nsh_app_kanon::domain::NewTask {
                title: "评审方案".to_owned(),
                scheduled_date: Some(date("2026-11-20")),
                ..Default::default()
            })
            .expect("task")
            .task;
        ws.save_document(
            doc.id,
            "方案",
            &format!(
                "{}\n\n- [ ] 锁定项",
                nsh_app_kanon::domain::task_card_marker(task.id)
            ),
        )
        .expect("seed body");
    });
    let mut app = start(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "方案")?;

    // Tab 2 reads the same Document; tab 1 takes the single-editor lock.
    app.press("在新标签页打开")?;
    app.wait_for("编辑")?;
    app.press("label:标签页 方案 >> nth=0")?;
    app.wait_for("编辑")?;
    app.press("编辑")?;
    app.wait_for("完成")?;

    // Tab 2 (reading): the lock banner shows and its Checklist Items
    // are read-only…
    app.press("label:标签页 方案 >> nth=1")?;
    app.wait_for("此文档正在其他标签页编辑 · 清单项已锁定")?;
    assert!(
        app.screen()
            .accessibility_state("清单项")
            .expect("the checklist state")
            .disabled,
        "reading Checklist Items lock while another tab edits"
    );

    // …but its Linked Task Card stays checkable — a Task write, not a
    // Document write.
    app.press("完成 评审方案")?;
    assert!(
        circle_checked(&app, "完成 评审方案"),
        "the card toggles from the reading tab"
    );
    app.wait_for("此文档正在其他标签页编辑 · 清单项已锁定")?;

    // The editing tab agrees without any document write of its own.
    app.press("label:标签页 方案 >> nth=0")?;
    assert!(
        circle_checked(&app, "完成 评审方案"),
        "the editing tab's card sees the same live state"
    );
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn trashed_linked_task_card_degrades_recovers_and_stays_invalid_after_delete() -> Result<(), String>
{
    let path = temp_db("card-trash-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "周报").expect("doc");
        let task = ws
            .create_task(&nsh_app_kanon::domain::NewTask {
                title: "写周报".to_owned(),
                ..Default::default()
            })
            .expect("task")
            .task;
        ws.save_document(
            doc.id,
            "周报",
            &nsh_app_kanon::domain::task_card_marker(task.id),
        )
        .expect("seed body");
    });
    let mut app = start(&path, "2026-11-20 09:00");
    open_seeded_document(&mut app, "周报")?;
    app.wait_for("打开任务 写周报")?;

    // Trash the Task from its Task Detail: the card turns into the
    // non-interactive removed-task placeholder in place.
    app.press("打开任务 写周报")?;
    app.wait_for("任务详情")?;
    app.press("移入回收站")?;
    app.wait_for("任务已移除")?;
    app.wait_for_gone("完成 写周报", Duration::from_secs(2))?;

    // Restore it from the Trash screen: the card goes live again.
    app.press("id:nav-回收站")?;
    app.wait_for("写周报")?;
    app.press("恢复")?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:周报")?;
    app.wait_for("完成 写周报")?;
    assert!(
        !circle_checked(&app, "完成 写周报"),
        "the restored card is live and unchecked"
    );

    // Trash again and delete permanently: the invalid placeholder stays.
    app.press("打开任务 写周报")?;
    app.wait_for("任务详情")?;
    app.press("移入回收站")?;
    app.wait_for("任务已移除")?;
    app.press("id:nav-回收站")?;
    app.wait_for("写周报")?;
    app.press("彻底删除")?;
    app.press("确认删除")?;
    app.wait_for_gone("写周报", Duration::from_secs(2))?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:周报")?;
    app.wait_for("任务已移除")?;
    app.wait_for_gone("完成 写周报", Duration::from_secs(2))?;

    // The invalid placeholder survives a restart.
    drop(app);
    let mut app = start(&path, "2026-11-20 09:30");
    open_seeded_document(&mut app, "周报")?;
    app.wait_for("任务已移除")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn typed_date_mentions_only_suggest_real_days_and_survive_restart() -> Result<(), String> {
    let path = temp_db("typed-date-mention");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_document(book.id, None, "约定").unwrap().id
    });
    let mut app = start(&path, now);
    open_seeded_document(&mut app, "约定")?;
    app.press("编辑")?;
    let editor = "label:文档正文";
    app.wait_for(editor)?;
    let mut typed = String::new();
    for (prefix, rest) in [("", "2026-04-31"), (" ", "2024-02-30"), (" ", "2026-02-29")] {
        let next = format!("{prefix}@{rest}");
        app.type_text(editor, &next)?;
        typed.push_str(&next);
        app.wait_for(&format!("text:{typed}"))?;
        assert!(
            !app.shows(&format!("日期 · {rest}")),
            "invalid candidate {rest}"
        );
    }
    app.type_text(editor, " @2024-02-")?;
    typed.push_str(" @2024-02-");
    app.wait_for(&format!("text:{typed}"))?;
    assert!(!app.shows("日期 · 2024-02-29"));
    app.type_text(editor, "29")?;
    app.wait_for("日期 · 2024-02-29")?;
    app.press("日期 · 2024-02-29")?;
    app.press("完成")?;
    drop(app);

    let mut app = start(&path, now);
    open_seeded_document(&mut app, "约定")?;
    app.wait_for("2024-02-29")?;
    let body = seed(&path, now, |ws| ws.document(id).unwrap().unwrap().body);
    let mentions = nsh_app_kanon::domain::scan_mention_markers(&body);
    assert_eq!(mentions.len(), 1, "saved body: {body}");
    assert_eq!(mentions[0].kind, "date");
    assert_eq!(mentions[0].id_part, "2024-02-29");
    assert_eq!(mentions[0].label, "2024-02-29");
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn inline_mentions_flow_and_feed_the_backlinks_panel() -> Result<(), String> {
    let path = temp_db("mention-ui");
    let (source_id, target_id) = seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let target = ws
            .create_document(book.id, None, "手册正文")
            .expect("target");
        let source = ws.create_document(book.id, None, "计划").expect("source");
        let body = format!(
            "前文{}后文{}",
            nsh_app_kanon::domain::mention_marker("document", &target.id.to_string(), "手册正文"),
            nsh_app_kanon::domain::mention_marker("date", "2026-11-21", "2026-11-21"),
        );
        // The editor save path indexes the references; use it in the seed
        // so the backlinks panel has rows from the start.
        ws.update_document_body_and_references(source.id, "计划", &body, None)
            .expect("seed body");
        (source.id, target.id)
    });
    let _ = (source_id, target_id);
    let mut app = start(&path, "2026-11-20 09:00");

    // The mentions flow inline: 前文 and 后文 stay inside ONE paragraph
    // run (no line breaks around the chips), and both chips render
    // their labels as live targets.
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:计划")?;
    app.wait_for("手册正文")?;
    let texts = visible_texts(&app);
    let paragraph = texts
        .iter()
        .find(|text| text.contains("前文") && text.contains("后文"))
        .expect("前文 and 后文 stay in one paragraph run");
    assert!(
        !paragraph.contains('\n'),
        "no line break inside the paragraph: {paragraph:?}"
    );
    assert!(
        texts.iter().any(|text| text == "手册正文"),
        "the document chip shows its label: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "2026-11-21"),
        "the date chip shows its label: {texts:?}"
    );
    assert!(
        !texts.iter().any(|text| text.contains("已失效")),
        "live targets do not render the invalid placeholder: {texts:?}"
    );

    // The target Document's right panel lists the backlink.
    app.press("id:catalog-tree >> text:手册正文")?;
    app.press("label:关联与反链")?;
    app.wait_for("反向链接")?;
    app.wait_for("label:打开文档 计划")?;
    // Jump through the backlink into the source Document.
    app.press("label:打开文档 计划")?;
    app.wait_for("text:手册正文")?;
    app.wait_for("text:2026-11-21")?;

    // Trash the source through its catalog row menu: the backlink
    // degrades but stays listed.
    app.press("节点菜单 >> nth=0")?;
    app.wait_for("移入回收站")?;
    app.press("移入回收站")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:手册正文")?;
    app.wait_for("反向链接")?;
    app.wait_for("计划（源文档已删除）")?;

    // Restore the source from the catalog's 最近删除 section: the
    // backlink recovers and jumps again.
    app.press("label:恢复 计划")?;
    app.wait_for_gone("label:恢复 计划", Duration::from_secs(2))?;
    app.press("id:catalog-tree >> text:手册正文")?;
    app.wait_for("label:打开文档 计划")?;
    app.press("label:打开文档 计划")?;
    app.wait_for("text:手册正文")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn mention_chips_degrade_while_the_target_sits_in_trash_and_recover_on_restore()
-> Result<(), String> {
    let path = temp_db("mention-degrade-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let target = ws
            .create_document(book.id, None, "手册正文")
            .expect("target");
        let source = ws.create_document(book.id, None, "计划").expect("source");
        let body = format!(
            "前文{}后文",
            nsh_app_kanon::domain::mention_marker("document", &target.id.to_string(), "手册正文"),
        );
        ws.update_document_body_and_references(source.id, "计划", &body, None)
            .expect("seed body");
    });
    let mut app = start(&path, "2026-11-20 09:00");

    // The mentions live-chip view degrades while its target sits in
    // Trash and recovers on restore.
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:计划")?;
    // The live target renders its plain label.
    app.wait_for("手册正文")?;
    let texts = visible_texts(&app);
    assert!(
        !texts.iter().any(|text| text.contains("已失效")),
        "a live target shows no invalid placeholder: {texts:?}"
    );

    // Trash the TARGET through its catalog row menu: the chip degrades
    // to the invalid placeholder while the source Document stays put.
    app.press("节点菜单 >> nth=1")?;
    app.wait_for("移入回收站")?;
    app.press("移入回收站")?;
    app.wait_for("手册正文（已失效）")?;

    // Restore the target: the chip recovers automatically.
    app.press("label:恢复 手册正文")?;
    app.wait_for_gone("label:恢复 手册正文", Duration::from_secs(2))?;
    app.wait_for("手册正文")?;
    let texts = visible_texts(&app);
    assert!(
        !texts.iter().any(|text| text.contains("已失效")),
        "the restored target renders the live chip again: {texts:?}"
    );
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn edit_ownership_is_per_document_and_does_not_lock_other_reading_tabs() -> Result<(), String> {
    let path = temp_db("lock-per-doc-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        ws.create_document(book.id, None, "文档一").expect("d1");
        ws.create_document(book.id, None, "文档二").expect("d2");
    });
    let mut app = start(&path, "2026-11-20 09:00");

    // Tab 1 edits 文档一.
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:文档一")?;
    app.wait_for("编辑")?;
    app.press("编辑")?;
    app.wait_for("完成")?;

    // Pin it, then open 文档二 in a second tab.
    app.press("固定标签页 >> nth=0")?;
    app.press("id:catalog-tree >> text:文档二")?;
    app.wait_for("编辑")?;

    // 文档二's reading tab is NOT locked by 文档一's edit session: the
    // banner stays away (ownership is per document_id, issue #6).
    assert!(
        !tree_shows(&app, "此文档正在其他标签页编辑 · 清单项已锁定"),
        "another document's edit session does not lock this reading tab"
    );

    // Requesting Edit for 文档二 is granted instead of focusing tab 1:
    // the editing chrome of 文档二 shows in this tab.
    app.press("编辑")?;
    app.wait_for("完成")?;
    let texts = visible_texts(&app);
    assert!(
        texts.iter().any(|text| text == "文档二"),
        "the second tab edits its own document: {texts:?}"
    );
    let _ = std::fs::remove_file(path);
    Ok(())
}

// ---------------------------------------------------------------------
// Projects (issue #8, ADR-0001)
// ---------------------------------------------------------------------

/// Opens the only project's page through the sidebar.
fn open_project(app: &mut Headless) -> Result<(), String> {
    app.wait_for("今天")?;
    app.press("id:sidebar-project")?;
    app.wait_for("id:project-view")?;
    Ok(())
}

/// Trashes the project's linked grouping node through the book's catalog
/// row menu.
fn trash_linked_group(app: &mut Headless) -> Result<(), String> {
    // The project catalog starts at the bound group's children. Open
    // the owning book to manage the group itself.
    app.press("手册 / 第一章")?;
    app.press("id:catalog-tree >> label:第一章")?;
    app.wait_for("节点菜单")?;
    app.press("id:catalog-tree >> label:节点菜单")?;
    app.wait_for("移入回收站")?;
    app.press("移入回收站")?;
    Ok(())
}

#[test]
fn creating_a_project_with_a_same_named_knowledge_base_lists_both() -> Result<(), String> {
    let path = temp_db("proj-create");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);

    // Create from the sidebar with the one-click same-named binding.
    app.wait_for("今天")?;
    app.press("id:project-new")?;
    app.wait_for("新建项目")?;
    app.type_text("text:项目名称", "发布会")?;
    app.press("新建同名知识库")?;
    app.press("id:project-save")?;

    // The project view opens, bound to the fresh book.
    app.wait_for("id:project-view")?;
    app.wait_for("发布会")?;
    app.wait_for("还没有关联知识库")
        .expect_err("bound projects skip the unbound state");

    // The same-named Knowledge Base exists on the shelf.
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 发布会")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn project_sub_views_show_metrics_quick_add_milestones_and_kanban_moves() -> Result<(), String> {
    let path = temp_db("proj-subviews");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let group = ws
            .create_catalog_node(book.id, None, "第一章")
            .expect("group");
        let project = ws
            .create_project("改版", "#547093", "🚀", Some(book.id), Some(group.id))
            .expect("project");
        let milestone = ws
            .create_milestone(project.id, "阶段一", None)
            .expect("milestone");
        let task = ws
            .create_task(&nsh_app_kanon::domain::NewTask {
                title: "画稿".to_owned(),
                project_id: Some(project.id),
                ..Default::default()
            })
            .expect("task");
        ws.update_task(
            task.task.id,
            &nsh_app_kanon::domain::TaskPatch {
                milestone_id: Some(Some(milestone.id)),
                ..Default::default()
            },
        )
        .expect("assign milestone");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    open_project(&mut app)?;

    // Overview: metrics and the milestone with its live progress.
    app.wait_for("总任务")?;
    app.wait_for("关联文档")?;
    app.wait_for("阶段一")?;
    app.wait_for("0/1 项完成")?;

    // Add a milestone inline.
    app.type_text("text:里程碑名称，回车添加", "上线")?;
    app.press("id:milestone-add")?;
    app.wait_for("上线")?;

    // Task List: the inline quick-add lands in the project.
    app.press("任务列表")?;
    app.type_text("text:添加项目任务，回车创建", "走查")?;
    app.press("id:project-quick-add")?;
    app.wait_for("走查")?;
    app.press("label:按里程碑分组")?;
    app.wait_for("阶段一")?;
    app.wait_for("未分配里程碑")?;
    app.press("label:筛选项目任务 已完成")?;
    app.wait_for("没有符合筛选的项目任务")?;
    app.press("label:筛选项目任务 全部")?;
    app.wait_for("label:打开任务 走查")?;

    // Kanban: move the new card across lanes.
    app.press("看板")?;
    app.wait_for("id:kanban-todo")?;
    app.press("移动 走查")?;
    app.wait_for("移到进行中")?;
    app.press("移到进行中")?;
    app.wait_for("id:kanban-doing >> text:走查")?;

    // Deleting the milestone clears the reference without deleting the
    // task: the progress line is gone, and 画稿 still lists in the Task
    // List sub-view.
    app.press("概览与里程碑")?;
    app.press("删除里程碑 >> nth=0")?;
    app.wait_for_gone("0/1 项完成", Duration::from_secs(2))?;
    app.press("任务列表")?;
    app.wait_for("画稿")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn kanban_shows_the_cancel_column_only_while_it_holds_cards() -> Result<(), String> {
    let path = temp_db("proj-kanban-cancel");
    seed(&path, "2026-11-20 09:00", |ws| {
        let project = ws
            .create_project("小项目", "#547093", "📌", None, None)
            .expect("project");
        ws.create_task(&nsh_app_kanon::domain::NewTask {
            title: "任务甲".to_owned(),
            project_id: Some(project.id),
            ..Default::default()
        })
        .expect("task");
        ws.create_task(&nsh_app_kanon::domain::NewTask {
            title: "任务乙".to_owned(),
            project_id: Some(project.id),
            ..Default::default()
        })
        .expect("task");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    open_project(&mut app)?;
    app.press("看板")?;

    // Two todo cards, no cancel column yet.
    app.wait_for("id:kanban-todo")?;
    app.wait_for("任务甲")?;
    app.wait_for("任务乙")?;
    app.wait_for("id:kanban-cancel")
        .expect_err("the cancel lane hides while empty");

    // Move one card to cancel: the optional column appears with it.
    app.press("移动 任务乙")?;
    app.wait_for("移到已取消")?;
    app.press("移到已取消")?;
    app.wait_for("id:kanban-cancel >> text:任务乙")?;

    // Move it back: the column disappears again.
    app.press("移动 任务乙")?;
    app.wait_for("移到待办")?;
    app.press("移到待办")?;
    app.wait_for("id:kanban-todo >> text:任务乙")?;
    app.wait_for_gone("id:kanban-cancel", Duration::from_secs(2))?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn documents_created_from_linked_documents_land_in_the_linked_scope() -> Result<(), String> {
    let path = temp_db("proj-doc-scope");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let group = ws
            .create_catalog_node(book.id, None, "第一章")
            .expect("group");
        ws.create_project("分组项目", "#547093", "📌", Some(book.id), Some(group.id))
            .expect("project");
        ws.create_project("整本项目", "#547093", "📌", Some(book.id), None)
            .expect("project");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);

    // Bound to a grouping node: the landing names it, and the new
    // document appears inside it.
    app.wait_for("今天")?;
    app.press("id:sidebar-project >> nth=0")?;
    app.wait_for("id:project-view")?;
    app.press("关联文档")?;
    app.wait_for("新建文档将落在关联目录「第一章」下")?;
    app.press("id:project-doc-create")?;
    app.wait_for("未命名文档")?;
    assert!(
        tree_shows(&app, "未命名文档"),
        "the project document renders in the reused catalog tree"
    );
    // The document opened inside the project tab (the sub-view switch
    // stays visible next to the canvas).
    app.wait_for("概览与里程碑")?;

    // Bound to the whole book: the document lands at the root top.
    app.press("id:sidebar-project >> nth=1")?;
    app.wait_for("整本项目")?;
    app.press("关联文档")?;
    app.wait_for("新建文档将落在知识库「手册」的目录顶部")?;
    app.press("id:project-doc-create")?;
    app.wait_for("未命名文档")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn switching_linked_documents_replaces_the_canvas() -> Result<(), String> {
    let path = temp_db("proj-doc-switch-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let group = ws
            .create_catalog_node(book.id, None, "第一章")
            .expect("group");
        let first = ws
            .create_document(book.id, Some(group.id), "文档甲")
            .expect("d1");
        let second = ws
            .create_document(book.id, Some(group.id), "文档乙")
            .expect("d2");
        ws.save_document(first.id, "文档甲", "甲的正文内容")
            .expect("body");
        ws.save_document(second.id, "文档乙", "乙的正文内容")
            .expect("body");
        ws.create_project("分组项目", "#547093", "📌", Some(book.id), Some(group.id))
            .expect("project");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);

    app.wait_for("今天")?;
    app.press("id:sidebar-project >> nth=0")?;
    app.wait_for("id:project-view")?;
    app.press("关联文档")?;
    app.wait_for("id:catalog-tree")?;

    // Open 文档甲 inside the sub-view, then switch to 文档乙: the
    // canvas follows (a `when` branch would have kept the first one).
    app.press("id:catalog-tree >> text:文档甲")?;
    app.wait_for("甲的正文内容")?;
    app.press("id:catalog-tree >> text:文档乙")?;
    app.wait_for("乙的正文内容")?;
    app.wait_for_gone("text:甲的正文内容", Duration::from_secs(2))?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn trashing_a_project_keeps_its_tasks_visible_and_restore_is_lossless() -> Result<(), String> {
    let path = temp_db("proj-trash-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let project = ws
            .create_project("过渡项目", "#547093", "📌", None, None)
            .expect("project");
        ws.create_task(&nsh_app_kanon::domain::NewTask {
            title: "收尾任务".to_owned(),
            project_id: Some(project.id),
            ..Default::default()
        })
        .expect("task");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    open_project(&mut app)?;

    // Trash it from the project menu; the tab falls back to 待办.
    app.press("项目菜单")?;
    app.wait_for("移入回收站")?;
    app.press("移入回收站")?;
    app.wait_for("id:tasks-list >> text:未排期")?;

    // The task stays visible in the regular task views (ADR-0001).
    app.wait_for("收尾任务")?;

    // Back cannot reopen the trashed Project: its route was purged from
    // the tab history, so the step lands on the previous destination.
    app.press("label:后退")?;
    app.wait_for_gone("项目菜单", Duration::from_secs(2))?;

    // Restore from the Trash screen; the task never lost its assignment.
    app.press("id:nav-回收站")?;
    app.wait_for("过渡项目")?;
    app.press("id:project-restore-1")?;
    app.wait_for("回收站是空的")?;
    app.press("id:sidebar-project")?;
    app.wait_for("过渡项目")?;
    app.press("任务列表")?;
    app.wait_for("收尾任务")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn permanent_project_deletion_detaches_tasks_but_preserves_the_knowledge_base() -> Result<(), String>
{
    let path = temp_db("proj-delete-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("沉淀").expect("kb");
        ws.create_document(book.id, None, "纪要").expect("doc");
        let project = ws
            .create_project("短项目", "#547093", "📌", Some(book.id), None)
            .expect("project");
        ws.create_task(&nsh_app_kanon::domain::NewTask {
            title: "孤儿任务".to_owned(),
            project_id: Some(project.id),
            ..Default::default()
        })
        .expect("task");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    open_project(&mut app)?;
    app.press("项目菜单")?;
    app.wait_for("移入回收站")?;
    app.press("移入回收站")?;

    app.press("id:nav-回收站")?;
    app.wait_for("短项目")?;
    app.press("id:project-delete-1")?;
    app.wait_for("彻底删除项目？")?;
    app.press("取消")?;
    app.wait_for_gone("彻底删除项目？", Duration::from_secs(2))?;
    app.wait_for("短项目")?;
    app.press("id:project-delete-1")?;
    app.press("确认删除")?;
    app.wait_for_gone("短项目", Duration::from_secs(2))?;

    // The task survives, now without a project…
    app.press("id:nav-待办")?;
    app.wait_for("孤儿任务")?;
    app.wait_for("text:短项目")
        .expect_err("the row no longer names a project");

    // …and the Knowledge Base with its document is intact.
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 沉淀")?;
    app.press("打开知识库 沉淀")?;
    app.wait_for("1 篇文档 · 0 字")?;
    app.wait_for("纪要")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn trashing_the_linked_grouping_node_shows_the_recoverable_notice() -> Result<(), String> {
    let path = temp_db("proj-node-trash-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let group = ws
            .create_catalog_node(book.id, None, "第一章")
            .expect("group");
        ws.create_project("绑定项目", "#547093", "📌", Some(book.id), Some(group.id))
            .expect("project");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    open_project(&mut app)?;
    app.press("关联文档")?;
    app.wait_for("id:catalog-tree")?;

    // Trash the linked node from the book's catalog.
    trash_linked_group(&mut app)?;

    // The project's binding survives with the recoverable notice (the
    // Linked Documents sub-view explains the state and offers actions).
    app.press("id:sidebar-project")?;
    app.wait_for("id:project-view")?;
    app.press("关联文档")?;
    app.wait_for("关联目录「第一章」在回收站中")?;
    app.wait_for("id:project-restore-node")?;
    app.wait_for("id:project-rebind")?;

    // One-click restore brings the linked tree back.
    app.press("id:project-restore-node")?;
    app.wait_for("id:catalog-tree")?;
    app.wait_for("新建文档将落在关联目录「第一章」下")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn a_project_can_restore_its_trashed_knowledge_base_before_creating_documents() -> Result<(), String>
{
    let path = temp_db("project-book-trash");
    let now = "2026-11-20 09:00";
    seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("项目手册").unwrap();
        let project = ws
            .create_project("绑定项目", "#547093", "📌", Some(book.id), None)
            .unwrap();
        ws.trash_knowledge_base(book.id).unwrap();
        assert!(
            ws.create_document_for_project(project.id, "隐形文档")
                .is_err()
        );
    });
    let mut app = start_sized(&path, now, 1440.0);
    open_project(&mut app)?;
    app.press("关联文档")?;
    app.wait_for("关联知识库「项目手册」在回收站中")?;
    assert!(!app.shows("id:project-doc-create"));
    app.press("恢复知识库")?;
    app.wait_for("id:project-doc-create")?;
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn permanently_deleting_the_linked_grouping_node_resets_the_project_to_unbound()
-> Result<(), String> {
    let path = temp_db("proj-node-delete-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let group = ws
            .create_catalog_node(book.id, None, "第一章")
            .expect("group");
        ws.create_project("绑定项目", "#547093", "📌", Some(book.id), Some(group.id))
            .expect("project");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    open_project(&mut app)?;
    app.press("关联文档")?;
    app.wait_for("id:catalog-tree")?;
    trash_linked_group(&mut app)?;

    // Permanently delete the node from the Trash screen (目录 section).
    app.press("id:nav-回收站")?;
    app.wait_for("第一章")?;
    app.press("id:node-delete-1")?;
    app.wait_for("彻底删除目录？")?;
    app.press("确认删除")?;
    app.wait_for_gone("第一章", Duration::from_secs(2))?;

    // The project is cleanly unbound — never widened to the whole book.
    app.press("id:sidebar-project")?;
    app.wait_for("id:project-view")?;
    app.press("关联文档")?;
    app.wait_for("还没有关联知识库")?;
    app.wait_for("id:project-bind")?;
    app.wait_for("id:project-bind-new-book")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn rebinding_a_project_to_a_grouping_node_scopes_new_documents() -> Result<(), String> {
    let path = temp_db("proj-rebind-ui");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        ws.create_catalog_node(book.id, None, "第一章")
            .expect("group");
        ws.create_project("未绑定", "#547093", "📌", None, None)
            .expect("project");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    open_project(&mut app)?;

    // The unbound state offers the binding actions.
    app.press("关联文档")?;
    app.wait_for("还没有关联知识库")?;

    // Rebind through the editor to the book's grouping node.
    app.press("id:project-bind")?;
    app.wait_for("编辑项目")?;
    app.press("关联目录分组")?;
    app.press("id:project-book-picker")?;
    app.wait_for("role:menuitem[手册]")?;
    app.press("role:menuitem[手册]")?;
    app.press("id:project-node-picker")?;
    app.wait_for("第一章")?;
    app.press("第一章")?;
    app.press("id:project-save")?;

    // Back on the project, the linked scope names the node.
    app.wait_for("id:project-view")?;
    app.wait_for("手册 / 第一章")?;
    app.press("关联文档")?;
    app.wait_for("新建文档将落在关联目录「第一章」下")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn recent_browsing_survives_restart_without_listing_unvisited_documents() -> Result<(), String> {
    let path = temp_db("recent-browsing");
    let now = "2026-11-20 09:00";
    seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("浏览记录").expect("book");
        ws.create_document(book.id, None, "待浏览文档")
            .expect("first document");
        ws.create_document(book.id, None, "从未打开的文档")
            .expect("other document");
    });

    {
        let mut app = start_sized(&path, now, 1440.0);
        app.wait_for("id:nav-开始")?;
        app.press("id:nav-开始")?;
        app.wait_for("待浏览文档")?;
        app.press("待浏览文档")?;
        app.wait_for("label:收藏文档")?;
        app.press("label:收藏文档")?;
        app.wait_for("label:取消收藏文档")?;
    }

    let mut app = start_sized(&path, now, 1440.0);
    app.wait_for("id:nav-开始")?;
    app.press("id:nav-开始")?;
    app.wait_for("最近浏览")?;
    app.press("最近浏览")?;
    app.wait_for("待浏览文档")?;
    assert!(!app.shows("从未打开的文档"));
    app.press("已收藏")?;
    app.wait_for("待浏览文档")?;
    assert!(!app.shows("从未打开的文档"));
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn choosing_calendar_startup_and_week_range_survives_restart() -> Result<(), String> {
    let path = temp_db("startup-calendar");
    let now = "2026-11-20 09:00";
    {
        let mut app = start_sized(&path, now, 1440.0);
        app.wait_for("id:nav-设置")?;
        app.press("id:nav-设置")?;
        app.press("label:通用")?;
        app.wait_for("默认日历视图")?;
        app.press("label:默认日历视图")?;
        app.press("text:周视图")?;
        app.press("label:每周起始日")?;
        app.press("text:周日")?;
        app.press("label:启动页")?;
        app.press("role:listbox >> text:日历")?;
    }

    let mut app = start_sized(&path, now, 1440.0);
    app.wait_for("id:calendar")?;
    app.wait_for("11月15日 — 11月21日")?;
    app.press("label:迷你日历")?;
    app.wait_for("id:mini-calendar >> id:mini-day-2026-11-01")?;
    assert!(!app.shows("id:mini-day-2026-10-26"));
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn context_panel_remembers_task_and_settings_scenes_separately() -> Result<(), String> {
    let path = temp_db("panel-scenes");
    let now = "2026-11-20 09:00";
    let mut app = start_sized(&path, now, 1440.0);
    app.wait_for("任务速览")?;
    app.press("label:迷你日历")?;
    app.wait_for("id:mini-calendar")?;
    app.press("id:nav-设置")?;
    app.wait_for("启动页")?;
    app.wait_for_gone("id:context-pane", Duration::from_secs(2))?;
    app.press("id:inbox-badge")?;
    app.wait_for("任务速览")?;
    app.wait_for("自定义你的 Kanon 工作区")?;
    assert!(!app.shows("label:显示任务速览"));
    app.press("id:nav-今天")?;
    app.wait_for("id:mini-calendar")?;
    app.press("id:nav-设置")?;
    app.wait_for("任务速览")?;
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn settings_about_copy_version_info_writes_the_build_string_to_the_clipboard() -> Result<(), String> {
    let path = temp_db("version-copy");
    let now = "2026-11-20 09:00";
    // The manifest is the independent source of truth for the copied text.
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../nsh.json")).expect("valid nsh.json");
    let version = config["version"].as_str().expect("nsh.json version");
    let build = &config["build"];
    let id = config["id"].as_str().expect("nsh.json id");
    let expected = format!("Kanon v{version} · Build {build} · {id}");

    let mut app = start(&path, now);
    app.wait_for("id:nav-设置")?;
    app.press("id:nav-设置")?;
    app.press("label:关于")?;
    app.wait_for("复制版本信息")?;
    app.press("label:复制版本信息")?;
    // The headless platform does not report clipboard write results, so
    // the app shows its "handed to the system" feedback; on Windows and
    // macOS the same action answers `Written` ("已复制版本信息").
    app.wait_for("已请求复制，请检查剪贴板。")?;
    assert_eq!(app.screen().clipboard(), Some(expected.as_str()));
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

fn assert_no_ui_icon_glyphs(app: &Headless, screen_name: &str) {
    const FORBIDDEN_CHARS: &[char] = &[
        '▾', '▸', '▴', '‹', '›', '✕', '☰', '⋯', '✓', '⤢', '⤡', '★', '☆', '▦', '▣', '＋',
        '◎', '◇', '🕘', '📄', '📁', '🏠', '📚', '⚠',
    ];
    for text in app.screen().texts() {
        for ch in FORBIDDEN_CHARS {
            assert!(
                !text.contains(*ch),
                "{screen_name}: unexpected Unicode/emoji icon glyph {ch:?} in rendered text {text:?}"
            );
        }
    }
}

fn assert_square_hit_target(app: &Headless, selector: &str) -> Result<(), String> {
    let layout = app
        .screen()
        .layout(selector)?
        .ok_or_else(|| format!("missing layout for {selector}"))?;
    let size = layout.bounds.size;
    assert!(
        size.width.0 > 0.0 && (size.width.0 - size.height.0).abs() < 0.01,
        "{selector} should have a non-zero square hit target, got {}x{}",
        size.width.0,
        size.height.0
    );
    Ok(())
}

#[test]
fn workbench_renders_svg_icons_without_unicode_or_emoji_glyphs() -> Result<(), String> {
    use nsh_app_kanon::domain::{NewTask, TaskPatch};
    let path = temp_db("svg-icons");
    let now = "2026-11-20 09:00";
    seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").expect("book");
        let group = ws
            .create_catalog_node(book.id, None, "第一章")
            .expect("group");
        let doc = ws
            .create_document(book.id, Some(group.id), "架构设计")
            .expect("doc");
        ws.save_document(doc.id, "架构设计", "# 概览\n\n- [ ] 评审")
            .expect("save doc");
        let project = ws
            .create_project("发布计划", "#ff4f4f", "🚀", Some(book.id), Some(group.id))
            .expect("project");
        ws.create_milestone(project.id, "上线", Some(date("2026-11-21")))
            .expect("milestone");
        let task = ws
            .create_task(&NewTask {
                title: "准备发布".to_owned(),
                project_id: Some(project.id),
                scheduled_date: Some(date("2026-11-20")),
                ..Default::default()
            })
            .expect("task");
        ws.add_subtask(task.task.id, "核对清单").expect("subtask");
        let tag = ws.ensure_tag("关键").expect("tag");
        ws.attach_tag(task.task.id, tag.id).expect("attach tag");
        let done_task = ws
            .create_task(&NewTask {
                title: "已归档事项".to_owned(),
                scheduled_date: Some(date("2026-11-20")),
                ..Default::default()
            })
            .expect("done task");
        ws.update_task(
            done_task.task.id,
            &TaskPatch {
                status: Some(nsh_app_kanon::domain::TaskStatus::Done),
                ..Default::default()
            },
        )
        .expect("mark done");
        ws.create_task(&NewTask {
            title: "昨日未完成".to_owned(),
            scheduled_date: Some(date("2026-11-19")),
            ..Default::default()
        })
        .expect("carryover task");
        ws.create_quick_note("记录一条想法").expect("note");
    });

    let mut app = start_sized(&path, now, 1440.0);

    // Today: date navigation + carryover disclosure + task circle checkmark.
    app.wait_for("今天")?;
    app.wait_for("label:前一天")?;
    app.wait_for("label:后一天")?;
    app.wait_for("label:展开结转任务")?;
    assert_square_hit_target(&app, "label:前一天")?;
    assert_square_hit_target(&app, "label:后一天")?;
    assert_square_hit_target(&app, "label:展开结转任务")?;
    assert_no_ui_icon_glyphs(&app, "Today");

    // Task detail: close button, clear date, subtask checkmark/remove, tag remove.
    app.press("id:today-task-list >> label:打开任务 准备发布")?;
    app.wait_for("任务详情")?;
    app.wait_for("label:关闭任务详情")?;
    app.wait_for("label:删除子任务")?;
    app.wait_for("label:移除标签 关键")?;
    assert_square_hit_target(&app, "label:关闭任务详情")?;
    assert_square_hit_target(&app, "label:删除子任务")?;
    assert_no_ui_icon_glyphs(&app, "TaskDetail");

    // Calendar & Mini Calendar: period nav, month nav, milestone diamond.
    app.press("id:nav-日历")?;
    app.wait_for("id:calendar-grid")?;
    app.wait_for("label:上一期")?;
    app.wait_for("label:下一期")?;
    app.wait_for("label:里程碑 上线 · 发布计划")?;
    assert_square_hit_target(&app, "label:上一期")?;
    assert_square_hit_target(&app, "label:下一期")?;
    assert_no_ui_icon_glyphs(&app, "Calendar");
    app.press("label:迷你日历")?;
    app.wait_for("id:mini-calendar")?;
    app.wait_for("label:上一月")?;
    app.wait_for("label:下一月")?;
    assert_square_hit_target(&app, "label:上一月")?;
    assert_square_hit_target(&app, "label:下一月")?;
    assert_no_ui_icon_glyphs(&app, "MiniCalendar");

    // Quick Notes: overflow menu button.
    app.press("id:nav-小记")?;
    app.wait_for("记录一条想法")?;
    app.wait_for("label:/小记操作/")?;
    assert_no_ui_icon_glyphs(&app, "QuickNotes");

    // Knowledge Bases shelf: list/grid toggle, favorite star, more menu, create button.
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 手册")?;
    app.wait_for("label:切换为列表视图")?;
    app.wait_for("label:新建知识库")?;
    app.wait_for("label:收藏 手册")?;
    assert_square_hit_target(&app, "label:切换为列表视图")?;
    assert_square_hit_target(&app, "label:收藏 手册")?;
    assert_no_ui_icon_glyphs(&app, "KnowledgeBaseShelfGrid");
    app.press("label:切换为列表视图")?;
    app.wait_for("label:切换为卡片网格")?;
    assert_square_hit_target(&app, "label:切换为卡片网格")?;
    assert_no_ui_icon_glyphs(&app, "KnowledgeBaseShelfList");

    // Book home & catalog sidebar: home row, tree chevrons, doc/folder icons, locate, expand/collapse all.
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.wait_for("label:收起目录")?;
    app.wait_for("label:全部展开")?;
    app.wait_for("label:新建文档")?;
    assert_square_hit_target(&app, "label:收起目录")?;
    assert_square_hit_target(&app, "label:全部展开")?;
    assert_no_ui_icon_glyphs(&app, "BookHome");

    // Document reading view: new tab, history clock, favorite, overflow, outline rail, checklist.
    app.press("id:catalog-tree >> text:架构设计")?;
    app.wait_for("label:在新标签页打开")?;
    app.wait_for("label:本地历史版本")?;
    app.wait_for("label:定位当前文档")?;
    assert_square_hit_target(&app, "label:在新标签页打开")?;
    assert_square_hit_target(&app, "label:本地历史版本")?;
    assert_square_hit_target(&app, "label:定位当前文档")?;
    assert_no_ui_icon_glyphs(&app, "DocumentReading");

    // History drawer close button.
    app.press("label:本地历史版本")?;
    app.wait_for("label:关闭历史")?;
    assert_square_hit_target(&app, "label:关闭历史")?;
    assert_no_ui_icon_glyphs(&app, "DocumentHistory");
    app.press("label:关闭历史")?;

    // Outline rail when context panel is collapsed on Document route.
    app.wait_for("label:文档大纲")?;
    assert_square_hit_target(&app, "label:文档大纲")?;
    assert_no_ui_icon_glyphs(&app, "DocumentOutlineRail");

    // Project view: favorite, menu, scope chip, milestones, board card overflow.
    app.press("text:发布计划")?;
    app.wait_for("id:project-view")?;
    app.wait_for("label:收藏项目")?;
    app.wait_for("label:项目菜单")?;
    app.wait_for("label:切换里程碑任务清单")?;
    app.wait_for("label:删除里程碑")?;
    assert_square_hit_target(&app, "label:收藏项目")?;
    assert_square_hit_target(&app, "label:项目菜单")?;
    assert_no_ui_icon_glyphs(&app, "ProjectOverview");
    app.press("label:看板")?;
    app.wait_for("label:移动 准备发布")?;
    assert_square_hit_target(&app, "label:移动 准备发布")?;
    assert_no_ui_icon_glyphs(&app, "ProjectBoard");

    // Settings Appearance: accent swatches checkmark.
    app.press("id:nav-设置")?;
    app.press("label:外观")?;
    app.wait_for("label:珊瑚红")?;
    assert_no_ui_icon_glyphs(&app, "SettingsAppearance");

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

fn start_with_os(path: &std::path::Path, now: &str, os: nsh_core::platform::Os) -> Headless {
    let path = path.to_string_lossy().into_owned();
    let now = now.to_owned();
    let tokens = nsh_base::Theme::from_json(include_str!("../../theme.json"))
        .expect("theme.json")
        .into_tokens();
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        environment: nsh_engine::Environment {
            os,
            reduce_motion: true,
            ..Default::default()
        },
        ..EngineConfig::new(
            Root::new::<nsh_app_kanon::App>(move || AppProps {
                workspace_path: Some(path.clone()).into(),
                fixed_now: Some(now.clone()).into(),
            })
            .tokens(tokens),
        )
    })
    .expect("start Kanon")
}

#[test]
fn document_find_bar_highlights_navigates_preserves_across_modes_and_returns_focus_on_escape()
-> Result<(), String> {
    let path = temp_db("doc-find-bar");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "检索文档").expect("doc");
        ws.save_document(
            doc.id,
            "检索文档",
            "Alpha one\n\nalphaPin two\n\nalpha three",
        )
        .expect("seed body");
    });
    let mut app = start_with_os(&path, "2026-11-20 09:00", nsh_core::platform::Os::MacOs);
    open_seeded_document(&mut app, "检索文档")?;
    app.wait_for("Alpha one")?;

    let paper_before = app
        .screen()
        .layout("id:document-paper")?
        .expect("document-paper layout")
        .bounds;

    // Reading mode: mod+f opens floating find bar without shifting paper layout.
    app.press_key("mod+f")?;
    app.wait_for("id:document-find-bar")?;
    app.wait_for("id:document-find-input")?;
    assert!(
        !app.screen().matches("id:document-replace-input")?,
        "reading mode must not expose replace row"
    );
    let paper_after = app
        .screen()
        .layout("id:document-paper")?
        .expect("document-paper layout")
        .bounds;
    assert_eq!(
        paper_before, paper_after,
        "opening floating find bar must not shift document-paper layout"
    );

    // Type query: highlights matches, shows i / N, navigates next/prev.
    app.type_text("id:document-find-input", "alpha")?;
    app.wait_for("id:document-find-bar >> text:1 / 3")?;
    assert_no_ui_icon_glyphs(&app, "DocumentFindBar");
    for btn in [
        "id:document-find-case",
        "id:document-find-whole",
        "id:document-find-prev",
        "id:document-find-next",
        "id:document-find-close",
    ] {
        assert_square_hit_target(&app, btn)?;
    }

    // Active match ("Alpha") uses accent-soft + accent-ink; passive match ("alpha") uses warning-soft.
    let active_style = app.screen().span_style("id:document-paper >> text:Alpha one")?;
    let passive_style = app.screen().span_style("id:document-paper >> text:alpha three")?;
    assert!(active_style.background.is_some(), "active match has background highlight");
    assert!(passive_style.background.is_some(), "passive match has background highlight");
    assert_ne!(
        active_style.background, passive_style.background,
        "active match and passive match use distinct semantic highlight washes"
    );
    assert_ne!(
        active_style.color, passive_style.color,
        "active match uses high-contrast accent-ink foreground"
    );

    app.press("id:document-find-next")?;
    app.wait_for("id:document-find-bar >> text:2 / 3")?;
    app.press("id:document-find-next")?;
    app.wait_for("id:document-find-bar >> text:3 / 3")?;
    app.press("id:document-find-next")?;
    app.wait_for("id:document-find-bar >> text:1 / 3")?;
    app.press("id:document-find-prev")?;
    app.wait_for("id:document-find-bar >> text:3 / 3")?;

    // Case-sensitive and whole-word toggles preserve the current match when it still matches.
    app.press("id:document-find-case")?;
    app.wait_for("id:document-find-bar >> text:2 / 2")?;
    app.press("id:document-find-case")?;
    app.wait_for("id:document-find-bar >> text:3 / 3")?;

    app.press("id:document-find-whole")?;
    app.wait_for("id:document-find-bar >> text:2 / 2")?;

    // Toggle reading -> editing preserves query and match state, unlocks replace toggle.
    app.press_key("mod+e")?;
    app.wait_for("完成")?;
    app.wait_for("id:document-find-bar")?;
    app.wait_for("id:document-find-toggle-replace")?;
    assert_eq!(
        app.screen().input_field_text("id:document-find-input")?,
        Some("alpha")
    );
    app.wait_for("id:document-find-bar >> text:2 / 2")?;

    // Expand replace row in editing mode, then toggle back to reading: collapses replace, keeps query.
    app.press("id:document-find-toggle-replace")?;
    app.wait_for("id:document-replace-input")?;
    app.press_key("mod+e")?;
    app.wait_for("编辑")?;
    app.wait_for("id:document-find-bar")?;
    assert!(!app.screen().matches("id:document-replace-input")?);
    assert_eq!(
        app.screen().input_field_text("id:document-find-input")?,
        Some("alpha")
    );
    app.wait_for("id:document-find-bar >> text:2 / 2")?;

    // Escape closes the bar and restores focus to the Document body.
    app.clear_commands();
    app.press_key("escape")?;
    app.wait_for_gone("id:document-find-bar", Duration::from_secs(2))?;
    assert!(
        app.screen()
            .commands()
            .iter()
            .any(|(_, cmd)| matches!(cmd, nsh_core::Command::Focus)),
        "closing find bar in reading mode focuses the Document body"
    );

    // Also verify Escape in editing mode restores focus directly to the Document body for typing.
    app.press_key("mod+e")?;
    app.wait_for("完成")?;
    app.press_key("mod+f")?;
    app.wait_for("id:document-find-bar")?;
    app.type_text("id:document-find-input", "alpha")?;
    app.press_key("escape")?;
    app.wait_for_gone("id:document-find-bar", Duration::from_secs(2))?;
    app.press_key("shift+z")?;
    app.wait_for("Z one")?;

    // Close button also closes the bar and restores focus to the Document body.
    app.press_key("mod+f")?;
    app.wait_for("id:document-find-bar")?;
    app.press("id:document-find-close")?;
    app.wait_for_gone("id:document-find-bar", Duration::from_secs(2))?;
    app.press_key("shift+x")?;
    app.wait_for("ZX one")?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

fn verify_replace_flow_for_os(
    os: nsh_core::platform::Os,
    replace_shortcut: &str,
) -> Result<(), String> {
    use nsh_app_kanon::domain::NewTask;
    let path = temp_db(&format!("doc-replace-{}", format!("{os:?}").to_lowercase()));
    let (doc_id, task_id) = seed(&path, "2026-11-20 09:00", |ws| {
        let task = ws
            .create_task(&NewTask {
                title: "关联发布任务".to_owned(),
                ..Default::default()
            })
            .expect("task");
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "替换文档").expect("doc");
        let body = format!(
            "Alpha one\n\n- [ ] Alpha checklist\n\n@task({})\n\nAlpha two",
            task.task.id
        );
        ws.save_document(doc.id, "替换文档", &body).expect("seed body");
        (doc.id, task.task.id)
    });

    let mut app = start_with_os(&path, "2026-11-20 09:00", os);
    open_seeded_document(&mut app, "替换文档")?;
    app.wait_for("Alpha one")?;
    app.wait_for("关联发布任务")?;

    // Enter editing mode and invoke platform replace shortcut.
    app.press("编辑")?;
    app.wait_for("完成")?;
    app.press_key(replace_shortcut)?;
    app.wait_for("id:document-find-bar")?;
    app.wait_for("id:document-replace-input")?;

    app.type_text("id:document-find-input", "Alpha")?;
    app.wait_for("id:document-find-bar >> text:1 / 3")?;
    app.type_text("id:document-replace-input", "Beta")?;

    // Single replace replaces first occurrence and advances to next.
    app.press("id:document-replace-one")?;
    app.wait_for("Beta one")?;
    app.wait_for("id:document-find-bar >> text:1 / 2")?;

    // Replace all replaces remaining 2 occurrences in one undoable step.
    app.press("id:document-replace-all")?;
    app.wait_for("Beta checklist")?;
    app.wait_for("Beta two")?;
    app.wait_for("id:document-find-bar >> text:0 / 0")?;

    // Close find bar via Escape (returns focus to Document body) and single-step undo.
    app.press_key("escape")?;
    app.wait_for_gone("id:document-find-bar", Duration::from_secs(2))?;
    app.press_key("mod+z")?;
    app.wait_for("Alpha checklist")?;
    app.wait_for("Alpha two")?;
    // First single-replaced item stays "Beta one" because Replace All was one undo step.
    assert!(app.screen().shows("Beta one"));

    // Linked Task Card and Checklist Item remain intact across save & workspace reopen.
    app.wait_for("关联发布任务")?;
    app.press("完成")?;
    app.wait_for("编辑")?;
    drop(app);

    use nsh_app_kanon::domain::{FixedClock, LocalDateTime, Workspace};
    let clock = FixedClock::at(LocalDateTime::parse("2026-11-20 09:30").expect("valid datetime"));
    let ws = Workspace::open(&path, clock).expect("reopen workspace");
    let doc = ws.document(doc_id).expect("doc").expect("persisted");
    let expected = format!(
        "Beta one\n\n- [ ] Alpha checklist\n\n@task({})\n\nAlpha two",
        task_id
    );
    assert_eq!(doc.body, expected);
    assert!(ws.task(task_id).expect("task").is_some());
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn document_replace_and_replace_all_undo_in_one_step_on_macos_and_windows() -> Result<(), String> {
    verify_replace_flow_for_os(nsh_core::platform::Os::MacOs, "cmd+alt+f")?;
    verify_replace_flow_for_os(nsh_core::platform::Os::Windows, "ctrl+h")?;
    Ok(())
}
