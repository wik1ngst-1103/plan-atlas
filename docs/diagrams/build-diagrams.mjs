// Plan Atlas diagrams drawn to the diagram-design primitives (dark skin from the app's own tokens).
// build(slug, lang) -> { svg, w, h, title }. CLI: node dd.mjs <out dir> writes one HTML per diagram and language.
import { writeFileSync, mkdirSync } from 'node:fs';

export const SK = {
  paper: '#0b0c0f', paper2: '#131418', ink: '#eef0f3', muted: '#a1a6b0', soft: '#8b919b',
  rule: 'rgba(238,240,243,0.14)', ruleSolid: '#3a3d44', accent: '#6aa3ff', accentTint: 'rgba(106,163,255,0.10)',
  ok: '#4fd69a', warn: '#f2b544', bad: '#f26d6d',
};
// type ramp: sized for a 1000-wide canvas shown at ~1.8x in the films and 2x in the README
const R = { name: 20, sub: 16, arrow: 16, legend: 16 };
const SANS = "'Geist', system-ui, sans-serif";
const MONO = "'Geist Mono', ui-monospace, monospace";
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');
const snap = (v) => { if (v % 4) throw new Error(`off-grid value ${v}`); return v; };
const textW = (s, size, mono) => [...s].length * size * (mono ? 0.62 : 0.6);

