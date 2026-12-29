//! Knowledge-controls regressions that `tests/app.rs` does not cover:
//! the shelf book card's secondary menu, the catalog sidebar's
//! 最近删除 section, the book switcher, the book home's dot-leader
//! catalog, the project editor's conditional submit, the reading
//! header's new-tab action, the kanban card's metadata line and its
//! cross-column drag. Helpers are local to this file, matching the
//! per-file convention of `tests/app.rs` and `tests/acceptance.rs`.

use std::path::PathBuf;
use std::time::Duration;

use kanon_native::AppProps;
use nsh_engine::{EngineConfig, Point, Points, Root, Size};
use nsh_testing::Headless;

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-knowledge-{name}-{}-{}.sqlite3",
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
        ..EngineConfig::new(Root::new::<kanon_native::LegacyApp>(move || AppProps {
            workspace_path: Some(path.clone()).into(),
            fixed_now: Some(now.clone()).into(),
        }))
    })
    .expect("start the app")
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
    Headless::start(config).expect("start the desktop app")
}

/// Seeds a workspace file through the domain facade, so a UI test starts
/// from a deterministic world. Returns the closure's value.
fn seed<T>(
    path: &std::path::Path,
    now: &str,
    setup: impl FnOnce(&mut kanon_native::domain::Workspace) -> T,
) -> T {
    use kanon_native::domain::{FixedClock, LocalDateTime, Workspace};
    let clock = FixedClock::at(LocalDateTime::parse(now).expect("valid fixed datetime"));
    let mut ws = Workspace::open(path, clock).expect("seed workspace");
    let value = setup(&mut ws);
    drop(ws);
    value
}

/// The Knowledge Base shelf: creates a book and lands on its home.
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
    app.press("id:catalog-create")?;
    Ok(())
}

/// Creates a top-level grouping node through the catalog's top `+`.
fn create_top_group(app: &mut Headless, title: &str) -> Result<(), String> {
    app.press("id:catalog-new")?;
    app.wait_for("在顶部新建分组")?;
    app.press("在顶部新建分组")?;
    app.type_text("text:在目录顶部新建分组，回车创建", title)?;
    app.press("id:catalog-create")?;
    Ok(())
}

