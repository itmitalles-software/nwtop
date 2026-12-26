//! Shared runtime primitives for `nwtop` and `dwtop`.
//!
//! Covers cooperative shutdown signals, Linux per-thread capability dropping
//! and environment scrubbing, and bounded deadline-aware JSON-lines stdio
//! helper communication.

pub mod helper;
pub mod privilege;
pub mod shutdown;
