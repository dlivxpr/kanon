//! Rust-side contract tests for `kanon_native::bridge`.
//!
//! Covers disk byte-immutability guarantees for rejected workspace opens
//! (`ForeignDatabase`, `UnknownWorkspace`, `NewerWorkspace`), thread-local
//! registry cleanup on drop, and runtime appearance/template helpers.

use std::fs;
use std::path::Path;

use kanon_native::bridge::{KanonRuntime, KanonWorkspace};
use rusqlite::Connection;
use tempfile::TempDir;

fn create_sqlite_fixture(path: &Path, app_id: i32, user_version: i32, ddl: &str) {
    let conn = Connection::open(path).expect("open fixture db");
    conn.execute_batch(ddl).expect("create fixture schema");
    conn.pragma_update(None, "application_id", app_id)
        .expect("set application_id");
    conn.pragma_update(None, "user_version", user_version)
        .expect("set user_version");
    drop(conn);
}

#[test]
fn rejected_database_opens_return_typed_errors_without_altering_disk_bytes() {
    let dir = TempDir::new().expect("temp dir");
    let foreign = dir.path().join("foreign.sqlite3");
    let unknown = dir.path().join("unknown.sqlite3");
    let newer = dir.path().join("newer.sqlite3");

    create_sqlite_fixture(
        &foreign,
        0x1234_5678,
        1,
        "CREATE TABLE other (id INTEGER PRIMARY KEY);",
    );
    create_sqlite_fixture(
        &unknown,
        0,
        0,
        "CREATE TABLE weird (id INTEGER PRIMARY KEY);",
    );
    create_sqlite_fixture(
        &newer,
        0x4b41_4e4f,
        99,
        "CREATE TABLE knowledge_bases (id INTEGER PRIMARY KEY);",
    );

    for (path, expected_prefix) in [
        (&foreign, "[ForeignDatabase]"),
        (&unknown, "[UnknownWorkspace]"),
        (&newer, "[NewerWorkspace:99]"),
    ] {
        let before = fs::read(path).expect("read fixture before open");
        let err = KanonWorkspace::open(Some(path.to_string_lossy().into_owned()), None)
            .err()
            .expect("expected open to fail");
        assert!(
            err.starts_with(expected_prefix),
            "expected error starting with {expected_prefix}, got {err:?}"
        );
        let after = fs::read(path).expect("read fixture after open");
        assert_eq!(
            before,
            after,
            "opening rejected file mutated {}",
            path.display()
        );
    }
}

#[test]
fn workspace_instances_get_unique_ids_and_clean_up_on_drop() {
    let ws1 = KanonWorkspace::open_in_memory(Some("2026-11-20 09:00".to_owned())).expect("ws1");
    let ws2 = KanonWorkspace::open_in_memory(Some("2026-11-20 09:00".to_owned())).expect("ws2");
    assert_ne!(ws1.id(), ws2.id());
    assert!(ws1.db_path().is_none());
    assert_eq!(ws1.workspace_status().expect("status").tasks, 0);
    drop(ws1);
    assert_eq!(ws2.workspace_status().expect("status").tasks, 0);
}

#[test]
fn runtime_accent_derivation_and_templates_contract() {
    let presets = KanonRuntime::accent_presets();
    assert_eq!(presets.len(), 5);
    let derived =
        KanonRuntime::derive_system_accent("#ffd60a".to_owned(), "#ffea00".to_owned(), None, None)
            .expect("derive");
    assert!(derived.ink.light.starts_with('#'));
    assert!(derived.ink.dark.starts_with('#'));

    assert_eq!(KanonRuntime::text_size_presets().len(), 4);
    assert_eq!(KanonRuntime::document_templates().len(), 3);
}