#[test]
fn shelf_menu_edits_book_info_inline() -> Result<(), String> {
    let path = temp_db("kb-shelf-menu");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "货架")?;
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 货架")?;

    // The card's ⋯ menu edits the book inline on the shelf (the book
    // home has its own 编辑信息; this is the card form).
    app.press("更多 货架")?;
    app.wait_for("移入回收站")?;
    app.press("编辑信息")?;
    app.wait_for("id:kb-edit-save")?;
    app.clear("label:名称")?;
    app.type_text("label:名称", "货架 v2")?;
    app.clear("label:简介")?;
    app.type_text("label:简介", "第二版")?;
    app.press("id:kb-edit-save")?;
    app.wait_for("打开知识库 货架 v2")?;

    // The description follows on the card.
    app.wait_for("第二版")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn catalog_trash_section_in_the_sidebar_restores_nodes() -> Result<(), String> {
    let path = temp_db("kb-side-trash");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "回收角")?;
    create_top_document(&mut app, "废弃稿")?;
    app.wait_for("id:catalog-tree >> text:废弃稿")?;

    // Trash the node from its row menu.
    app.press("节点菜单 >> nth=0")?;
    app.wait_for("移到目录顶层")?;
    app.press("移入回收站")?;
    app.wait_for_gone("id:catalog-tree >> text:废弃稿", Duration::from_secs(2))?;

    // The sidebar's own 最近删除 section offers the restore.
    app.wait_for("最近删除")?;
    app.press("恢复 废弃稿")?;
    app.wait_for("id:catalog-tree >> text:废弃稿")?;
    app.wait_for_gone("最近删除", Duration::from_secs(2))?;
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn book_switcher_jumps_between_books() -> Result<(), String> {
    let path = temp_db("kb-switcher");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "甲库")?;
    create_top_document(&mut app, "甲文")?;
    app.press("id:nav-知识库")?;
    create_book(&mut app, "乙库")?;
    app.wait_for("这本知识库还没有简介。")?;

    // The switcher lists every book; picking 甲库 replaces the shell.
    app.press("id:book-switcher")?;
    app.wait_for("text:新建知识库")?;
    app.press("切换到 甲库")?;
    app.wait_for("甲库")?;
    app.wait_for("id:catalog-tree >> text:甲文")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn book_home_catalog_toggles_groups_and_opens_documents() -> Result<(), String> {
    let path = temp_db("kb-home-catalog");
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    create_book(&mut app, "书目首页")?;
    create_top_document(&mut app, "文稿甲")?;
    create_top_group(&mut app, "分组一")?;
    app.press("新建子文档 >> nth=0")?;
    app.type_text("text:在「分组一」下新建文档，回车创建", "子文档")?;
    app.press("id:catalog-create")?;
    app.wait_for("id:catalog-tree >> text:子文档")?;

    // The book home's dot-leader catalog mirrors the tree.
    app.press("首页")?;
    app.wait_for("id:home-catalog")?;
    app.wait_for("id:home-catalog >> text:子文档")?;

    // Collapsing the group on the home page hides the child row…
    app.press("id:home-catalog >> label:切换展开")?;
    app.wait_for_gone("id:home-catalog >> text:子文档", Duration::from_secs(2))?;
    // …and expanding brings it back (the child stays in the sidebar).
    app.press("id:home-catalog >> label:切换展开")?;
    app.wait_for("id:home-catalog >> text:子文档")?;

    // A document row opens the reading view in this tab.
    app.press("id:home-catalog >> text:文稿甲")?;
    app.wait_for("编辑")?;
    app.wait_for("id:catalog-tree >> text:文稿甲")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn project_editor_disables_submit_until_the_form_commits() -> Result<(), String> {
    let path = temp_db("proj-editor-disabled");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        ws.create_catalog_node(book.id, None, "第一章")
            .expect("group");
        ws.create_knowledge_base("第二本手册").expect("second book");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);

    // No name: the submit stays disabled.
    app.wait_for("今天")?;
    app.press("id:project-new")?;
    app.wait_for("新建项目")?;
    app.press("创建项目")
        .expect_err("an empty name keeps the submit disabled");

    // WholeBook without a chosen book: still disabled…
    app.type_text("text:项目名称", "整本绑定")?;
    app.press("关联整本知识库")?;
    app.press("创建项目")
        .expect_err("an unchosen book keeps the submit disabled");
    // …until the book is picked.
    app.press("id:project-book-picker")?;
    app.press("id:project-bind-book-1")?;
    app.press("id:project-save")?;
    app.wait_for("id:project-view")?;
    app.wait_for("手册")?;

    // Node mode without a chosen grouping node: disabled, then committable.
    app.press("id:project-new")?;
    app.wait_for("新建项目")?;
    app.type_text("text:项目名称", "分组绑定")?;
    app.press("关联目录分组")?;
    app.press("创建项目")
        .expect_err("an unchosen grouping node keeps the submit disabled");
    app.press("id:project-book-picker")?;
    app.press("id:project-bind-book-1")?;
    app.press("id:project-node-picker")?;
    app.press("id:project-bind-node-1")?;
    app.press("id:project-book-picker")?;
    app.press("id:project-bind-book-2")?;
    assert!(
        !app.screen().enabled("id:project-save")?,
        "changing the book clears the old grouping node"
    );
    app.press("id:project-book-picker")?;
    app.press("id:project-bind-book-1")?;
    app.press("id:project-node-picker")?;
    app.press("id:project-bind-node-1")?;
    app.press("id:project-save")?;
    app.wait_for("id:project-view")?;
    app.wait_for("手册 / 第一章")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn reading_view_opens_the_document_in_a_new_tab() -> Result<(), String> {
    let path = temp_db("doc-new-tab");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "周报").expect("doc");
        ws.save_document(doc.id, "周报", "# 本周进展")
            .expect("seed body");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:周报")?;
    app.wait_for("编辑")?;

    // The header action opens the same document in a second work tab.
    app.press("在新标签页打开")?;
    app.wait_for("本周进展")?;
    app.press("标签页 周报 >> nth=1")?;
    app.wait_for("编辑")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn reading_menu_creates_a_template_sibling_without_changing_the_original() -> Result<(), String> {
    let path = temp_db("reading-template");
    let now = "2026-11-20 09:00";
    let (book, group, original) = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        let group = ws.create_catalog_node(book.id, None, "会议").unwrap();
        let original = ws
            .create_document(book.id, Some(group.id), "现有文档")
            .unwrap();
        (book.id, group.id, original.id)
    });
    let mut app = start_desktop(&path, now, 1440.0);
    app.wait_for("label:全局搜索")?;
    app.press("label:全局搜索")?;
    app.type_text("label:搜索工作区", "现有文档")?;
    app.press("text:现有文档")?;
    app.press("label:更多")?;
    app.press("role:menuitem[从模板新建…]")?;
    app.press("role:button[会议纪要]")?;
    app.wait_for("label:标签页 会议纪要")?;
    app.wait_for("label:文档正文")?;
    app.wait_for("下一步行动")?;
    drop(app);
    seed(&path, now, |ws| {
        let entries = ws.catalog_outline(book).unwrap();
        assert!(entries
            .iter()
            .any(|e| e.node.title == "会议纪要" && e.node.parent_id == Some(group)));
        assert!(ws.document(original).unwrap().unwrap().body.is_empty());
    });
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn reading_menu_trashes_only_after_confirmation() -> Result<(), String> {
    let path = temp_db("reading-trash");
    let now = "2026-11-20 09:00";
    seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_document(book.id, None, "待回收文档").unwrap();
    });
    let mut app = start_desktop(&path, now, 1440.0);
    app.wait_for("label:全局搜索")?;
    app.press("label:全局搜索")?;
    app.type_text("label:搜索工作区", "待回收文档")?;
    app.press("text:待回收文档")?;
    app.press("label:更多")?;
    app.press("role:menuitem[移入回收站]")?;
    app.press("role:button[取消]")?;
    app.wait_for("label:标签页 待回收文档")?;

    app.press("label:更多")?;
    app.press("role:menuitem[移入回收站]")?;
    app.press("role:button[确认移入回收站]")?;
    app.wait_for_gone("label:标签页 待回收文档", Duration::from_secs(2))?;
    app.press("id:nav-回收站")?;
    app.wait_for("待回收文档")?;
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn blank_document_starts_in_edit_mode_and_persists_an_applied_template() -> Result<(), String> {
    let path = temp_db("blank-template");
    let now = "2026-11-20 09:00";
    {
        let mut app = start_desktop(&path, now, 1440.0);
        create_book(&mut app, "手册")?;
        app.press("新建文档")?;
        app.wait_for("完成")?;
        app.press("label:套用模板 会议纪要")?;
        app.wait_for("下一步行动")?;
        app.wait_for_gone("label:套用模板 会议纪要", std::time::Duration::from_secs(2))?;
        app.press("完成")?;
        app.wait_for("编辑")?;
    }
    let mut app = start_desktop(&path, now, 1440.0);
    app.wait_for("id:nav-知识库")?;
    app.press("id:nav-知识库")?;
    app.press("打开知识库 手册")?;
    app.press("id:catalog-tree >> text:未命名文档")?;
    app.wait_for("下一步行动")?;
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}


