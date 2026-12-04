import { writable } from 'svelte/store';
import type { PlanSummary } from './generated/PlanSummary';
import { planStatus } from './plans';

/** What a plan list is ordered by; `created` desc ("newest first") is the default. */
export type PlanSortKey = 'created' | 'title' | 'status' | 'progress';
export type SortDir = 'asc' | 'desc';
export type PlanSort = { key: PlanSortKey; dir: SortDir };

export const DEFAULT_SORT: PlanSort = { key: 'created', dir: 'desc' };
/** The direction a column starts in when first picked. */
export const FIRST_DIR: Record<PlanSortKey, SortDir> = {
  created: 'desc',
  title: 'asc',
  status: 'asc',
  progress: 'desc',
};

/** Number at the end of a plan id ("PLAN-shop-021" → 21): ids are handed out in creation order. */
export const planSeq = (id: string) => Number(/(\d+)$/.exec(id)?.[1] ?? 0);

/**
 * Creation order: the frontmatter date when there is one (imported plans often have none),
 * then the id's sequence number.
 */
function byCreated(a: PlanSummary, b: PlanSummary) {
  const ca = a.created ?? '';
  const cb = b.created ?? '';
  if (ca !== cb) return ca < cb ? -1 : 1;
  return planSeq(a.id) - planSeq(b.id) || a.id.localeCompare(b.id);
}

/** Running work first, then not started, then done, then plans with no task list. */
const STATUS_RANK = { in_progress: 0, todo: 1, done: 2, none: 3 } as const;
const statusRank = (p: PlanSummary) =>
  STATUS_RANK[
    planStatus(
      p.done_count,
      p.task_count,
      p.tasks.some((x) => x.status !== 'todo'),
    ) ?? 'none'
  ];
/** Plans with no task list sort after every plan with one, in both directions. */
const ratio = (p: PlanSummary) => (p.task_count ? p.done_count / p.task_count : -1);

export function sortPlans(plans: PlanSummary[], sort: PlanSort): PlanSummary[] {
  const sign = sort.dir === 'asc' ? 1 : -1;
  const cmp = (a: PlanSummary, b: PlanSummary): number => {
    switch (sort.key) {
      case 'title':
        return sign * a.title.localeCompare(b.title) || -byCreated(a, b);
      case 'status':
        return sign * (statusRank(a) - statusRank(b)) || -byCreated(a, b);
      case 'progress': {
        const [ra, rb] = [ratio(a), ratio(b)];
        if (ra < 0 || rb < 0) return rb - ra || -byCreated(a, b);
        return sign * (ra - rb) || -byCreated(a, b);
      }
      default:
        return sign * byCreated(a, b);
    }
  };
  return [...plans].sort(cmp);
}

/** Pick a column: the same column flips its direction, a new one starts in its natural one. */
export const toggleSort = (cur: PlanSort, key: PlanSortKey): PlanSort =>
  cur.key === key ? { key, dir: cur.dir === 'asc' ? 'desc' : 'asc' } : { key, dir: FIRST_DIR[key] };

const KEY = 'plan-atlas.planSort';
function initial(): PlanSort {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? 'null');
    if (v && v.key in FIRST_DIR && (v.dir === 'asc' || v.dir === 'desc')) return v;
  } catch {
    /* private window or bad value: the default */
  }
  return DEFAULT_SORT;
}

/** The order every plan table uses, remembered across visits. */
export const planSort = writable<PlanSort>(initial());
planSort.subscribe((v) => {
  try {
    localStorage.setItem(KEY, JSON.stringify(v));
  } catch {
    /* not saved; the order still applies for this visit */
  }
});
