//! Spec-driven workflow: feature folders (`<project>/NNN-slug/`).

pub mod layout;
pub mod model;
pub mod parse;
pub mod state;

pub use model::*;
pub use parse::{parse_checklist, parse_doc, parse_spec};
pub use state::{Derived, StepFlag, StepState, StepView, derive, tasks_hash};
