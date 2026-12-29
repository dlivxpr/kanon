//! Headless integration tests for virtualized `list()` collections (#40):
//! verifies large-dataset virtualization (off-screen items unmounted until
//! scrolled), zero stale cell recycling or transient edit-state leakage across
//! recycled rows, and persisted mutations surviving workspace reopen.

use std::path::PathBuf;
use std::time::Duration;

use nsh_app_kanon::AppProps;
use nsh_app_kanon::domain::{
    FixedClock, LocalDate, LocalDateTime, NewTask, TaskPatch, TaskStatus, Workspace,
};
use nsh_core::Checked;
use nsh_engine::{EngineConfig, Point, Points, Root, Size};
use nsh_testing::Headless;

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-vlist-{name}-{}-{}.sqlite3",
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
    let path = path.to_string_lossy().into_owned();
    let now = now.to_owned();
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        ..EngineConfig::new(Root::new::<nsh_app_kanon::App>(move || AppProps {
            workspace_path: Some(path.clone()).into(),
            fixed_now: Some(now.clone()).into(),
        }))
    })
    .expect("start the app")
}

fn seed<T>(
    path: &std::path::Path,
    now: &str,
    setup: impl FnOnce(&mut Workspace) -> T,
) -> T {
    let clock = FixedClock::at(LocalDateTime::parse(now).expect("valid fixed datetime"));
    let mut ws = Workspace::open(path, clock).expect("seed workspace");
    let value = setup(&mut ws);
    drop(ws);
    value
}

fn date(text: &str) -> LocalDate {
    LocalDate::parse(text).unwrap()
}

fn fast_scroll(app: &mut Headless, selector: &str, dy: f32) -> Result<(), String> {
    app.wheel(selector, Point::new(Points::ZERO, Points(dy)))
}

fn circle_checked(app: &Headless, label: &str) -> bool {
    matches!(
        app.screen()
            .accessibility_state(label)
            .expect("the circle's state")
            .checked,
        Some(Checked::True)
    )
}

