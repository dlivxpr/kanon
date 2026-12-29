//! The end-to-end first-slice acceptance journey (issue #9), driven
//! headlessly through the real Rust root:
//!
//! open a Project → enter its linked Knowledge Base Document → edit and
//! promote a Checklist Item to a Task → schedule it for Today → complete
//! it in Today → verify the synchronized completion on the Document's
//! Linked Task Card AND the Project Task List → restart the app against
//! the same SQLite workspace → verify full consistency.
//!
//! Helpers are intentionally local to this file, matching the per-file
//! convention of `tests/app.rs` and `tests/workspace.rs`.

use std::path::PathBuf;
use std::time::Duration;

use kanon_native::AppProps;
use nsh_core::Checked;
use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-acceptance-{name}-{}-{}.sqlite3",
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
    start_with_clock(path, now, width, nsh_engine::Clock::system())
}

fn start_with_clock(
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
        ..EngineConfig::new(Root::new::<kanon_native::LegacyApp>(move || AppProps {
            workspace_path: Some(path.clone()).into(),
            fixed_now: Some(now.clone()).into(),
        }))
    })
    .expect("start the app")
}

/// Seeds a workspace file through the domain facade, so the journey
/// starts from a deterministic world. Returns the closure's value.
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

/// Opens the only project's page through the sidebar.
fn open_project(app: &mut Headless) -> Result<(), String> {
    app.wait_for("今天")?;
    app.press("id:sidebar-project")?;
    app.wait_for("id:project-view")?;
    Ok(())
}

/// From the project page, enters its linked Document's reading view.
fn open_linked_document(app: &mut Headless, title: &str) -> Result<(), String> {
    app.press("关联文档")?;
    app.wait_for("id:catalog-tree")?;
    app.press(&format!("id:catalog-tree >> text:{title}"))?;
    app.wait_for("编辑")?;
    Ok(())
}

