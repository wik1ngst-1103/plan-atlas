<script lang="ts">
  import type { OpenWork } from '../lib/generated/OpenWork';
  import { t } from '../lib/i18n';

  /** "In progress" on the project page (spec-lineage §8): the open work from `/api/resume`. */
  let { items }: { items: OpenWork[] } = $props();

  const enc = encodeURIComponent;
  const href = (o: OpenWork) =>
    o.kind === 'feature' || o.kind === 'small'
      ? `#/feature/${enc(o.id)}/flow`
      : `#/plan/${enc(o.id)}/flow`;
</script>

{#if items.length}
  <section class="open-work">
    <h2 class="sect">{$t('openWork.title')}</h2>
    <ul>
      {#each items as o (o.id)}
        <li>
          <span class="dot" aria-hidden="true">●</span>
          <a href={href(o)} aria-label={$t('openWork.open', { title: o.title })}>
            <span class="id">{o.id}</span>
            <span class="title">{o.title}</span>
          </a>
          <span class="kind k-{o.kind}">{$t(`openWork.kind.${o.kind}`)}</span>
          <span class="step">{o.step ? $t(`fstep.${o.step}`) : ''}</span>
          <span class="count">{o.done}/{o.total}</span>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .sect {
    font-size: 18px;
    margin: 24px 0 12px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto 110px 60px;
    gap: 10px;
    align-items: baseline;
    padding: 6px 0;
    border-bottom: 1px solid var(--line);
    font-size: 14px;
  }
  .dot {
    color: var(--run);
  }
  a {
    color: inherit;
    text-decoration: none;
  }
  a:hover .title {
    text-decoration: underline;
  }
  .id {
    font-family: ui-monospace, monospace;
    font-size: 12px;
    color: var(--mute);
    margin-right: 8px;
  }
  .kind,
  .step {
    color: var(--mute);
    font-size: 12px;
  }
  .count {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
</style>
