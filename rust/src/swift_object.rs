//! Temporary source-compatible bridge for existing CLI and field labs.
//! Remove after signed dynamic task parity and routing are qualified.
#[path="../plugins/swift/src/adapter.rs"]
mod adapter;
pub use adapter::*;
