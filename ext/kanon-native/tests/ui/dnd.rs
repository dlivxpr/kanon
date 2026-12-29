//! Headless integration tests for native NSH view-to-view drag and drop (#45):
//! work tab reordering, Knowledge Base Catalog Node sibling insert & reparenting
//! (including cycle rejection, virtualized auto-scroll, and Escape cancel), and
//! Project kanban cross-column dragging with SQLite persistence.

use std::path::PathBuf;
use std::time::Duration;

use kanon_native::AppProps;
use kanon_native::domain::{FixedClock, LocalDateTime, NewTask, TaskStatus, Workspace};
use nsh_engine::{EngineConfig, Point, Points, Root, Size};
use nsh_testing::Headless;

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-dnd-{name}-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

fn start_desktop(path: &std::path::Path, now: &str, width: f32) -> Headless {
    let path = path.to_string_lossy().into_owned();
    let now = now.to_owned();
    let mut config = EngineConfig::new(Root::new::<kanon_native::LegacyApp>(move || AppProps {
        workspace_path: Some(path.clone()).into(),
        fixed_now: Some(now.clone()).into(),
    }));
    config.viewport = Size::new(Points(width), Points(800.0));
    config.environment.os = nsh_core::platform::Os::MacOs;
    Headless::start(config).expect("start desktop app")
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

fn tab_labels(app: &mut Headless) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..10 {
        let sel = format!("id:tab-strip >> label:/^标签页 / >> nth={i}");
        if !matches!(app.screen().matches(&sel), Ok(true)) {
            break;
        }
        if let Ok(Some(node)) = app.screen().accessibility(Some(&sel))
            && let Some(label) = node.label
        {
            out.push(label);
        }
    }
    out
}

