import type { Feature } from './generated/Feature';
import type { FeatureMeta } from './generated/FeatureMeta';
import type { FeatureStep } from './generated/FeatureStep';
import type { Plan } from './generated/Plan';
import type { StepView } from './generated/StepView';
import type { Task } from './generated/Task';

/** Test data shared by the flow-map tests: a feature at Implement with Clarify and Analyze skipped. */
export const STEPS: FeatureStep[] = [
  'specify',
  'clarify',
  'plan',
  'checklist',
  'tasks',
  'analyze',
  'implement',
  'converge',
];

const view = (step: FeatureStep, state: StepView['state'], extra: Partial<StepView> = {}) => ({
  step,
  state,
  enabled: state !== 'skipped',
  reason: null,
  flags: [],
  ...extra,
});

export function makeFeature(over: Partial<Feature> = {}): Feature {
  const meta: FeatureMeta = {
    id: 'P-003-product-reviews',
    project: 'p',
    feature: '003-product-reviews',
    title: 'Product reviews',
    kind: 'feature',
    status: 'active',
    created: null,
    track: {
      proposed: ['checklist'],
      reasons: { clarify: 'Spec is clear', checklist: 'Touches the API', analyze: 'One story' },
      confirmed: true,
      confirmed_at: '2026-12-01',
    },
    converge: [{ round: 1, gaps: 2, unverified: 0, at: '2026-12-02' }],
    changes: [],
  };
  return {
    meta,
    spec: {
      meta,
      stories: [
        { id: 'US1', title: 'Write a review', priority: 'P1' },
        { id: 'US2', title: 'Read reviews', priority: 'P2' },
      ],
      requirements: [
        { id: 'FR-001', text: 'Users can write' },
        { id: 'FR-003', text: 'Users can rate' },
        { id: 'FR-004', text: 'Nobody does this yet' },
      ],
      needs_clarification: 0,
      has_clarifications: false,
      sections: [],
      warnings: [],
    },
    plan_id: 'P-003-product-reviews',
    checklists: [
      {
        domain: 'requirements',
        title: 'Spec quality',
        items: [{ id: 'CHK001', text: 'a', checked: true, refs: [] }],
      },
      {
        domain: 'security',
        title: 'Security',
        items: [
          { id: 'CHK001', text: 'a', checked: true, refs: [] },
          { id: 'CHK002', text: 'b', checked: false, refs: [] },
        ],
      },
    ],
    docs: [
      {
        path: 'research.md',
        title: 'Research',
        task: null,
        step: null,
        tasks_hash: null,
        sections: [],
      },
      {
        path: 'contracts/api.md',
        title: 'API',
        task: null,
        step: null,
        tasks_hash: null,
        sections: [],
      },
      {
        path: 'analysis.md',
        title: 'Analysis',
        task: null,
        step: null,
        tasks_hash: null,
        sections: [],
      },
      {
        path: 'docs/api-notes.md',
        title: 'API notes',
        task: 'TASK-002',
        step: null,
        tasks_hash: null,
        sections: [],
      },
      {
        path: 'docs/other.md',
        title: 'Other',
        task: 'TASK-001',
        step: null,
        tasks_hash: null,
        sections: [],
      },
    ],
    derived: {
      steps: [
        view('specify', 'done'),
        view('clarify', 'skipped', { reason: 'Spec is clear' }),
        view('plan', 'done'),
        view('checklist', 'active', { flags: ['checklist_pending'] }),
        view('tasks', 'done'),
        view('analyze', 'skipped', { reason: 'One story' }),
        view('implement', 'active'),
        view('converge', 'todo'),
      ],
      current: 'implement',
      gate_open: false,
      // Matches makePlan(): TASK-001 (done) covers FR-001, TASK-002/003 cover FR-003.
      coverage: {
        requirements: [
          {
            id: 'FR-001',
            state: 'claimed',
            tasks: ['TASK-001', 'TASK-003'],
            confirmed: false,
            fix_plans: [],
            changed_at: null,
          },
          {
            id: 'FR-003',
            state: 'planned',
            tasks: ['TASK-002', 'TASK-003'],
            confirmed: false,
            fix_plans: [],
            changed_at: null,
          },
          {
            id: 'FR-004',
            state: 'uncovered',
            tasks: [],
            confirmed: false,
            fix_plans: [],
            changed_at: null,
          },
        ],
        counts: { uncovered: 1, planned: 1, claimed: 1, implemented: 0, verified: 0 },
      },
    },
    dir: '/x',
    has_constitution: false,
    evidence: [],
    fix_plans: [],
    ...over,
  };
}

const task = (id: string, status: Task['status'], covers: string[]): Task => ({
  id,
  name: `Do ${id}`,
  complexity: 2,
  model: null,
  effort: null,
  depends_on: [],
  status,
  tags: [],
  story: 'US1',
  covers,
  converge: null,
  gap: null,
  body_md: '',
});

export function makePlan(): Plan {
  return {
    id: 'P-003-product-reviews',
    project: 'p',
    title: 'Product reviews plan',
    tags: [],
    related: [],
    created: null,
    feature: 'P-003-product-reviews',
    fixes: [],
    sections: [],
    tasks: [
      task('TASK-001', 'done', ['FR-001']),
      task('TASK-002', 'in_progress', ['FR-003']),
      task('TASK-003', 'todo', ['FR-001', 'FR-003']),
    ],
    structured: true,
    source_path: '/x/plan.md',
    content_hash: '',
    warnings: [],
  };
}
