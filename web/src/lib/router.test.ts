import { describe, expect, it } from 'vitest';
import { formatRoute, parseRoute } from './router';

describe('router', () => {
  it('router_parses_all_routes', () => {
    expect(parseRoute('#/home')).toEqual({ page: 'home' });
    expect(parseRoute('#/project/auth-gateway')).toEqual({
      page: 'project',
      project: 'auth-gateway',
    });
    expect(parseRoute('#/plan/PLAN-auth-001/docs')).toEqual({
      page: 'plan',
      plan: 'PLAN-auth-001',
      tab: 'docs',
    });
    expect(parseRoute('#/plan/PLAN-auth-001/tasks')).toEqual({
      page: 'plan',
      plan: 'PLAN-auth-001',
      tab: 'tasks',
    });
    expect(parseRoute('#/plan/PLAN-auth-001')).toEqual({
      page: 'plan',
      plan: 'PLAN-auth-001',
      tab: 'docs',
    });
    expect(parseRoute('#/plan/PLAN-auth-001/docs/03-technical-analysis')).toEqual({
      page: 'plan',
      plan: 'PLAN-auth-001',
      tab: 'docs',
      anchor: '03-technical-analysis',
    });
    expect(formatRoute({ page: 'plan', plan: 'P 1', tab: 'docs', anchor: 'new-file-a-ts' })).toBe(
      '#/plan/P%201/docs/new-file-a-ts',
    );
    expect(parseRoute('#/plan/P/tasks/x')).toEqual({ page: 'plan', plan: 'P', tab: 'tasks' });
    expect(formatRoute({ page: 'plan', plan: 'P', tab: 'tasks', anchor: 'x' })).toBe(
      '#/plan/P/tasks',
    );
    expect(parseRoute('#/plan/P/flow')).toEqual({ page: 'plan', plan: 'P', tab: 'flow' });
    expect(parseRoute('#/plan/P/flow/x')).toEqual({ page: 'plan', plan: 'P', tab: 'flow' });
    expect(formatRoute({ page: 'plan', plan: 'P', tab: 'flow' })).toBe('#/plan/P/flow');
    expect(parseRoute('#/board')).toEqual({ page: 'board' });
    expect(parseRoute('#/map')).toEqual({ page: 'map' });
  });

  it('falls back to home and decodes segments', () => {
    expect(parseRoute('')).toEqual({ page: 'home' });
    expect(parseRoute('#/nope')).toEqual({ page: 'home' });
    expect(parseRoute('#/project/a%20b')).toEqual({ page: 'project', project: 'a b' });
  });

  it('round-trips through formatRoute', () => {
    const r = { page: 'plan', plan: 'PLAN-x-001', tab: 'tasks' } as const;
    expect(parseRoute(formatRoute(r))).toEqual(r);
  });

  it('router_feature_routes_round_trip', () => {
    expect(parseRoute('#/feature/PROJ-001-login')).toEqual({
      page: 'feature',
      feature: 'PROJ-001-login',
      tab: 'flow',
    });
    for (const tab of ['flow', 'spec', 'plan', 'checklist', 'docs'] as const) {
      const r = { page: 'feature', feature: 'a b', tab } as const;
      expect(formatRoute(r)).toBe(`#/feature/a%20b/${tab}`);
      expect(parseRoute(formatRoute(r))).toEqual(r);
    }
    expect(parseRoute('#/feature/x/nope')).toEqual({ page: 'feature', feature: 'x', tab: 'flow' });
    expect(parseRoute('#/feature')).toEqual({ page: 'home' });
  });
});