/// Opens the seeded (single) Project's 看板 sub-view.
fn open_project_board(app: &mut Headless) -> Result<(), String> {
    app.wait_for("今天")?;
    app.press("id:sidebar-project")?;
    app.wait_for("id:project-view")?;
    app.press("看板")?;
    app.wait_for("id:kanban-todo")?;
    Ok(())
}

#[test]
fn kanban_cards_show_due_priority_subtasks_and_the_linked_document() -> Result<(), String> {
    let path = temp_db("proj-kanban-meta");
    seed(&path, "2026-11-20 09:00", |ws| {
        use kanon_native::domain::{LocalDate, NewTask, Priority};
        let book = ws.create_knowledge_base("手册").expect("kb");
        let project = ws
            .create_project("改版", "#547093", "🚀", None, None)
            .expect("project");
        let rich = ws
            .create_task(&NewTask {
                title: "画稿".to_owned(),
                priority: Some(Priority::High),
                project_id: Some(project.id),
                due_date: LocalDate::parse("2026-11-19"),
                ..Default::default()
            })
            .expect("task");
        // A Document embedding the task's card (ADR-0002) is the linked
        // document the card's meta line badges.
        let doc = ws.create_document(book.id, None, "验收清单").expect("doc");
        ws.update_document_body_and_references(
            doc.id,
            "验收清单",
            &format!("检查项\n@task({})", rich.task.id),
            None,
        )
        .expect("indexed linked task card");
        let first = ws.add_subtask(rich.task.id, "线框").expect("subtask");
        ws.add_subtask(rich.task.id, "配色").expect("subtask");
        ws.set_subtask_done(first.id, true).expect("done subtask");
        ws.create_task(&NewTask {
            title: "走查".to_owned(),
            project_id: Some(project.id),
            ..Default::default()
        })
        .expect("plain task");
    });
    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);
    open_project_board(&mut app)?;

    // The metadata line (docs/ui-design.md §4.3): Due indicator,
    // priority marker, subtask progress, linked-document chip.
    app.wait_for("id:kanban-todo >> text:画稿")?;
    app.wait_for("id:kanban-todo >> text:2026-11-19")?;
    app.wait_for("id:kanban-todo >> text:高优先级")?;
    app.wait_for("id:kanban-todo >> text:1/2")?;
    app.wait_for("id:kanban-todo >> label:关联文档 验收清单")?;
    // The plain card carries no metadata line.
    app.wait_for("id:kanban-todo >> text:走查")?;

    // The chip opens the linked Document in this tab.
    app.press("id:kanban-todo >> label:关联文档 验收清单")?;
    app.wait_for("编辑")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn kanban_drag_moves_a_card_across_lanes_and_stays_put_on_a_short_drag() -> Result<(), String> {
    let path = temp_db("proj-kanban-drag");
    seed(&path, "2026-11-20 09:00", |ws| {
        let project = ws
            .create_project("改版", "#547093", "🚀", None, None)
            .expect("project");
        for title in ["画稿", "走查"] {
            ws.create_task(&kanon_native::domain::NewTask {
                title: title.to_owned(),
                project_id: Some(project.id),
                ..Default::default()
            })
            .expect("task");
        }
    });
    let mut app = start_desktop(&path, "2026-11-20 09:00", 1440.0);
    open_project_board(&mut app)?;
    app.wait_for("id:kanban-todo >> text:画稿")?;
    let card_layout = app
        .screen()
        .layout("id:kanban-todo >> id:kanban-card >> nth=0")?
        .ok_or("card layout")?
        .bounds;
    let doing_layout = app
        .screen()
        .layout("id:kanban-doing")?
        .ok_or("doing layout")?
        .bounds;
    app.drag(
        "id:kanban-todo >> text:画稿",
        Point::new(
            Points(
                (doing_layout.origin.x.0 + doing_layout.size.width.0 * 0.5)
                    - (card_layout.origin.x.0 + card_layout.size.width.0 * 0.5),
            ),
            Points(
                (doing_layout.origin.y.0 + doing_layout.size.height.0 * 0.3)
                    - (card_layout.origin.y.0 + card_layout.size.height.0 * 0.5),
            ),
        ),
        Default::default(),
    )?;
    app.wait_for("id:kanban-doing >> text:画稿")?;
    app.wait_for_gone("id:kanban-todo >> text:画稿", Duration::from_secs(2))?;

    // A short drag that releases inside the same lane keeps the status.
    app.drag(
        "id:kanban-doing >> text:画稿",
        Point::new(Points(20.0), Points(0.0)),
        Default::default(),
    )?;
    app.wait_for("id:kanban-doing >> text:画稿")?;
    app.wait_for_gone("id:kanban-todo >> text:画稿", Duration::from_secs(2))?;

    // The 移动 menu stays as the keyboard path (docs/ui-design.md §4.3).
    app.press("移动 走查")?;
    app.wait_for("移到进行中")?;
    app.press("移到进行中")?;
    app.wait_for("id:kanban-doing >> text:走查")?;
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn catalog_sidebar_virtualizes_large_tree_filters_and_locates_offscreen() -> Result<(), String> {
    let path = temp_db("kb-catalog-virtual");
    let now = "2026-11-20 09:00";
    seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("大型目录").expect("kb");
        for i in (0..80).rev() {
            if i == 75 {
                let group = ws
                    .create_catalog_node(book.id, None, "分组-075")
                    .expect("group 75");
                let doc = ws
                    .create_document(book.id, Some(group.id), "深层文档-075")
                    .expect("deep doc");
                ws.save_document(doc.id, "深层文档-075", "深层正文")
                    .expect("save deep doc");
            } else {
                ws.create_document(book.id, None, &format!("节点-{i:03}"))
                    .expect("doc");
            }
        }
    });
    let mut app = start_desktop(&path, now, 1440.0);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 大型目录")?;
    app.press("打开知识库 大型目录")?;
    app.wait_for("id:catalog-tree >> text:节点-000")?;

    // Virtualized list does not mount far off-screen rows upfront.
    assert!(
        app.screen().count("id:catalog-row")? < 81,
        "virtualized catalog-tree must mount only viewport + overscan rows"
    );
    assert!(
        !app.shows("id:catalog-tree >> text:分组-075"),
        "off-screen node 75 must not be mounted before scrolling"
    );
    assert!(
        !app.shows("id:catalog-tree >> text:深层文档-075"),
        "off-screen deep child must not be mounted before scrolling"
    );

    // Filter brings the off-screen branch into view; open the deep document.
    app.type_text("id:catalog-filter", "075")?;
    app.wait_for("id:catalog-tree >> text:分组-075")?;
    app.wait_for("id:catalog-tree >> text:深层文档-075")?;
    app.press("id:catalog-tree >> text:深层文档-075")?;
    app.wait_for("深层正文")?;

    // Clear filter, scroll down to 分组-075, collapse it, then scroll back to top.
    app.clear("id:catalog-filter")?;
    app.wheel("id:catalog-tree", Point::new(Points::ZERO, Points(2200.0)))?;
    app.wait_for("id:catalog-tree >> text:分组-075")?;
    app.press("收起 分组-075")?;
    app.wait_for_gone("id:catalog-tree >> text:深层文档-075", Duration::from_secs(2))?;
    app.wheel("id:catalog-tree", Point::new(Points::ZERO, Points(-3000.0)))?;
    app.wait_for("id:catalog-tree >> text:节点-000")?;
    assert!(
        !app.shows("id:catalog-tree >> text:分组-075"),
        "after scrolling to top, 分组-075 is off-screen again"
    );

    // Locate-current expands the collapsed group AND jumps the virtualized list to reveal it.
    app.press("定位当前文档")?;
    app.wait_for("id:catalog-tree >> text:深层文档-075")?;
    assert!(
        !app.shows("id:catalog-tree >> text:节点-000"),
        "jumping to row 75 recycles top row 000 off-screen"
    );

    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn catalog_sidebar_rename_draft_stays_bound_to_node_across_scroll_and_collapse()
