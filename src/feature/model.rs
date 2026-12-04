use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::plan::model::{Section, Warning};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum FeatureStatus {
    #[default]
    Draft,
    Active,
    Converged,
}

/// A full feature, or a small spec (spec-lineage §4): a few requirements and
/// a one-task plan created with it. Specs without `kind` are features.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum FeatureKind {
    #[default]
    Feature,
    Small,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    TS,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub enum OptStep {
    Clarify,
    Checklist,
    Analyze,
}

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    TS,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
// TS name differs: events::Step is already exported as `Step`.
#[ts(
    export,
    export_to = "../web/src/lib/generated/",
    rename = "FeatureStep"
)]
pub enum Step {
    Specify,
    Clarify,
    Plan,
    Checklist,
    Tasks,
    Analyze,
    Implement,
    Converge,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Track {
    #[serde(default)]
    pub proposed: Vec<OptStep>,
    /// Keys are step names in snake_case ("clarify", "checklist", "analyze").
    #[serde(default)]
    pub reasons: BTreeMap<String, String>,
    #[serde(default)]
    pub confirmed: bool,
    #[serde(default)]
    pub confirmed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct ConvergeRound {
    pub round: u32,
    pub gaps: u32,
    /// Requirements not `verified` when the round was recorded (spec §6).
    /// Rounds written before 0.4 have none and read as 0.
    #[serde(default)]
    pub unverified: u32,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct FeatureMeta {
    pub id: String,
    pub project: String,
    pub feature: String,
    pub title: String,
    #[serde(default)]
    pub kind: FeatureKind,
    pub status: FeatureStatus,
    pub created: Option<String>,
    pub track: Track,
    pub converge: Vec<ConvergeRound>,
    /// Changes made after the spec was locked (its feature has a plan.md),
    /// written by the server (spec-lineage §6). Older specs have none.
    #[serde(default)]
    pub changes: Vec<SpecChange>,
}

/// One logged edit of a locked spec: when, why, and which requirement ids
/// were added, removed or changed (spec-lineage §6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct SpecChange {
    pub at: String,
    pub reason: String,
    #[serde(default)]
    pub added: Vec<String>,
    #[serde(default)]
    pub removed: Vec<String>,
    #[serde(default)]
    pub changed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Story {
    /// "US1"
    pub id: String,
    pub title: String,
    /// "P1"
    pub priority: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Requirement {
    /// "FR-003" or "SC-001"
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Spec {
    pub meta: FeatureMeta,
    pub stories: Vec<Story>,
    pub requirements: Vec<Requirement>,
    pub needs_clarification: u32,
    pub has_clarifications: bool,
    pub sections: Vec<Section>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct ChecklistItem {
    /// "CHK001"
    pub id: String,
    pub text: String,
    pub checked: bool,
    pub refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Checklist {
    pub domain: String,
    pub title: String,
    pub items: Vec<ChecklistItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../web/src/lib/generated/")]
pub struct Doc {
    /// Relative to the feature dir, '/' separators.
    pub path: String,
    pub title: String,
    pub task: Option<String>,
    pub step: Option<Step>,
    pub tasks_hash: Option<String>,
    pub sections: Vec<Section>,
}