function Canvas(slug, w, h) {
  const zones = [], edges = [], nodes = [], extra = [];
  const fit = (label, s, size, mono, box) => {
    const tw = textW(s, size, mono) + 32;
    if (tw > box) throw new Error(`${slug}: "${s}" needs ${Math.ceil(tw)}px, box ${label} is ${box}px`);
  };
  return {
    // kind: step | focal | optional | store | external | ok | warn | bad | terminal
    node({ id, x, y, w: bw, h: bh, name, sub = '', kind = 'step', monoName = false, subColor }) {
      [x, y, bw, bh].forEach(snap);
      fit(id, name, R.name, monoName, bw);
      if (sub) fit(id, sub, R.sub, true, bw);
      const st = {
        step: [SK.paper2, SK.ruleSolid, ''], focal: [SK.accentTint, SK.accent, ''], optional: [SK.paper, SK.soft, '5,4'],
        store: [SK.paper2, SK.ruleSolid, ''], external: [SK.paper, SK.soft, ''], ok: [SK.paper2, SK.ok, ''],
        warn: [SK.paper2, SK.warn, ''], bad: [SK.paper2, SK.bad, ''], terminal: [SK.paper2, SK.ok, ''],
      }[kind];
      const rx = kind === 'terminal' ? bh / 2 : 6;
      const cx = x + bw / 2, cy = y + bh / 2;
      // name and sublabel centred as a block; baseline = centre + 0.35 em
      const gap = 6;
      const nameC = sub ? cy - (R.sub + gap) / 2 : cy;
      const subC = cy + (R.name + gap) / 2;
      const nameFill = { ok: SK.ok, warn: SK.warn, bad: SK.bad }[kind] || (kind === 'optional' ? SK.muted : SK.ink);
      nodes.push(`  <g id="${slug}-n-${id}">
    <rect x="${x}" y="${y}" width="${bw}" height="${bh}" rx="${rx}" fill="${SK.paper}"/>
    <rect x="${x}" y="${y}" width="${bw}" height="${bh}" rx="${rx}" fill="${st[0]}" stroke="${st[1]}" stroke-width="1.2"${st[2] ? ` stroke-dasharray="${st[2]}"` : ''}/>
${kind === 'store' ? `    <line x1="${x + 8}" y1="${y + 6}" x2="${x + bw - 8}" y2="${y + 6}" stroke="${SK.ruleSolid}" stroke-width="1"/>\n` : ''}    <text x="${cx}" y="${(nameC + R.name * 0.35).toFixed(1)}" fill="${nameFill}" font-size="${R.name}" font-weight="600" font-family="${monoName ? MONO : SANS}" text-anchor="middle">${esc(name)}</text>
${sub ? `    <text x="${cx}" y="${(subC + R.sub * 0.35).toFixed(1)}" fill="${subColor || SK.muted}" font-size="${R.sub}" font-family="${MONO}" text-anchor="middle">${esc(sub)}</text>\n` : ''}  </g>`);
      return { x, y, w: bw, h: bh, cx, cy };
    },
    // orthogonal connector through points, rounded r=8 at each bend; label on segment `seg`, side 'above' | 'below' | 'right' | 'left'
    edge({ id, pts, color = SK.muted, dash = false, label = '', seg = 0, side = 'above', marker = true }) {
      pts.flat().forEach(snap);
      for (let i = 1; i < pts.length; i++) if (pts[i][0] !== pts[i - 1][0] && pts[i][1] !== pts[i - 1][1]) throw new Error(`${slug}: diagonal in ${id}`);
      const r = 8;
      let d = `M ${pts[0][0]} ${pts[0][1]}`;
      for (let i = 1; i < pts.length - 1; i++) {
        const [px, py] = pts[i - 1], [x, y] = pts[i], [nx, ny] = pts[i + 1];
        const ax = x - Math.sign(x - px) * r, ay = y - Math.sign(y - py) * r;
        const bx = x + Math.sign(nx - x) * r, by = y + Math.sign(ny - y) * r;
        d += ` L ${ax} ${ay} Q ${x} ${y} ${bx} ${by}`;
      }
      d += ` L ${pts.at(-1)[0]} ${pts.at(-1)[1]}`;
      const mk = color === SK.accent ? 'arrow-accent' : color === SK.ok ? 'arrow-ok' : color === SK.bad ? 'arrow-bad' : 'arrow';
      let lab = '';
      if (label) {
        if ([...label].length > 14) throw new Error(`${slug}: label "${label}" over 14 chars`);
        const [a, b] = [pts[seg], pts[seg + 1]];
        const lw = Math.ceil((textW(label, R.arrow, true) + 12) / 4) * 4, lh = 20;
        let mx, my;
        if (a[1] === b[1]) { // horizontal: centred, 8px gap above or below
          mx = (a[0] + b[0]) / 2 - lw / 2;
          my = side === 'below' ? a[1] + 8 : a[1] - 8 - lh;
          const span = Math.abs(a[0] - b[0]);
          if (lw > span - 8) throw new Error(`${slug}: label "${label}" (${lw}px) wider than its segment (${span}px)`);
        } else { // vertical: beside, 8px gap
          my = (a[1] + b[1]) / 2 - lh / 2;
          mx = side === 'left' ? a[0] - 8 - lw : a[0] + 8;
        }
        lab = `\n    <rect x="${mx}" y="${my}" width="${lw}" height="${lh}" rx="2" fill="${SK.paper}"/>
    <text x="${mx + lw / 2}" y="${my + 15}" fill="${color === SK.muted ? SK.soft : color}" font-size="${R.arrow}" font-family="${MONO}" text-anchor="middle" letter-spacing="0.06em">${esc(label)}</text>`;
      }
      edges.push(`  <g id="${slug}-e-${id}">
    <path d="${d}" fill="none" stroke="${color}" stroke-width="1.6"${dash ? ' stroke-dasharray="5,4"' : ''}${marker ? ` marker-end="url(#${slug}-${mk})"` : ''}/>${lab}
  </g>`);
    },
    // dashed boundary drawn first; eyebrow label on a paper mask over the top border
    zone({ x, y, w: zw, h: zh, label }) {
      [x, y, zw, zh].forEach(snap);
      const size = 14, lw = Math.ceil((textW(label, size, true) + 16) / 4) * 4;
      zones.push(`  <g id="${slug}-zone">
    <rect x="${x}" y="${y}" width="${zw}" height="${zh}" rx="8" fill="rgba(238,240,243,0.02)" stroke="${SK.soft}" stroke-width="1" stroke-dasharray="4,4"/>
    <rect x="${x + zw / 2 - lw / 2}" y="${y - 10}" width="${lw}" height="20" rx="2" fill="${SK.paper}"/>
    <text x="${x + zw / 2}" y="${y + 5}" fill="${SK.soft}" font-size="${size}" font-family="${MONO}" text-anchor="middle" letter-spacing="0.14em">${esc(label)}</text>
  </g>`);
    },
    legend(y, items) {
      const parts = [`  <g id="${slug}-legend">`, `    <line x1="32" y1="${y}" x2="${w - 32}" y2="${y}" stroke="${SK.rule}" stroke-width="1"/>`];
      let x = 32;
      for (const it of items) {
        const iy = y + 24;
        if (it.kind === 'line') parts.push(`    <line x1="${x}" y1="${iy + 8}" x2="${x + 28}" y2="${iy + 8}" stroke="${it.color}" stroke-width="1.6"${it.dash ? ' stroke-dasharray="5,4"' : ''}/>`);
        else parts.push(`    <rect x="${x}" y="${iy}" width="28" height="16" rx="3" fill="${it.fill || SK.paper2}" stroke="${it.color}" stroke-width="1.2"${it.dash ? ' stroke-dasharray="5,4"' : ''}/>`);
        parts.push(`    <text x="${x + 40}" y="${iy + 13.6}" fill="${SK.muted}" font-size="${R.legend}" font-family="${SANS}">${esc(it.text)}</text>`);
        x += 40 + Math.ceil(textW(it.text, R.legend, false) / 4) * 4 + 40;
      }
      if (x - 40 > w - 32) throw new Error(`${slug}: legend too wide (${x - 40})`);
      parts.push('  </g>');
      extra.push(parts.join('\n'));
    },
    svg(title, desc) {
      const m = (name, c) => `<marker id="${slug}-${name}" markerWidth="8" markerHeight="6" refX="7" refY="3" orient="auto"><polygon points="0 0, 8 3, 0 6" fill="${c}"/></marker>`;
      return `<svg viewBox="0 0 ${w} ${h}" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="${slug}-title ${slug}-desc">
  <title id="${slug}-title">${esc(title)}</title>
  <desc id="${slug}-desc">${esc(desc)}</desc>
  <defs>
    ${m('arrow', SK.muted)}
    ${m('arrow-accent', SK.accent)}
    ${m('arrow-ok', SK.ok)}
    ${m('arrow-bad', SK.bad)}
  </defs>
  <rect width="100%" height="100%" fill="${SK.paper}"/>
${zones.join('\n')}
${edges.join('\n')}
${nodes.join('\n')}
${extra.join('\n')}
</svg>`;
    },
  };
}