#[test]
fn tab_reorder_native_dnd_shows_preview_and_bars_and_cancels_on_escape() -> Result<(), String> {
    let path = temp_db("tab-reorder");
    let now = "2026-11-20 09:00";
    seed(&path, now, |_| {});
    let mut app = start_desktop(&path, now, 1280.0);
    app.wait_for("今天")?;

    // Open two more tabs so we have [今天, 待办, 日历], with 日历 active.
    app.press("label:新建标签页")?;
    app.press("id:nav-待办")?;
    app.wait_for("id:tab-chip-2 >> label:标签页 待办")?;
    app.press("label:新建标签页")?;
    app.press("id:nav-日历")?;
    app.wait_for("id:tab-chip-3 >> label:标签页 日历")?;
    assert_eq!(
        tab_labels(&mut app),
        vec!["标签页 今天", "标签页 待办", "标签页 日历"]
    );

    // Drag tab 1 right onto tab 2 and hold: check dimmed source, preview capsule, and 2pt bar.
    let c1 = app
        .screen()
        .layout("id:tab-chip-1")?
        .ok_or("tab-chip-1 layout")?
        .bounds;
    let c2 = app
        .screen()
        .layout("id:tab-chip-2")?
        .ok_or("tab-chip-2 layout")?
        .bounds;
    let to_c2_right = Point::new(
        Points((c2.origin.x.0 + c2.size.width.0 * 0.75) - (c1.origin.x.0 + c1.size.width.0 * 0.5)),
        Points(0.0),
    );
    app.drag_and_hold(
        "id:tab-chip-1 >> label:标签页 今天",
        to_c2_right,
        Default::default(),
    )?;

    let style = app
        .screen()
        .view_style("id:tab-chip-1")?
        .ok_or("tab-chip-1 style")?;
    assert!(
        (style.opacity - 0.4).abs() < 0.05,
        "dragged tab should dim to 0.4 opacity, got {}",
        style.opacity
    );
    app.wait_for("id:drag-preview-capsule >> text:今天")?;
    app.wait_for("id:tab-chip-2 >> id:tab-drop-after")?;

    // Escape cancels without mutating tab order and clears preview/dimming/bar.
    app.press_key("escape")?;
    app.wait_for_gone("id:drag-preview-capsule", Duration::from_secs(1))?;
    app.wait_for_gone("id:tab-drop-after", Duration::from_secs(1))?;
    let restored = app
        .screen()
        .view_style("id:tab-chip-1")?
        .ok_or("tab-chip-1 style after escape")?;
    assert!(
        (restored.opacity - 1.0).abs() < 0.05,
        "opacity should restore to 1.0 after Escape, got {}",
        restored.opacity
    );
    app.drop_held()?;
    assert_eq!(
        tab_labels(&mut app),
        vec!["标签页 今天", "标签页 待办", "标签页 日历"]
    );

    // Real drop onto right side of tab 2 -> [待办, 今天, 日历], active stays 日历.
    app.drag(
        "id:tab-chip-1 >> label:标签页 今天",
        to_c2_right,
        Default::default(),
    )?;
    assert_eq!(
        tab_labels(&mut app),
        vec!["标签页 待办", "标签页 今天", "标签页 日历"]
    );
    assert!(app.screen().selected("id:tab-chip-3 >> label:标签页 日历")?);

    // Drag tab 3 onto left side of tab 2 -> [日历, 待办, 今天], active stays 日历.
    let c2_now = app
        .screen()
        .layout("id:tab-chip-2")?
        .ok_or("tab-chip-2 layout")?
        .bounds;
    let c3_now = app
        .screen()
        .layout("id:tab-chip-3")?
        .ok_or("tab-chip-3 layout")?
        .bounds;
    let to_c2_left = Point::new(
        Points((c2_now.origin.x.0 + c2_now.size.width.0 * 0.25) - (c3_now.origin.x.0 + c3_now.size.width.0 * 0.5)),
        Points(0.0),
    );
    app.drag(
        "id:tab-chip-3 >> label:标签页 日历",
        to_c2_left,
        Default::default(),
    )?;
    assert_eq!(
        tab_labels(&mut app),
        vec!["标签页 日历", "标签页 待办", "标签页 今天"]
    );
    assert!(app.screen().selected("id:tab-chip-3 >> label:标签页 日历")?);

    // Outside drop leaves order intact.
    app.drag(
        "id:tab-chip-3 >> label:标签页 日历",
        Point::new(Points(0.0), Points(200.0)),
        Default::default(),
    )?;
    assert_eq!(
        tab_labels(&mut app),
        vec!["标签页 日历", "标签页 待办", "标签页 今天"]
    );

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn catalog_native_dnd_reorders_reparents_rejects_cycles_and_cancels_on_escape() -> Result<(), String>
{
    let path = temp_db("catalog-dnd");
    let now = "2026-11-20 09:00";
    let (book_id, doc_a_id, group_id, child_id, doc_b_id) = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("技术手册").expect("kb");
        let b = ws.create_document(book.id, None, "附录").expect("doc b");
        let group = ws
            .create_catalog_node(book.id, None, "模块")
            .expect("group");
        let child = ws
            .create_document(book.id, Some(group.id), "子文档")
            .expect("child doc");
        let a = ws.create_document(book.id, None, "概述").expect("doc a");
        let outline = ws.catalog_outline(book.id).expect("outline");
        let node_id = |doc_id: i64| {
            outline
                .iter()
                .find(|e| e.node.document_id == Some(doc_id))
                .expect("node for doc")
                .node
                .id
        };
        assert_eq!(
            outline.iter().map(|e| e.node.title.as_str()).collect::<Vec<_>>(),
            vec!["概述", "模块", "子文档", "附录"]
        );
        (book.id, node_id(a.id), group.id, node_id(child.id), node_id(b.id))
    });

    let mut app = start_desktop(&path, now, 1280.0);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 技术手册")?;
    app.press("打开知识库 技术手册")?;
    app.wait_for("id:catalog-tree >> text:概述")?;
    app.wait_for("id:catalog-tree >> text:附录")?;

    // 1. Drag 概述 onto top 25% of 附录 and hold: verify dimmed source, preview, and top bar.
    let row_a = app
        .screen()
        .layout("id:catalog-tree >> id:catalog-row >> nth=0")?
        .ok_or("row 0")?
        .bounds;
    let row_b = app
        .screen()
        .layout("id:catalog-tree >> id:catalog-row >> nth=3")?
        .ok_or("row 3")?
        .bounds;
    let to_b_top = Point::new(
        Points(0.0),
        Points((row_b.origin.y.0 + row_b.size.height.0 * 0.12) - (row_a.origin.y.0 + row_a.size.height.0 * 0.5)),
    );
    app.drag_and_hold("id:catalog-tree >> text:概述", to_b_top, Default::default())?;
    let style_a = app
        .screen()
        .view_style("id:catalog-tree >> id:catalog-row >> nth=0")?
        .ok_or("row 0 style")?;
    assert!(
        (style_a.opacity - 0.4).abs() < 0.05,
        "dragged catalog row should dim to 0.4, got {}",
        style_a.opacity
    );
    app.wait_for("id:drag-preview-capsule >> text:概述")?;
    app.wait_for("id:catalog-drop-before")?;

    // Escape cancels without mutating tree.
    app.press_key("escape")?;
    app.wait_for_gone("id:drag-preview-capsule", Duration::from_secs(1))?;
    app.wait_for_gone("id:catalog-drop-before", Duration::from_secs(1))?;
    let restored = app
        .screen()
        .view_style("id:catalog-tree >> id:catalog-row >> nth=0")?
        .ok_or("row 0 restored style")?;
    assert!(
        (restored.opacity - 1.0).abs() < 0.05,
        "catalog row opacity should restore to 1.0 after Escape, got {}",
        restored.opacity
    );
    app.drop_held()?;

    // 2. Invalid descendant drop rejection: dragging 模块 onto its child 子文档 must show no indicator and reject drop.
    let row_group = app
        .screen()
        .layout("id:catalog-tree >> id:catalog-row >> nth=1")?
        .ok_or("group row")?
        .bounds;
    let row_child = app
        .screen()
        .layout("id:catalog-tree >> id:catalog-row >> nth=2")?
        .ok_or("child row")?
        .bounds;
    let to_child = Point::new(
        Points(0.0),
        Points((row_child.origin.y.0 + row_child.size.height.0 * 0.5) - (row_group.origin.y.0 + row_group.size.height.0 * 0.5)),
    );
    app.drag_and_hold("id:catalog-tree >> text:模块", to_child, Default::default())?;
    assert!(!matches!(
        app.screen().matches("id:catalog-drop-before"),
        Ok(true)
    ));
    assert!(!matches!(
        app.screen().matches("id:catalog-drop-after"),
        Ok(true)
    ));
    let child_bg_during = app
        .screen()
        .view_style("id:catalog-tree >> id:catalog-row >> nth=2")?
        .ok_or("child row style")?
        .background_color;
    assert_eq!(
        child_bg_during, None,
        "descendant row must not highlight as a valid drop target"
    );
    app.drop_held()?;

    // 3. Bottom 25% sibling insert: drag 概述 below 附录 -> [模块, 子文档, 附录, 概述].
    let to_b_bottom = Point::new(
        Points(0.0),
        Points((row_b.origin.y.0 + row_b.size.height.0 * 0.88) - (row_a.origin.y.0 + row_a.size.height.0 * 0.5)),
    );
    app.drag_and_hold("id:catalog-tree >> text:概述", to_b_bottom, Default::default())?;
    app.wait_for("id:catalog-drop-after")?;
    app.drop_held()?;

    // 4. Top 25% sibling insert: drag 概述 onto top of 模块 -> [概述, 模块, 子文档, 附录].
    let row_a_after = app
        .screen()
        .layout("id:catalog-tree >> id:catalog-row >> nth=3")?
        .ok_or("row 3 (概述)")?
        .bounds;
    let row_group_now = app
        .screen()
        .layout("id:catalog-tree >> id:catalog-row >> nth=0")?
        .ok_or("row 0 (模块)")?
        .bounds;
    let to_group_top = Point::new(
        Points(0.0),
        Points((row_group_now.origin.y.0 + row_group_now.size.height.0 * 0.12) - (row_a_after.origin.y.0 + row_a_after.size.height.0 * 0.5)),
    );
    app.drag("id:catalog-tree >> text:概述", to_group_top, Default::default())?;

    // 5. Middle 50% reparent as child: drag 附录 onto center of 模块 -> 附录 becomes child of 模块.
    let row_b_now = app
        .screen()
        .layout("id:catalog-tree >> id:catalog-row >> nth=3")?
        .ok_or("row 3 (附录)")?
        .bounds;
    let row_group_now2 = app
        .screen()
        .layout("id:catalog-tree >> id:catalog-row >> nth=1")?
        .ok_or("row 1 (模块)")?
        .bounds;
    let to_group_center = Point::new(
        Points(0.0),
        Points((row_group_now2.origin.y.0 + row_group_now2.size.height.0 * 0.5) - (row_b_now.origin.y.0 + row_b_now.size.height.0 * 0.5)),
    );
    app.drag_and_hold("id:catalog-tree >> text:附录", to_group_center, Default::default())?;
    let group_bg = app
        .screen()
        .view_style("id:catalog-tree >> id:catalog-row >> nth=1")?
        .ok_or("group style during child hover")?
        .background_color;
    assert!(
        group_bg.is_some(),
        "middle 50% hover on target node must highlight with accent_soft"
    );
    app.drop_held()?;

    // Reopen SQLite workspace and verify persisted order & parent_id.
    drop(app);
    seed(&path, now, |ws| {
        let outline = ws.catalog_outline(book_id).expect("reopened outline");
        let summary: Vec<(i64, Option<i64>)> = outline
            .iter()
            .map(|e| (e.node.id, e.node.parent_id))
            .collect();
        assert_eq!(
            summary,
            vec![
                (doc_a_id, None),
                (group_id, None),
                (child_id, Some(group_id)),
                (doc_b_id, Some(group_id)),
            ]
        );
    });

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn catalog_native_dnd_auto_scrolls_virtualized_tree_near_edge() -> Result<(), String> {
    let path = temp_db("catalog-autoscroll");
    let now = "2026-11-20 09:00";
    let book_id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("长目录").expect("kb");
        for i in (0..60).rev() {
            ws.create_document(book.id, None, &format!("条目-{i:03}"))
                .expect("doc");
        }
        book.id
    });

    let mut app = start_desktop(&path, now, 1280.0);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 长目录")?;
    app.press("打开知识库 长目录")?;
    app.wait_for("id:catalog-tree >> text:条目-000")?;
    assert!(
        !app.shows("id:catalog-tree >> text:条目-059"),
        "far off-screen entry must start unmounted"
    );

    // Drag 条目-000 near the bottom edge of id:catalog-tree (within AUTOSCROLL_INNER_ZONE = 16pt).
    let row0 = app
        .screen()
        .layout("id:catalog-tree >> id:catalog-row >> nth=0")?
        .ok_or("row 0 layout")?
        .bounds;
    let tree = app
        .screen()
        .layout("id:catalog-tree")?
        .ok_or("catalog-tree layout")?
        .bounds;
    let near_bottom = Point::new(
        Points(0.0),
        Points((tree.origin.y.0 + tree.size.height.0 - 6.0) - (row0.origin.y.0 + row0.size.height.0 * 0.5)),
    );
    app.drag_and_hold("id:catalog-tree >> text:条目-000", near_bottom, Default::default())?;

    // Built-in edge auto-scroll advances the virtualized list down to 条目-059 while holding.
    app.wait_for_within("id:catalog-tree >> text:条目-059", Duration::from_secs(5))?;
    app.press_key("escape")?;
    app.drop_held()?;

    // Verify tree remained intact after auto-scroll + Escape cancel.
    drop(app);
    seed(&path, now, |ws| {
        let outline = ws.catalog_outline(book_id).expect("outline");
        assert_eq!(outline.len(), 60);
        assert_eq!(outline[0].node.title, "条目-000");
        assert_eq!(outline[59].node.title, "条目-059");
    });

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn kanban_native_dnd_moves_cards_shows_preview_and_column_highlight_and_persists()
-> Result<(), String> {
    let path = temp_db("kanban-dnd");
    let now = "2026-11-20 09:00";
    let (project_id, task_a, task_b) = seed(&path, now, |ws| {
        let project = ws
            .create_project("看板改版", "#547093", "🚀", None, None)
            .expect("project");
        let a = ws
            .create_task(&NewTask {
                title: "画稿".to_owned(),
                project_id: Some(project.id),
                ..Default::default()
            })
            .expect("task a");
        let b = ws
            .create_task(&NewTask {
                title: "走查".to_owned(),
                project_id: Some(project.id),
                ..Default::default()
            })
            .expect("task b");
        (project.id, a.task.id, b.task.id)
    });

    let mut app = start_desktop(&path, now, 1440.0);
    app.wait_for("今天")?;
    app.press("id:sidebar-project")?;
    app.wait_for("id:project-view")?;
    app.press("看板")?;
    app.wait_for("id:kanban-todo >> text:画稿")?;

    let card_a = app
        .screen()
        .layout("id:kanban-todo >> id:kanban-card >> nth=0")?
        .ok_or("card a layout")?
        .bounds;
    let lane_doing = app
        .screen()
        .layout("id:kanban-doing")?
        .ok_or("doing layout")?
        .bounds;
    let to_doing = Point::new(
        Points((lane_doing.origin.x.0 + lane_doing.size.width.0 * 0.5) - (card_a.origin.x.0 + card_a.size.width.0 * 0.5)),
        Points((lane_doing.origin.y.0 + lane_doing.size.height.0 * 0.3) - (card_a.origin.y.0 + card_a.size.height.0 * 0.5)),
    );

    // Drag and hold over 进行中: source dims, preview shows, target lane highlights.
    app.drag_and_hold("id:kanban-todo >> text:画稿", to_doing, Default::default())?;
    let card_style = app
        .screen()
        .view_style("id:kanban-todo >> id:kanban-card >> nth=0")?
        .ok_or("card style while dragging")?;
    assert!(
        (card_style.opacity - 0.4).abs() < 0.05,
        "dragged kanban card should dim to 0.4, got {}",
        card_style.opacity
    );
    app.wait_for("id:drag-preview-capsule >> text:画稿")?;
    app.wait_for("id:kanban-doing >> id:kanban-hover-active")?;

    // Escape cancels cleanly without changing status.
    app.press_key("escape")?;
    app.wait_for_gone("id:drag-preview-capsule", Duration::from_secs(1))?;
    app.wait_for_gone("id:kanban-doing >> id:kanban-hover-active", Duration::from_secs(1))?;
    app.drop_held()?;
    app.wait_for("id:kanban-todo >> text:画稿")?;

    // Real drop onto 进行中.
    app.drag("id:kanban-todo >> text:画稿", to_doing, Default::default())?;
    app.wait_for("id:kanban-doing >> text:画稿")?;
    app.wait_for_gone("id:kanban-todo >> text:画稿", Duration::from_secs(2))?;

    // Short drag inside 进行中 does not highlight or move.
    app.drag_and_hold(
        "id:kanban-doing >> text:画稿",
        Point::new(Points(16.0), Points(0.0)),
        Default::default(),
    )?;
    app.wait_for_gone("id:kanban-doing >> id:kanban-hover-active", Duration::from_millis(500))?;
    app.drop_held()?;
    app.wait_for("id:kanban-doing >> text:画稿")?;

    // Drop 走查 onto 已完成.
    let card_b = app
        .screen()
        .layout("id:kanban-todo >> id:kanban-card >> nth=0")?
        .ok_or("card b layout")?
        .bounds;
    let lane_done = app
        .screen()
        .layout("id:kanban-done")?
        .ok_or("done layout")?
        .bounds;
    let to_done = Point::new(
        Points((lane_done.origin.x.0 + lane_done.size.width.0 * 0.5) - (card_b.origin.x.0 + card_b.size.width.0 * 0.5)),
        Points((lane_done.origin.y.0 + lane_done.size.height.0 * 0.3) - (card_b.origin.y.0 + card_b.size.height.0 * 0.5)),
    );
    app.drag("id:kanban-todo >> text:走查", to_done, Default::default())?;
    app.wait_for("id:kanban-done >> text:走查")?;
    app.wait_for_gone("id:kanban-todo >> text:走查", Duration::from_secs(2))?;

    // Reopen SQLite workspace and verify persisted statuses.
    drop(app);
    seed(&path, now, |ws| {
        let tasks = ws.project_tasks(project_id).expect("project tasks");
        let status_of = |id: i64| {
            tasks
                .iter()
                .find(|t| t.task.id == id)
                .expect("task")
                .task
                .status
        };
        assert_eq!(status_of(task_a), TaskStatus::Doing);
        assert_eq!(status_of(task_b), TaskStatus::Done);
    });

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn kanban_virtualized_column_recycles_cells_cleanly_under_drag() -> Result<(), String> {
    let path = temp_db("kanban-virtual-drag");
    let now = "2026-11-20 09:00";
    let (project_id, first_id, last_id) = seed(&path, now, |ws| {
        let project = ws
            .create_project("大看板", "#547093", "🚀", None, None)
            .expect("project");
        let mut ids = Vec::new();
        for i in 0..50 {
            let t = ws
                .create_task(&NewTask {
                    title: format!("看板任务-{i:03}"),
                    project_id: Some(project.id),
                    ..Default::default()
                })
                .expect("task");
            ids.push(t.task.id);
        }
        (project.id, ids[0], ids[49])
    });

    let mut app = start_desktop(&path, now, 1440.0);
    app.wait_for("今天")?;
    app.press("id:sidebar-project")?;
    app.wait_for("id:project-view")?;
    app.press("看板")?;
    app.wait_for("id:kanban-todo >> text:看板任务-000")?;

    // Virtualized column mounts only viewport + overscan cards.
    assert!(
        app.screen().count("id:kanban-todo >> id:kanban-card")? < 50,
        "kanban column must virtualize card list"
    );
    assert!(
        !app.shows("id:kanban-todo >> text:看板任务-049"),
        "off-screen card 049 must not be mounted upfront"
    );

    // Scroll to bottom so recycled cells hold 看板任务-049, then drag 看板任务-049 to 进行中.
    app.wheel(
        "id:kanban-todo >> id:kanban-list-todo",
        Point::new(Points::ZERO, Points(5000.0)),
    )?;
    app.wait_for("id:kanban-todo >> text:看板任务-049")?;

    let lane_doing = app
        .screen()
        .layout("id:kanban-doing")?
        .ok_or("doing layout")?
        .bounds;
    let card_49 = app
        .screen()
        .layout("id:kanban-todo >> text:看板任务-049")?
        .ok_or("card 049 layout")?
        .bounds;
    let to_doing = Point::new(
        Points((lane_doing.origin.x.0 + lane_doing.size.width.0 * 0.5) - (card_49.origin.x.0 + card_49.size.width.0 * 0.5)),
        Points((lane_doing.origin.y.0 + lane_doing.size.height.0 * 0.5) - (card_49.origin.y.0 + card_49.size.height.0 * 0.5)),
    );
    app.drag(
        "id:kanban-todo >> text:看板任务-049",
        to_doing,
        Default::default(),
    )?;
    app.wait_for("id:kanban-doing >> text:看板任务-049")?;

    // Verify 看板任务-049 (not 000!) persisted as Doing in SQLite.
    drop(app);
    seed(&path, now, |ws| {
        let tasks = ws.project_tasks(project_id).expect("project tasks");
        let status_of = |id: i64| {
            tasks
                .iter()
                .find(|t| t.task.id == id)
                .expect("task")
                .task
                .status
        };
        assert_eq!(status_of(first_id), TaskStatus::Todo);
        assert_eq!(status_of(last_id), TaskStatus::Doing);
    });

    let _ = std::fs::remove_file(path);
    Ok(())
}
