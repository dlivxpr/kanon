//! Desktop integration tests (#46): auxiliary mouse clicks (`on_aux_click`),
//! macOS application/Dock menus, and Settings Data & Backup `reveal_path`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use nsh_app_kanon::AppProps;
use nsh_app_kanon::domain::{FixedClock, LocalDateTime, Workspace};
use nsh_core::MouseButton;
use nsh_core::file_dialog::FileRequest;
use nsh_core::platform::Os;
use nsh_engine::{EngineConfig, Environment, Points, Root, Size};
use nsh_testing::Headless;

const NOW: &str = "2026-11-20 09:00";

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-desktop-{name}-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

fn start(path: &std::path::Path, now: &str, os: Os) -> Headless {
    start_with_env(path, now, os, false)
}

fn start_with_env(path: &std::path::Path, now: &str, os: Os, file_requests: bool) -> Headless {
    let path = path.to_string_lossy().into_owned();
    let now = now.to_owned();
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        environment: Environment {
            os,
            reduce_motion: true,
            file_requests,
            ..Default::default()
        },
        ..EngineConfig::new(Root::new::<nsh_app_kanon::App>(move || AppProps {
            workspace_path: Some(path.clone()).into(),
            fixed_now: Some(now.clone()).into(),
        }))
    })
    .expect("start Kanon headless")
}

fn seed<T>(path: &std::path::Path, now: &str, setup: impl FnOnce(&mut Workspace) -> T) -> T {
    let clock = FixedClock::at(LocalDateTime::parse(now).expect("valid fixed datetime"));
    let mut ws = Workspace::open(path, clock).expect("seed workspace");
    let value = setup(&mut ws);
    drop(ws);
    value
}

