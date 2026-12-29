//! Seam tests for Ticket #55: reading-mode floating Document outline Popover.
//!
//! Covers:
//! - Semantic `Popover` trigger state (`expanded`), heading hierarchy, and empty hint
//! - Heading click jumps the Document and closes the popover
//! - Escape dismissal and outside-click dismissal without disturbing reading state
//! - Fade/slide/scale transition styles honoring `reduce_motion()`

use std::path::PathBuf;
use std::time::Duration;

use kanon_native::AppProps;
use kanon_native::domain::{FixedClock, LocalDateTime, Workspace};
use nsh_core::platform::{Idiom, Os};
use nsh_engine::{EngineConfig, Environment, Points, Root, Size};
use nsh_testing::Headless;

const NOW: &str = "2026-11-20 09:00";

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-ui55-{name}-{}-{}.sqlite3",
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

fn seed<T>(path: &std::path::Path, now: &str, setup: impl FnOnce(&mut Workspace) -> T) -> T {
    let clock = FixedClock::at(LocalDateTime::parse(now).expect("valid fixed datetime"));
    let mut ws = Workspace::open(path, clock).expect("seed workspace");
    let value = setup(&mut ws);
    drop(ws);
    value
}

fn open_doc(app: &mut Headless, book: &str, title: &str) -> Result<(), String> {
    app.press(&format!("text:{book}"))?;
    app.wait_for(&format!("id:catalog-tree >> text:{title}"))?;
    app.press(&format!("id:catalog-tree >> text:{title}"))?;
    app.wait_for("label:文档正文")?;
    app.wait_for("label:文档大纲")?;
    Ok(())
}

