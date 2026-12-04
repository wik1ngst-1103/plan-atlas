<script lang="ts">
  import StateMark, { type Mark } from './StateMark.svelte';
  import { coverageRows, type CoverageRow } from '../lib/coverage';
  import type { Feature } from '../lib/generated/Feature';
  import type { Plan } from '../lib/generated/Plan';
  import type { ReqState } from '../lib/generated/ReqState';
  import { highlightedRequirement, highlightRequirement } from '../lib/highlight';
  import { t } from '../lib/i18n';

  /**
   * Coverage tab (spec §9.1): every requirement with the state derived from evidence, the
   * evidence of its covering tasks labelled observed/declared, and a Confirm / Revoke button.
   * There is deliberately no "confirm all".
   */
  let {
    feature,
    plan,
    onConfirm,
    onOpenTask,
  }: {
    feature: Feature;
    plan: Plan | null;
    onConfirm: (reqId: string, confirmed: boolean) => void;
    onOpenTask: (taskId: string) => void;
  } = $props();

  const enc = encodeURIComponent;
  const ICON: Record<ReqState, Mark> = {
    uncovered: 'empty',
    planned: 'half',
    claimed: 'most',
    implemented: 'full',
    verified: 'check',
  };

  // Read `$t` so the rows re-render when the language changes.
  const rows = $derived.by(() => {
    void $t;
    return coverageRows(feature, plan);
  });
  const counts = $derived(feature.derived.coverage.counts);
  const total = $derived(
    counts.uncovered + counts.planned + counts.claimed + counts.implemented + counts.verified,
  );
  const pct = $derived(total ? Math.round((counts.verified / total) * 100) : 0);
  const statusOf = (taskId: string) => plan?.tasks.find((x) => x.id === taskId)?.status ?? null;

  /** Confirming is refused while a fix plan is open (revoking stays possible). */
  const blocked = (r: CoverageRow) => r.fixOpen && !r.cov.confirmed;

  function jump(id: string) {
    highlightRequirement(id);
    location.hash = `#/feature/${enc(feature.meta.id)}/flow`;
  }
</script>