#[test]
fn project_to_document_to_task_journey_survives_restart() -> Result<(), String> {
    let path = temp_db("first-slice");
    seed(&path, "2026-11-20 09:00", |ws| {
        let book = ws.create_knowledge_base("发布会手册").expect("kb");
        let group = ws.create_catalog_node(book.id, None, "第一章").expect("group");
        ws.create_project("发布会", "#547093", "🚀", Some(book.id), Some(group.id))
            .expect("project");
        let doc = ws
            .create_document(book.id, Some(group.id), "筹备清单")
            .expect("doc");
        ws.save_document(doc.id, "筹备清单", "- [ ] 确认场地")
            .expect("seed body");
    });

    let mut app = start_sized(&path, "2026-11-20 09:00", 1440.0);

    // 1. Open the Project from the sidebar.
    open_project(&mut app)?;
    app.wait_for("发布会手册 / 第一章")?;

    // 2. Enter its linked Knowledge Base Document.
    open_linked_document(&mut app, "筹备清单")?;
    app.wait_for("确认场地")?;

    // 3. Edit and promote the Checklist Item to a Task in this Project.
    app.press("编辑")?;
    app.wait_for("完成")?;
    app.wait_for("转为任务")?;
    app.press("转为任务")?;
    app.wait_for("新任务存入")?;
    app.press("项目 · 发布会")?;
    app.wait_for("打开任务 确认场地")?;
    assert!(
        !circle_checked(&app, "完成 确认场地"),
        "the Linked Task Card starts unchecked"
    );
    app.wait_for("label:收件箱 0 项任务")?;

    // 4. Schedule it for Today through the Task Detail.
    app.press("打开任务 确认场地")?;
    app.wait_for("任务详情")?;
    app.type_text("text:排期日 (YYYY-MM-DD)", "2026-11-20")?;
    app.wait_for("label:排期日")?;
    app.press("切换上下文面板")?;
    app.wait_for_gone("任务速览", Duration::from_secs(2))?;

    // 5. Complete it in Today.
    app.press("id:nav-今天")?;
    app.wait_for("id:date-strip")?;
    app.wait_for("完成 确认场地 >> nth=0")?;
    app.press("完成 确认场地 >> nth=0")?;
    assert!(
        circle_checked(&app, "完成 确认场地 >> nth=0"),
        "Today shows the completed circle"
    );

    // 6. The Document's Linked Task Card shows the same completion.
    open_project(&mut app)?;
    open_linked_document(&mut app, "筹备清单")?;
    assert!(
        circle_checked(&app, "完成 确认场地"),
        "the Document's Linked Task Card shows the synchronized completion"
    );

    // 7. The Project Task List shows the same completion.
    app.press("任务列表")?;
    app.wait_for("已完成")?;
    app.wait_for("完成 确认场地")?;
    assert!(
        circle_checked(&app, "完成 确认场地"),
        "the Project Task List shows the synchronized completion"
    );

    // 8. Restart against the same SQLite workspace: full consistency.
    drop(app);
    let mut app = start_sized(&path, "2026-11-20 09:30", 1440.0);

    // Today still lists it as completed.
    app.wait_for("今天")?;
    app.wait_for("id:date-strip")?;
    assert!(
        circle_checked(&app, "完成 确认场地 >> nth=0"),
        "the completion survived the restart on Today"
    );

    // The Document's Linked Task Card still agrees.
    open_project(&mut app)?;
    open_linked_document(&mut app, "筹备清单")?;
    assert!(
        circle_checked(&app, "完成 确认场地"),
        "the Document's card survived the restart"
    );

    // The Project Task List still agrees.
    app.press("任务列表")?;
    app.wait_for("已完成")?;
    app.wait_for("完成 确认场地")?;
    assert!(
        circle_checked(&app, "完成 确认场地"),
        "the Project Task List survived the restart"
    );

    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn document_draft_survives_switching_tabs_before_autosave() -> Result<(), String> {
    let path = temp_db("draft-tabs");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        let doc = ws.create_document(book.id, None, "旧标题").unwrap();
        ws.save_document(doc.id, "旧标题", "原文").unwrap();
        doc.id
    });
    let mut app = start_with_clock(
        &path,
        now,
        1440.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.press("打开知识库 手册")?;
    app.press("id:catalog-tree >> text:旧标题")?;
    app.press("编辑")?;
    app.type_text("label:文档标题", "已更新")?;
    app.type_text("label:文档正文", "未保存的正文")?;
    app.press("新建标签页")?;
    let stored = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!(stored.title, "旧标题");
    assert_eq!(stored.body, "原文");
    app.press("label:标签页 旧标题")?;
    app.wait_for("text:旧标题已更新")?;
    app.wait_for("未保存的正文原文")?;
    app.run_for(Duration::from_millis(600))?;
    let first_save = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!(first_save.title, "旧标题已更新");
    app.type_text("label:文档标题", "二次")?;
    app.run_for(Duration::from_millis(330))?;
    app.type_text("label:文档标题", "定稿")?;
    app.run_for(Duration::from_millis(300))?;
    let stored = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!(
        stored.title, "旧标题已更新",
        "the earlier timer cannot save a newer edit"
    );
    app.run_for(Duration::from_millis(600))?;
    drop(app);
    let reopened = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!(reopened.title, "旧标题已更新二次定稿");
    assert_eq!(reopened.body.trim(), "未保存的正文原文");
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn project_document_conflict_survives_tab_switch_and_requires_an_explicit_choice()
-> Result<(), String> {
    let path = temp_db("project-draft-conflict");
    let now = "2026-11-20 09:00";
    let (id, other_id) = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_project("修订", "#547093", "", Some(book.id), None)
            .unwrap();
        let doc = ws.create_document(book.id, None, "项目文档").unwrap();
        ws.save_document(doc.id, "项目文档", "原文").unwrap();
        let other = ws.create_document(book.id, None, "另一篇文档").unwrap();
        ws.save_document(other.id, "另一篇文档", "另一篇正文")
            .unwrap();
        (doc.id, other.id)
    });
    let mut app = start_with_clock(
        &path,
        now,
        1440.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    open_project(&mut app)?;
    open_linked_document(&mut app, "项目文档")?;
    app.press("编辑")?;
    app.type_text("label:文档标题", "草稿")?;
    app.type_text("label:文档正文", "第一段")?;
    seed(&path, now, |ws| {
        ws.save_document(id, "外部标题", "外部正文").unwrap()
    });
    app.press("新建标签页")?;
    app.run_for(Duration::from_millis(600))?;
    app.press("id:nav-知识库")?;
    app.press("打开知识库 手册")?;
    app.press("id:catalog-tree >> text:外部标题")?;
    app.wait_for("id:project-view")?;
    app.wait_for("text:项目文档草稿")?;
    app.wait_for("第一段原文")?;
    app.wait_for("版本冲突 · 草稿已保留")?;

    // Neither navigation nor canceling the conflict decision overwrites the external writer.
    app.press("id:catalog-tree >> text:另一篇文档")?;
    app.wait_for("text:项目文档草稿")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("取消".to_owned()));
    app.press("处理冲突…")?;
    let stored = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!(
        (stored.title.as_str(), stored.body.as_str()),
        ("外部标题", "外部正文")
    );

    // Confirm only against the version encountered by the failed save.
    seed(&path, now, |ws| {
        ws.save_document(id, "再次修改", "外部第二版").unwrap()
    });
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("用草稿覆盖".to_owned()));
    app.press("处理冲突…")?;
    let stored = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!(stored.body, "外部第二版");
    app.wait_for("版本冲突 · 草稿已保留")?;
    app.press("处理冲突…")?;
    app.wait_for("已自动保存")?;
    app.type_text("label:文档标题", "定稿")?;
    app.press("id:catalog-tree >> text:另一篇文档")?;
    app.wait_for("另一篇正文")?;
    drop(app);

    let (reopened, other) = seed(&path, now, |ws| {
        (
            ws.document(id).unwrap().unwrap(),
            ws.document(other_id).unwrap().unwrap(),
        )
    });
    assert_eq!(reopened.title, "项目文档草稿定稿");
    assert_eq!(reopened.body.trim(), "第一段原文");
    assert_eq!(other.body, "另一篇正文");
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn editor_guard_saves_before_back_forward_same_tab_navigation_and_close() -> Result<(), String> {
    let path = temp_db("guard-navigation");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_document(book.id, None, "导航文档").unwrap().id
    });
    let mut app = start_with_clock(
        &path,
        now,
        1440.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.press("打开知识库 手册")?;
    app.press("id:catalog-tree >> text:导航文档")?;
    app.press("id:nav-待办")?;
    app.press("后退")?;
    app.press("编辑")?;
    app.type_text("label:文档标题", "前进")?;
    app.press("前进")?;
    app.wait_for("暂无任务")?;
    assert_eq!(
        seed(&path, now, |ws| ws.document(id).unwrap().unwrap().title),
        "导航文档前进"
    );

    app.press("后退")?;
    app.press("编辑")?;
    app.type_text("label:文档标题", "后退")?;
    app.press("后退")?;
    app.wait_for("label:标签页 手册")?;
    assert_eq!(
        seed(&path, now, |ws| ws.document(id).unwrap().unwrap().title),
        "导航文档前进后退"
    );

    app.press("前进")?;
    app.press("编辑")?;
    app.type_text("label:文档标题", "切换")?;
    app.press("id:nav-日历")?;
    app.wait_for("label:标签页 日历")?;
    assert_eq!(
        seed(&path, now, |ws| ws.document(id).unwrap().unwrap().title),
        "导航文档前进后退切换"
    );

    app.press("后退")?;
    app.press("编辑")?;
    app.type_text("label:文档正文", "关闭前的正文")?;
    app.press("关闭标签页")?;
    app.wait_for("id:start-heading")?;
    drop(app);
    let stored = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!(stored.body.trim(), "关闭前的正文");
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn editor_guard_focuses_a_background_draft_on_trash_failure_and_allows_retry() -> Result<(), String> {
    let path = temp_db("guard-background-trash");
    let now = "2026-11-20 09:00";
    let (book_id, id) = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        let doc = ws.create_document(book.id, None, "待回收文档").unwrap();
        (book.id, doc.id)
    });
    let mut app = start_with_clock(
        &path,
        now,
        1440.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.press("打开知识库 手册")?;
    app.press("id:catalog-tree >> text:待回收文档")?;
    app.press("编辑")?;
    app.type_text("label:文档正文", "回收前的草稿")?;
    app.press("新建标签页")?;
    app.press("id:nav-知识库")?;

    // Fail only the Document write. Trash must leave the background route and draft intact.
    let writer = rusqlite::Connection::open(&path).map_err(|error| error.to_string())?;
    writer
        .execute_batch(
            "CREATE TRIGGER reject_draft BEFORE UPDATE OF body ON documents
             BEGIN SELECT RAISE(ABORT, 'fixture: cannot save body'); END;",
        )
        .map_err(|error| error.to_string())?;
    app.press("更多 手册")?;
    app.press("移入回收站")?;
    app.wait_for("保存失败 · 草稿已保留")?;
    app.wait_for("回收前的草稿")?;
    assert!(seed(&path, now, |ws| ws
        .trashed_knowledge_bases()
        .unwrap()
        .is_empty()));
    writer
        .execute_batch("DROP TRIGGER reject_draft")
        .map_err(|error| error.to_string())?;
    drop(writer);

    app.press("重试")?;
    app.wait_for("已自动保存")?;
    app.type_text("label:文档标题", "定稿")?;
    app.press("id:nav-知识库")?;
    app.press("更多 手册")?;
    app.press("移入回收站")?;
    app.wait_for_gone("label:标签页 待回收文档定稿", Duration::from_secs(2))?;
    app.press("id:nav-回收站")?;
    app.wait_for("手册")?;
    drop(app);

    seed(&path, now, |ws| {
        assert!(
            ws.trashed_knowledge_bases()
                .unwrap()
                .iter()
                .any(|book| book.id == book_id)
        );
        ws.restore_knowledge_base(book_id).unwrap();
        let stored = ws.document(id).unwrap().unwrap();
        assert_eq!(stored.title, "待回收文档定稿");
        assert_eq!(stored.body.trim(), "回收前的草稿");
    });
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn editor_guard_waits_for_title_and_body_composition_before_leaving() -> Result<(), String> {
    let path = temp_db("guard-composition");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_document(book.id, None, "输入法文档").unwrap().id
    });
    let mut app = start_with_clock(
        &path,
        now,
        1440.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.press("打开知识库 手册")?;
    app.press("id:catalog-tree >> text:输入法文档")?;
    app.press("编辑")?;
    app.compose("label:文档标题", "weiqueren")?;
    app.press("后退")?;
    app.wait_for("请先确认输入法文字")?;
    app.wait_for("label:文档标题")?;
    app.compose("label:文档标题", "")?;
    app.type_text("label:文档标题", "标题")?;
    app.compose("label:文档正文", "weiqueren")?;
    app.press("关闭标签页")?;
    app.wait_for("请先确认输入法文字")?;
    let stored = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!(stored.title, "输入法文档");
    assert!(stored.body.is_empty());

    app.compose("label:文档正文", "")?;
    app.type_text("label:文档正文", "确认正文")?;
    app.press("关闭标签页")?;
    app.wait_for("id:start-heading")?;
    drop(app);
    let stored = seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    assert_eq!(stored.title, "输入法文档标题");
    assert_eq!(stored.body.trim(), "确认正文");
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn editor_guard_keeps_a_background_project_draft_reachable_during_rebind() -> Result<(), String> {
    let path = temp_db("guard-project-rebind");
    let now = "2026-11-20 09:00";
    let (book_id, project_id, document_id) = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        let project = ws
            .create_project("修订", "#547093", "", Some(book.id), None)
            .unwrap();
        let doc = ws.create_document(book.id, None, "项目文档").unwrap();
        (book.id, project.id, doc.id)
    });
    let mut app = start_with_clock(
        &path,
        now,
        1440.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    open_project(&mut app)?;
    open_linked_document(&mut app, "项目文档")?;
    app.press("编辑")?;
    app.type_text("label:文档正文", "待保存的项目草稿")?;
    app.press("固定标签页")?;
    app.press("项目菜单")?;
    app.press("编辑与关联")?;
    app.wait_for("编辑项目")?;
    app.press("暂不关联")?;
    seed(&path, now, |ws| {
        ws.save_document(document_id, "项目文档", "另一处保存的正文")
            .unwrap();
    });

    app.press("id:project-save")?;
    assert_eq!(
        seed(&path, now, |ws| ws.project(project_id).unwrap().unwrap().linked_book_id),
        Some(book_id),
        "rebinding would hide the background project's unresolved Document draft"
    );
    app.wait_for("待保存的项目草稿")?;
    app.wait_for("版本冲突 · 草稿已保留")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("用草稿覆盖".to_owned()));
    app.press("处理冲突…")?;
    app.wait_for("已自动保存")?;
    app.press("项目菜单")?;
    app.press("编辑与关联")?;
    app.press("暂不关联")?;
    app.press("id:project-save")?;
    app.wait_for("还没有关联知识库")?;
    drop(app);

    seed(&path, now, |ws| {
        assert!(ws.project_document_target(project_id).unwrap().is_none());
        assert_eq!(
            ws.document(document_id).unwrap().unwrap().body.trim(),
            "待保存的项目草稿"
        );
    });
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn continuous_document_edits_save_and_create_one_checkpoint_before_restart() -> Result<(), String> {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().join("continuous.sqlite3");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_project("修订", "#547093", "", Some(book.id), None)
            .unwrap();
        let doc = ws.create_document(book.id, None, "项目文档").unwrap();
        ws.save_document(doc.id, "项目文档", "原文").unwrap().id
    });
    let mut app = start_with_clock(
        &path,
        now,
        1440.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    open_project(&mut app)?;
    open_linked_document(&mut app, "项目文档")?;
    app.press("编辑")?;

    let document = || seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    let revisions = || seed(&path, now, |ws| ws.document_revisions(id).unwrap());
    for edit in 0..=127 {
        app.type_text("label:文档正文", "x")?;
        if edit == 10 {
            assert_eq!(document().body, "原文", "still pending at 4.8 s");
            app.fast_forward(Duration::from_millis(200))?;
            assert_eq!(document().body.trim(), format!("{}原文", "x".repeat(11)));
            app.fast_forward(Duration::from_millis(280))?;
        } else {
            if edit == 124 {
                assert!(revisions().is_empty(), "no history before 60 s");
            }
            app.fast_forward(Duration::from_millis(480))?;
        }
        if edit == 124 {
            let committed = document();
            let history = revisions();
            assert_eq!(history.len(), 1, "first checkpoint is due at 60 s");
            assert_eq!(
                history[0].body, committed.body,
                "checkpoint uses committed text"
            );
            assert_eq!(committed.body.trim(), format!("{}原文", "x".repeat(121)));
        }
    }
    let checkpoint = revisions().remove(0);
    app.press("完成")?;
    app.wait_for("编辑")?;
    let final_body = format!("{}原文", "x".repeat(128));
    assert_eq!(document().body.trim(), final_body);
    drop(app);

    let mut app = start_sized(&path, now, 1440.0);
    open_project(&mut app)?;
    open_linked_document(&mut app, "项目文档")?;
    app.wait_for(&final_body)?;
    assert_eq!(
        seed(&path, now, |ws| ws
            .document_revision(checkpoint.id)
            .unwrap()),
        Some(checkpoint)
    );
    Ok(())
}