#[test]
fn today_list_virtualizes_large_dataset_recycles_cleanly_and_persists_toggle() -> Result<(), String>
{
    let path = temp_db("today");
    let now = "2026-11-20 09:00";
    let today = date("2026-11-20");
    let task_ids = seed(&path, now, |ws| {
        (1..=80)
            .map(|i| {
                ws.create_task(&NewTask {
                    title: format!("今日事项 {i:03}"),
                    scheduled_date: Some(today),
                    ..Default::default()
                })
                .expect("seed today task")
                .task
                .id
            })
            .collect::<Vec<_>>()
    });
    let target_id = task_ids[74]; // 今日事项 075 (well off-screen initially)

    let mut app = start(&path, now);
    app.wait_for("id:today-task-list >> text:今日事项 001")?;
    let mounted_initial = app
        .screen()
        .count("id:today-task-list >> label:/^完成 今日事项 /")?;
    assert!(
        mounted_initial < 80,
        "virtualized list must mount only near-viewport cells, got {mounted_initial}"
    );
    assert!(
        !app.screen()
            .matches("id:today-task-list >> text:今日事项 075")?,
        "off-screen item 075 must not be mounted before scrolling"
    );

    // Scroll far down the list so cells recycle to later items.
    fast_scroll(&mut app, "id:today-task-list", 3200.0)?;
    app.wait_for("id:today-task-list >> text:今日事项 075")?;
    let mounted_after = app
        .screen()
        .count("id:today-task-list >> label:/^完成 今日事项 /")?;
    assert!(
        mounted_after < 80,
        "recycled cell pool must remain bounded, got {mounted_after}"
    );
    assert!(
        !app.screen()
            .matches("id:today-task-list >> text:今日事项 020")?,
        "scrolled-past item 020 must recycle away to later items"
    );

    // Toggle item 075 and verify only item 075's circle is checked.
    app.press("id:today-task-list >> label:完成 今日事项 075")?;
    assert!(circle_checked(
        &app,
        "id:today-task-list >> label:完成 今日事项 075"
    ));
    assert!(!circle_checked(
        &app,
        "id:today-task-list >> label:完成 今日事项 074"
    ));

    // Scroll back to top: recycled cells must not leak checked state onto item 001.
    fast_scroll(&mut app, "id:today-task-list", -3500.0)?;
    app.wait_for("id:today-task-list >> text:今日事项 001")?;
    assert!(
        !circle_checked(&app, "id:today-task-list >> label:完成 今日事项 001"),
        "recycled cell must not retain checked state on item 001"
    );
    drop(app);

    // Reopen workspace and verify persistence.
    seed(&path, now, |ws| {
        let task = ws.task(target_id).unwrap().unwrap();
        assert_eq!(task.task.status, TaskStatus::Done);
        let first = ws.task(task_ids[0]).unwrap().unwrap();
        assert_eq!(first.task.status, TaskStatus::Todo);
    });
    let mut app = start(&path, now);
    app.wait_for("id:today-task-list >> text:今日事项 001")?;
    fast_scroll(&mut app, "id:today-task-list", 3200.0)?;
    app.wait_for("id:today-task-list >> text:今日事项 075")?;
    assert!(circle_checked(
        &app,
        "id:today-task-list >> label:完成 今日事项 075"
    ));
    let _ = Duration::from_secs(1);
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn tasks_grouped_list_virtualizes_flattened_rows_and_persists_toggle() -> Result<(), String> {
    let path = temp_db("tasks");
    let now = "2026-11-20 09:00";
    let yesterday = date("2026-11-19");
    let today = date("2026-11-20");
    let inbox_ids = seed(&path, now, |ws| {
        for i in 1..=5 {
            ws.create_task(&NewTask {
                title: format!("待办逾期 {i:02}"),
                due_date: Some(yesterday),
                ..Default::default()
            })
            .expect("seed overdue");
            ws.create_task(&NewTask {
                title: format!("待办今天 {i:02}"),
                scheduled_date: Some(today),
                ..Default::default()
            })
            .expect("seed today");
        }
        let ids = (1..=65)
            .map(|i| {
                ws.create_task(&NewTask {
                    title: format!("待办收件箱 {i:03}"),
                    ..Default::default()
                })
                .expect("seed inbox")
                .task
                .id
            })
            .collect::<Vec<_>>();
        for i in 1..=5 {
            let done = ws
                .create_task(&NewTask {
                    title: format!("待办完成 {i:02}"),
                    ..Default::default()
                })
                .expect("seed done");
            ws.update_task(
                done.task.id,
                &TaskPatch {
                    status: Some(TaskStatus::Done),
                    ..Default::default()
                },
            )
            .expect("mark done");
        }
        ids
    });
    let target_id = inbox_ids[64]; // 待办收件箱 065

    let mut app = start(&path, now);
    app.wait_for("今天")?;
    app.press("切换上下文面板")?;
    app.press("id:nav-待办")?;
    app.wait_for("id:tasks-list >> text:待办逾期 01")?;

    let mounted_initial = app.screen().count("id:tasks-list >> label:/^完成 待办/")?;
    assert!(
        mounted_initial < 80,
        "tasks list must mount only near-viewport rows, got {mounted_initial}"
    );
    assert!(
        !app.screen()
            .matches("id:tasks-list >> text:待办收件箱 065")?,
        "off-screen task 065 must not be mounted initially"
    );

    fast_scroll(&mut app, "id:tasks-list", 3000.0)?;
    app.wait_for("id:tasks-list >> text:待办收件箱 065")?;
    app.wait_for("id:tasks-list >> text:已完成")?;
    assert!(
        !app.screen()
            .matches("id:tasks-list >> text:待办收件箱 015")?,
        "scrolled-past item 015 must recycle away"
    );

    // Toggle 待办收件箱 065: moves from 收件箱 to 已完成 cleanly.
    app.press("id:tasks-list >> label:完成 待办收件箱 065")?;
    app.wait_for("id:tasks-list >> text:待办收件箱 065")?;
    assert!(circle_checked(
        &app,
        "id:tasks-list >> label:完成 待办收件箱 065"
    ));

    // Scroll back to top: recycled cell must not leak checked state onto 待办逾期 01.
    fast_scroll(&mut app, "id:tasks-list", -3200.0)?;
    app.wait_for("id:tasks-list >> text:待办逾期 01")?;
    assert!(!circle_checked(
        &app,
        "id:tasks-list >> label:完成 待办逾期 01"
    ));
    drop(app);

    seed(&path, now, |ws| {
        assert_eq!(ws.task(target_id).unwrap().unwrap().task.status, TaskStatus::Done);
    });
    let mut app = start(&path, now);
    app.wait_for("今天")?;
    app.press("id:nav-待办")?;
    fast_scroll(&mut app, "id:tasks-list", 3000.0)?;
    app.wait_for("id:tasks-list >> text:待办收件箱 065")?;
    assert!(circle_checked(
        &app,
        "id:tasks-list >> label:完成 待办收件箱 065"
    ));
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn upcoming_stream_virtualizes_day_headers_and_task_rows_and_persists_toggle() -> Result<(), String>
{
    let path = temp_db("upcoming");
    let now = "2026-11-20 09:00";
    let today = date("2026-11-20");
    let task_ids = seed(&path, now, |ws| {
        (1..=70)
            .map(|i| {
                let day_offset = ((i - 1) / 3) as i64 + 1; // 24 future days
                ws.create_task(&NewTask {
                    title: format!("即将到来任务 {i:03}"),
                    scheduled_date: Some(today.add_days(day_offset)),
                    ..Default::default()
                })
                .expect("seed upcoming task")
                .task
                .id
            })
            .collect::<Vec<_>>()
    });
    let target_id = task_ids[64]; // 即将到来任务 065

    let mut app = start(&path, now);
    app.wait_for("今天")?;
    app.press("切换上下文面板")?;
    app.press("id:nav-即将到来")?;
    app.wait_for("id:upcoming-list >> text:即将到来任务 001")?;

    let mounted_initial = app
        .screen()
        .count("id:upcoming-list >> label:/^完成 即将到来任务 /")?;
    assert!(
        mounted_initial < 70,
        "upcoming stream must mount only near-viewport rows, got {mounted_initial}"
    );
    assert!(
        !app.screen()
            .matches("id:upcoming-list >> text:即将到来任务 065")?,
        "off-screen task 065 must not be mounted before scrolling"
    );

    fast_scroll(&mut app, "id:upcoming-list", 3400.0)?;
    app.wait_for("id:upcoming-list >> text:即将到来任务 065")?;
    assert!(
        !app.screen()
            .matches("id:upcoming-list >> text:即将到来任务 015")?,
        "scrolled-past task 015 must recycle away"
    );

    app.press("id:upcoming-list >> label:完成 即将到来任务 065")?;
    assert!(circle_checked(
        &app,
        "id:upcoming-list >> label:完成 即将到来任务 065"
    ));

    fast_scroll(&mut app, "id:upcoming-list", -3600.0)?;
    app.wait_for("id:upcoming-list >> text:即将到来任务 001")?;
    assert!(!circle_checked(
        &app,
        "id:upcoming-list >> label:完成 即将到来任务 001"
    ));
    drop(app);

    seed(&path, now, |ws| {
        assert_eq!(ws.task(target_id).unwrap().unwrap().task.status, TaskStatus::Done);
    });
    let mut app = start(&path, now);
    app.wait_for("今天")?;
    app.press("id:nav-即将到来")?;
    fast_scroll(&mut app, "id:upcoming-list", 3400.0)?;
    app.wait_for("id:upcoming-list >> text:即将到来任务 065")?;
    assert!(circle_checked(
        &app,
        "id:upcoming-list >> label:完成 即将到来任务 065"
    ));
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn quick_notes_stream_and_grid_virtualize_and_persist_mutations() -> Result<(), String> {
    let path = temp_db("quick-notes");
    let now = "2026-11-20 09:00";
    let note_ids = seed(&path, now, |ws| {
        (1..=60)
            .map(|i| {
                ws.create_quick_note(&format!("小记条目 {i:03}\n- [ ] 待办行 {i:03}"))
                    .expect("seed quick note")
                    .id
            })
            .collect::<Vec<_>>()
    });
    let bottom_id = note_ids[1]; // 小记条目 002 (at the bottom initially)
    let top_id = note_ids[59]; // 小记条目 060 (at the top initially)

    let mut app = start(&path, now);
    app.wait_for("今天")?;
    app.press("切换上下文面板")?;
    app.press("id:nav-小记")?;
    app.wait_for("id:quick-notes-list >> text:小记条目 060")?;

    let mounted_stream = app.screen().count("id:quick-notes-list >> label:/^小记操作 /")?;
    assert!(
        mounted_stream < 60,
        "quick notes stream must mount only near-viewport cells, got {mounted_stream}"
    );
    assert!(
        !app.screen()
            .matches("id:quick-notes-list >> text:小记条目 002")?,
        "off-screen note 002 must not be mounted before scrolling"
    );

    // Scroll down the stream to reach note 002.
    fast_scroll(&mut app, "id:quick-notes-list >> text:小记条目 060", 6500.0)?;
    app.wait_for("id:quick-notes-list >> text:小记条目 002")?;
    assert!(
        !app.screen()
            .matches("id:quick-notes-list >> text:小记条目 040")?,
        "scrolled-past note 040 must recycle away"
    );

    // Toggle checklist item on scrolled note 002.
    app.press("id:quick-notes-list >> label:待办行 002")?;
    assert!(circle_checked(&app, "id:quick-notes-list >> label:待办行 002"));

    // Scroll back up to top and switch to 2-column grid layout.
    fast_scroll(&mut app, "id:quick-notes-list >> text:小记条目 008", -7000.0)?;
    app.wait_for("id:quick-notes-list >> text:小记条目 060")?;
    assert!(!circle_checked(&app, "id:quick-notes-list >> label:待办行 060"));

    app.press("label:网格")?;
    app.wait_for("id:quick-notes-list >> text:小记条目 059")?;
    let mounted_grid = app.screen().count("id:quick-notes-list >> label:/^小记操作 /")?;
    assert!(
        mounted_grid < 60,
        "quick notes 2-col grid must also virtualize, got {mounted_grid}"
    );

    // Scroll down in grid layout, reach note 002, and pin it so it jumps to top.
    fast_scroll(&mut app, "id:quick-notes-list >> text:小记条目 059", 4000.0)?;
    app.wait_for("id:quick-notes-list >> text:小记条目 002")?;
    app.press(&format!("id:quick-notes-list >> label:小记操作 {bottom_id}"))?;
    app.wait_for("置顶")?;
    app.press("置顶")?;

    // Scroll back to top: pinned note 002 is now at the top with its checked line intact.
    fast_scroll(&mut app, "id:quick-notes-list >> text:小记条目 008", -3500.0)?;
    app.wait_for("id:quick-notes-list >> text:小记条目 002")?;
    assert!(circle_checked(&app, "id:quick-notes-list >> label:待办行 002"));
    drop(app);

    // Reopen workspace and verify persisted pin + checklist toggle.
    seed(&path, now, |ws| {
        let all = ws.quick_notes().unwrap();
        let bottom = all.iter().find(|n| n.id == bottom_id).unwrap();
        assert!(bottom.pinned);
        assert!(bottom.content.contains("- [x] 待办行 002"));
        let top = all.iter().find(|n| n.id == top_id).unwrap();
        assert!(!top.pinned);
        assert!(top.content.contains("- [ ] 待办行 060"));
    });
    let mut app = start(&path, now);
    app.wait_for("今天")?;
    app.press("id:nav-小记")?;
    app.wait_for("id:quick-notes-list >> text:小记条目 002")?;
    assert!(circle_checked(&app, "id:quick-notes-list >> label:待办行 002"));
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn project_milestones_and_tasks_virtualize_with_externalized_edit_state() -> Result<(), String> {
    let path = temp_db("project");
    let now = "2026-11-20 09:00";
    let (milestone_ids, task_ids) = seed(&path, now, |ws| {
        let project = ws
            .create_project("虚拟化项目", "#547093", "🚀", None, None)
            .expect("seed project");
        let m_ids = (1..=75)
            .map(|i| {
                ws.create_milestone(project.id, &format!("里程碑 {i:03}"), None)
                    .expect("seed milestone")
                    .id
            })
            .collect::<Vec<_>>();
        let t_ids = (1..=55)
            .map(|i| {
                let id = ws
                    .create_task(&NewTask {
                        title: format!("项目任务 {i:03}"),
                        project_id: Some(project.id),
                        ..Default::default()
                    })
                    .expect("seed project task")
                    .task
                    .id;
                if i == 1 {
                    ws.update_task(
                        id,
                        &TaskPatch {
                            milestone_id: Some(Some(m_ids[0])),
                            ..Default::default()
                        },
                    )
                    .expect("assign milestone");
                }
                id
            })
            .collect::<Vec<_>>();
        (m_ids, t_ids)
    });
    let edited_milestone_id = milestone_ids[9]; // 里程碑 010
    let target_task_id = task_ids[49]; // 项目任务 050

    let mut app = start(&path, now);
    app.wait_for("今天")?;
    app.press("切换上下文面板")?;
    app.press("id:sidebar-project")?;
    app.wait_for("id:project-view")?;
    app.wait_for("id:project-milestones-list >> text:里程碑 001")?;

    let mounted_milestones = app
        .screen()
        .count("id:project-milestones-list >> label:/^编辑里程碑 /")?;
    assert!(
        mounted_milestones < 75,
        "milestones list must mount only near-viewport cells, got {mounted_milestones}"
    );
    assert!(
        !app.screen()
            .matches("id:project-milestones-list >> text:里程碑 070")?,
        "off-screen milestone 070 must not be mounted before scrolling"
    );

    // Begin editing Milestone 010 without saving, move focus to the external
    // add input so the list isn't pinning the focused cell, then scroll off-screen.
    app.press("id:project-milestones-list >> label:编辑里程碑 里程碑 010")?;
    app.wait_for("id:milestone-save")?;
    app.clear("label:里程碑名称")?;
    app.type_text("label:里程碑名称", "未保存草稿")?;
    app.type_text("label:里程碑名称，回车添加", "x")?;
    app.clear("label:里程碑名称，回车添加")?;

    fast_scroll(&mut app, "id:project-milestones-list >> text:里程碑 001", 2600.0)?;
    app.wait_for("id:project-milestones-list >> text:里程碑 070")?;
    assert!(
        !app.screen().matches("id:milestone-save")?,
        "recycled milestone cell must not leak open edit form to off-screen row"
    );
    assert!(
        !app.screen()
            .matches("id:project-milestones-list >> text:里程碑 010")?,
        "scrolled-past milestone 010 must recycle away"
    );

    // Scroll back up: Milestone 010 retains its unsaved draft and saves cleanly.
    fast_scroll(&mut app, "id:project-milestones-list >> text:里程碑 055", -2800.0)?;
    app.wait_for("id:milestone-save")?;
    assert_eq!(
        app.screen().input_text("label:里程碑名称")?,
        Some("未保存草稿")
    );
    app.press("id:milestone-save")?;
    app.wait_for("id:project-milestones-list >> text:未保存草稿")?;

    // Switch to Project Tasks tab.
    app.press("任务列表")?;
    app.wait_for("id:project-task-list >> text:项目任务 001")?;
    let mounted_tasks = app
        .screen()
        .count("id:project-task-list >> label:/^完成 项目任务 /")?;
    assert!(
        mounted_tasks < 55,
        "project tasks list must mount only near-viewport cells, got {mounted_tasks}"
    );
    assert!(
        !app.screen()
            .matches("id:project-task-list >> text:项目任务 050")?,
        "off-screen project task 050 must not be mounted before scrolling"
    );

    fast_scroll(&mut app, "id:project-task-list", 2400.0)?;
    app.wait_for("id:project-task-list >> text:项目任务 050")?;
    assert!(
        !app.screen()
            .matches("id:project-task-list >> text:项目任务 012")?,
        "scrolled-past project task 012 must recycle away"
    );

    app.press("id:project-task-list >> label:完成 项目任务 050")?;
    assert!(circle_checked(
        &app,
        "id:project-task-list >> label:完成 项目任务 050"
    ));

    fast_scroll(&mut app, "id:project-task-list", -2600.0)?;
    app.wait_for("id:project-task-list >> text:项目任务 001")?;
    assert!(!circle_checked(
        &app,
        "id:project-task-list >> label:完成 项目任务 001"
    ));
    drop(app);

    // Reopen workspace and verify persisted milestone rename and task toggle.
    seed(&path, now, |ws| {
        let project_id = ws.projects().unwrap()[0].id;
        let milestone = ws
            .milestones(project_id)
            .unwrap()
            .into_iter()
            .find(|m| m.id == edited_milestone_id)
            .unwrap();
        assert_eq!(milestone.title, "未保存草稿");
        assert_eq!(
            ws.task(target_task_id).unwrap().unwrap().task.status,
            TaskStatus::Done
        );
    });
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn context_overview_list_virtualizes_and_persists_toggle() -> Result<(), String> {
    let path = temp_db("ctx-overview");
    let now = "2026-11-20 09:00";
    let task_ids = seed(&path, now, |ws| {
        (1..=85)
            .map(|i| {
                ws.create_task(&NewTask {
                    title: format!("速览待办 {i:03}"),
                    ..Default::default()
                })
                .expect("seed inbox task")
                .task
                .id
            })
            .collect::<Vec<_>>()
    });
    let target_id = task_ids[79]; // 速览待办 080

    let mut app = start(&path, now);
    app.wait_for("id:context-overview-list >> text:速览待办 001")?;

    let mounted_initial = app
        .screen()
        .count("id:context-overview-list >> label:/^完成 速览待办 /")?;
    assert!(
        mounted_initial < 85,
        "context overview list must mount only near-viewport rows, got {mounted_initial}"
    );
    assert!(
        !app.screen()
            .matches("id:context-overview-list >> text:速览待办 080")?,
        "off-screen overview task 080 must not be mounted before scrolling"
    );

    fast_scroll(&mut app, "id:context-overview-list >> text:速览待办 001", 2600.0)?;
    app.wait_for("id:context-overview-list >> text:速览待办 080")?;
    assert!(
        !app.screen()
            .matches("id:context-overview-list >> text:速览待办 015")?,
        "scrolled-past overview task 015 must recycle away"
    );

    app.press("id:context-overview-list >> label:完成 速览待办 080")?;
    // Toggling Done removes it from Inbox in Overview; scroll back to top and check 001.
    fast_scroll(&mut app, "id:context-overview-list >> text:速览待办 079", -2800.0)?;
    app.wait_for("id:context-overview-list >> text:速览待办 001")?;
    assert!(!circle_checked(
        &app,
        "id:context-overview-list >> label:完成 速览待办 001"
    ));
    drop(app);

    seed(&path, now, |ws| {
        assert_eq!(ws.task(target_id).unwrap().unwrap().task.status, TaskStatus::Done);
        assert_eq!(ws.task(task_ids[0]).unwrap().unwrap().task.status, TaskStatus::Todo);
    });
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn context_links_and_backlinks_virtualize_and_persist_toggle() -> Result<(), String> {
    use nsh_app_kanon::domain::{mention_marker, task_card_marker};
    let path = temp_db("ctx-links");
    let now = "2026-11-20 09:00";
    let target_task_id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("资料").expect("kb");
        let target_doc = ws
            .create_document(book.id, None, "核心文档")
            .expect("target doc");
        let mut body = String::new();
        let mut target_id = 0;
        for i in 1..=50 {
            let task = ws
                .create_task(&NewTask {
                    title: format!("卡片任务 {i:03}"),
                    ..Default::default()
                })
                .expect("seed card task");
            if i == 48 {
                target_id = task.task.id;
            }
            body.push_str(&task_card_marker(task.task.id));
            body.push('\n');
        }
        ws.update_document_body_and_references(target_doc.id, "核心文档", &body, None)
            .expect("index task cards");

        for i in 1..=50 {
            let title = format!("引用文档 {i:03}");
            let src = ws
                .create_document(book.id, None, &title)
                .expect("seed source doc");
            let src_body = mention_marker("document", &target_doc.id.to_string(), "核心文档");
            ws.update_document_body_and_references(src.id, &title, &src_body, None)
                .expect("index backlink");
        }
        target_id
    });

    let mut app = start(&path, now);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press("打开知识库 资料")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:核心文档")?;
    app.press("label:关联与反链")?;
    app.wait_for("id:context-linked-tasks-list >> text:卡片任务 001")?;

    let mounted_cards = app
        .screen()
        .count("id:context-linked-tasks-list >> label:/^完成关联任务 卡片任务 /")?;
    assert!(
        mounted_cards < 50,
        "linked tasks list must mount only near-viewport rows, got {mounted_cards}"
    );
    assert!(
        !app.screen()
            .matches("id:context-linked-tasks-list >> text:卡片任务 048")?,
        "off-screen linked task 048 must not be mounted before scrolling"
    );
    let mounted_backlinks_before = app
        .screen()
        .count("id:context-backlinks-list >> label:/^打开文档 引用文档 /")?;
    assert!(
        mounted_backlinks_before < 50,
        "backlinks list must mount only near-viewport rows, got {mounted_backlinks_before}"
    );

    // Scroll down to linked task 048 and toggle it.
    fast_scroll(&mut app, "id:context-links-scroll", 1400.0)?;
    app.wait_for("id:context-linked-tasks-list >> text:卡片任务 048")?;
    app.press("id:context-linked-tasks-list >> label:完成关联任务 卡片任务 048")?;
    assert!(circle_checked(
        &app,
        "id:context-linked-tasks-list >> label:完成关联任务 卡片任务 048"
    ));

    // Scroll further down into the backlinks list and open an off-screen backlink.
    fast_scroll(&mut app, "id:context-links-scroll", 1800.0)?;
    app.wait_for("id:context-backlinks-list >> label:打开文档 引用文档 050")?;
    app.press("id:context-backlinks-list >> label:打开文档 引用文档 050")?;
    app.wait_for("核心文档")?;
    drop(app);

    seed(&path, now, |ws| {
        assert_eq!(
            ws.task(target_task_id).unwrap().unwrap().task.status,
            TaskStatus::Done
        );
    });
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn favorites_list_virtualizes_filters_and_unfavorites_without_stale_cells() -> Result<(), String> {
    let path = temp_db("favorites");
    let now = "2026-11-20 09:00";
    let (target_doc_id, kept_book_id, project_id) = seed(&path, now, |ws| {
        let mut kept_book = 0;
        for i in 1..=30 {
            let book = ws
                .create_knowledge_base(&format!("收藏书目 {i:03}"))
                .expect("seed book");
            ws.set_knowledge_base_favorite(book.id, true)
                .expect("fav book");
            if i == 1 {
                kept_book = book.id;
            }
        }
        let doc_book = ws.create_knowledge_base("文档所属库").expect("doc book");
        let mut target_doc = 0;
        for i in 1..=50 {
            let doc = ws
                .create_document(doc_book.id, None, &format!("收藏文档 {i:03}"))
                .expect("seed doc");
            ws.set_document_favorite(doc.id, true).expect("fav doc");
            if i == 45 {
                target_doc = doc.id;
            }
        }
        let project = ws
            .create_project("收藏项目样本", "#547093", "", None, None)
            .expect("seed project");
        (target_doc, kept_book, project.id)
    });

    let mut app = start(&path, now);
    // Favorite the project through the public UI control.
    app.wait_for("id:sidebar-project")?;
    app.press("id:sidebar-project")?;
    app.press("label:收藏项目")?;
    assert!(app.screen().selected("label:收藏项目")?);

    app.wait_for("id:nav-收藏")?;
    app.press("id:nav-收藏")?;
    app.wait_for("id:favorites-list >> label:收藏 收藏书目 001")?;

    let mounted_initial = app
        .screen()
        .count("id:favorites-list >> label:/^取消收藏 /")?;
    assert!(
        mounted_initial < 81,
        "virtualized favorites list must mount only near-viewport cells, got {mounted_initial}"
    );
    assert!(
        !app.screen()
            .matches("id:favorites-list >> label:收藏 收藏文档 045（文档所属库）")?,
        "off-screen favorite document 045 must not be mounted before scrolling"
    );

    // Scroll far down the list so cells recycle to favorited documents.
    fast_scroll(&mut app, "id:favorites-list", 3200.0)?;
    app.wait_for("id:favorites-list >> label:收藏 收藏文档 045（文档所属库）")?;
    let mounted_after = app
        .screen()
        .count("id:favorites-list >> label:/^取消收藏 /")?;
    assert!(
        mounted_after < 81,
        "recycled favorites cell pool must remain bounded, got {mounted_after}"
    );
    assert!(
        !app.screen()
            .matches("id:favorites-list >> label:收藏 收藏书目 010")?,
        "scrolled-past favorite book 010 must recycle away"
    );

    // Unstar the scrolled-in document; it disappears immediately.
    app.press("id:favorites-list >> label:取消收藏 收藏文档 045")?;
    app.wait_for_gone(
        "id:favorites-list >> label:收藏 收藏文档 045（文档所属库）",
        Duration::from_secs(2),
    )?;

    // Live type filtering narrows the list to projects, documents, then back to all.
    app.press("label:筛选收藏：项目")?;
    app.wait_for("id:favorites-list >> label:收藏 收藏项目样本")?;
    assert!(
        !app.screen()
            .matches("id:favorites-list >> label:/^收藏 收藏文档 /")?,
        "document favorites must be filtered out under 项目"
    );
    app.press("label:筛选收藏：文档")?;
    app.wait_for("id:favorites-list >> label:收藏 收藏文档 001（文档所属库）")?;
    assert!(
        !app.screen()
            .matches("id:favorites-list >> label:收藏 收藏项目样本")?,
        "project favorites must be filtered out under 文档"
    );
    app.press("label:筛选收藏：知识库")?;
    app.wait_for("id:favorites-list >> label:收藏 收藏书目 001")?;
    assert!(
        !app.screen()
            .matches("id:favorites-list >> label:/^收藏 收藏文档 /")?,
        "document favorites must be filtered out under 知识库"
    );
    app.press("label:筛选收藏：全部")?;
    app.wait_for("id:favorites-list >> label:收藏 收藏书目 001")?;
    drop(app);

    // Verify persistence across workspace reopen.
    seed(&path, now, |ws| {
        let favs = ws.favorites().expect("favorites");
        assert!(
            !favs.iter().any(|entry| entry.id == target_doc_id
                && entry.kind == nsh_app_kanon::domain::FavoriteKind::Document),
            "unstarred document must stay removed after reopen"
        );
        assert!(
            favs.iter().any(|entry| entry.id == kept_book_id
                && entry.kind == nsh_app_kanon::domain::FavoriteKind::Book),
            "untouched favorite book must remain persisted"
        );
        assert!(
            favs.iter().any(|entry| entry.id == project_id
                && entry.kind == nsh_app_kanon::domain::FavoriteKind::Project),
            "favorited project must remain persisted"
        );
    });
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn tags_related_list_virtualizes_filters_and_updates_on_mutation() -> Result<(), String> {
    let path = temp_db("tags");
    let now = "2026-11-20 09:00";
    let (target_task_id, tag_id) = seed(&path, now, |ws| {
        let batch_tag = ws.ensure_tag("批量").expect("seed tag");
        let other_tag = ws.ensure_tag("其他").expect("seed other tag");
        let mut target_task = 0;
        for i in 1..=40 {
            let task = ws
                .create_task(&NewTask {
                    title: format!("批量任务 {i:03}"),
                    ..Default::default()
                })
                .expect("seed task");
            ws.attach_tag(task.task.id, batch_tag.id)
                .expect("attach tag");
            if i == 1 {
                target_task = task.task.id;
            }
        }
        let other_task = ws
            .create_task(&NewTask {
                title: "其他专属任务".to_owned(),
                ..Default::default()
            })
            .expect("seed other task");
        ws.attach_tag(other_task.task.id, other_tag.id)
            .expect("attach other tag");

        let book = ws.create_knowledge_base("标签书目").expect("book");
        for i in 1..=15 {
            let source = ws
                .publish_quick_note(&format!("批量文档 {i:03}"), &["批量".to_owned()])
                .expect("seed doc source");
            ws.convert_quick_note_to_document(source.id, book.id)
                .expect("convert doc");
        }
        for i in 1..=25 {
            ws.publish_quick_note(&format!("批量小记 {i:03}"), &["批量".to_owned()])
                .expect("seed note");
        }
        (target_task, batch_tag.id)
    });

    let mut app = start(&path, now);
    app.wait_for("id:nav-标签")?;
    app.press("id:nav-标签")?;
    app.wait_for("label:查看标签 批量")?;
    app.press("label:查看标签 批量")?;
    app.wait_for("id:tag-related-list >> label:打开 批量任务 001")?;

    let mounted_initial = app
        .screen()
        .count("id:tag-related-list >> label:/^打开 批量/")?;
    assert!(
        mounted_initial < 95,
        "virtualized tags list must mount only near-viewport cells, got {mounted_initial}"
    );
    assert!(
        !app.screen()
            .matches("id:tag-related-list >> label:打开 批量小记 001")?,
        "off-screen tagged quick note 001 must not be mounted before scrolling"
    );

    // Scroll down to the tagged quick notes at the bottom of the list.
    fast_scroll(&mut app, "id:tag-related-list", 3600.0)?;
    app.wait_for("id:tag-related-list >> label:打开 批量小记 001")?;
    let mounted_after = app
        .screen()
        .count("id:tag-related-list >> label:/^打开 批量/")?;
    assert!(
        mounted_after < 95,
        "recycled tags cell pool must remain bounded, got {mounted_after}"
    );
    assert!(
        !app.screen()
            .matches("id:tag-related-list >> label:打开 批量任务 015")?,
        "scrolled-past tagged task 015 must recycle away"
    );

    // Live filtering between tags switches the virtualized list cleanly.
    app.press("label:查看标签 其他")?;
    app.wait_for("id:tag-related-list >> label:打开 其他专属任务")?;
    assert!(
        !app.screen()
            .matches("id:tag-related-list >> label:/^打开 批量/")?,
        "批量 items must be filtered out when 其他 is selected"
    );
    app.press("label:查看标签 批量")?;
    app.wait_for("id:tag-related-list >> label:打开 批量任务 001")?;

    // Open a tagged task, rename it in Task Detail, and verify live list update.
    app.press("id:tag-related-list >> label:打开 批量任务 001")?;
    app.wait_for("任务详情")?;
    app.clear("label:任务标题")?;
    app.type_text("label:任务标题", "批量任务已改名")?;
    app.wait_for("id:tag-related-list >> label:打开 批量任务已改名")?;
    app.wait_for_gone(
        "id:tag-related-list >> label:打开 批量任务 001",
        Duration::from_secs(2),
    )?;
    drop(app);

    // Verify mutation persisted across workspace reopen.
    seed(&path, now, |ws| {
        let updated = ws.task(target_task_id).unwrap().unwrap();
        assert_eq!(updated.task.title, "批量任务已改名");
        let tasks = ws.tasks_for_tag(tag_id).unwrap();
        assert!(tasks.iter().any(|a| a.task.id == target_task_id));
    });
    let _ = std::fs::remove_file(path);
    Ok(())
}
