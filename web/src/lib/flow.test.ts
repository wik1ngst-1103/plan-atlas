import { describe, expect, it } from 'vitest';
import { layoutFlow, lineage, type FlowLayout } from './flow';

const t = (id: string, ...deps: string[]) => ({ id, depends_on: deps });
const node = (l: FlowLayout, id: string) => l.nodes.find((n) => n.id === id)!;
const critical = (l: FlowLayout) => l.nodes.filter((n) => n.critical).map((n) => n.id);
const criticalEdges = (l: FlowLayout) =>
  l.edges.filter((e) => e.critical).map((e) => `${e.from}>${e.to}`);

describe('layoutFlow', () => {
  it('empty_plan', () => {
    expect(layoutFlow([])).toEqual({
      waves: 0,
      waveGroup: [],
      nodes: [],
      edges: [],
      independent: [],
      warnings: [],
    });
  });

  it('straight_chain', () => {
    const l = layoutFlow([t('A'), t('B', 'A'), t('C', 'B')]);
    expect(l.waves).toBe(3);
    expect(l.nodes.map((n) => [n.id, n.wave, n.row])).toEqual([
      ['A', 1, 0],
      ['B', 2, 0],
      ['C', 3, 0],
    ]);
    expect(critical(l)).toEqual(['A', 'B', 'C']);
    expect(criticalEdges(l)).toEqual(['A>B', 'B>C']);
  });

  it('diamond', () => {
    const l = layoutFlow([t('T1'), t('T2', 'T1'), t('T3', 'T1'), t('T4', 'T2', 'T3')]);
    expect(l.nodes.map((n) => n.wave)).toEqual([1, 2, 2, 3]);
    expect(node(l, 'T2').row).toBe(0);
    expect(node(l, 'T3').row).toBe(1);
    expect(critical(l)).toEqual(['T1', 'T2', 'T4']);
    expect(criticalEdges(l).sort()).toEqual(['T1>T2', 'T2>T4']);
  });

  it('independent_tasks', () => {
    const l = layoutFlow([t('A'), t('B', 'A'), t('C')]);
    expect(l.independent).toEqual(['C']);
    expect(l.nodes.map((n) => n.id)).toEqual(['A', 'B']);
    expect(l.waves).toBe(2);
  });

  it('all_independent', () => {
    const l = layoutFlow([t('A'), t('B')]);
    expect(l.waves).toBe(0);
    expect(l.nodes).toEqual([]);
    expect(l.independent).toEqual(['A', 'B']);
  });

  it('multiple_roots', () => {
    const l = layoutFlow([t('A'), t('B'), t('C', 'A', 'B')]);
    expect([node(l, 'A').wave, node(l, 'A').row]).toEqual([1, 0]);
    expect([node(l, 'B').wave, node(l, 'B').row]).toEqual([1, 1]);
    expect(node(l, 'C').wave).toBe(2);
  });

  it('cycle', () => {
    const l = layoutFlow([t('A', 'B'), t('B', 'A')]);
    expect(l.edges.filter((e) => e.broken)).toHaveLength(1);
    expect(l.warnings).toHaveLength(1);
    expect(l.warnings[0].code).toBe('cycle');
    expect(l.nodes.map((n) => n.id).sort()).toEqual(['A', 'B']);
    expect(l.independent).toEqual([]);
  });

  it('self_dependency', () => {
    const l = layoutFlow([t('A', 'A')]);
    expect(l.warnings).toEqual([{ code: 'cycle', task: 'A', dep: 'A' }]);
    expect(node(l, 'A').wave).toBe(1);
    expect(l.independent).toEqual([]);
  });

  it('unknown_dep', () => {
    const l = layoutFlow([t('A', 'ZZZ')]);
    expect(l.warnings).toEqual([{ code: 'unknown_dep', task: 'A', dep: 'ZZZ' }]);
    expect(l.edges).toEqual([]);
    expect(l.independent).toEqual(['A']);
  });

  it('duplicate_ids_and_deps', () => {
    const l = layoutFlow([t('A'), t('A'), t('B', 'A', 'A')]);
    expect(l.nodes.map((n) => n.id)).toEqual(['A', 'B']);
    expect(l.edges.map((e) => `${e.from}>${e.to}`)).toEqual(['A>B']);
  });

  it('barycenter_reduces_crossing', () => {
    const l = layoutFlow([t('A'), t('B'), t('C', 'B'), t('D', 'A')]);
    expect(node(l, 'D').row).toBe(0);
    expect(node(l, 'C').row).toBe(1);
  });

  it('long_edge_routes_around_boxes', () => {
    const l = layoutFlow([t('A'), t('B', 'A'), t('C', 'A'), t('D', 'C'), t('E', 'B', 'D')]);
    expect(node(l, 'E').wave).toBe(4);
    const be = l.edges.find((e) => e.from === 'B' && e.to === 'E')!;
    expect(be.via.map((v) => v.wave)).toEqual([3]);
    expect(be.via[0].row).not.toBe(node(l, 'D').row);
    expect(l.edges.find((e) => e.from === 'A' && e.to === 'B')!.via).toEqual([]);
  });

  it('lineage', () => {
    const l = layoutFlow([t('T1'), t('T2', 'T1'), t('T3', 'T1'), t('T4', 'T2', 'T3')]);
    expect(lineage(l, 'T2')).toEqual(new Set(['T1', 'T2', 'T4']));
    expect(lineage(l, 'T4')).toEqual(new Set(['T1', 'T2', 'T3', 'T4']));
  });
});

describe('layoutFlow maxPerWave', () => {
  it('splits a wide wave into lines of one group and routes through them', () => {
    const tasks = [
      { id: 'A', depends_on: [] },
      ...['B', 'C', 'D'].map((id) => ({ id, depends_on: ['A'] })),
      { id: 'E', depends_on: ['B', 'C', 'D'] },
    ];
    const l = layoutFlow(tasks, { maxPerWave: 2 });
    expect(l.waves).toBe(4);
    expect(l.waveGroup).toEqual([1, 2, 2, 3]);
    const at = Object.fromEntries(l.nodes.map((n) => [n.id, [n.wave, n.group]]));
    expect(at).toEqual({ A: [1, 1], B: [2, 2], C: [2, 2], D: [3, 2], E: [4, 3] });
    // A → D passes the first line through a slot; the critical path still counts groups.
    expect(l.edges.find((e) => e.from === 'A' && e.to === 'D')!.via).toHaveLength(1);
    expect(l.nodes.filter((n) => n.critical).map((n) => n.id)).toEqual(['A', 'B', 'E']);
  });
});