#[test]
fn bridge_document_tags_round_trip() {
    let mut ws = KanonWorkspace::open_in_memory(Some("2026-11-20 09:00".to_owned())).expect("ws");
    let book = ws.create_knowledge_base("知识库".to_owned()).expect("book");
    let doc = ws
        .create_document(book.id, None, "标签文档".to_owned())
        .expect("doc");

    let set_res = ws
        .set_document_tags(doc.id, vec!["计划".to_owned(), "产品".to_owned()])
        .expect("set tags");
    assert_eq!(set_res.len(), 2);
    assert_eq!(ws.document_tags(doc.id).expect("get tags"), set_res);

    let extra = ws.ensure_tag("评审".to_owned()).expect("ensure tag");
    ws.attach_document_tag(doc.id, extra.id).expect("attach");
    assert_eq!(ws.document_tags(doc.id).expect("after attach").len(), 3);

    ws.detach_document_tag(doc.id, extra.id).expect("detach");
    assert_eq!(ws.document_tags(doc.id).expect("after detach").len(), 2);
}

#[test]
fn bridge_catalog_pin_duplicate_move_and_delete_revision() {
    let mut ws = KanonWorkspace::open_in_memory(Some("2026-11-20 09:00".to_owned())).expect("ws");
    let book_a = ws.create_knowledge_base("库A".to_owned()).expect("bookA");
    let book_b = ws.create_knowledge_base("库B".to_owned()).expect("bookB");
    let doc = ws
        .create_document_with_body(book_a.id, None, "源文档".to_owned(), "内容".to_owned())
        .expect("doc");
    let node = ws
        .catalog_node_of_document(doc.id)
        .expect("lookup")
        .expect("node");

    ws.set_catalog_node_pinned(node.id, true).expect("pin");
    assert!(
        ws.catalog_node(node.id)
            .expect("node")
            .expect("exists")
            .pinned
    );

    let copy = ws.duplicate_document(doc.id).expect("duplicate");
    assert_eq!(copy.title, "源文档 副本");

    ws.move_document_to_book(copy.id, book_b.id).expect("move");
    assert_eq!(
        ws.document(copy.id).expect("doc").expect("exists").book_id,
        book_b.id
    );

    let rev = ws
        .save_document_revision(doc.id, Some("v1".to_owned()))
        .expect("rev");
    ws.delete_document_revision(rev.id).expect("delete rev");
    assert!(ws.document_revisions(doc.id).expect("revs").is_empty());
}

#[test]
fn bridge_document_assets_save_list_and_delete() {
    let dir = tempfile::tempdir().expect("tempdir");
    let img_path = dir.path().join("pixel.png");
    let png = [0x89_u8, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    std::fs::write(&img_path, png).expect("write png");

    let mut ws = KanonWorkspace::open_in_memory(Some("2026-11-20 09:00".to_owned())).expect("ws");
    let book = ws.create_knowledge_base("资产库".to_owned()).expect("book");
    let doc = ws
        .create_document(book.id, None, "文档".to_owned())
        .expect("doc");

    let saved = ws
        .save_document_asset_from_file(doc.id, img_path.to_string_lossy().into_owned())
        .expect("save asset");
    assert_eq!(saved.file_name, "pixel.png");
    assert_eq!(saved.mime_type, "image/png");
    assert_eq!(saved.byte_size, png.len() as u64);

    let list = ws.list_document_assets(doc.id).expect("list assets");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, saved.id);

    ws.delete_document_asset(saved.id).expect("delete asset");
    assert!(ws.list_document_assets(doc.id).expect("empty").is_empty());
}

#[test]
fn bridge_custom_templates_round_trip() {
    let mut ws = KanonWorkspace::open_in_memory(Some("2026-11-20 09:00".to_owned())).expect("ws");
    let book = ws.create_knowledge_base("模板库".to_owned()).expect("book");
    let doc = ws
        .create_document_with_body(
            book.id,
            None,
            "评审清单".to_owned(),
            "- [ ] 检查边界".to_owned(),
        )
        .expect("doc");
    let saved = ws
        .save_document_as_template(doc.id, None)
        .expect("save template");
    assert_eq!(saved.title, "评审清单");
    assert_eq!(saved.markdown, "- [ ] 检查边界");
    assert_eq!(ws.custom_templates().expect("list").len(), 1);
    ws.delete_custom_template(saved.id).expect("delete");
    assert!(ws.custom_templates().expect("empty").is_empty());
}
