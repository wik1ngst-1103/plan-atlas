import { get } from 'svelte/store';
import type { Feature } from './generated/Feature';
import type { Plan } from './generated/Plan';
import type { ReqCoverage } from './generated/ReqCoverage';
import type { ReqState } from './generated/ReqState';
import type { Requirement } from './generated/Requirement';
import type { TaskEvidence } from './generated/TaskEvidence';
import { t as tStore, type Params } from './i18n';

export type Translate = (key: string, params?: Params) => string;

/** States that need attention first (spec §9.1). */
export const STATE_ORDER: ReqState[] = [
  'uncovered',
  'claimed',
  'planned',
  'implemented',
  'verified',
];

export interface TaskEvidenceLine {
  taskId: string;
  /** `code`: a check command, shown verbatim in a `<code>` element. */
  lines: { label: 'observed' | 'declared'; text: string; code?: string }[];
}

/** A fix plan pointing at a requirement; `open` while it has a task not done (spec-lineage §5.2). */
export interface FixLink {
  planId: string;
  open: boolean;
}

export interface CoverageRow {
  req: Requirement;
  cov: ReqCoverage;
  /** Tasks of the feature's own plan (fix-plan tasks are reached through `fixes`). */
  tasks: TaskEvidenceLine[];
  fixes: FixLink[];
  /** Some fix plan of this requirement is open: Confirm is off. */
  fixOpen: boolean;
}

/** The fix plans of one requirement, in `cov.fix_plans` order. */
export function fixLinks(feature: Feature, cov: ReqCoverage): FixLink[] {
  return cov.fix_plans.map((planId) => {
    const s = feature.fix_plans.find((p) => p.plan_id === planId);
    return { planId, open: !!s && (s.total === 0 || s.done < s.total) };
  });
}

/** "2026-12-03T10:20:58+07:00" → "10:20" (the time as recorded, in its own offset). */
export const clock = (at: string | null | undefined): string => (at ? at.slice(11, 16) : '');

/** One line per commit / check / observed edits of a completion; [] when the task has none. */
export function evidenceLines(
  e: TaskEvidence | undefined,
  t: Translate,
): TaskEvidenceLine['lines'] {
  if (!e) return [];
  const c = e.completion;
  const out: TaskEvidenceLine['lines'] = [];
  for (const k of c.checks) {
    out.push(
      k.result === 'pass'
        ? {
            label: 'observed',
            code: k.command,
            text: t('coverage.checkPassed', { time: clock(k.observed_at) }),
          }
        : { label: 'declared', code: k.command, text: t('coverage.checkUnobserved') },
    );
  }
  for (const m of c.commits) {
    out.push(
      m.verified
        ? {
            label: 'observed',
            text: t('coverage.commitVerified', { sha: m.sha.slice(0, 7), files: m.files.length }),
          }
        : { label: 'declared', text: t('coverage.commitDeclared', { sha: m.sha }) },
    );
  }
  if (c.edits_observed > 0) {
    out.push({ label: 'observed', text: t('coverage.edits', { n: c.edits_observed }) });
  }
  return out;
}

/** Rows sorted by STATE_ORDER, then by requirement id. */
export function coverageRows(feature: Feature, plan: Plan | null): CoverageRow[] {
  const t = get(tStore);
  const byId = new Map(feature.derived.coverage.requirements.map((c) => [c.id, c]));
  const done = new Set(plan?.tasks.filter((x) => x.status === 'done').map((x) => x.id) ?? []);
  const rows: CoverageRow[] = [];
  for (const req of feature.spec.requirements) {
    const cov = byId.get(req.id);
    if (!cov) continue;
    const tasks = cov.tasks
      .filter((taskId) => !taskId.includes('/'))
      .map((taskId) => {
        if (!done.has(taskId)) return { taskId, lines: [] };
        const e = feature.evidence.find((x) => x.task === taskId);
        // Evidence counts only for the requirements the task covered when it was
        // completed (spec §5.2); for one added later the task is just claimed.
        if (e && !e.completion.covers.includes(req.id)) {
          return {
            taskId,
            lines: [
              { label: 'declared' as const, text: t('coverage.notInSnapshot', { id: req.id }) },
            ],
          };
        }
        return { taskId, lines: evidenceLines(e, t) };
      });
    const fixes = fixLinks(feature, cov);
    rows.push({ req, cov, tasks, fixes, fixOpen: fixes.some((f) => f.open) });
  }
  const rank = (s: ReqState) => STATE_ORDER.indexOf(s);
  return rows.sort(
    (a, b) => rank(a.cov.state) - rank(b.cov.state) || a.req.id.localeCompare(b.req.id),
  );
}
