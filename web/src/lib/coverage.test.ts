import { describe, expect, it } from 'vitest';
import { STATE_ORDER, coverageRows, evidenceLines, fixLinks } from './coverage';
import { EVIDENCE, coverageFeature, coveragePlan } from './coverage.fixture';
import { setLocale, t } from './i18n';
import { get } from 'svelte/store';

describe('coverage', () => {
  it('sorts rows by state order, then id', () => {
    setLocale('en');
    const rows = coverageRows(coverageFeature(), coveragePlan());
    expect(rows.map((r) => [r.cov.state, r.req.id])).toEqual([
      ['uncovered', 'FR-004'],
      ['claimed', 'FR-003'],
      ['verified', 'FR-001'],
      ['verified', 'SC-001'],
    ]);
    expect(STATE_ORDER).toEqual(['uncovered', 'claimed', 'planned', 'implemented', 'verified']);
    expect(rows.find((r) => r.req.id === 'FR-001')!.tasks[0].taskId).toBe('TASK-001');
    expect(rows.find((r) => r.req.id === 'FR-004')!.tasks).toEqual([]);
  });

  it('labels a verified commit and a passing check as observed', () => {
    setLocale('en');
    const lines = evidenceLines(EVIDENCE[0], get(t));
    expect(lines.map((l) => l.label)).toEqual(['observed', 'observed']);
    expect(lines.some((l) => l.code === 'cargo test review || true')).toBe(true);
    expect(lines.some((l) => l.text.includes('9f2c1ab'))).toBe(true);
  });

  it('labels an unverified commit and an unobserved check as declared', () => {
    setLocale('en');
    const lines = evidenceLines(EVIDENCE[1], get(t));
    expect(lines.map((l) => l.label)).toEqual(['declared', 'declared']);
    expect(lines.some((l) => l.code === 'yarn lint')).toBe(true);
    expect(lines.some((l) => l.text.includes('deadbeef'))).toBe(true);
  });

  it('returns no lines for a task without a completion', () => {
    expect(evidenceLines(undefined, get(t))).toEqual([]);
    const edits = {
      ...EVIDENCE[1],
      completion: { ...EVIDENCE[1].completion, commits: [], checks: [], edits_observed: 7 },
    };
    const lines = evidenceLines(edits, get(t));
    expect(lines).toHaveLength(1);
    expect(lines[0].label).toBe('observed');
    expect(lines[0].text).toContain('7');
  });
});

describe('coverage snapshot', () => {
  it('does not show evidence for a requirement the completion did not cover', () => {
    setLocale('en');
    const f = coverageFeature();
    // TASK-001 now covers FR-004 too, but it was completed covering FR-001 only.
    f.derived.coverage.requirements = f.derived.coverage.requirements.map((r) =>
      r.id === 'FR-004' ? { ...r, state: 'claimed', tasks: ['TASK-001'] } : r,
    );
    const row = coverageRows(f, coveragePlan()).find((r) => r.req.id === 'FR-004')!;
    const lines = row.tasks[0].lines;
    expect(lines.some((l) => l.label === 'observed')).toBe(false);
    expect(lines).toHaveLength(1);
    expect(lines[0].label).toBe('declared');
    expect(lines[0].text).toContain('FR-004');
    // FR-001, which the completion covered, keeps its evidence.
    const fr1 = coverageRows(f, coveragePlan()).find((r) => r.req.id === 'FR-001')!;
    expect(fr1.tasks[0].lines.some((l) => l.label === 'observed')).toBe(true);
  });
});

describe('fixLinks', () => {
  it('marks a fix plan open while a task is not done (or it has none)', () => {
    const f = coverageFeature({
      fix_plans: [
        { plan_id: 'PLAN-p-009', title: 'a', fixes: [], done: 2, total: 2 },
        { plan_id: 'PLAN-p-021', title: 'b', fixes: [], done: 1, total: 2 },
        { plan_id: 'PLAN-p-030', title: 'c', fixes: [], done: 0, total: 0 },
      ],
    });
    const cov = {
      ...f.derived.coverage.requirements[0],
      fix_plans: ['PLAN-p-009', 'PLAN-p-021', 'PLAN-p-030'],
    };
    expect(fixLinks(f, cov)).toEqual([
      { planId: 'PLAN-p-009', open: false },
      { planId: 'PLAN-p-021', open: true },
      { planId: 'PLAN-p-030', open: true },
    ]);
  });
});