#[test]
fn document_and_checkpoint_failures_retry_independently() -> Result<(), String> {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().join("failure.sqlite3");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_project("修订", "#547093", "", Some(book.id), None)
            .unwrap();
        let doc = ws.create_document(book.id, None, "故障处理").unwrap();
        ws.save_document(doc.id, "故障处理", "原文").unwrap().id
    });
    // Two independent write faults on the fixture file. Read every outcome
    // through Workspace on a separate connection.
    let faults = rusqlite::Connection::open(&path).unwrap();
    faults
        .execute_batch(
            "CREATE TRIGGER reject_document BEFORE UPDATE OF body ON documents
               BEGIN SELECT RAISE(ABORT, 'fixture: reject document'); END;
             CREATE TRIGGER reject_history BEFORE INSERT ON document_revisions
               BEGIN SELECT RAISE(ABORT, 'fixture: reject history'); END;",
        )
        .unwrap();
    let mut app = start_with_clock(
        &path,
        now,
        1440.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    open_project(&mut app)?;
    open_linked_document(&mut app, "故障处理")?;
    app.press("编辑")?;
    app.type_text("label:文档正文", "确认稿")?;

    let document = || seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    let revisions = || seed(&path, now, |ws| ws.document_revisions(id).unwrap());
    app.fast_forward(Duration::from_millis(550))?;
    assert!(!app.shows("保存失败 · 草稿已保留"));
    app.fast_forward(Duration::from_millis(50))?;
    app.wait_for("保存失败 · 草稿已保留")?;
    app.wait_for("确认稿原文")?;
    assert_eq!(document().body, "原文");
    assert!(revisions().is_empty());

    faults
        .execute_batch("DROP TRIGGER reject_document")
        .unwrap();
    app.fast_forward(Duration::from_secs(4))?;
    assert_eq!(document().body, "原文", "no immediate retry after failure");
    app.fast_forward(Duration::from_secs(1))?;
    app.wait_for("已自动保存")?;
    let committed = document();
    assert_eq!(committed.body.trim(), "确认稿原文");
    app.fast_forward(Duration::from_millis(4400))?;
    assert!(revisions().is_empty(), "the history write is still blocked");
    assert_eq!(document(), committed);

    // Restore history writes and replace the current body from a separate
    // writer. The pending checkpoint still belongs to the confirmed commit.
    faults.execute_batch("DROP TRIGGER reject_history").unwrap();
    seed(&path, now, |ws| {
        ws.save_document(id, "外部标题", "外部正文").unwrap()
    });
    app.type_text("label:文档正文", "未保存")?;
    app.fast_forward(Duration::from_secs(4))?;
    app.wait_for("版本冲突 · 草稿已保留")?;
    assert!(
        revisions().is_empty(),
        "history retries are paced independently"
    );
    app.fast_forward(Duration::from_secs(1))?;
    let history = revisions();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].title, committed.title);
    assert_eq!(history[0].body, committed.body);
    assert_eq!(document().body, "外部正文");
    app.fast_forward(Duration::from_secs(70))?;
    assert_eq!(
        revisions(),
        history,
        "unchanged commits produce no duplicate"
    );
    Ok(())
}

