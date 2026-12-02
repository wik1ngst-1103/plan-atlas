import type { ConvergeRound } from './generated/ConvergeRound';
import type { Doc } from './generated/Doc';
import type { Feature } from './generated/Feature';
import type { FeatureStep } from './generated/FeatureStep';
import type { Plan } from './generated/Plan';
import type { StepView } from './generated/StepView';

/** The eight workflow steps, in order. */
export const STEP_ORDER: FeatureStep[] = [
  'specify',
  'clarify',
  'plan',
  'checklist',
  'tasks',
  'analyze',
  'implement',
  'converge',
];

export type Artifact =
  | { kind: 'spec'; stories: string[]; reqs: string[] }
  | { kind: 'doc'; path: string; title: string; task?: string }
  | { kind: 'checklist'; domain: string; checked: number; total: number }
  | { kind: 'tasks'; done: number; total: number; active: string[] }
  | { kind: 'rounds'; rounds: ConvergeRound[] };

export interface FlowColumn {
  step: FeatureStep;
  view: StepView;
  artifacts: Artifact[];
}

/** The spec-quality checklist written by specify (every other checklist is a domain checklist). */
export const REQUIREMENTS_CHECKLIST = 'requirements';

/**
 * Which step produced a doc without a `task`: its `step` frontmatter, else analysis.md →
 * analyze, else plan (research, data-model, quickstart, contracts/* and other design notes).
 */
const docStep = (d: Doc): FeatureStep => d.step ?? (d.path === 'analysis.md' ? 'analyze' : 'plan');

/**
 * One column per step (always 8, in `STEP_ORDER`) with the documents and summaries that step
 * produced. Docs written for a task hang under implement (the UI groups them by task).
 */
export function buildFlow(feature: Feature, plan: Plan | null): FlowColumn[] {
  const out = new Map<FeatureStep, Artifact[]>(STEP_ORDER.map((s) => [s, []]));
  const add = (s: FeatureStep, a: Artifact) => out.get(s)!.push(a);
  const { spec } = feature;

  add('specify', {
    kind: 'spec',
    stories: spec.stories.map((s) => s.id),
    reqs: spec.requirements.map((r) => r.id),
  });
  if (spec.has_clarifications) {
    add('clarify', { kind: 'doc', path: 'spec.md', title: 'Clarifications' });
  }
  if (plan) add('plan', { kind: 'doc', path: 'plan.md', title: plan.title });

  for (const c of feature.checklists) {
    add(c.domain === REQUIREMENTS_CHECKLIST ? 'specify' : 'checklist', {
      kind: 'checklist',
      domain: c.domain,
      checked: c.items.filter((i) => i.checked).length,
      total: c.items.length,
    });
  }

  if (plan && plan.tasks.length) {
    const summary: Artifact = {
      kind: 'tasks',
      done: plan.tasks.filter((t) => t.status === 'done').length,
      total: plan.tasks.length,
      active: plan.tasks
        .filter((t) => t.status === 'in_progress' || t.status === 'review')
        .map((t) => t.id),
    };
    add('tasks', summary);
    add('implement', { ...summary, active: [...summary.active] });
  }

  for (const d of feature.docs) {
    if (d.task) add('implement', { kind: 'doc', path: d.path, title: d.title, task: d.task });
    else add(docStep(d), { kind: 'doc', path: d.path, title: d.title });
  }

  if (feature.meta.converge.length) {
    add('converge', { kind: 'rounds', rounds: feature.meta.converge });
  }

  const views = new Map(feature.derived.steps.map((v) => [v.step, v]));
  return STEP_ORDER.map((step) => ({
    step,
    view: views.get(step) ?? { step, state: 'todo', enabled: true, reason: null, flags: [] },
    artifacts: out.get(step)!,
  }));
}

/** Tasks whose `covers` lists requirement `id`, and the docs written for those tasks. */
export function relatedTo(
  id: string,
  feature: Feature,
  plan: Plan | null,
): { tasks: string[]; docs: string[] } {
  const tasks = (plan?.tasks ?? []).filter((t) => t.covers.includes(id)).map((t) => t.id);
  const set = new Set(tasks);
  const docs = feature.docs.filter((d) => d.task && set.has(d.task)).map((d) => d.path);
  return { tasks, docs };
}
