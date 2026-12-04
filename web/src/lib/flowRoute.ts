import type { Task } from './generated/Task';
import { layoutFlow, type FlowEdge, type FlowLayout } from './flow';

/**
 * Geometry of a layered flow diagram, after the diagram-design connector rules:
 * orthogonal connectors with rounded elbows, one attach point per connector on a
 * box edge, one lane per connector in the gap between two waves (no stacked
 * strokes), and edges that skip waves pass through reserved slots — thin lanes
 * between the boxes of the wave in between — never behind another box.
 *
 * `h` runs waves left to right; `v` runs them top to bottom, so a long plan reads by
 * scrolling the page. Coordinates are computed on two abstract axes — major (along
 * the waves) and cross (within a wave) — and mapped to x/y at the end. Each wave is
 * centred on the cross axis on its own: connectors turn in the gaps, so boxes of
 * consecutive waves need not line up.
 */

export type Orient = 'h' | 'v';
export type Pt = { x: number; y: number };
export type RoutedEdge = { edge: FlowEdge; d: string };
export type FlowGeometry = {
  orient: Orient;
  boxW: number;
  boxH: number;
  width: number;
  height: number;
  nodes: Map<string, Pt>;
  edges: RoutedEdge[];
  /** One per group of waves (a split wave spans several): label position and band. */
  groups: { n: number; label: Pt; band: { x: number; y: number; w: number; h: number } }[];
};

export const BOX_H = 64;
export const BOX_MIN = 176;
export const BOX_MAX = 232;
const BOX_IDEAL = 208;
const PAD = 16;
/** Band for the wave labels: above the columns (h) or left of the rows (v). */
const HEAD_H = 28;
const HEAD_V = 64;
/** Gap between two items of the same wave, and the width of a pass-through slot. */
const CROSS_GAP = 16;
const SLOT = 4;
const RADIUS = 8;
/** Attach points keep this far from a box corner. */
const PORT_INSET = 12;

/** Gap between two waves: room for one lane per connector crossing it. */
const gapFor = (lanes: number) => Math.min(128, Math.max(48, 14 * (lanes + 1)));

type Stop = { wave: number; row: number };
const stopKey = (s: Stop) => `${s.wave}:${s.row}`;

function stopsOf(e: FlowEdge, at: Map<string, Stop>): Stop[] {
  return [at.get(e.from)!, ...e.via, at.get(e.to)!];
}

/** Gap widths, from the number of lanes each one needs (independent of the box size). */
export function flowGaps(layout: FlowLayout): number[] {
  const at = new Map(layout.nodes.map((n) => [n.id, { wave: n.wave, row: n.row }]));
  const lanes = Array.from({ length: Math.max(0, layout.waves - 1) }, () => 0);
  for (const e of layout.edges) {
    if (e.broken) continue;
    const s = stopsOf(e, at);
    for (let i = 0; i + 1 < s.length; i++) lanes[s[i].wave - 1]++;
  }
  return lanes.map(gapFor);
}

/** Boxes and pass-through slots of each wave. */
function waveItems(layout: FlowLayout) {
  const items = Array.from({ length: layout.waves }, () => ({ boxes: 0, slots: 0 }));
  for (const n of layout.nodes) items[n.wave - 1].boxes++;
  for (const e of layout.edges) for (const v of e.via) items[v.wave - 1].slots++;
  return items;
}

/** Cross extent of the widest wave for a box of cross size `c`. */
function crossExtent(layout: FlowLayout, c: number) {
  return Math.max(
    0,
    ...waveItems(layout).map(
      ({ boxes, slots }) => boxes * c + slots * SLOT + Math.max(0, boxes + slots - 1) * CROSS_GAP,
    ),
  );
}

/** Widest box (≤ BOX_MAX) that lets every wave fit `room` px on the cross axis, or 0. */
function widestBox(layout: FlowLayout, room: number) {
  let w = BOX_MAX;
  for (const { boxes, slots } of waveItems(layout)) {
    if (!boxes) continue;
    const fixed = slots * SLOT + Math.max(0, boxes + slots - 1) * CROSS_GAP;
    w = Math.min(w, Math.floor((room - fixed) / boxes));
  }
  return w;
}

/**
 * Layout, direction and box width for a container `avail` px wide. Left to right
 * while every wave fits side by side at a readable box width; otherwise top to
 * bottom, with waves too wide for one line split over several. An explicit
 * direction is honoured; whatever still does not fit is scaled or panned by the view.
 */