#[test]
fn document_checkpoint_waits_for_confirmed_composition() -> Result<(), String> {
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().join("composition.sqlite3");
    let now = "2026-11-20 09:00";
    let id = seed(&path, now, |ws| {
        let book = ws.create_knowledge_base("手册").unwrap();
        ws.create_project("修订", "#547093", "", Some(book.id), None)
            .unwrap();
        let doc = ws.create_document(book.id, None, "输入法").unwrap();
        ws.save_document(doc.id, "输入法", "原文").unwrap().id
    });
    let mut app = start_with_clock(
        &path,
        now,
        1440.0,
        nsh_engine::Clock::manual(std::time::SystemTime::UNIX_EPOCH),
    );
    open_project(&mut app)?;
    open_linked_document(&mut app, "输入法")?;
    app.press("编辑")?;
    app.type_text("label:文档正文", "先写")?;
    app.fast_forward(Duration::from_millis(600))?;
    let document = || seed(&path, now, |ws| ws.document(id).unwrap().unwrap());
    let revisions = || seed(&path, now, |ws| ws.document_revisions(id).unwrap());
    assert_eq!(document().body.trim(), "先写原文");

    app.compose("label:文档正文", "zhong")?;
    app.fast_forward(Duration::from_secs(60))?;
    assert_eq!(document().body.trim(), "先写原文");
    assert!(revisions().is_empty());

    app.type_text("label:文档正文", "中")?;
    app.fast_forward(Duration::from_millis(600))?;
    let committed = document();
    assert_eq!(committed.body.trim(), "先写中原文");
    app.fast_forward(Duration::from_secs(10))?;
    let history = revisions();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].body, committed.body);
    app.press("完成")?;
    assert_eq!(revisions(), history);
    Ok(())
}

