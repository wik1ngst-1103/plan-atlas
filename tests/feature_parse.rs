use std::path::Path;

use plan_atlas::feature::{OptStep, Step, parse_checklist, parse_doc, parse_spec};

const SPEC: &str = "---
id: FEAT-shop-003
project: shop
feature: 003-product-reviews
title: Product reviews
status: active
created: 2026-12-01
track:
  proposed: [clarify, checklist]
  reasons:
    clarify: two open questions
  confirmed: true
  confirmed_at: 2026-12-02
converge:
  - round: 1
    gaps: 3
    at: 2026-12-03
---
# Feature Specification: Product reviews

## Clarifications
- Q: x

## User Scenarios

### User Story 1 - Write a review (Priority: P1)
Text

### User Story 2 - Browse reviews (Priority: P2)
Text

## Requirements
- **FR-001**: Users can post. [NEEDS CLARIFICATION: limit?]
- **FR-002**: Users can edit.
- **FR-003**: Users can delete. [NEEDS CLARIFICATION: soft?]

## Success Criteria
- **SC-001**: 90% succeed
";

#[test]
fn spec_extracts_ids() {
    let s = parse_spec(SPEC.as_bytes(), Path::new("shop/003-product-reviews"));
    assert_eq!(s.meta.id, "FEAT-shop-003");
    assert_eq!(s.meta.title, "Product reviews");
    let st: Vec<_> = s
        .stories
        .iter()
        .map(|x| (x.id.as_str(), x.title.as_str(), x.priority.as_deref()))
        .collect();
    assert_eq!(
        st,
        vec![
            ("US1", "Write a review", Some("P1")),
            ("US2", "Browse reviews", Some("P2"))
        ]
    );
    let r: Vec<_> = s.requirements.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(r, vec!["FR-001", "FR-002", "FR-003", "SC-001"]);
    assert_eq!(s.requirements[1].text, "Users can edit.");
    assert_eq!(s.needs_clarification, 2);
    assert!(s.has_clarifications);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
}

#[test]
fn spec_without_frontmatter_defaults() {
    let s = parse_spec(
        b"# Feature Specification: Product reviews\n\nbody\n",
        Path::new("/root/shop/003-product-reviews"),
    );
    assert_eq!(s.meta.id, "FEAT-shop-003");
    assert_eq!(s.meta.project, "shop");
    assert_eq!(s.meta.feature, "003-product-reviews");
    assert_eq!(s.meta.title, "Product reviews");
    assert!(s.warnings.iter().any(|w| w.code == "missing_frontmatter"));
}

#[test]
fn spec_track_roundtrip() {
    let s = parse_spec(SPEC.as_bytes(), Path::new("shop/003-product-reviews"));
    assert_eq!(
        s.meta.track.proposed,
        vec![OptStep::Clarify, OptStep::Checklist]
    );
    assert_eq!(s.meta.track.reasons["clarify"], "two open questions");
    assert!(s.meta.track.confirmed);
    assert_eq!(s.meta.track.confirmed_at.as_deref(), Some("2026-12-02"));
    assert_eq!(s.meta.converge.len(), 1);
    assert_eq!(s.meta.converge[0].round, 1);
    assert_eq!(s.meta.converge[0].gaps, 3);
    assert_eq!(s.meta.converge[0].at, "2026-12-03");
}

#[test]
fn checklist_items() {
    let md = "# Checklist\n\n- [ ] CHK001 Is it clear? [Clarity, Spec §FR-004]\n- [x] CHK002 Done thing\n- [X] CHK003 Upper\n```\n- [ ] CHK004 fenced\n```\n";
    let c = parse_checklist(md.as_bytes(), "ux");
    assert_eq!(c.domain, "ux");
    assert_eq!(c.items.len(), 3);
    assert_eq!(c.items[0].id, "CHK001");
    assert!(!c.items[0].checked);
    assert_eq!(c.items[0].text, "Is it clear?");
    assert_eq!(c.items[0].refs, vec!["Clarity", "Spec §FR-004"]);
    assert!(c.items[1].checked && c.items[2].checked);
    assert!(c.items[1].refs.is_empty());
}

#[test]
fn doc_frontmatter() {
    let d = parse_doc(
        b"---\ntask: TASK-009\nstep: implement\ntitle: Notes\ntasks_hash: abc\n---\n# H1\n\n## Sec\nx\n",
        "research/notes.md",
    );
    assert_eq!(d.task.as_deref(), Some("TASK-009"));
    assert_eq!(d.step, Some(Step::Implement));
    assert_eq!(d.title, "Notes");
    assert_eq!(d.tasks_hash.as_deref(), Some("abc"));
    assert_eq!(d.sections.len(), 1);
    let d = parse_doc(b"# H1 title\n", "a/b.md");
    assert_eq!(d.title, "H1 title");
    let d = parse_doc(b"nothing", "a/b.md");
    assert_eq!(d.title, "b");
}

#[test]
fn doc_intro_text_becomes_a_section() {
    let d = parse_doc(
        b"---\ntask: TASK-001\n---\n# Research\n\nPrior art lives here.\n\nMore.\n\n## Options\nA or B\n",
        "research.md",
    );
    assert_eq!(d.sections.len(), 2);
    assert_eq!(d.sections[0].level, 2);
    assert_eq!(d.sections[0].title, "");
    assert_eq!(d.sections[0].anchor, "intro");
    assert_eq!(d.sections[0].body_md, "Prior art lives here.\n\nMore.");
    assert_eq!(d.sections[1].title, "Options");

    // No headings at all: the whole body is the intro.
    let d = parse_doc(b"Just some notes.\n", "docs/notes.md");
    assert_eq!(d.sections.len(), 1);
    assert_eq!(d.sections[0].anchor, "intro");
    assert_eq!(d.sections[0].body_md, "Just some notes.");

    // Only an H1 and blank lines: no intro.
    let d = parse_doc(b"# Title\n\n\n## A\nx\n", "research.md");
    assert_eq!(d.sections.len(), 1);
    assert_eq!(d.sections[0].title, "A");

    let s = parse_spec(
        b"# Feature Specification: X\n\nSummary line.\n\n## Requirements\n- r\n",
        Path::new("shop/001-x"),
    );
    assert_eq!(s.sections[0].anchor, "intro");
    assert_eq!(s.sections[0].body_md, "Summary line.");
}

#[test]
fn checklist_tilde_fence_hides_items() {
    let md = "# C\n~~~\n- [ ] CHK009 fenced\n~~~\n- [ ] CHK001 real\n";
    let c = parse_checklist(md.as_bytes(), "ux");
    let ids: Vec<&str> = c.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, vec!["CHK001"]);
}
