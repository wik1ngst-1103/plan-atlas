import { describe, expect, it } from 'vitest';
import type { PlanSummary } from './generated/PlanSummary';
import { DEFAULT_SORT, planSeq, sortPlans, toggleSort } from './planSort';

const plan = (id: string, over: Partial<PlanSummary> = {}): PlanSummary => ({
  id,
  project: 'shop',
  title: id,
  tags: [],
  created: null,
  task_count: 0,
  done_count: 0,
  structured: true,
  warnings_count: 0,
  feature: null,
  fixes: [],
  tasks: [],
  ...over,
});
const ids = (ps: PlanSummary[]) => ps.map((p) => p.id);

describe('sortPlans', () => {
  it('puts the newest plan first by default: date, then id number', () => {
    const ps = [
      plan('PLAN-shop-002'),
      plan('PLAN-shop-010'),
      plan('PLAN-shop-011', { created: '2026-12-01' }),
      plan('PLAN-shop-009'),
    ];
    expect(ids(sortPlans(ps, DEFAULT_SORT))).toEqual([
      'PLAN-shop-011',
      'PLAN-shop-010',
      'PLAN-shop-009',
      'PLAN-shop-002',
    ]);
    expect(ids(sortPlans(ps, { key: 'created', dir: 'asc' }))[0]).toBe('PLAN-shop-002');
  });

  it('orders by status with running work first', () => {
    const ps = [
      plan('PLAN-shop-001', { task_count: 2, done_count: 2 }),
      plan('PLAN-shop-002'),
      plan('PLAN-shop-003', { task_count: 2, done_count: 1 }),
      plan('PLAN-shop-004', { task_count: 2 }),
    ];
    expect(ids(sortPlans(ps, { key: 'status', dir: 'asc' }))).toEqual([
      'PLAN-shop-003',
      'PLAN-shop-004',
      'PLAN-shop-001',
      'PLAN-shop-002',
    ]);
  });

  it('keeps plans without tasks last when ordering by progress', () => {
    const ps = [
      plan('PLAN-shop-001'),
      plan('PLAN-shop-002', { task_count: 4, done_count: 1 }),
      plan('PLAN-shop-003', { task_count: 2, done_count: 2 }),
    ];
    expect(ids(sortPlans(ps, { key: 'progress', dir: 'desc' }))).toEqual([
      'PLAN-shop-003',
      'PLAN-shop-002',
      'PLAN-shop-001',
    ]);
    expect(ids(sortPlans(ps, { key: 'progress', dir: 'asc' }))).toEqual([
      'PLAN-shop-002',
      'PLAN-shop-003',
      'PLAN-shop-001',
    ]);
  });
});

describe('toggleSort', () => {
  it('flips the same column and starts a new one in its natural direction', () => {
    expect(toggleSort(DEFAULT_SORT, 'created')).toEqual({ key: 'created', dir: 'asc' });
    expect(toggleSort(DEFAULT_SORT, 'title')).toEqual({ key: 'title', dir: 'asc' });
  });
});

it('planSeq reads the trailing number', () => {
  expect(planSeq('PLAN-adscivil-cde-074')).toBe(74);
  expect(planSeq('odd')).toBe(0);
});
