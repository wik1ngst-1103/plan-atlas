import type { Translate } from './coverage';
import type { Progress } from './generated/Progress';
import type { TruthCheck } from './generated/TruthCheck';

/** "Group 3/5 · TASK-015 · 14/32 tasks"; without groups: "TASK-015 · 14/32 tasks"; all done: "32/32 tasks". */
export function positionLine(p: Progress, t: Translate): string {
  const { done, total } = p;
  const pos = p.position;
  if (!pos) return t('resume.allDone', { done, total });
  if (pos.group_count <= 1) return t('resume.positionNoGroups', { task: pos.task, done, total });
  return t('resume.position', {
    i: pos.group_index,
    n: pos.group_count,
    task: pos.task,
    done,
    total,
  });
}

/** Short reminders from truth_check, most important first; [] when nothing needs checking. */
export function truthLines(c: TruthCheck, t: Translate): string[] {
  const out: string[] = [];
  if (c.lost_commits.length) out.push(t('resume.lostCommits', { n: c.lost_commits.length }));
  if (c.spec_changed) out.push(t('resume.specChanged'));
  const n = c.claimed_done.length;
  if (n) out.push(n === 1 ? t('resume.claimedDoneOne') : t('resume.claimedDone', { n }));
  return out;
}

/** The sentence copied to the clipboard, in the UI language, e.g. "Continue FEAT-shop-003 in Plan Atlas". */
export function resumePrompt(id: string, t: Translate): string {
  return t('resume.prompt', { id });
}
