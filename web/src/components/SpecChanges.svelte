<script lang="ts">
  import { clock } from '../lib/coverage';
  import type { SpecChange } from '../lib/generated/SpecChange';
  import { t } from '../lib/i18n';

  /**
   * "Changes after lock" (spec-lineage §6, §8): the spec's change log, newest first, with the
   * reason and the requirement ids each change added, removed or changed. Nothing when empty.
   */
  let { changes }: { changes: SpecChange[] } = $props();

  const list = $derived([...changes].reverse());
  const ids = (c: SpecChange) =>
    (['added', 'removed', 'changed'] as const)
      .filter((k) => c[k].length)
      .map((k) => $t(`specChanges.${k}`, { ids: c[k].join(', ') }));
</script>

{#if list.length}
  <section class="spec-changes">
    <h3>{$t('specChanges.title')}</h3>
    <ul>
      {#each list as c, i (i)}
        {@const parts = ids(c)}
        <li class="change">
          <time datetime={c.at}>{c.at.slice(0, 10)} {clock(c.at)}</time>
          <span class="reason">{c.reason}</span>
          <span class="ids">{parts.length ? parts.join(' · ') : $t('specChanges.none')}</span>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .spec-changes {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 10px 14px;
    margin-bottom: 16px;
    font-size: 13px;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 13px;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    padding: 3px 0;
  }
  time,
  .ids {
    color: var(--mute);
  }
  .ids {
    font-family: ui-monospace, monospace;
    font-size: 12px;
  }
</style>