const L = {
  en: {
    wf: { t: 'Feature workflow', d: 'A feature runs specify, plan, tasks, implement and converge; clarify, checklist and analyze run only when the spec calls for them, and converge sends gaps back as new tasks until none remain.', gap: 'GAP → NEW TASK', done: '0 GAPS', term: 'Verified', lg: ['always runs', 'optional, when the spec calls for it', 'converge loop'] },
    paths: { t: 'Three paths to a spec', d: 'New behavior becomes a feature, a bug against a requirement becomes a fix plan, everything else gets a small spec, and a plan with no spec is refused.',
      rows: [['New behavior', 'Feature', 'full workflow'], ['Bug against FR-002', 'Fix plan', 'fixes: FR-002'], ['Everything else', 'Small spec', 'a few lines'], ['Plan with no spec', 'Refused', 'create_plan']] },
    roots: { t: 'Where the workflow comes from', d: 'The Plan Atlas workflow adapts GitHub spec-kit and obra superpowers.', a: ['github/spec-kit', 'spec-driven development'], b: ['obra/superpowers', 'questions, verification'], p: ['Plan Atlas workflow', 'adapted, not copied'] },
    ev: { t: 'Where verified comes from', d: 'A commit is looked up in git and a check command is matched against what the hooks saw; anything else stays declared.',
      rows: [['commit f6df3db', 'git log', 'found in repo', 'observed'], ['check: cargo test', 'hook record', 'passed, seen', 'observed'], ['check, no record', '', '', 'declared']], lk: 'LOOK UP', mt: 'MATCH' },
    arch: { t: 'Plan Atlas architecture', d: 'Claude Code reaches one Rust binary over MCP stdio and hooks; it writes a SQLite index kept in step with the Markdown files and streams live updates to the browser.',
      cc: ['Claude Code', 'agent session'], bin: ['plan-atlas', 'one Rust binary'], br: ['Browser', '127.0.0.1'], idx: ['SQLite index', 'rusqlite'], md: ['Markdown files', 'source of truth'], mcp: 'MCP STDIO', hooks: 'HOOKS', wr: 'WRITES', watch: 'FILE WATCHER', sse: 'SSE' },
    fix: { t: 'Fixing a bug against a requirement', d: 'A verified requirement drops to planned while a fix plan naming it is open, becomes verified again once the fix tasks are done with evidence, and the feature then runs converge again.',
      s: [['verified', 'requirement met'], ['planned', 'fix plan open'], ['verified', 'with evidence'], ['converge', 'run again']], open: 'FIX PLAN OPENS', done: 'FIX TASKS DONE', lg: ['requirement state', 'feature step'] },
    sys: { t: 'Plan Atlas architecture', d: 'Claude Code reaches plan-atlas mcp over stdio and plan-atlas hook through hooks; both feed the SQLite index, a file watcher keeps it in step with the Markdown plans, and plan-atlas server reads it and streams updates to the browser.',
      cc: ['Claude Code', 'agent session'], mcp: ['plan-atlas mcp', 'MCP server'], hook: ['plan-atlas hook', 'hook handler'], idx: ['SQLite index', 'can be rebuilt'], md: ['~/.plan-atlas/plans', '**/*.md, source of truth'], srv: ['plan-atlas server', '127.0.0.1'], br: ['Browser', 'web app'],
      zone: 'ONE RUST BINARY', e: { mcp: 'MCP STDIO', hooks: 'HOOKS', watch: 'FILE WATCHER', rd: 'READS', sse: 'SSE' }, lg: ['in the binary', 'source of truth', 'index', 'outside'] },
    rs: { t: 'Resuming work', d: 'A new session calls resume and continues from the files and the evidence.', a: ['Session stops', 'halfway'], b: ['Next session', 'resume'], c: ['Files + evidence', 'not memory'] },
  },
  vi: {
    wf: { t: 'Quy trình một tính năng', d: 'Một tính năng đi qua specify, plan, tasks, implement và converge; clarify, checklist và analyze chỉ chạy khi spec cần, và converge biến mỗi chỗ thiếu thành việc mới cho tới khi hết.', gap: 'THIẾU → VIỆC', done: 'HẾT CHỖ THIẾU', term: 'Đã xác minh', lg: ['luôn chạy', 'tuỳ chọn, khi spec cần', 'vòng hội tụ'] },
    paths: { t: 'Ba đường vào một spec', d: 'Hành vi mới thành tính năng, lỗi sai một yêu cầu thành plan sửa lỗi, việc còn lại có spec nhỏ, plan không có spec bị từ chối.',
      rows: [['Hành vi mới', 'Tính năng', 'đủ quy trình'], ['Lỗi sai FR-002', 'Plan sửa lỗi', 'fixes: FR-002'], ['Việc còn lại', 'Spec nhỏ', 'vài dòng'], ['Plan không có spec', 'Bị từ chối', 'create_plan']] },
    roots: { t: 'Quy trình đến từ đâu', d: 'Quy trình Plan Atlas kế thừa spec-kit của GitHub và superpowers của obra.', a: ['github/spec-kit', 'hướng đặc tả'], b: ['obra/superpowers', 'hỏi rõ, kiểm chứng'], p: ['Quy trình Plan Atlas', 'kế thừa, không chép'] },
    ev: { t: 'Đã xác minh đến từ đâu', d: 'Commit được tra trong git, lệnh kiểm tra được đối chiếu với ghi nhận của hook; còn lại là tự khai.',
      rows: [['commit f6df3db', 'git log', 'có trong repo', 'quan sát được'], ['check: cargo test', 'hook ghi lại', 'thấy chạy qua', 'quan sát được'], ['check, không ghi', '', '', 'tự khai']], lk: 'TRA', mt: 'ĐỐI CHIẾU' },
    arch: { t: 'Kiến trúc Plan Atlas', d: 'Claude Code gọi một file thực thi Rust qua MCP stdio và hook; nó ghi chỉ mục SQLite khớp với file Markdown và đẩy cập nhật trực tiếp tới trình duyệt.',
      cc: ['Claude Code', 'phiên agent'], bin: ['plan-atlas', 'một file Rust'], br: ['Trình duyệt', '127.0.0.1'], idx: ['Chỉ mục SQLite', 'rusqlite'], md: ['File Markdown', 'nguồn gốc'], mcp: 'MCP STDIO', hooks: 'HOOK', wr: 'GHI', watch: 'THEO DÕI', sse: 'SSE' },
    fix: { t: 'Sửa một bug làm hỏng yêu cầu', d: 'Yêu cầu đã xác minh tụt về planned khi plan sửa lỗi ghi tên nó còn mở, trở lại verified khi các việc sửa xong kèm bằng chứng, rồi tính năng chạy converge lại.',
      s: [['verified', 'đạt yêu cầu'], ['planned', 'plan sửa lỗi mở'], ['verified', 'kèm bằng chứng'], ['converge', 'chạy lại']], open: 'MỞ PLAN SỬA', done: 'SỬA XONG', lg: ['trạng thái yêu cầu', 'bước của tính năng'] },
    sys: { t: 'Kiến trúc Plan Atlas', d: 'Claude Code gọi plan-atlas mcp qua stdio và plan-atlas hook qua hook; cả hai cập nhật chỉ mục SQLite, bộ theo dõi file giữ chỉ mục khớp với các plan Markdown, và plan-atlas server đọc chỉ mục rồi đẩy cập nhật tới trình duyệt.',
      cc: ['Claude Code', 'phiên agent'], mcp: ['plan-atlas mcp', 'MCP server'], hook: ['plan-atlas hook', 'xử lý hook'], idx: ['Chỉ mục SQLite', 'dựng lại được'], md: ['~/.plan-atlas/plans', '**/*.md, nguồn gốc'], srv: ['plan-atlas server', '127.0.0.1'], br: ['Trình duyệt', 'web app'],
      zone: 'MỘT FILE RUST', e: { mcp: 'MCP STDIO', hooks: 'HOOK', watch: 'THEO DÕI FILE', rd: 'ĐỌC', sse: 'SSE' }, lg: ['trong file thực thi', 'nguồn gốc', 'chỉ mục', 'bên ngoài'] },
    rs: { t: 'Làm tiếp công việc', d: 'Session mới gọi resume và làm tiếp từ file và bằng chứng.', a: ['Session dừng', 'giữa chừng'], b: ['Session sau', 'resume'], c: ['File + bằng chứng', 'không dựa trí nhớ'] },
  },
};