<section class="coverage tabbody">
  <div class="summary">
    <div
      class="meter"
      role="meter"
      aria-valuemin="0"
      aria-valuemax={total}
      aria-valuenow={counts.verified}
      aria-label={$t('coverage.title')}
    >
      <span style="width: {pct}%"></span>
    </div>
    <span class="nums">
      {$t('coverage.summary', { verified: counts.verified, total })}
      {#each ['implemented', 'claimed', 'planned', 'uncovered'] as s (s)}
        · {$t(`coverage.count.${s}`, { n: counts[s as keyof typeof counts] })}
      {/each}
    </span>
  </div>

  {#if !rows.length}
    <div class="empty">{$t('coverage.none')}</div>
  {:else}
    <table>
      <thead>
        <tr>
          <th>{$t('coverage.colId')}</th>
          <th>{$t('coverage.colReq')}</th>
          <th>{$t('coverage.colState')}</th>
          <th>{$t('coverage.colTask')}</th>
          <th>{$t('coverage.colEvidence')}</th>
          <th><span class="sr">{$t('coverage.colAction')}</span></th>
        </tr>
      </thead>
      <tbody>
        {#each rows as r (r.req.id)}
          <tr data-req={r.req.id} class:hl={$highlightedRequirement === r.req.id}>
            <td>
              <button
                class="req"
                title={$t('coverage.jump', { id: r.req.id })}
                onclick={() => jump(r.req.id)}
              >
                {r.req.id}
              </button>
            </td>
            <td class="text">{r.req.text}</td>
            <td>
              <span class="state s-{r.cov.state}">
                <StateMark mark={ICON[r.cov.state]} />
                {$t(`coverage.state.${r.cov.state}`)}
              </span>
              {#if r.cov.changed_at}
                <div class="changed mute">
                  {$t('coverage.changedOn', { date: r.cov.changed_at.slice(0, 10) })}
                </div>
              {/if}
            </td>
            <td>
              {#each r.tasks as tk (tk.taskId)}
                <button class="task" onclick={() => onOpenTask(tk.taskId)}>{tk.taskId}</button>
              {:else}
                {#if !r.fixes.length}<span class="mute">—</span>{/if}
              {/each}
              {#each r.fixes as f (f.planId)}
                <div class="fixline">
                  <a
                    class="fix"
                    href="#/plan/{enc(f.planId)}/flow"
                    title={$t('coverage.fixLink', { id: f.planId })}
                  >
                    {f.planId}
                  </a>
                  {#if f.open}<span class="being-fixed">{$t('coverage.beingFixed')}</span>{/if}
                </div>
              {/each}
            </td>
            <td class="evidence">
              {#if r.cov.confirmed}
                <div class="line">
                  <span class="lbl observed">{$t('coverage.label.confirmed')}</span>
                </div>
              {/if}
              {#each r.tasks as tk (tk.taskId)}
                {#each tk.lines as l, i (i)}
                  <div class="line">
                    <span class="lbl {l.label}">{$t(`coverage.label.${l.label}`)}</span>
                    {#if l.code}<code>{l.code}</code>{/if}
                    <span class="mute">{l.text}</span>
                  </div>
                {:else}
                  {@const st = statusOf(tk.taskId)}
                  <div class="line mute">
                    {st === 'done'
                      ? $t('coverage.noEvidence')
                      : st === 'todo'
                        ? $t('coverage.notStarted')
                        : $t('coverage.inProgress')}
                    {#if r.tasks.length > 1}({tk.taskId}){/if}
                  </div>
                {/each}
              {:else}
                {#if !r.cov.confirmed}<span class="mute">—</span>{/if}
              {/each}
            </td>
            <td>
              <button
                class="confirm"
                disabled={blocked(r)}
                title={blocked(r) ? $t('coverage.confirmBlocked') : undefined}
                onclick={() => blocked(r) || onConfirm(r.req.id, !r.cov.confirmed)}
              >
                {r.cov.confirmed ? $t('coverage.revoke') : $t('coverage.confirm')}
              </button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}

  <p class="footnote">{$t('coverage.footnote')}</p>
</section>

<style>
  .summary {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    margin-bottom: 14px;
  }
  .meter {
    width: 160px;
    height: 8px;
    border-radius: 4px;
    background: var(--line);
    overflow: hidden;
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--ok);
  }
  .nums {
    color: var(--mute);
    font-size: 13px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  th {
    text-align: left;
    font-weight: 600;
    color: var(--mute);
    border-bottom: 1px solid var(--line);
    padding: 6px 8px;
  }
  td {
    vertical-align: top;
    padding: 8px;
    border-bottom: 1px solid var(--line);
  }
  .text {
    max-width: 280px;
  }
  button.req,
  button.task {
    font: inherit;
    font-family: var(--font-mono);
    background: none;
    border: 0;
    padding: 0 4px 0 0;
    color: var(--accent);
    cursor: pointer;
  }
  .state {
    white-space: nowrap;
  }
  .s-verified {
    color: var(--ok);
  }
  .s-implemented {
    color: var(--run);
  }
  .s-claimed {
    color: var(--warn);
  }
  .s-planned,
  .s-uncovered {
    color: var(--mute);
  }
  .line {
    display: flex;
    gap: 6px;
    align-items: baseline;
    flex-wrap: wrap;
    margin-bottom: 2px;
  }
  .lbl {
    font-size: 11px;
    border-radius: 4px;
    padding: 0 5px;
    border: 1px solid var(--line);
  }
  .lbl.observed {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .lbl.declared {
    background: var(--type);
    color: var(--typei);
  }
  code {
    font-size: 12px;
    word-break: break-all;
  }
  .mute {
    color: var(--mute);
  }
  button.confirm {
    font: inherit;
    font-size: 12px;
    border: 1px solid var(--line);
    background: var(--panel);
    color: var(--ink);
    border-radius: var(--r-sm);
    padding: 2px 8px;
    cursor: pointer;
  }
  button.confirm:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  tr.hl td {
    background: var(--hl, var(--ok-soft));
  }
  a.fix {
    font-family: var(--font-mono);
    color: var(--accent);
  }
  .fixline,
  .changed {
    font-size: 12px;
  }
  .being-fixed {
    margin-left: 6px;
    color: var(--warn);
  }
  .footnote {
    margin-top: 14px;
    color: var(--mute);
    font-size: 12px;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
</style>
