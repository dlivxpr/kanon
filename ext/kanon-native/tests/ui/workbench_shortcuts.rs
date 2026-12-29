//! Global workbench shortcuts end to end (docs/ui-design.md §7): every
//! global shortcut triggers its expected action through the live workbench,
//! and the Settings 快捷键 page shows the platform's shortcut chips — driven
//! purely through the public App UI surface.

use std::path::PathBuf;
use std::time::Duration;

use kanon_native::AppProps;
use kanon_native::domain::{FixedClock, LocalDateTime, Workspace};
use nsh_core::platform::Os;
use nsh_engine::{EngineConfig, Environment, Points, Root, Size};
use nsh_testing::Headless;

const NOW: &str = "2026-11-20 09:00";

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-workbench-shortcuts-{name}-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

/// Starts Kanon headlessly with the OS pinned, so both platforms' label
/// conventions are testable on either host.
fn start(path: &std::path::Path, now: &str, os: Os) -> Headless {
    let path = path.to_string_lossy().into_owned();
    let now = now.to_owned();
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        environment: Environment {
            os,
            reduce_motion: true,
            ..Default::default()
        },
        ..EngineConfig::new(Root::new::<kanon_native::LegacyApp>(move || AppProps {
            workspace_path: Some(path.clone()).into(),
            fixed_now: Some(now.clone()).into(),
        }))
    })
    .expect("start Kanon headless")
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

fn shows_text(app: &Headless, needle: &str) -> bool {
    app.screen().texts().iter().any(|text| text.trim() == needle)
}

