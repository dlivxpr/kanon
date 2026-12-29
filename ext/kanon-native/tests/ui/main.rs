//! Consolidated headless UI integration test harness.
//!
//! Grouping all `nsh_testing::Headless` suites into a single integration test
//! binary avoids linking 15 separate debug executables (saving minutes of
//! linker overhead on Windows and macOS) and lets Cargo schedule every UI test
//! across all CPU cores in one pass. Pure-domain tests live in
//! `tests/workspace.rs` so domain-only edits keep a sub-second test loop.

mod acceptance;
mod app;
mod appearance;
mod collections_controls;
mod desktop_integration;
mod dialogs;
mod dnd;
mod knowledge_controls;
mod live_clock;
mod palette_search;
mod planning_controls;
mod reactivity;
mod reading_outline;
mod ui_consolidation;
mod virtualized_lists;
mod workbench_shortcuts;
