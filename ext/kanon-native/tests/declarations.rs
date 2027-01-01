//! Declaration contract tests for the `kanon-native` native module boundary.
//!
//! Ensures every exported component, module, class, method, prop, event, and
//! DTO field carries Rust doc comments (with Rust-only notes kept under `#`)
//! and that the generated TypeScript declarations expose ONLY the final hybrid
//! contract (`DocumentCanvas`, `KanonRuntime`, `KanonWorkspace`).

use nsh_core::element::declarations;

#[test]
fn native_module_has_zero_undocumented_exports() {
    let registry = kanon_native::registry();
    let missing = registry.undocumented();
    assert!(
        missing.is_empty(),
        "undocumented exports in kanon-native:\n{}",
        missing.join("\n")
    );
}

#[test]
fn generated_declarations_expose_only_final_hybrid_contract() {
    let dts = declarations(&kanon_native::registry(), &[]);
    assert!(!dts.is_empty(), "expected non-empty declarations output");

    for retired in [
        "LegacyApp",
        "LegacyRouteView",
        "outlineJump",
        "findTrigger",
        "pinLocale",
        "setColorScheme",
        "completionSoundWav",
        "playCompletionSound",
        "ColorSchemeMode",
    ] {
        assert!(
            !dts.contains(retired),
            "retired export/prop `{retired}` must not appear in generated declarations:\n{dts}"
        );
    }

    for symbol in [
        "DocumentCanvas",
        "DocumentCanvasRef",
        "jumpToHeading",
        "openFind",
        "onOpenTask",
        "onOpenDocument",
        "onOpenHistory",
        "onOpenExport",
        "onSaveStateChange",
        "onComposingChange",
        "onHeadingsChange",
        "onFocusEditingTab",
        "KanonRuntime",
        "defaultWorkspacePath",
        "applyAppearance",
        "applyTextSize",
        "accentPresets",
        "documentTemplates",
        "deriveSystemAccent",
        "systemAccentColor",
        "textSizePresets",
        "KanonWorkspace",
        "openInMemory",
        "revision",
        "preferencesRevision",
        "clockNow",
        "editorRevision",
        "createTask",
        "taskGroups",
        "carryover",
        "createProjectWithBinding",
        "createKnowledgeBase",
        "catalogOutline",
        "moveCatalogNode",
        "createDocument",
        "promoteChecklistItem",
        "publishQuickNote",
        "renameTag",
        "favorites",
        "setPreference",
        "searchAll",
        "exportBackup",
        "inspectBackup",
        "restoreBackupCopy",
        "importTextDocument",
        "exportDocumentMarkdown",
        "exportDocumentHtml",
        "acquireEditorLock",
        "releaseEditorLock",
        "canLeaveTab",
        "saveNamedEditorRevision",
        "resolveEditorConflict",
        "flushEditor",
        "flushAllEditors",
        "Accessor<",
    ] {
        assert!(
            dts.contains(symbol),
            "expected symbol `{symbol}` in generated declarations:\n{dts}"
        );
    }

    // Rust-only notes placed below `# Rust` must stay out of TypeScript docs.
    assert!(
        !dts.contains("nsh-macros 0.12.0 disallows"),
        "Rust-only `# Rust` section leaked into generated .d.ts:\n{dts}"
    );
}
