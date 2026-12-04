import type { OpenWork } from './generated/OpenWork';
import type { WorkDetail } from './generated/WorkDetail';

/** Feature FEAT-shop-003: group 3/5, TASK-015 next, 14/32 done, two claimed tasks, spec changed. */
export function makeDetail(over: Partial<WorkDetail> = {}): WorkDetail {
  return {
    id: 'FEAT-shop-003',
    kind: 'feature',
    spec: {
      feature_id: 'FEAT-shop-003',
      title: 'Product reviews',
      kind: 'feature',
      path: '/x/shop/003-product-reviews/spec.md',
      changes_since: [
        {
          at: '2026-12-04T09:00:00+07:00',
          reason: 'limit',
          added: [],
          removed: [],
          changed: ['FR-002'],
        },
      ],
    },
    step: 'implement',
    progress: {
      done: 14,
      total: 32,
      groups: [
        { label: 'US1', done: 6, total: 6 },
        { label: 'US2', done: 6, total: 6 },
        { label: 'US3', done: 2, total: 8 },
        { label: 'US4', done: 0, total: 6 },
        { label: 'US5', done: 0, total: 6 },
      ],
      position: { group_index: 3, group_count: 5, task: 'TASK-015' },
    },
    in_progress: [],
    last_done: [],
    next: ['TASK-015'],
    open_fixes: [],
    truth_check: {
      claimed_done: ['TASK-004', 'TASK-009'],
      lost_commits: [],
      open_requirements: { uncovered: 0, planned: 3, claimed: 1, implemented: 0, verified: 0 },
      gate_open: true,
      flags: [],
      spec_changed: true,
    },
    ...over,
  };
}

export const OPEN: OpenWork[] = [
  {
    id: 'FEAT-shop-003',
    kind: 'feature',
    title: 'Product reviews',
    step: 'implement',
    done: 14,
    total: 32,
    last_activity: '2026-12-04T10:00:00+07:00',
  },
  {
    id: 'FEAT-shop-014',
    kind: 'small',
    title: 'Bump axum to 0.8',
    step: 'implement',
    done: 0,
    total: 1,
    last_activity: '2026-12-03',
  },
  {
    id: 'PLAN-shop-021',
    kind: 'fix',
    title: 'Fix the character limit',
    step: null,
    done: 1,
    total: 2,
    last_activity: '2026-12-02',
  },
];
