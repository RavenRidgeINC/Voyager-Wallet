//! Untrusted text from people and files: public addresses and balance snapshots.
mod address;
mod snapshot;

pub use address::{Inspection, Likeness, Problem, compare, inspect, normalize, previews};
pub use snapshot::{MAX_SNAPSHOT_BYTES, Snapshot, read_snapshot, write_snapshot};