export function fitFlow(
  tasks: Pick<Task, 'id' | 'depends_on'>[],
  avail: number,
  want: Orient | 'auto',
): { layout: FlowLayout; orient: Orient; boxW: number } {
  const base = layoutFlow(tasks);
  const waves = Math.max(1, base.waves);
  const gaps = flowGaps(base).reduce((a, b) => a + b, 0);
  const wH = Math.min(BOX_MAX, Math.floor((avail - 2 * PAD - gaps) / waves));
  if (want === 'h' || (want === 'auto' && wH >= BOX_MIN))
    return { layout: base, orient: 'h', boxW: Math.max(BOX_MIN, wH) };

  const room = avail - 2 * PAD - HEAD_V;
  const perLine = Math.max(1, Math.floor((room + CROSS_GAP) / (BOX_IDEAL + CROSS_GAP)));
  // Slots take room too: tighten the split until the widest line fits, if it can.
  for (let k = perLine; k >= 1; k--) {
    const layout = layoutFlow(tasks, { maxPerWave: k });
    const w = widestBox(layout, room);
    if (w >= BOX_MIN || k === 1) return { layout, orient: 'v', boxW: Math.max(BOX_MIN, w) };
  }
  return { layout: base, orient: 'v', boxW: BOX_MIN };
}

/** Orthogonal polyline → SVG path with rounded elbows; repeated and collinear points are dropped. */
export function roundedPath(points: Pt[]): string {
  const same = (a: number, b: number) => Math.abs(a - b) < 0.01;
  const pts: Pt[] = [];
  for (const p of points) {
    const last = pts[pts.length - 1];
    if (last && same(last.x, p.x) && same(last.y, p.y)) continue;
    const prev = pts[pts.length - 2];
    if (
      prev &&
      last &&
      ((same(prev.x, last.x) && same(last.x, p.x)) || (same(prev.y, last.y) && same(last.y, p.y)))
    )
      pts.pop();
    pts.push(p);
  }
  if (pts.length < 2) return '';
  const f = (n: number) => Math.round(n * 10) / 10;
  const unit = (p: Pt, q: Pt) => {
    const l = Math.hypot(q.x - p.x, q.y - p.y) || 1;
    return { x: (q.x - p.x) / l, y: (q.y - p.y) / l };
  };
  let d = `M${f(pts[0].x)},${f(pts[0].y)}`;
  for (let i = 1; i < pts.length - 1; i++) {
    const [a, b, c] = [pts[i - 1], pts[i], pts[i + 1]];
    const r = Math.min(
      RADIUS,
      Math.hypot(b.x - a.x, b.y - a.y) / 2,
      Math.hypot(c.x - b.x, c.y - b.y) / 2,
    );
    const [ua, uc] = [unit(b, a), unit(b, c)];
    d += ` L${f(b.x + ua.x * r)},${f(b.y + ua.y * r)} Q${f(b.x)},${f(b.y)} ${f(b.x + uc.x * r)},${f(b.y + uc.y * r)}`;
  }
  const z = pts[pts.length - 1];
  return `${d} L${f(z.x)},${f(z.y)}`;
}