#[test]
fn global_shortcuts_trigger_their_workbench_actions() -> Result<(), String> {
    let path = temp_db("global-shortcuts");
    let mut app = start(&path, NOW, Os::Ios);

    // Today is tab 1, the sidebar expanded, the context panel open.
    app.wait_for("id:date-strip")?;
    assert!(shows_text(&app, "知识库"), "the sidebar starts expanded");
    app.wait_for("任务速览")?;

    // mod+\ collapses and expands the outer sidebar.
    app.press_key("mod+\\")?;
    assert!(
        !shows_text(&app, "知识库"),
        "mod+\\ collapses the sidebar"
    );
    app.press_key("mod+\\")?;
    app.wait_for("知识库")?;

    // mod+. collapses and expands the right context panel.
    app.press_key("mod+.")?;
    app.wait_for_gone("任务速览", Duration::from_secs(2))?;
    app.press_key("mod+.")?;
    app.wait_for("任务速览")?;

    // mod+t opens a new tab on Start; mod+w closes it; mod+shift+t reopens it.
    app.press_key("mod+t")?;
    app.wait_for("label:标签页 开始")?;
    app.wait_for("text:模板中心")?;
    app.press_key("mod+w")?;
    app.wait_for_gone("label:标签页 开始", Duration::from_secs(2))?;
    app.wait_for("id:date-strip")?;
    app.press_key("mod+shift+t")?;
    app.wait_for("label:标签页 开始")?;

    // mod+1 / mod+2 activate the tab the binding's index carries; mod+tab cycles.
    app.press_key("mod+1")?;
    app.wait_for("id:date-strip")?;
    app.press_key("mod+2")?;
    app.wait_for("text:模板中心")?;
    app.press_key("mod+tab")?;
    app.wait_for("id:date-strip")?;

    // mod+, opens Settings.
    app.press_key("mod+,")?;
    app.wait_for("text:自定义你的 Kanon 工作区")?;

    // mod+k and mod+j both open the command palette. The first Escape
    // leaves the focused search field (the desktops' behavior), the
    // second reaches the dialog and closes it.
    app.press_key("mod+k")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;
    app.press_key("mod+j")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn the_keymap_drives_the_document_read_edit_toggle() -> Result<(), String> {
    let path = temp_db("doc-toggle-shortcut");
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "方案").expect("doc");
        ws.save_document(doc.id, "方案", "正文").expect("seed body");
    });
    let mut app = start(&path, NOW, Os::Ios);
    app.wait_for("今天")?;
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:方案")?;
    app.wait_for("收藏文档")?;

    // mod+e comes from the shared keymap and toggles reading ↔ editing.
    app.press_key("mod+e")?;
    app.wait_for("text:完成")?;
    app.press_key("mod+e")?;
    app.wait_for("收藏文档")?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn mod_f_is_scoped_strictly_to_document_views_and_does_not_hijack_global_search() -> Result<(), String> {
    let path = temp_db("doc-find-scoping");
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("手册").expect("kb");
        let doc = ws.create_document(book.id, None, "方案").expect("doc");
        ws.save_document(doc.id, "方案", "正文关键字").expect("seed body");
    });
    let mut app = start(&path, NOW, Os::MacOs);

    // Today view: mod+f is a no-op; mod+k / mod+j still opens global search.
    app.wait_for("id:date-strip")?;
    app.press_key("mod+f")?;
    assert!(!app.screen().matches("id:document-find-bar")?);
    app.press_key("mod+k")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;

    // Tasks view: mod+f is a no-op.
    app.press("id:nav-待办")?;
    app.wait_for("text:待办")?;
    app.press_key("mod+f")?;
    assert!(!app.screen().matches("id:document-find-bar")?);

    // Quick Notes view: mod+f is a no-op.
    app.press("id:nav-小记")?;
    app.wait_for("text:小记")?;
    app.press_key("mod+f")?;
    assert!(!app.screen().matches("id:document-find-bar")?);

    // Knowledge Base shelf & Book Home: mod+f is a no-op.
    app.press("id:nav-知识库")?;
    app.wait_for("全部知识库")?;
    app.press_key("mod+f")?;
    assert!(!app.screen().matches("id:document-find-bar")?);
    app.press("打开知识库 手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press_key("mod+f")?;
    assert!(!app.screen().matches("id:document-find-bar")?);

    // Document view: mod+f opens the floating find bar.
    app.press("id:catalog-tree >> text:方案")?;
    app.wait_for("收藏文档")?;
    app.press_key("mod+f")?;
    app.wait_for("id:document-find-bar")?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

fn settings_labels_match(os: Os) -> Result<(), String> {
    let path = temp_db(&format!("settings-labels-{}", format!("{os:?}").to_lowercase()));
    let mut app = start(&path, NOW, os);
    app.wait_for("id:nav-设置")?;
    app.press("id:nav-设置")?;
    app.press("label:快捷键")?;

    let apple = matches!(os, Os::MacOs | Os::Ios);
    let prefix = if apple { "⌘" } else { "Ctrl+" };
    let indexed: Vec<String> = (1..=9).map(|n| format!("{prefix}{n}")).collect();
    let shift_reopen = if apple { "⇧⌘T" } else { "Ctrl+Shift+T" };
    let cycle_tab = if apple { "⌘⇥" } else { "Ctrl+Tab" };
    let doc_replace = if apple { "⌥⌘F" } else { "Ctrl+H" };
    let publish_note = if apple { "⌘↩" } else { "Ctrl+Enter" };
    let expected_rows: [(&str, Vec<String>); 14] = [
        (
            "打开全局搜索与命令面板",
            vec![format!("{prefix}J"), format!("{prefix}K")],
        ),
        ("打开设置", vec![format!("{prefix},")]),
        ("新建工作标签页", vec![format!("{prefix}T")]),
        ("恢复刚关闭的标签页", vec![shift_reopen.into()]),
        ("关闭当前标签页", vec![format!("{prefix}W")]),
        ("切换到下一个工作标签页", vec![cycle_tab.into()]),
        ("切换到对应标签页", indexed),
        ("折叠或展开主导航", vec![format!("{prefix}\\")]),
        ("展开或收起上下文面板", vec![format!("{prefix}.")]),
        ("在文档页面切换阅读态与编辑态", vec![format!("{prefix}E")]),
        ("在文档内查找", vec![format!("{prefix}F")]),
        ("在文档编辑态查找并替换", vec![doc_replace.into()]),
        ("用 / 打开块插入菜单，用 @ 提及对象", Vec::new()),
        ("在小记输入框快速发布", vec![publish_note.into()]),
    ];
    let texts: Vec<String> = app
        .screen()
        .texts()
        .iter()
        .map(|text| (*text).to_owned())
        .collect();
    for (position, (title, expected)) in expected_rows.iter().enumerate() {
        assert!(shows_text(&app, title), "{os:?}: row {title:?} is listed");
        // The chips rendered between this row's title and the next row's
        // title are the platform's shortcut labels for that action.
        let start = texts
            .iter()
            .position(|text| text.trim() == *title)
            .unwrap_or_else(|| panic!("{os:?}: row {title:?} is on screen"));
        let end = expected_rows
            .get(position + 1)
            .and_then(|(next_title, _)| {
                texts
                    .iter()
                    .skip(start + 1)
                    .position(|text| text.trim() == *next_title)
            })
            .map(|offset| start + 1 + offset)
            .unwrap_or(texts.len());
        let shown: Vec<&str> = texts[start + 1..end]
            .iter()
            .map(|text| text.trim())
            .filter(|text| !text.is_empty())
            .collect();
        let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
        assert_eq!(shown, expected, "{os:?}: the chips of row {title:?}");
    }

    // The displayed shortcut also fires through the live workbench on this OS.
    app.press("id:nav-今天")?;
    app.wait_for("id:date-strip")?;
    app.press_key("mod+t")?;
    app.wait_for("label:标签页 开始")?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn settings_shortcuts_page_matches_the_keymap_on_apple() -> Result<(), String> {
    settings_labels_match(Os::MacOs)
}

#[test]
fn settings_shortcuts_page_matches_the_keymap_on_windows() -> Result<(), String> {
    settings_labels_match(Os::Windows)
}
