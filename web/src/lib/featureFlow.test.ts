import { describe, expect, it } from 'vitest';
import { buildFlow, relatedTo, type Artifact, type FlowColumn } from './featureFlow';
import { STEPS, makeFeature, makePlan } from './featureFlow.fixture';

const col = (cols: FlowColumn[], step: string) => cols.find((c) => c.step === step)!;
const kinds = (c: FlowColumn) => c.artifacts.map((a) => a.kind);
const paths = (c: FlowColumn) =>
  c.artifacts.flatMap((a: Artifact) => (a.kind === 'doc' ? [a.path] : []));

describe('buildFlow', () => {
  it('keeps 8 columns in step order with skipped states', () => {
    const cols = buildFlow(makeFeature(), makePlan());
    expect(cols.map((c) => c.step)).toEqual(STEPS);
    expect(col(cols, 'clarify').view.state).toBe('skipped');
    expect(col(cols, 'clarify').view.reason).toBe('Spec is clear');
    expect(col(cols, 'analyze').view.state).toBe('skipped');
  });

  it('places each artifact kind in the right column', () => {
    const cols = buildFlow(makeFeature(), makePlan());
    expect(col(cols, 'specify').artifacts[0]).toEqual({
      kind: 'spec',
      stories: ['US1', 'US2'],
      reqs: ['FR-001', 'FR-003', 'FR-004'],
    });
    // The spec-quality checklist belongs to specify, domain checklists to checklist.
    expect(col(cols, 'specify').artifacts).toContainEqual({
      kind: 'checklist',
      domain: 'requirements',
      checked: 1,
      total: 1,
    });
    expect(col(cols, 'checklist').artifacts).toEqual([
      { kind: 'checklist', domain: 'security', checked: 1, total: 2 },
    ]);
    expect(paths(col(cols, 'plan'))).toEqual(['plan.md', 'research.md', 'contracts/api.md']);
    expect(col(cols, 'tasks').artifacts).toEqual([
      { kind: 'tasks', done: 1, total: 3, active: ['TASK-002'] },
    ]);
    expect(paths(col(cols, 'analyze'))).toEqual(['analysis.md']);
    const impl = col(cols, 'implement').artifacts;
    expect(impl).toContainEqual({
      kind: 'doc',
      path: 'docs/api-notes.md',
      title: 'API notes',
      task: 'TASK-002',
    });
    expect(impl).toContainEqual({
      kind: 'doc',
      path: 'docs/other.md',
      title: 'Other',
      task: 'TASK-001',
    });
    expect(col(cols, 'converge').artifacts).toEqual([
      { kind: 'rounds', rounds: [{ round: 1, gaps: 2, unverified: 0, at: '2026-12-02' }] },
    ]);
    expect(kinds(col(cols, 'clarify'))).toEqual([]);
  });

  it('puts clarifications under clarify and a doc step overrides its path', () => {
    const f = makeFeature();
    f.spec.has_clarifications = true;
    f.docs.push({
      path: 'notes/edge.md',
      title: 'Edge',
      task: null,
      step: 'clarify',
      tasks_hash: null,
      sections: [],
    });
    const cols = buildFlow(f, null);
    // Clarify is skipped in the fixture, yet its artifacts are still placed there.
    expect(col(cols, 'clarify').view.state).toBe('skipped');
    expect(paths(col(cols, 'clarify'))).toEqual(['spec.md', 'notes/edge.md']);
    // No plan: no plan.md, no tasks summary.
    expect(paths(col(cols, 'plan'))).toEqual(['research.md', 'contracts/api.md']);
    expect(col(cols, 'tasks').artifacts).toEqual([]);
  });
});

describe('relatedTo', () => {
  it('finds the tasks covering FR-003 and their docs', () => {
    expect(relatedTo('FR-003', makeFeature(), makePlan())).toEqual({
      tasks: ['TASK-002', 'TASK-003'],
      docs: ['docs/api-notes.md'],
    });
  });

  it('is empty for an uncovered requirement or without a plan', () => {
    expect(relatedTo('FR-004', makeFeature(), makePlan())).toEqual({ tasks: [], docs: [] });
    expect(relatedTo('FR-003', makeFeature(), null)).toEqual({ tasks: [], docs: [] });
  });
});
