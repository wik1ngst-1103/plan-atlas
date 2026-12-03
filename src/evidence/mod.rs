//! Evidence that a task was done: append-only JSONL files next to each plan
//! (`evidence/<plan_id>.jsonl`) and per feature (`evidence/confirmations.jsonl`).

pub mod model;
pub mod ops;
pub mod store;
pub mod verify;

pub use model::*;
pub use store::*;
