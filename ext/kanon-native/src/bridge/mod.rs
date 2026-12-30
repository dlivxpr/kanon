//! Native bridge exporting Kanon's SQLite workspace, reactive signals,
//! runtime appearance helpers, and document editor lock coordination to TSX.

pub mod dto;
pub(crate) mod editor_locks;
pub(crate) mod registry;
pub mod runtime;
pub mod workspace;

pub use runtime::KanonRuntime;
pub use workspace::KanonWorkspace;