export function build(name, lang, suffix = '') {
  const T = L[lang];
  const slug = `${name}-${lang}${suffix}`;
  if (name === 'workflow') {
    const t = T.wf, W = 1000, H = 396, c = Canvas(slug, W, H);
    const X = (i) => 32 + i * 196, Y = 108, BW = 152, BH = 64, MID = Y + 32;
    const names = ['specify', 'plan', 'tasks', 'implement', 'converge'];
    // optional detours: leave one step's bottom, return into the next step's bottom
    const OY = 240, OH = 56, OM = OY + 28;
    const opt = [['clarify', 140], ['checklist', 336], ['analyze', 532]];
    for (let i = 0; i < 4; i++) c.edge({ id: `m${i}`, pts: [[X(i) + BW, MID], [X(i + 1), MID]] });
    opt.forEach(([nm, ox], i) => {
      const outX = X(i) + 88, inX = X(i + 1) + 76; // ports on the bottom edges
      c.edge({ id: `o${i}a`, pts: [[outX, Y + BH], [outX, OM], [ox, OM]], dash: true });
      c.edge({ id: `o${i}b`, pts: [[ox + 148, OM], [inX, OM], [inX, Y + BH]], dash: true });
    });
    // converge loop: gaps go back to implement as new tasks
    c.edge({ id: 'loop', pts: [[X(4) + 40, Y], [X(4) + 40, 52], [X(3) + 40, 52], [X(3) + 40, Y]], color: SK.accent, label: t.gap, seg: 1, side: 'above' });
    c.edge({ id: 'exit', pts: [[X(4) + 112, Y + BH], [X(4) + 112, OY]], color: SK.ok, label: t.done, seg: 0, side: 'left' });
    names.forEach((nm, i) => c.node({ id: nm, x: X(i), y: Y, w: BW, h: BH, name: nm, kind: i === 4 ? 'focal' : 'step', monoName: true }));
    opt.forEach(([nm, ox]) => c.node({ id: nm, x: ox, y: OY, w: 148, h: OH, name: nm, kind: 'optional', monoName: true }));
    c.node({ id: 'done', x: X(4) - 16, y: OY, w: 184, h: OH, name: t.term, kind: 'terminal' });
    c.legend(336, [{ color: SK.ruleSolid, text: t.lg[0] }, { color: SK.soft, dash: true, fill: SK.paper, text: t.lg[1] }, { kind: 'line', color: SK.accent, text: t.lg[2] }]);
    return { svg: c.svg(t.t, t.d), w: W, h: H, title: t.t };
  }
  if (name === 'paths') {
    const t = T.paths, W = 1000, H = 372, c = Canvas(slug, W, H);
    t.rows.forEach((r, i) => {
      const y = 16 + i * 88, m = y + 32;
      const bad = i === 3;
      c.edge({ id: `r${i}`, pts: [[364, m], [516, m]], color: bad ? SK.bad : SK.muted, dash: bad });
      c.node({ id: `in${i}`, x: 32, y, w: 332, h: 64, name: r[0], kind: 'external' });
      c.node({ id: `out${i}`, x: 516, y, w: 452, h: 64, name: r[1], sub: r[2], kind: bad ? 'bad' : i === 0 ? 'focal' : 'step' });
    });
    return { svg: c.svg(t.t, t.d), w: W, h: H, title: t.t };
  }
  if (name === 'roots') {
    const t = T.roots, W = 1000, H = 340, c = Canvas(slug, W, H);
    c.edge({ id: 'a', pts: [[392, 88], [492, 88], [492, 156], [600, 156]] });
    c.edge({ id: 'b', pts: [[392, 252], [492, 252], [492, 184], [600, 184]] });
    c.node({ id: 'a', x: 32, y: 52, w: 360, h: 72, name: t.a[0], sub: t.a[1], kind: 'external', monoName: true });
    c.node({ id: 'b', x: 32, y: 216, w: 360, h: 72, name: t.b[0], sub: t.b[1], kind: 'external', monoName: true });
    c.node({ id: 'p', x: 600, y: 128, w: 368, h: 84, name: t.p[0], sub: t.p[1], kind: 'focal' });
    return { svg: c.svg(t.t, t.d), w: W, h: H, title: t.t };
  }
  if (name === 'evidence') {
    const t = T.ev, W = 1000, H = 304, c = Canvas(slug, W, H);
    t.rows.forEach((r, i) => {
      const y = 16 + i * 96, m = y + 36;
      const obs = !!r[1];
      if (obs) {
        c.edge({ id: `a${i}`, pts: [[332, m], [412, m]] });
        c.edge({ id: `b${i}`, pts: [[668, m], [748, m]], color: SK.ok });
      } else c.edge({ id: `a${i}`, pts: [[332, m], [748, m]], color: SK.muted, dash: true });
      c.node({ id: `c${i}`, x: 32, y, w: 300, h: 72, name: r[0], kind: 'external', monoName: true });
      if (obs) c.node({ id: `k${i}`, x: 412, y, w: 256, h: 72, name: r[1], sub: r[2], kind: 'step', monoName: i === 0 });
      c.node({ id: `s${i}`, x: 748, y: y + 8, w: 220, h: 56, name: r[3], kind: obs ? 'ok' : 'warn' });
    });
    return { svg: c.svg(t.t, t.d), w: W, h: H, title: t.t };
  }
  if (name === 'arch') {
    const t = T.arch, W = 1000, H = 372, c = Canvas(slug, W, H);
    c.edge({ id: 'mcp', pts: [[252, 88], [392, 88]], label: t.mcp });
    c.edge({ id: 'hooks', pts: [[252, 120], [392, 120]], label: t.hooks, side: 'below' });
    c.edge({ id: 'wr', pts: [[528, 168], [528, 268]], label: t.wr, side: 'right' });
    c.edge({ id: 'watch', pts: [[232, 304], [392, 304]], label: t.watch });
    c.edge({ id: 'sse', pts: [[664, 104], [788, 104]], label: t.sse });
    c.node({ id: 'cc', x: 32, y: 64, w: 220, h: 80, name: t.cc[0], sub: t.cc[1], kind: 'external' });
    c.node({ id: 'bin', x: 392, y: 40, w: 272, h: 128, name: t.bin[0], sub: t.bin[1], kind: 'focal', monoName: true });
    c.node({ id: 'br', x: 788, y: 64, w: 180, h: 80, name: t.br[0], sub: t.br[1], kind: 'external' });
    c.node({ id: 'idx', x: 392, y: 268, w: 272, h: 72, name: t.idx[0], sub: t.idx[1], kind: 'store' });
    c.node({ id: 'md', x: 32, y: 268, w: 200, h: 72, name: t.md[0], sub: t.md[1], kind: 'store' });
    return { svg: c.svg(t.t, t.d), w: W, h: H, title: t.t };
  }
  if (name === 'bugfix') {
    // state machine: one requirement's state while a bug against it is fixed
    const t = T.fix, W = 1000, H = 328, c = Canvas(slug, W, H);
    const X = (i) => 32 + i * 368, Y = 32, BW = 200, BH = 80, MID = Y + 40;
    c.edge({ id: 'open', pts: [[X(0) + BW, MID], [X(1), MID]], label: t.open });
    c.edge({ id: 'done', pts: [[X(1) + BW, MID], [X(2), MID]], color: SK.ok, label: t.done });
    c.edge({ id: 'conv', pts: [[X(2) + BW / 2, Y + BH], [X(2) + BW / 2, 168]], color: SK.accent });
    [0, 1, 2].forEach((i) => c.node({ id: `s${i}`, x: X(i), y: Y, w: BW, h: BH, name: t.s[i][0], sub: t.s[i][1], monoName: true, kind: i === 1 ? 'warn' : 'ok' }));
    c.node({ id: 'conv', x: X(2), y: 168, w: BW, h: 64, name: t.s[3][0], sub: t.s[3][1], kind: 'focal', monoName: true });
    c.legend(264, [{ color: SK.ok, text: t.lg[0] }, { color: SK.accent, fill: SK.accentTint, text: t.lg[1] }]);
    return { svg: c.svg(t.t, t.d), w: W, h: H, title: t.t };
  }
  if (name === 'system') {
    // architecture: who talks to whom; the binary's three entry points sit in one zone
    const t = T.sys, W = 1000, H = 480, c = Canvas(slug, W, H);
    c.zone({ x: 288, y: 28, w: 304, h: 376, label: t.zone });
    c.edge({ id: 'mcp', pts: [[204, 100], [316, 100]], label: t.e.mcp });
    c.edge({ id: 'hooks', pts: [[204, 220], [316, 220]], label: t.e.hooks });
    c.edge({ id: 'm2i', pts: [[564, 100], [604, 100], [604, 140], [648, 140]] });
    c.edge({ id: 'h2i', pts: [[564, 220], [616, 220], [616, 160], [648, 160]] });
    c.edge({ id: 'rd', pts: [[648, 180], [632, 180], [632, 340], [564, 340]], label: t.e.rd, seg: 1, side: 'right' });
    c.edge({ id: 'watch', pts: [[808, 304], [808, 196]], color: SK.accent, label: t.e.watch, side: 'right' });
    c.edge({ id: 'sse', pts: [[316, 340], [204, 340]], label: t.e.sse });
    c.node({ id: 'cc', x: 32, y: 64, w: 172, h: 192, name: t.cc[0], sub: t.cc[1], kind: 'external' });
    c.node({ id: 'br', x: 32, y: 304, w: 172, h: 72, name: t.br[0], sub: t.br[1], kind: 'external' });
    c.node({ id: 'mcp', x: 316, y: 64, w: 248, h: 72, name: t.mcp[0], sub: t.mcp[1], monoName: true });
    c.node({ id: 'hook', x: 316, y: 184, w: 248, h: 72, name: t.hook[0], sub: t.hook[1], monoName: true });
    c.node({ id: 'srv', x: 316, y: 304, w: 248, h: 72, name: t.srv[0], sub: t.srv[1], monoName: true });
    c.node({ id: 'idx', x: 648, y: 124, w: 320, h: 72, name: t.idx[0], sub: t.idx[1], kind: 'store' });
    c.node({ id: 'md', x: 648, y: 304, w: 320, h: 72, name: t.md[0], sub: t.md[1], kind: 'focal', monoName: true });
    c.legend(424, [{ color: SK.ruleSolid, text: t.lg[0] }, { color: SK.accent, fill: SK.accentTint, text: t.lg[1] }, { color: SK.ruleSolid, text: t.lg[2] }, { color: SK.soft, fill: SK.paper, text: t.lg[3] }]);
    return { svg: c.svg(t.t, t.d), w: W, h: H, title: t.t };
  }
  if (name === 'resume') {
    const t = T.rs, W = 1000, H = 160, c = Canvas(slug, W, H);
    c.edge({ id: 'a', pts: [[296, 80], [356, 80]] });
    c.edge({ id: 'b', pts: [[620, 80], [680, 80]] });
    c.node({ id: 'a', x: 32, y: 40, w: 264, h: 80, name: t.a[0], sub: t.a[1], kind: 'external' });
    c.node({ id: 'b', x: 356, y: 40, w: 264, h: 80, name: t.b[0], sub: t.b[1], kind: 'focal', subColor: SK.accent });
    c.node({ id: 'c', x: 680, y: 40, w: 288, h: 80, name: t.c[0], sub: t.c[1], kind: 'store' });
    return { svg: c.svg(t.t, t.d), w: W, h: H, title: t.t };
  }
  throw new Error('unknown diagram ' + name);
}