-> Result<(), String> {
    let path = temp_db("kb-catalog-rename-recycle");
    let now = "2026-11-20 09:00";
    let (node0_id, child_id) = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("重命名树").expect("kb");
        for i in (2..70).rev() {
            ws.create_document(book.id, None, &format!("条目-{i:03}"))
                .expect("doc");
        }
        let group = ws
            .create_catalog_node(book.id, None, "折叠组")
            .expect("group");
        let child = ws
            .create_document(book.id, Some(group.id), "目标子节点")
            .expect("child");
        let node0 = ws
            .create_document(book.id, None, "条目-000")
            .expect("node 0");
        (node0.id, child.id)
    });
    let mut app = start_desktop(&path, now, 1440.0);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 重命名树")?;
    app.press("打开知识库 重命名树")?;
    app.wait_for("id:catalog-tree >> text:条目-000")?;

    // Start inline rename on 条目-000 and type a draft without submitting.
    app.right_click("id:catalog-tree >> text:条目-000")?;
    app.press("role:menuitem[重命名]")?;
    app.clear("label:重命名，回车确认")?;
    app.type_text("label:重命名，回车确认", "草稿-000")?;

    // Scroll far down so 条目-000's cell recycles to a later node; no rename input may leak.
    app.wheel("id:catalog-tree", Point::new(Points::ZERO, Points(1800.0)))?;
    app.wait_for("id:catalog-tree >> text:条目-069")?;
    assert!(
        !app.shows("label:重命名，回车确认"),
        "cell recycling must not carry the inline rename input onto another row"
    );

    // Scroll back to the top: the draft remains bound to 条目-000 and submits cleanly.
    app.wheel("id:catalog-tree", Point::new(Points::ZERO, Points(-2500.0)))?;
    app.wait_for("label:重命名，回车确认")?;
    assert_eq!(
        app.screen().input_text("label:重命名，回车确认")?,
        Some("草稿-000")
    );
    app.press_key("enter")?;
    app.wait_for("id:catalog-tree >> text:草稿-000")?;

    // Start renaming 目标子节点 under 折叠组, collapse 折叠组, verify no leak, then re-expand and commit.
    app.right_click("id:catalog-tree >> text:目标子节点")?;
    app.press("role:menuitem[重命名]")?;
    app.clear("label:重命名，回车确认")?;
    app.type_text("label:重命名，回车确认", "子草稿")?;
    app.press("收起 折叠组")?;
    app.wait_for_gone("label:重命名，回车确认", Duration::from_secs(2))?;
    app.press("展开 折叠组")?;
    app.wait_for("label:重命名，回车确认")?;
    assert_eq!(
        app.screen().input_text("label:重命名，回车确认")?,
        Some("子草稿")
    );
    app.press_key("enter")?;
    app.wait_for("id:catalog-tree >> text:子草稿")?;
    drop(app);

    seed(&path, now, |ws| {
        assert_eq!(ws.document(node0_id).unwrap().unwrap().title, "草稿-000");
        assert_eq!(ws.document(child_id).unwrap().unwrap().title, "子草稿");
    });
    let _ = std::fs::remove_file(path);
    Ok(())
}