#[test]
fn aux_click_middle_closes_unpinned_tab_and_ignores_pinned_tab() -> Result<(), String> {
    let path = temp_db("aux-tab-close");
    let mut app = start(&path, NOW, Os::MacOs);
    app.wait_for("id:date-strip")?;

    // Open a second tab (id 2: Start) and close it with middle click.
    app.press_key("mod+t")?;
    app.wait_for("id:tab-chip-2")?;
    app.wait_for("text:模板中心")?;
    app.press_button("id:tab-chip-2", None, MouseButton::Middle)?;
    app.wait_for_gone("id:tab-chip-2", Duration::from_secs(2))?;
    app.wait_for("id:date-strip")?;

    // Open tab 3, pin it, and verify middle click ignores the pinned tab.
    app.press_key("mod+t")?;
    app.wait_for("id:tab-chip-3")?;
    app.press("id:tab-chip-3 >> label:固定标签页")?;
    app.press_button("id:tab-chip-3", None, MouseButton::Middle)?;
    app.settle();
    assert!(
        app.screen().matches("id:tab-chip-3")?,
        "middle-clicking a pinned tab must leave it open"
    );

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn aux_click_middle_opens_sidebar_projects_kbs_and_catalog_nodes_in_new_tab() -> Result<(), String> {
    let path = temp_db("aux-open-new-tab");
    seed(&path, NOW, |ws| {
        ws.create_project("研发项目", "#4a6fa5", "🚀", None, None)
            .expect("project");
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "指南").expect("doc");
        ws.save_document(doc.id, "指南", "正文内容")
            .expect("save doc");
    });

    let mut app = start(&path, NOW, Os::MacOs);
    app.wait_for("id:date-strip")?;

    // 1. Middle-click main sidebar nav item -> opens Tasks in a new tab (tab 2), keeping tab 1 on Today.
    app.press_button("id:nav-待办", None, MouseButton::Middle)?;
    app.wait_for("id:tab-chip-2")?;
    app.wait_for("label:标签页 待办")?;
    app.press_key("mod+1")?;
    app.wait_for("id:date-strip")?;

    // 2. Middle-click sidebar Project -> opens Project in tab 3, keeping tab 1 on Today.
    app.press_button("id:sidebar-project", None, MouseButton::Middle)?;
    app.wait_for("id:tab-chip-3")?;
    app.wait_for("label:标签页 研发项目")?;
    app.press_key("mod+1")?;
    app.wait_for("id:date-strip")?;

    // 3. Middle-click sidebar Knowledge Base -> opens Book in tab 4, keeping tab 1 on Today.
    app.press_button("label:手册", None, MouseButton::Middle)?;
    app.wait_for("id:tab-chip-4")?;
    app.wait_for("id:catalog-tree")?;
    app.press_key("mod+1")?;
    app.wait_for("id:date-strip")?;

    // 4. Open KB Shelf in tab 1, then middle-click a Book card -> opens Book in tab 5 without replacing tab 1's shelf.
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press_button("label:打开知识库 手册", None, MouseButton::Middle)?;
    app.wait_for("id:tab-chip-5")?;
    app.wait_for("id:catalog-tree")?;
    app.press_key("mod+1")?;
    app.wait_for("全部知识库")?;

    // 5. Switch to Book tab 5, middle-click Catalog Node "指南" -> opens Document in tab 6 while tab 5 remains Book Home.
    app.press("id:tab-chip-5 >> label:标签页 手册")?;
    app.wait_for("id:catalog-tree >> text:指南")?;
    app.press_button("id:catalog-tree >> text:指南", None, MouseButton::Middle)?;
    app.wait_for("id:tab-chip-6")?;
    app.wait_for("收藏文档")?;
    app.press("id:tab-chip-5 >> label:标签页 手册")?;
    app.wait_for("text:这本知识库还没有简介。")?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn aux_click_back_and_forward_navigate_active_tab_history() -> Result<(), String> {
    let path = temp_db("aux-history");
    let mut app = start(&path, NOW, Os::MacOs);
    app.wait_for("id:date-strip")?;

    // Navigate Today -> Tasks -> Start on tab 1.
    app.press("id:nav-待办")?;
    app.wait_for("text:没有未完成的任务")?;
    app.press("id:nav-开始")?;
    app.wait_for("text:模板中心")?;

    // Mouse Back button anywhere in the workbench goes back Start -> Tasks -> Today.
    app.press_button("id:workbench-root", None, MouseButton::Back)?;
    app.wait_for("text:没有未完成的任务")?;
    app.press_button("id:workbench-root", None, MouseButton::Back)?;
    app.wait_for("id:date-strip")?;

    // Mouse Forward button goes forward Today -> Tasks -> Start.
    app.press_button("id:workbench-root", None, MouseButton::Forward)?;
    app.wait_for("text:没有未完成的任务")?;
    app.press_button("id:workbench-root", None, MouseButton::Forward)?;
    app.wait_for("text:模板中心")?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

fn has_reveal_path(requests: &[FileRequest], expected: &Path) -> bool {
    let expected_canonical = std::fs::canonicalize(expected).unwrap_or_else(|_| expected.to_path_buf());
    requests.iter().any(|req| match req {
        FileRequest::RevealPath(actual) => {
            actual == expected
                || std::fs::canonicalize(actual).unwrap_or_else(|_| actual.clone())
                    == expected_canonical
        }
        _ => false,
    })
}

#[test]
fn settings_data_page_reveals_workspace_and_backup_paths_on_macos_and_windows()
-> Result<(), String> {
    let path = temp_db("reveal-path");
    let backup_path = temp_db("reveal-backup");

    // macOS: reveal workspace path and newly exported backup path ("在访达中显示").
    let mut mac = start_with_env(&path, NOW, Os::MacOs, true);
    mac.wait_for("id:date-strip")?;
    mac.press_key("mod+,")?;
    mac.wait_for("label:数据与备份")?;
    mac.press("label:数据与备份")?;
    mac.wait_for("id:reveal-workspace-path")?;
    mac.wait_for("id:reveal-workspace-path >> text:在访达中显示")?;
    mac.press("id:reveal-workspace-path")?;
    mac.settle();
    assert!(
        has_reveal_path(mac.screen().file_requests(), &path),
        "expected RevealPath for workspace DB, got {:?}",
        mac.screen().file_requests()
    );

    mac.on_pick_save_path(Some(backup_path.clone()))?;
    mac.press("text:导出备份")?;
    mac.wait_for("id:reveal-export-path")?;
    mac.wait_for("id:reveal-export-path >> text:在访达中显示")?;
    mac.press("id:reveal-export-path")?;
    mac.settle();
    assert!(
        has_reveal_path(mac.screen().file_requests(), &backup_path),
        "expected RevealPath for exported backup, got {:?}",
        mac.screen().file_requests()
    );
    drop(mac);

    // Windows: reveal button shows "在文件资源管理器中显示" and invokes reveal_path.
    let mut win = start_with_env(&path, NOW, Os::Windows, true);
    win.wait_for("id:date-strip")?;
    win.press_key("mod+,")?;
    win.wait_for("label:数据与备份")?;
    win.press("label:数据与备份")?;
    win.wait_for("id:reveal-workspace-path")?;
    win.wait_for("id:reveal-workspace-path >> text:在文件资源管理器中显示")?;
    win.press("id:reveal-workspace-path")?;
    win.settle();
    assert!(
        has_reveal_path(win.screen().file_requests(), &path),
        "expected RevealPath on Windows, got {:?}",
        win.screen().file_requests()
    );
    drop(win);

    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(backup_path);
    Ok(())
}