export function routeFlow(layout: FlowLayout, orient: Orient, boxW: number): FlowGeometry {
  const h = orient === 'h';
  const L = h ? boxW : BOX_H; // box length along the waves
  const C = h ? BOX_H : boxW; // box length across them
  const crossBase = PAD + (h ? HEAD_H : HEAD_V);
  const gaps = flowGaps(layout);
  const extent = crossExtent(layout, C);

  const waveStart: number[] = [];
  let m = PAD;
  for (let w = 0; w < layout.waves; w++) {
    waveStart.push(m);
    m += L + (gaps[w] ?? 0);
  }
  const majorEnd = layout.waves ? waveStart[layout.waves - 1] + L + PAD : 2 * PAD;

  // Cross position of every box and slot: each wave in row order, centred.
  const at = new Map(layout.nodes.map((n) => [n.id, { wave: n.wave, row: n.row }]));
  const items: { s: Stop; size: number }[][] = Array.from({ length: layout.waves }, () => []);
  for (const n of layout.nodes)
    items[n.wave - 1].push({ s: { wave: n.wave, row: n.row }, size: C });
  for (const e of layout.edges) for (const v of e.via) items[v.wave - 1].push({ s: v, size: SLOT });
  const place = new Map<string, { start: number; size: number }>();
  for (const list of items) {
    list.sort((a, b) => a.s.row - b.s.row);
    const used = list.reduce((n, x) => n + x.size, 0) + Math.max(0, list.length - 1) * CROSS_GAP;
    let c = crossBase + (extent - used) / 2;
    for (const x of list) {
      place.set(stopKey(x.s), { start: c, size: x.size });
      c += x.size + CROSS_GAP;
    }
  }
  const mid = (s: Stop) => {
    const p = place.get(stopKey(s))!;
    return p.start + p.size / 2;
  };
  const xy = (major: number, cross: number): Pt =>
    h ? { x: major, y: cross } : { x: cross, y: major };

  const live = layout.edges.filter((e) => !e.broken);
  const route = new Map(live.map((e) => [e, stopsOf(e, at)]));

  // Attach points: on each box edge, one per connector, ordered like where they lead.
  const outs = new Map<string, FlowEdge[]>();
  const ins = new Map<string, FlowEdge[]>();
  for (const e of live) {
    (outs.get(e.from) ?? outs.set(e.from, []).get(e.from)!).push(e);
    (ins.get(e.to) ?? ins.set(e.to, []).get(e.to)!).push(e);
  }
  const port = (id: string, k: number, n: number) =>
    place.get(stopKey(at.get(id)!))!.start +
    PORT_INSET +
    ((C - 2 * PORT_INSET) * (k + 1)) / (n + 1);
  const outPort = new Map<FlowEdge, number>();
  const inPort = new Map<FlowEdge, number>();
  for (const [id, es] of outs)
    [...es]
      .sort((a, b) => mid(route.get(a)![1]) - mid(route.get(b)![1]))
      .forEach((e, k) => outPort.set(e, port(id, k, es.length)));
  for (const [id, es] of ins) {
    const prev = (e: FlowEdge) => {
      const s = route.get(e)!;
      return s.length > 2 ? mid(s[s.length - 2]) : (outPort.get(e) ?? 0);
    };
    [...es]
      .sort((a, b) => prev(a) - prev(b))
      .forEach((e, k) => inPort.set(e, port(id, k, es.length)));
  }

  // Cross position at each stop: the ports at both ends, the slot's middle in between.
  const crossAt = (e: FlowEdge, i: number, s: Stop[]) =>
    i === 0 ? outPort.get(e)! : i === s.length - 1 ? inPort.get(e)! : mid(s[i]);

  // Lanes: in each gap, connectors heading down take the lanes nearest the source when
  // they start lower, those heading up when they start higher, so turns do not cross.
  type Hop = { e: FlowEdge; i: number; from: number; to: number };
  const hops: Hop[][] = gaps.map(() => []);
  for (const [e, s] of route)
    for (let i = 0; i + 1 < s.length; i++)
      hops[s[i].wave - 1].push({ e, i, from: crossAt(e, i, s), to: crossAt(e, i + 1, s) });
  const lane = new Map<string, number>();
  const hopKey = (e: FlowEdge, i: number) => `${e.from}>${e.to}:${i}`;
  hops.forEach((hs, g) => {
    const down = hs.filter((x) => x.to > x.from).sort((a, b) => b.from - a.from);
    const flat = hs.filter((x) => x.to === x.from);
    const up = hs.filter((x) => x.to < x.from).sort((a, b) => a.from - b.from);
    const ordered = [...down, ...flat, ...up];
    const start = waveStart[g] + L;
    ordered.forEach((x, k) =>
      lane.set(hopKey(x.e, x.i), start + (gaps[g] * (k + 1)) / (ordered.length + 1)),
    );
  });

  const broken = layout.edges.some((e) => e.broken);
  const outside = crossBase + extent + 12;
  const edges: RoutedEdge[] = [];
  for (const e of layout.edges) {
    const a = at.get(e.from)!;
    const b = at.get(e.to)!;
    if (e.broken) {
      // A cycle edge may point backwards: loop it outside every box, dashed by the view.
      const m1 = waveStart[a.wave - 1] + L;
      const m2 = waveStart[b.wave - 1];
      edges.push({
        edge: e,
        d: roundedPath([
          xy(m1, mid(a)),
          xy(m1 + 12, mid(a)),
          xy(m1 + 12, outside),
          xy(m2 - 12, outside),
          xy(m2 - 12, mid(b)),
          xy(m2, mid(b)),
        ]),
      });
      continue;
    }
    const s = route.get(e)!;
    const pts: Pt[] = [xy(waveStart[a.wave - 1] + L, crossAt(e, 0, s))];
    for (let i = 0; i + 1 < s.length; i++) {
      const lm = lane.get(hopKey(e, i))!;
      const next = crossAt(e, i + 1, s);
      pts.push(xy(lm, crossAt(e, i, s)), xy(lm, next));
      const w = s[i + 1].wave - 1;
      pts.push(xy(waveStart[w], next));
      if (i + 1 < s.length - 1) pts.push(xy(waveStart[w] + L, next));
    }
    edges.push({ edge: e, d: roundedPath(pts) });
  }

  const crossEnd = crossBase + extent + PAD + (broken ? 20 : 0);
  const nodes = new Map(
    layout.nodes.map(
      (n) => [n.id, xy(waveStart[n.wave - 1], place.get(stopKey(n))!.start)] as const,
    ),
  );

  // Groups: a split wave's lines share one label and one band.
  const groups: FlowGeometry['groups'] = [];
  layout.waveGroup.forEach((g, w) => {
    const last = groups[groups.length - 1];
    const end = waveStart[w] + L;
    if (last && last.n === g) {
      if (h) last.band.w = end + 8 - last.band.x;
      else last.band.h = end + 8 - last.band.y;
      return;
    }
    const s = waveStart[w] - 8;
    groups.push({
      n: g,
      label: h ? { x: waveStart[w], y: PAD + 12 } : { x: PAD, y: waveStart[w] + BOX_H / 2 + 4 },
      band: h
        ? { x: s, y: PAD - 4, w: L + 16, h: crossEnd - PAD }
        : { x: PAD - 8, y: s, w: crossBase + extent - PAD + 16, h: L + 16 },
    });
  });

  const [width, height] = h ? [majorEnd, crossEnd] : [crossEnd, majorEnd];
  return { orient, boxW, boxH: BOX_H, width, height, nodes, edges, groups };
}
