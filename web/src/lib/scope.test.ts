import { describe, expect, it } from 'vitest';
import { formatRoute, parseRoute } from './router';
import { routeProject } from './scope';

describe('project tabs', () => {
  it('keeps the plain project URL for the overview', () => {
    expect(parseRoute('#/project/shop')).toEqual({ page: 'project', project: 'shop' });
    expect(formatRoute({ page: 'project', project: 'shop' })).toBe('#/project/shop');
  });

  it('round-trips the features and plans tabs', () => {
    for (const tab of ['features', 'plans'] as const) {
      const r = parseRoute(`#/project/shop/${tab}`);
      expect(r).toEqual({ page: 'project', project: 'shop', tab });
      expect(formatRoute(r)).toBe(`#/project/shop/${tab}`);
    }
    expect(parseRoute('#/project/shop/nope')).toEqual({ page: 'project', project: 'shop' });
  });
});

describe('routeProject', () => {
  const known = { 'PLAN-shop-001': { project: 'shop' }, 'FEAT-shop-002': { project: 'shop' } };
  it('names the project a page belongs to', () => {
    expect(routeProject({ page: 'project', project: 'a' }, known)).toBe('a');
    expect(routeProject({ page: 'plan', plan: 'PLAN-shop-001', tab: 'docs' }, known)).toBe('shop');
    expect(routeProject({ page: 'feature', feature: 'FEAT-shop-002', tab: 'flow' }, known)).toBe('shop');
    expect(routeProject({ page: 'board' }, known)).toBeNull();
  });
});