#[test]
fn book_home_catalog_virtualizes_large_tree_and_scrolls_to_open_offscreen() -> Result<(), String> {
    let path = temp_db("kb-home-virtual");
    let now = "2026-11-20 09:00";
    seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("长书目").expect("kb");
        let doc99 = ws
            .create_document(book.id, None, "书目文档-099")
            .expect("doc 99");
        ws.save_document(doc99.id, "书目文档-099", "九十九号正文")
            .expect("save doc 99");
        for i in (1..99).rev() {
            ws.create_document(book.id, None, &format!("书目文档-{i:03}"))
                .expect("doc");
        }
        let group = ws
            .create_catalog_node(book.id, None, "书目组-000")
            .expect("group 0");
        ws.create_document(book.id, Some(group.id), "书目子文-000")
            .expect("child 0");
    });
    let mut app = start_sized(&path, now, 1440.0);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 长书目")?;
    app.press("打开知识库 长书目")?;
    app.wait_for("id:home-catalog >> text:书目组-000")?;
    app.wait_for("id:home-catalog >> text:书目子文-000")?;

    // Virtualized Book Home catalog must not mount row 099 upfront.
    assert!(
        !app.screen().matches("id:home-catalog >> text:书目文档-099")?,
        "off-screen Book Home row 099 must not be mounted before scrolling"
    );

    // Collapse & re-expand group 000 on Book Home.
    app.press("id:home-catalog >> label:切换展开")?;
    app.wait_for_gone("id:home-catalog >> text:书目子文-000", Duration::from_secs(2))?;
    app.press("id:home-catalog >> label:切换展开")?;
    app.wait_for("id:home-catalog >> text:书目子文-000")?;

    // Scroll Book Home down to row 099: row 000 recycles out and row 099 mounts and opens.
    app.wheel(
        "id:home-catalog >> text:书目文档-001",
        Point::new(Points::ZERO, Points(2600.0)),
    )?;
    app.wait_for("id:home-catalog >> text:书目文档-099")?;
    assert!(
        !app.shows("id:home-catalog >> text:书目组-000"),
        "top row 000 must be recycled off-screen after scrolling to 099"
    );
    app.press("id:home-catalog >> text:书目文档-099")?;
    app.wait_for("九十九号正文")?;

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn trash_list_virtualizes_large_trash_and_recycles_cleanly_on_restore_and_purge()
-> Result<(), String> {
    let path = temp_db("kb-trash-virtual");
    let now = "2026-11-20 09:00";
    let (node0_id, doc78_id, node78_id, doc79_id, node79_id) = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("垃圾箱母库").expect("kb");
        let project = ws
            .create_project("废项目-001", "#547093", "📌", None, None)
            .expect("project");
        ws.trash_project(project.id).expect("trash project");
        let task = ws
            .create_task(&kanon_native::domain::NewTask {
                title: "废任务-001".to_owned(),
                ..Default::default()
            })
            .expect("task");
        ws.move_task_to_trash(task.task.id).expect("trash task");
        let mut n0 = 0;
        let mut d78 = 0;
        let mut n78 = 0;
        let mut d79 = 0;
        let mut n79 = 0;
        for i in 0..80 {
            let doc = ws
                .create_document(book.id, None, &format!("废稿-{i:03}"))
                .expect("doc");
            let node = ws
                .catalog_node_of_document(doc.id)
                .expect("node lookup")
                .expect("node");
            ws.trash_catalog_node(node.id).expect("trash node");
            if i == 0 {
                n0 = node.id;
            }
            if i == 78 {
                d78 = doc.id;
                n78 = node.id;
            }
            if i == 79 {
                d79 = doc.id;
                n79 = node.id;
            }
        }
        (n0, d78, n78, d79, n79)
    });
    let mut app = start_sized(&path, now, 1440.0);
    app.wait_for("今天")?;
    app.press("id:nav-回收站")?;
    app.wait_for("废项目-001")?;
    app.wait_for("废任务-001")?;
    app.wait_for("废稿-000")?;

    // Virtualized Trash list must not mount far off-screen row 079 upfront.
    assert!(
        !app.screen().matches("text:废稿-079")?,
        "off-screen Trash item 079 must not be mounted before scrolling"
    );

    // Scroll down to the bottom of the Trash list: early items recycle out, 078 & 079 mount.
    app.wheel("id:trash-list", Point::new(Points::ZERO, Points(4000.0)))?;
    app.wait_for("废稿-079")?;
    assert!(
        !app.shows("废稿-000"),
        "early Trash row 000 must recycle off-screen when scrolled to bottom"
    );
    assert!(
        !app.screen().matches(&format!("id:node-restore-{node0_id}"))?,
        "recycled cells must not retain stale restore test_id from row 000"
    );

    // Restore 废稿-079 via its domain-ID test_id (must not be stale from recycled cells).
    app.press(&format!("id:node-restore-{node79_id}"))?;
    app.wait_for_gone("text:废稿-079", Duration::from_secs(2))?;

    // Permanently delete 废稿-078 via confirmation dialog.
    app.press(&format!("id:node-delete-{node78_id}"))?;
    app.wait_for("彻底删除目录？")?;
    app.press("确认删除")?;
    app.wait_for_gone("text:废稿-078", Duration::from_secs(2))?;
    drop(app);

    // Verify persisted restore and permanent deletion in SQLite.
    seed(&path, now, |ws| {
        assert!(!ws.catalog_node_is_trashed(node79_id).unwrap());
        assert_eq!(ws.document(doc79_id).unwrap().unwrap().title, "废稿-079");
        assert!(ws.catalog_node(node78_id).unwrap().is_none());
        assert!(ws.document(doc78_id).unwrap().is_none());
    });
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn document_history_virtualizes_large_revision_list_and_restores_offscreen_version()
-> Result<(), String> {
    let path = temp_db("doc-history-virtual");
    let now = "2026-11-20 09:00";
    let doc_id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("历史库").expect("kb");
        let doc = ws.create_document(book.id, None, "演进文稿").expect("doc");
        for i in 0..80 {
            let title = format!("标题-{i:03}");
            let body = format!("正文-{i:03}");
            ws.save_document(doc.id, &title, &body)
                .expect("save doc version");
            ws.save_document_revision(doc.id, Some(&format!("版本-{i:03}")))
                .expect("save revision");
        }
        doc.id
    });
    let mut app = start_sized(&path, now, 1440.0);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 历史库")?;
    app.press("打开知识库 历史库")?;
    app.wait_for("id:catalog-tree >> text:标题-079")?;
    app.press("id:catalog-tree >> text:标题-079")?;
    app.wait_for("编辑")?;

    app.press("本地历史版本")?;
    app.wait_for("恢复 版本-079")?;

    // Virtualized revision list must not mount oldest row 000 upfront.
    assert!(
        !app.screen().matches("text:版本-000")?,
        "off-screen revision 000 must not be mounted before scrolling"
    );

    // Scroll down to the oldest revision: earlier revisions recycle out, 000 mounts.
    app.wheel("id:revision-list", Point::new(Points::ZERO, Points(6000.0)))?;
    app.wait_for("恢复 版本-000")?;
    assert!(
        !app.shows("版本-050"),
        "scrolled-past revision 050 must recycle off-screen when scrolled to bottom"
    );

    // Restore 版本-000 and verify both UI and SQLite reflect the restored content.
    app.press("恢复 版本-000")?;
    app.wait_for("标题-000")?;
    app.wait_for("正文-000")?;
    drop(app);

    seed(&path, now, |ws| {
        let doc = ws.document(doc_id).unwrap().unwrap();
        assert_eq!(doc.title, "标题-000");
        assert_eq!(doc.body, "正文-000");
    });
    let _ = std::fs::remove_file(path);
    Ok(())
}