#[test]
fn restored_catalog_branch_survives_ancestor_purge_and_restart() -> Result<(), String> {
    let path = temp_db("catalog-branch");
    let (book_id, ancestor_id, branch_id, project_id, first_id, second_id, revision, discarded_id) =
        seed(&path, "2026-11-20 09:00", |ws| {
            let book = ws.create_knowledge_base("设计手册").unwrap();
            let ancestor = ws.create_catalog_node(book.id, None, "旧版目录").unwrap();
            let branch = ws
                .create_catalog_node(book.id, Some(ancestor.id), "保留分组")
                .unwrap();
            let discarded = ws
                .create_document(book.id, Some(ancestor.id), "废弃附录")
                .unwrap();
            let second = ws
                .create_document(book.id, Some(branch.id), "实施步骤")
                .unwrap();
            ws.save_document(second.id, "实施步骤", "先确认现场条件")
                .unwrap();
            let first = ws
                .create_document(book.id, Some(branch.id), "设计说明")
                .unwrap();
            ws.save_document(first.id, "设计说明", "初稿的设计要求")
                .unwrap();
            let revision = ws.save_document_revision(first.id, Some("评审稿")).unwrap();
            ws.save_document(first.id, "设计说明", "定稿的设计要求")
                .unwrap();
            let project = ws
                .create_project("改建设计", "#547093", "📌", Some(book.id), Some(branch.id))
                .unwrap();
            ws.trash_catalog_node(ancestor.id).unwrap();
            (
                book.id,
                ancestor.id,
                branch.id,
                project.id,
                first.id,
                second.id,
                revision,
                discarded.id,
            )
        });

    let mut app = start_sized(&path, "2026-11-20 09:15", 1440.0);
    open_project(&mut app)?;
    app.press("关联文档")?;
    app.wait_for("关联目录「保留分组」在回收站中")?;
    app.press("id:project-restore-node")?;
    app.wait_for("id:catalog-tree >> text:设计说明")?;
    seed(&path, "2026-11-20 09:15", |ws| {
        assert_eq!(ws.catalog_node(branch_id).unwrap().unwrap().parent_id, None);
        assert!(ws.catalog_node_is_trashed(ancestor_id).unwrap());
    });
    app.press("id:nav-回收站")?;
    app.wait_for("旧版目录")?;
    app.press(&format!("id:node-delete-{ancestor_id}"))?;
    app.wait_for("彻底删除目录？")?;
    app.press("确认删除")?;
    app.wait_for("回收站是空的")?;
    drop(app);

    let mut app = start_sized(&path, "2026-11-20 09:30", 1440.0);
    open_project(&mut app)?;
    app.wait_for("设计手册 / 保留分组")?;
    open_linked_document(&mut app, "设计说明")?;
    app.wait_for("定稿的设计要求")?;
    app.press("id:catalog-tree >> text:实施步骤")?;
    app.wait_for("先确认现场条件")?;

    seed(&path, "2026-11-20 09:30", |ws| {
        let target = ws.project_document_target(project_id).unwrap().unwrap();
        assert_eq!(
            (target.book_id, target.group_node_id),
            (book_id, Some(branch_id))
        );
        let outline = ws.catalog_outline(book_id).unwrap();
        assert_eq!(
            outline
                .iter()
                .map(|entry| (entry.node.document_id, entry.depth))
                .collect::<Vec<_>>(),
            [(None, 0), (Some(first_id), 1), (Some(second_id), 1)]
        );
        assert_eq!(
            (outline[0].node.id, outline[0].node.parent_id),
            (branch_id, None)
        );
        assert_eq!(ws.document_revision(revision.id).unwrap(), Some(revision));
        assert!(ws.catalog_node(ancestor_id).unwrap().is_none());
        assert!(ws.document(discarded_id).unwrap().is_none());
    });

    app.press("id:catalog-tree >> text:设计说明")?;
    app.wait_for("定稿的设计要求")?;
    app.press("本地历史版本")?;
    app.wait_for("评审稿")?;
    app.press("恢复 评审稿")?;
    app.wait_for("初稿的设计要求")?;
    drop(app);
    std::fs::remove_file(path).map_err(|err| err.to_string())
}