#[test]
fn reading_outline_popover_opens_hierarchy_and_empty_state() -> Result<(), String> {
    let path = temp_db("open-hierarchy-empty");
    let body_with_headings = format!(
        "# 第一章\n\n{}\n\n## 第二节\n\n{}\n\n### 第三条\n\n收尾内容\n",
        "第一段内容用于拉长文档高度。".repeat(25),
        "第二段内容用于拉长文档高度。".repeat(25),
    );
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("研发手册").unwrap();
        let doc1 = ws.create_document(book.id, None, "结构文档").unwrap();
        ws.save_document(doc1.id, "结构文档", &body_with_headings)
            .unwrap();
        let doc2 = ws.create_document(book.id, None, "无标题文档").unwrap();
        ws.save_document(doc2.id, "无标题文档", "这里只有普通正文。")
            .unwrap();
    });

    let mut app = start(&path, NOW);
    app.wait_for("今天")?;
    open_doc(&mut app, "研发手册", "结构文档")?;

    // Semantic Popover trigger exposes collapsed `expanded` state initially.
    let trigger = app
        .screen()
        .accessibility(Some("label:文档大纲"))?
        .expect("outline trigger accessibility node");
    assert_eq!(
        trigger.expanded,
        Some(false),
        "outline trigger should expose expanded=false before opening"
    );

    // Open outline popover and verify heading hierarchy and indentation.
    app.press("label:文档大纲")?;
    app.wait_for("role:button[第一章]")?;
    app.wait_for("role:button[第二节]")?;
    app.wait_for("role:button[第三条]")?;

    let trigger_open = app
        .screen()
        .accessibility(Some("label:文档大纲"))?
        .expect("outline trigger accessibility node");
    assert_eq!(
        trigger_open.expanded,
        Some(true),
        "outline trigger should expose expanded=true while open"
    );

    let h1_text = app
        .screen()
        .layout("role:button[第一章] >> text:第一章")?
        .expect("h1 text layout");
    let h2_text = app
        .screen()
        .layout("role:button[第二节] >> text:第二节")?
        .expect("h2 text layout");
    let h3_text = app
        .screen()
        .layout("role:button[第三条] >> text:第三条")?
        .expect("h3 text layout");
    assert!(
        h2_text.bounds.origin.x.0 > h1_text.bounds.origin.x.0
            && h3_text.bounds.origin.x.0 > h2_text.bounds.origin.x.0,
        "heading indentation should increase with level: h1={} h2={} h3={}",
        h1_text.bounds.origin.x.0,
        h2_text.bounds.origin.x.0,
        h3_text.bounds.origin.x.0,
    );

    // Pressing the trigger again toggles closed.
    app.press("label:文档大纲")?;
    app.wait_for_gone("role:button[第一章]", Duration::from_secs(2))?;

    // Empty-heading document displays the empty-state hint inside the popover.
    app.press("id:catalog-tree >> text:无标题文档")?;
    app.wait_for("label:文档大纲")?;
    app.press("label:文档大纲")?;
    app.wait_for("添加标题后会显示大纲。")?;

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn reading_outline_heading_click_jumps_document_and_closes_popover() -> Result<(), String> {
    let path = temp_db("heading-jump");
    let spacer = (0..40)
        .map(|i| format!("第 {i} 段正文内容，用来确保目标标题位于首屏视口之外。"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let body = format!("# 第一章\n\n{spacer}\n\n## 目标章节\n\n目标章节的正文内容。\n");
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("研发手册").unwrap();
        let doc = ws.create_document(book.id, None, "长文档").unwrap();
        ws.save_document(doc.id, "长文档", &body).unwrap();
    });

    let mut app = start(&path, NOW);
    app.wait_for("今天")?;
    open_doc(&mut app, "研发手册", "长文档")?;

    let target_before = app
        .screen()
        .layout("text:目标章节")?
        .expect("target heading layout before jump");
    assert!(
        target_before.clipped || target_before.bounds.origin.y.0 >= 800.0,
        "test setup requires target heading to start offscreen: {target_before:?}"
    );

    app.press("label:文档大纲")?;
    app.wait_for("role:button[目标章节]")?;
    app.press("role:button[目标章节]")?;

    app.wait_for_gone("role:button[目标章节]", Duration::from_secs(2))?;
    let trigger = app
        .screen()
        .accessibility(Some("label:文档大纲"))?
        .expect("outline trigger");
    assert_eq!(
        trigger.expanded,
        Some(false),
        "selecting a heading should close the outline popover"
    );

    app.wait_until(
        "target heading scrolled into view",
        Duration::from_secs(2),
        |screen| {
            screen
                .layout("text:目标章节")
                .ok()
                .flatten()
                .is_some_and(|l| {
                    !l.clipped && l.bounds.origin.y.0 >= 0.0 && l.bounds.origin.y.0 < 800.0
                })
        },
    )?;
    let target_after = app
        .screen()
        .layout("text:目标章节")?
        .expect("target heading layout after jump");
    assert!(
        target_after.bounds.origin.y.0 < target_before.bounds.origin.y.0,
        "target heading should scroll upward into view: before={}, after={}",
        target_before.bounds.origin.y.0,
        target_after.bounds.origin.y.0
    );
    // Document remains in reading mode.
    assert!(app.screen().count("编辑")? > 0);

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn reading_outline_dismisses_on_escape_and_outside_click() -> Result<(), String> {
    let path = temp_db("dismiss");
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("研发手册").unwrap();
        let doc = ws.create_document(book.id, None, "大纲文档").unwrap();
        ws.save_document(
            doc.id,
            "大纲文档",
            "# 第一章\n\n正文第一段\n\n## 第二节\n\n正文第二段\n",
        )
        .unwrap();
    });

    let mut app = start(&path, NOW);
    app.wait_for("今天")?;
    open_doc(&mut app, "研发手册", "大纲文档")?;

    // 1. Escape dismissal.
    app.press("label:文档大纲")?;
    app.wait_for("role:button[第一章]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:button[第一章]", Duration::from_secs(2))?;
    assert_eq!(
        app.screen()
            .accessibility(Some("label:文档大纲"))?
            .expect("outline trigger")
            .expanded,
        Some(false),
        "Escape should close outline popover"
    );
    assert!(
        app.screen().count("正文第一段")? > 0 && app.screen().count("编辑")? > 0,
        "Escape dismissal must leave reading mode state intact"
    );

    // 2. Outside-click dismissal (clicking on the reading paper outside the popover).
    app.press("label:文档大纲")?;
    app.wait_for("role:button[第一章]")?;
    app.press("text:正文第一段")?;
    app.wait_for_gone("role:button[第一章]", Duration::from_secs(2))?;
    assert_eq!(
        app.screen()
            .accessibility(Some("label:文档大纲"))?
            .expect("outline trigger")
            .expanded,
        Some(false),
        "outside click should close outline popover"
    );
    assert!(
        app.screen().count("正文第一段")? > 0 && app.screen().count("编辑")? > 0,
        "outside-click dismissal must leave reading mode state intact"
    );

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn reading_outline_popover_transition_honors_reduce_motion() -> Result<(), String> {
    use nsh_core::{MountItem, TransformKind};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct MotionCapture {
        durations: Vec<f32>,
        opacities: Vec<f32>,
        scales: Vec<f32>,
        translate_x: Vec<f32>,
    }

    let path = temp_db("reduce-motion");
    seed(&path, NOW, |ws| {
        let book = ws.create_knowledge_base("研发手册").unwrap();
        let doc = ws.create_document(book.id, None, "动效文档").unwrap();
        ws.save_document(doc.id, "动效文档", "# 第一章\n\n正文\n")
            .unwrap();
    });

    let mut app = start(&path, NOW);
    app.wait_for("今天")?;
    open_doc(&mut app, "研发手册", "动效文档")?;

    let log = Arc::new(Mutex::new(MotionCapture::default()));
    let log_obs = Arc::clone(&log);
    app.observe(move |_step, batch| {
        let mut guard = log_obs.lock().unwrap();
        for item in &batch.items {
            if let MountItem::ViewStyle { style, .. } = item {
                if let Some(tr) = &style.transition {
                    guard.durations.push(tr.duration);
                }
                guard.opacities.push(style.opacity);
                for op in style.transform.ops() {
                    match op.kind {
                        TransformKind::Scale | TransformKind::ScaleX | TransformKind::ScaleY => {
                            guard.scales.push(op.value);
                        }
                        TransformKind::TranslateX => {
                            guard.translate_x.push(op.value);
                        }
                        _ => {}
                    }
                }
            }
        }
    });

    // Normal motion: opening the outline popover emits starting fade/slide/scale and non-zero transition.
    app.press("label:文档大纲")?;
    app.wait_for("role:button[第一章]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:button[第一章]", Duration::from_secs(2))?;
    {
        let mut guard = log.lock().unwrap();
        assert!(
            guard.durations.iter().any(|&d| d >= 100.0),
            "expected non-zero transition duration with reduce_motion=false: {:?}",
            guard.durations
        );
        assert!(
            guard.opacities.iter().any(|&o| o < 0.1),
            "expected fade starting/ending opacity with reduce_motion=false: {:?}",
            guard.opacities
        );
        assert!(
            guard.scales.iter().any(|&s| (s - 0.97).abs() < 0.005),
            "expected 0.97 scale starting/ending state with reduce_motion=false: {:?}",
            guard.scales
        );
        assert!(
            guard.translate_x.iter().any(|&x| (x - 8.0).abs() < 0.1),
            "expected 8pt translate_x starting/ending state with reduce_motion=false: {:?}",
            guard.translate_x
        );
        *guard = MotionCapture::default();
    }

    // Reduced motion: instant show/hide with zero transition duration and no slide/scale/fade start.
    app.set_environment("reduce_motion(true)", |env| env.reduce_motion = true)?;
    app.press("label:文档大纲")?;
    app.wait_for("role:button[第一章]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:button[第一章]", Duration::from_secs(2))?;
    {
        let guard = log.lock().unwrap();
        assert!(
            guard.durations.iter().all(|&d| d == 0.0),
            "expected zero transition durations under reduce_motion=true: {:?}",
            guard.durations
        );
        assert!(
            guard.scales.iter().all(|&s| (s - 1.0).abs() < 0.001),
            "expected no scale animation under reduce_motion=true: {:?}",
            guard.scales
        );
        assert!(
            guard.translate_x.iter().all(|&x| x.abs() < 0.001),
            "expected no slide animation under reduce_motion=true: {:?}",
            guard.translate_x
        );
    }

    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}
