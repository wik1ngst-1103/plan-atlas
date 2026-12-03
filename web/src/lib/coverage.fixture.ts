import type { Completion } from './generated/Completion';
import type { Feature } from './generated/Feature';
import type { Plan } from './generated/Plan';
import type { ReqState } from './generated/ReqState';
import type { TaskEvidence } from './generated/TaskEvidence';
import { makeFeature, makePlan } from './featureFlow.fixture';

const completion = (task: string, over: Partial<Completion> = {}): Completion => ({
  task,
  at: '2026-12-03T10:21:44+07:00',
  via: 'mcp',
  covers: [],
  commits: [],
  checks: [],
  edits_observed: 0,
  note: null,
  ...over,
});

/** Evidence of TASK-001 (verified: a passing check and a verified commit) and TASK-002 (declared only). */
export const EVIDENCE: TaskEvidence[] = [
  {
    task: 'TASK-001',
    level: 'verified',
    completion: completion('TASK-001', {
      covers: ['FR-001'],
      commits: [
        {
          sha: '9f2c1ab0000000000000000000000000000000aa',
          verified: true,
          repo: '/r',
          files: ['a.rs', 'b.rs', 'c.rs'],
        },
      ],
      checks: [
        {
          command: 'cargo test review || true',
          result: 'pass',
          observed_at: '2026-12-03T10:20:58+07:00',
        },
      ],
    }),
  },
  {
    task: 'TASK-002',
    level: 'claimed',
    completion: completion('TASK-002', {
      covers: ['FR-003'],
      commits: [{ sha: 'deadbeef', verified: false, repo: null, files: [] }],
      checks: [{ command: 'yarn lint', result: 'unobserved', observed_at: null }],
    }),
  },
];

const row = (id: string, state: ReqState, tasks: string[], confirmed = false) => ({
  id,
  state,
  tasks,
  confirmed,
  fix_plans: [] as string[],
  changed_at: null,
});

/** FR-001 verified by TASK-001, FR-003 claimed by TASK-002, FR-004 uncovered, SC-001 confirmed. */
export function coverageFeature(over: Partial<Feature> = {}): Feature {
  const base = makeFeature();
  return makeFeature({
    spec: {
      ...base.spec,
      requirements: [
        { id: 'FR-001', text: 'Users can write' },
        { id: 'FR-003', text: 'Users can rate' },
        { id: 'FR-004', text: 'Nobody does this yet' },
        { id: 'SC-001', text: 'Most finish fast' },
      ],
    },
    derived: {
      ...base.derived,
      coverage: {
        requirements: [
          row('FR-001', 'verified', ['TASK-001']),
          row('FR-003', 'claimed', ['TASK-002']),
          row('FR-004', 'uncovered', []),
          row('SC-001', 'verified', [], true),
        ],
        counts: { uncovered: 1, planned: 0, claimed: 1, implemented: 0, verified: 2 },
      },
    },
    evidence: EVIDENCE,
    ...over,
  });
}

/** TASK-001 and TASK-002 done, TASK-003 still to do. */
export function coveragePlan(): Plan {
  const p = makePlan();
  return {
    ...p,
    tasks: p.tasks.map((t) => (t.id === 'TASK-002' ? { ...t, status: 'done' } : t)),
  };
}
