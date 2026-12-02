//! Spec-driven workflow: feature folders (`<project>/NNN-slug/`).

pub mod layout;
pub mod model;
pub mod parse;

pub use model::*;
pub use parse::{parse_checklist, parse_doc, parse_spec};
