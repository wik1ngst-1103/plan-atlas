<script lang="ts">
  import type { WorkDetail } from '../lib/generated/WorkDetail';
  import { t } from '../lib/i18n';
  import { positionLine, resumePrompt, truthLines } from '../lib/resume';
  import { toast } from '../lib/toast';

  /**
   * "Continue" strip above a feature's tabs (spec-lineage §8): where the work stands, what to
   * re-check, the open fix plan to do first, and a button copying a short prompt for the agent.
   */
  let { detail }: { detail: WorkDetail } = $props();

  const enc = encodeURIComponent;
  const position = $derived(positionLine(detail.progress, $t));
  const truth = $derived(truthLines(detail.truth_check, $t));
  // With an open fix plan, the agent should continue that plan.
  const target = $derived(detail.open_fixes[0] ?? detail.id);

  async function copy() {
    try {
      await navigator.clipboard.writeText(resumePrompt(target, $t));
      toast($t('resume.copied'));
    } catch {
      toast($t('resume.copyFailed'), { error: true });
    }
  }
</script>

<section class="resume" aria-label={$t('resume.title')}>
  <div class="row">
    <span class="title">{$t('resume.title')}:</span>
    <span class="pos">{position}</span>
    <button class="copy" title={$t('resume.copyHint')} onclick={copy}>{$t('resume.copy')}</button>
  </div>
  {#if detail.open_fixes.length}
    <div class="row">
      <span>{$t('resume.openFix')}</span>
      {#each detail.open_fixes as f (f)}
        <a class="fix" href="#/plan/{enc(f)}/flow">{f}</a>
      {/each}
    </div>
  {/if}
  {#if truth.length}
    <div class="row truth">
      <span>{$t('resume.recheck')}</span>
      <span>{truth.join(' · ')}</span>
    </div>
  {/if}
</section>

<style>
  .resume {
    border: 1px solid var(--line);
    border-radius: var(--r);
    padding: 8px 14px;
    margin: 0 0 14px;
    font-size: 13px;
    display: grid;
    gap: 4px;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .title {
    font-weight: 600;
  }
  .pos {
    flex: 1;
  }
  .truth {
    color: var(--warn);
  }
  a.fix {
    font-family: var(--font-mono);
    color: var(--accent);
  }
  button.copy {
    font: inherit;
    font-size: 12px;
    border: 1px solid var(--line);
    background: var(--panel);
    color: var(--ink);
    border-radius: var(--r-sm);
    padding: 2px 8px;
    cursor: pointer;
  }
</style>