#[test]
fn trashing_a_project_updates_all_tabs_and_keeps_its_tasks() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|err| err.to_string())?;
    let path = dir.path().join("workspace.sqlite3");
    let now = "2026-11-20 09:00";
    let (project_id, task_id) = seed(&path, now, |ws| {
        let project = ws
            .create_project("发布计划", "#547093", "📌", None, None)
            .unwrap();
        let task = ws
            .create_task(&kanon_native::domain::NewTask {
                title: "联系供应商".to_owned(),
                project_id: Some(project.id),
                ..Default::default()
            })
            .unwrap();
        (project.id, task.task.id)
    });
    let mut app = start_sized(&path, now, 1440.0);
    let edit_project = |app: &mut Headless| -> Result<(), String> {
        app.press("项目菜单")?;
        app.press("编辑与关联")?;
        app.wait_for("编辑项目")?;
        Ok(())
    };

    // Leave both Project routes in the first tab's forward history and the
    // second tab's back history, between unrelated destinations.
    open_project(&mut app)?;
    edit_project(&mut app)?;
    app.press("id:nav-知识库")?;
    for _ in 0..3 {
        app.press("后退")?;
    }
    app.wait_for("id:date-strip")?;
    app.press("新建标签页")?;
    open_project(&mut app)?;
    edit_project(&mut app)?;
    app.press("id:nav-即将到来")?;

    // Close an unrelated tab, then a Project tab. Leave an editor open in
    // the background and Trash the Project from its display tab.
    app.press("新建标签页")?;
    app.press("id:nav-日历")?;
    app.press("label:关闭标签页 >> nth=2")?;
    app.press("新建标签页")?;
    open_project(&mut app)?;
    app.press("label:关闭标签页 >> nth=2")?;
    app.press("新建标签页")?;
    open_project(&mut app)?;
    edit_project(&mut app)?;
    app.press("新建标签页")?;
    open_project(&mut app)?;
    app.press("id:nav-小记")?;
    app.press("后退")?;
    app.press("项目菜单")?;
    app.press("移入回收站")?;

    app.wait_for("id:tasks-list >> text:未排期")?;
    app.wait_for("id:tasks-list >> text:联系供应商")?;
    assert_eq!(app.screen().count("label:标签页 待办")?, 2);
    assert!(!app.screen().matches("id:project-view")?);
    assert!(!app.screen().matches("id:project-quick-add")?);
    assert!(!app.screen().matches("id:sidebar-project")?);
    seed(&path, now, |ws| {
        assert_eq!(
            ws.task(task_id).unwrap().unwrap().task.project_id,
            Some(project_id)
        );
    });

    // The display tab keeps its unrelated forward entry and both fallback
    // tabs keep their positions relative to Today and Upcoming.
    let active_tab = |app: &Headless, index| {
        app.screen()
            .selected(&format!("id:tab-strip >> label:/^标签页 / >> nth={index}"))
    };
    assert!(active_tab(&app, 3)?);
    app.press("前进")?;
    app.wait_for("label:标签页 小记")?;
    app.press("label:标签页 待办")?;
    assert!(active_tab(&app, 2)?);
    app.wait_for("id:tasks-list >> text:未排期")?;
    app.wait_for("id:tasks-list >> text:联系供应商")?;

    app.press("label:标签页 今天")?;
    assert!(active_tab(&app, 0)?);
    app.press("前进")?;
    app.wait_for("全部知识库")?;
    app.press("后退")?;
    app.wait_for("id:date-strip")?;
    app.press("label:标签页 即将到来")?;
    assert!(active_tab(&app, 1)?);
    app.press("后退")?;
    app.wait_for("label:标签页 开始")?;
    app.press("前进")?;
    app.wait_for("label:标签页 即将到来")?;

    app.press("全局搜索")?;
    app.type_text("label:搜索工作区", ">> 恢复关闭的标签页")?;
    app.press("恢复关闭的标签页")?;
    app.wait_for("label:标签页 日历")?;

    app.press("id:nav-回收站")?;
    app.press(&format!("id:project-restore-{project_id}"))?;
    open_project(&mut app)?;
    app.press("任务列表")?;
    app.wait_for("打开任务 联系供应商")?;
    Ok(())
}
