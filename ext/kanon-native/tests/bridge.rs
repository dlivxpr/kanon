//! Rust-side contract tests for `kanon_native::bridge`.
//!
//! Covers disk byte-immutability guarantees for rejected workspace opens
//! (`ForeignDatabase`, `UnknownWorkspace`, `NewerWorkspace`), thread-local
//! registry cleanup on drop, and runtime appearance/WAV helpers.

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
fn runtime_accent_derivation_and_wav_contract() {
    let presets = KanonRuntime::accent_presets();
    assert_eq!(presets.len(), 5);
    let derived =
        KanonRuntime::derive_system_accent("#ffd60a".to_owned(), "#ffea00".to_owned(), None, None)
            .expect("derive");
    assert!(derived.ink.light.starts_with('#'));
    assert!(derived.ink.dark.starts_with('#'));

    let wav = KanonRuntime::completion_sound_wav();
    assert!(wav.len() > 44);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
}
