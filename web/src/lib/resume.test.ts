import { get } from 'svelte/store';
import { beforeEach, describe, expect, it } from 'vitest';
import { setLocale, t } from './i18n';
import { positionLine, resumePrompt, truthLines } from './resume';
import { makeDetail } from './resume.fixture';

beforeEach(() => setLocale('en'));

describe('resume', () => {
  it('builds the position line with and without groups', () => {
    const tr = get(t);
    const p = makeDetail().progress;
    expect(positionLine(p, tr)).toBe('Group 3/5 · TASK-015 · 14/32 tasks');
    const one = {
      ...p,
      groups: [{ label: '—', done: 14, total: 32 }],
      position: { group_index: 1, group_count: 1, task: 'TASK-015' },
    };
    expect(positionLine(one, tr)).toBe('TASK-015 · 14/32 tasks');
    const done = { ...p, done: 32, position: null };
    expect(positionLine(done, tr)).toBe('32/32 tasks');
    setLocale('vi');
    expect(positionLine(p, get(t))).toBe('Nhóm 3/5 · TASK-015 · 14/32 task');
  });

  it('orders truth lines: lost commits, spec changed, claimed done', () => {
    const tr = get(t);
    const c = {
      ...makeDetail().truth_check,
      lost_commits: [{ task: 'TASK-002', sha: 'abc1234' }],
    };
    const lines = truthLines(c, tr);
    expect(lines).toHaveLength(3);
    expect(lines[0]).toMatch(/commit/);
    expect(lines[1]).toMatch(/spec changed/);
    expect(lines[2]).toMatch(/2 tasks only claimed/);
    expect(
      truthLines({ ...c, lost_commits: [], spec_changed: false, claimed_done: [] }, tr),
    ).toEqual([]);
  });

  it('builds the prompt with the id', () => {
    expect(resumePrompt('FEAT-shop-003', get(t))).toBe('Continue FEAT-shop-003 in Plan Atlas');
    setLocale('vi');
    expect(resumePrompt('FEAT-shop-003', get(t))).toBe('Làm tiếp FEAT-shop-003 trong Plan Atlas');
  });
});