export const NAMES = ['workflow', 'paths', 'roots', 'evidence', 'arch', 'resume', 'bugfix', 'system'];

// HTML wrapper per the dark template, fonts from the repo so Vietnamese renders offline
export function html(d, fontDir) {
  const ff = (fam, file, r) => `@font-face { font-family: '${fam}'; src: url('${fontDir}/${file}.woff2') format('woff2'); font-weight: 100 900; unicode-range: ${r}; }`;
  const vi = 'U+0102-0103, U+0110-0111, U+0128-0129, U+0168-0169, U+01A0-01A1, U+01AF-01B0, U+0300-0301, U+0303-0304, U+0308-0309, U+0323, U+0329, U+1EA0-1EF9, U+20AB';
  const ext = 'U+0100-02BA, U+02BD-02C5, U+02C7-02CC, U+02CE-02D7, U+02DD-02FF, U+1D00-1DBF, U+1E00-1E9F, U+1EF2-1EFF, U+2020, U+20A0-20AA, U+20AD-20C0, U+2113, U+2C60-2C7F, U+A720-A7FF';
  const lat = 'U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+2000-206F, U+20AC, U+2122, U+2190-2193, U+2212, U+2215, U+FEFF, U+FFFD';
  return `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>${esc(d.title)}</title>
  <style>
    ${ff('Geist', 'geist-vietnamese', vi)}
    ${ff('Geist', 'geist-latin-ext', ext)}
    ${ff('Geist', 'geist-latin', lat)}
    ${ff('Geist Mono', 'geist-mono-vietnamese', vi)}
    ${ff('Geist Mono', 'geist-mono-latin-ext', ext)}
    ${ff('Geist Mono', 'geist-mono-latin', lat)}
    *, *::before, *::after { box-sizing: border-box; margin: 0; padding: 0; }
    body { font-family: 'Geist', system-ui, sans-serif; background: ${SK.paper}; color: ${SK.ink}; padding: 3rem 2rem; }
    .frame { max-width: ${d.w + 64}px; margin: 0 auto; }
    h1 { font-size: 2rem; font-weight: 600; letter-spacing: -0.02em; margin-bottom: 1.5rem; }
    .diagram-container { width: 100%; overflow-x: auto; }
    svg { width: 100%; min-width: ${d.w}px; display: block; }
  </style>
</head>
<body>
  <div class="frame">
    <h1>${esc(d.title)}</h1>
    <div class="diagram-container">
${d.svg}
    </div>
  </div>
</body>
</html>
`;
}

if (process.argv[1] && process.argv[1].endsWith('dd.mjs')) {
  const [out, fontDir] = process.argv.slice(2);
  mkdirSync(out, { recursive: true });
  for (const n of NAMES) for (const lang of ['en', 'vi']) {
    const d = build(n, lang);
    writeFileSync(`${out}/${n}-${lang}.html`, html(d, fontDir));
  }
  console.log('ok');
}
