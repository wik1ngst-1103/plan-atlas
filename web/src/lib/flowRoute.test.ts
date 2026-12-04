import { describe, expect, it } from 'vitest';
import { layoutFlow } from './flow';
import { BOX_H, BOX_MIN, fitFlow, roundedPath, routeFlow } from './flowRoute';

const t = (id: string, depends_on: string[] = []) => ({ id, depends_on });
// One task fanning out to six, which all feed one: the shape that made the old diagram scroll.
const fan = [
  t('A'),
  t('B', ['A']),
  ...['C', 'D', 'E', 'F', 'G', 'H'].map((id) => t(id, ['B'])),
  t('I', ['C', 'D', 'E', 'F', 'G', 'H']),
  t('J', ['I', 'A']),
];

/** Straight runs of a rounded path: M/L points, minus the curve control points. */
function runs(d: string) {
  const out: [number, number][][] = [];
  let cur: [number, number] | null = null;
  for (const m of d.matchAll(/([MLQ])([-\d.]+),([-\d.]+)(?: ([-\d.]+),([-\d.]+))?/g)) {
    const end: [number, number] = m[1] === 'Q' ? [+m[4], +m[5]] : [+m[2], +m[3]];
    if (m[1] === 'L' && cur) out.push([cur, end]);
    cur = end;
  }
  return out;
}

describe('routeFlow', () => {
  for (const orient of ['h', 'v'] as const) {
    it(`draws only orthogonal connectors that miss other boxes (${orient})`, () => {
      const layout = layoutFlow(fan, { maxPerWave: orient === 'v' ? 3 : Infinity });
      const geo = routeFlow(layout, orient, 200);
      const [w, h] = [200, BOX_H];
      for (const r of geo.edges) {
        for (const [a, b] of runs(r.d)) {
          expect(a[0] === b[0] || a[1] === b[1]).toBe(true);
          for (const [id, p] of geo.nodes) {
            if (id === r.edge.from || id === r.edge.to) continue;
            // The segment's midpoint never lies inside a box it does not attach to.
            const mx = (a[0] + b[0]) / 2;
            const my = (a[1] + b[1]) / 2;
            const inside = mx > p.x + 1 && mx < p.x + w - 1 && my > p.y + 1 && my < p.y + h - 1;
            expect(inside, `${r.edge.from}>${r.edge.to} crosses ${id}`).toBe(false);
          }
        }
      }
      for (const p of geo.nodes.values()) {
        expect(p.x + w).toBeLessThanOrEqual(geo.width);
        expect(p.y + h).toBeLessThanOrEqual(geo.height);
      }
    });
  }

  it('gives every connector on a box edge its own attach point', () => {
    const geo = routeFlow(layoutFlow(fan), 'h', 200);
    const starts = geo.edges
      .filter((r) => r.edge.from === 'B')
      .map((r) =>
        r.d
          .match(/^M([-\d.]+),([-\d.]+)/)!
          .slice(1)
          .join(','),
      );
    expect(new Set(starts).size).toBe(6);
  });
});

describe('fitFlow', () => {
  it('keeps left to right when it fits', () => {
    const f = fitFlow(fan, 2000, 'auto');
    expect(f.orient).toBe('h');
    expect(f.layout.waves).toBe(5);
  });

  it('turns top to bottom and splits a wide wave over lines that fit', () => {
    const f = fitFlow(fan, 800, 'auto');
    expect(f.orient).toBe('v');
    expect(f.boxW).toBeGreaterThanOrEqual(BOX_MIN);
    // The six parallel tasks share one group over several lines.
    const six = f.layout.nodes.filter((n) => 'CDEFGH'.includes(n.id));
    expect(new Set(six.map((n) => n.group)).size).toBe(1);
    expect(new Set(six.map((n) => n.wave)).size).toBeGreaterThan(1);
    expect(routeFlow(f.layout, f.orient, f.boxW).width).toBeLessThanOrEqual(800);
  });

  it('honours an explicit direction and never goes below the minimum box', () => {
    const f = fitFlow(fan, 300, 'h');
    expect([f.orient, f.boxW]).toEqual(['h', BOX_MIN]);
  });
});

it('roundedPath rounds the elbows and drops collinear points', () => {
  const d = roundedPath([
    { x: 0, y: 0 },
    { x: 20, y: 0 },
    { x: 40, y: 0 },
    { x: 40, y: 40 },
  ]);
  expect(d).toBe('M0,0 L32,0 Q40,0 40,8 L40,40');
});
