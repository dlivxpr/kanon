//! Native bridge exporting Kanon's SQLite workspace, reactive signals,
//! runtime appearance helpers, and document editor lock coordination to TSX.

pub mod dto;
pub mod legacy_route;
pub(crate) mod registry;
pub mod runtime;
pub mod workspace;

pub use legacy_route::LegacyRouteView;
pub use runtime::KanonRuntime;
pub use workspace::KanonWorkspace;
