use rusqlite::{Connection, Transaction};

use super::{Result, WorkspaceError};
use crate::domain::schema::{APPLICATION_ID, SCHEMA_VERSION};

pub(super) enum WorkspaceFormat {
    Empty,
    Kanon { version: i32, marked: bool },
}

/// Classify the main database in the caller's transaction without modifying it.
/// Opening can initialize `Empty`. A backup must already have a workspace schema.
pub(super) fn classify_workspace(snapshot: &Transaction<'_>) -> Result<WorkspaceFormat> {
    let application_id: i32 =
        snapshot.pragma_query_value(Some("main"), "application_id", |row| row.get(0))?;
    if application_id != 0 && application_id != APPLICATION_ID {
        return Err(WorkspaceError::ForeignDatabase);
    }
    let marked = application_id == APPLICATION_ID;
    let version: i32 =
        snapshot.pragma_query_value(Some("main"), "user_version", |row| row.get(0))?;
    if marked && version > SCHEMA_VERSION {
        return Err(WorkspaceError::NewerWorkspace(version));
    }
    if version < 0 || (version == 0 && marked) {
        return Err(WorkspaceError::UnknownWorkspace);
    }

    let mut schema = snapshot.prepare(
        "SELECT type, name, tbl_name, rootpage FROM main.sqlite_schema
         WHERE substr(name, 1, 7) <> 'sqlite_'",
    )?;
    let mut rows = schema.query([])?;
    let mut empty = true;
    let mut tables = 0;
    let mut has_books = false;
    let mut has_documents = false;
    while let Some(row) = rows.next()? {
        empty = false;
        let kind = row.get_ref(0)?.as_str().map_err(rusqlite::Error::from)?;
        let name = row.get_ref(1)?.as_str().map_err(rusqlite::Error::from)?;
        if let Some(&(table, columns)) = TABLE_SIGNATURES.iter().find(|&(table, _)| *table == name)
        {
            // Views and virtual tables cannot stand in for the stored tables.
            if kind != "table"
                || row.get::<_, i32>(3)? <= 0
                || !matches_columns(snapshot, table, columns, version)?
            {
                return Err(WorkspaceError::UnknownWorkspace);
            }
            tables += 1;
            has_books |= table == "knowledge_bases";
            has_documents |= table == "documents";
            continue;
        }
        let table_name = row.get_ref(2)?.as_str().map_err(rusqlite::Error::from)?;
        let related_index = kind == "index"
            && TABLE_SIGNATURES
                .iter()
                .any(|&(table, _)| table == table_name);
        let title_trigger =
            kind == "trigger" && name == "sync_catalog_document_title" && table_name == "documents";
        if !marked && !related_index && !title_trigger {
            return Err(WorkspaceError::UnknownWorkspace);
        }
    }
    if empty && version == 0 {
        return Ok(WorkspaceFormat::Empty);
    }
    if !has_books
        || !has_documents
        || (version >= SCHEMA_VERSION && tables != TABLE_SIGNATURES.len())
    {
        return Err(WorkspaceError::UnknownWorkspace);
    }
    if version > SCHEMA_VERSION {
        return Err(WorkspaceError::NewerWorkspace(version));
    }
    Ok(WorkspaceFormat::Kanon { version, marked })
}

fn matches_columns(
    conn: &Connection,
    table: &str,
    expected: &[&str],
    version: i32,
) -> Result<bool> {
    let optional = match table {
        "documents" if version < 2 => Some("version"),
        "projects" if version < 5 => Some("favorited"),
        "knowledge_bases" if version < 6 => Some("group_name"),
        "catalog_nodes" if version < 6 => Some("pinned"),
        _ => None,
    };
    // `table` comes from TABLE_SIGNATURES, never from the input database.
    let mut stmt = conn.prepare(&format!("PRAGMA main.table_xinfo('{table}')"))?;
    let mut rows = stmt.query([])?;
    let mut matched = 0;
    while let Some(row) = rows.next()? {
        let column = row.get_ref(1)?.as_str().map_err(rusqlite::Error::from)?;
        if row.get::<_, i32>(6)? != 0 || !expected.contains(&column) {
            return Ok(false);
        }
        if column == "id"
            && (row.get_ref(2)?.as_str().map_err(rusqlite::Error::from)? != "INTEGER"
                || row.get::<_, i32>(5)? != 1)
        {
            return Ok(false);
        }
        matched += usize::from(Some(column) != optional);
    }
    Ok(matched + usize::from(optional.is_some()) == expected.len())
}

// Persisted fingerprint for v5 and earlier, with legacy exceptions above.
// Keep it stable when adding a schema version. The unmarked-current reopen
// test checks that production DDL has a matching fingerprint.
const TABLE_SIGNATURES: &[(&str, &[&str])] = &[
    (
        "knowledge_bases",
        &[
            "id",
            "name",
            "description",
            "icon",
            "color",
            "group_name",
            "favorited",
            "sort_order",
            "created_at",
            "updated_at",
            "trashed_at",
        ],
    ),
    (
        "catalog_nodes",
        &[
            "id",
            "book_id",
            "parent_id",
            "document_id",
            "title",
            "sort_order",
            "expanded",
            "pinned",
            "created_at",
            "updated_at",
            "trashed_at",
        ],
    ),
    (
        "documents",
        &[
            "id",
            "book_id",
            "title",
            "body",
            "word_count",
            "favorited",
            "version",
            "created_at",
            "updated_at",
            "trashed_at",
        ],
    ),
    ("document_visits", &["document_id", "visit_order"]),
    (
        "document_revisions",
        &["id", "document_id", "title", "body", "name", "created_at"],
    ),
    (
        "document_references",
        &[
            "id",
            "document_id",
            "ref_type",
            "target_kind",
            "target_id",
            "target_label",
            "position",
            "created_at",
        ],
    ),
    (
        "projects",
        &[
            "id",
            "name",
            "description",
            "color",
            "emoji",
            "linked_book_id",
            "linked_group_node_id",
            "sort_order",
            "favorited",
            "created_at",
            "updated_at",
            "trashed_at",
        ],
    ),
    (
        "milestones",
        &[
            "id",
            "project_id",
            "title",
            "target_date",
            "sort_order",
            "created_at",
            "updated_at",
        ],
    ),
    (
        "tasks",
        &[
            "id",
            "title",
            "status",
            "priority",
            "memo",
            "project_id",
            "milestone_id",
            "scheduled_date",
            "scheduled_time",
            "due_date",
            "due_time",
            "sort_order",
            "created_at",
            "updated_at",
            "completed_at",
            "trashed_at",
        ],
    ),
    (
        "task_subtasks",
        &["id", "task_id", "title", "done", "sort_order", "created_at"],
    ),
    (
        "quick_notes",
        &[
            "id",
            "content",
            "pinned",
            "archived",
            "created_at",
            "updated_at",
            "trashed_at",
        ],
    ),
    ("tags", &["id", "name", "color", "created_at"]),
    ("task_tags", &["task_id", "tag_id"]),
    ("document_tags", &["document_id", "tag_id"]),
    ("quick_note_tags", &["quick_note_id", "tag_id"]),
    ("preferences", &["key", "value", "updated_at"]),
    (
        "document_assets",
        &[
            "id",
            "document_id",
            "file_name",
            "mime_type",
            "byte_size",
            "data",
            "created_at",
        ],
    ),
    (
        "document_templates",
        &["id", "title", "markdown", "created_at", "updated_at"],
    ),
];
