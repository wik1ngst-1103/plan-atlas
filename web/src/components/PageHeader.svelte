<script lang="ts">
  import type { Snippet } from 'svelte';

  /**
   * The frame every page starts with: its title (and badges), one sentence, a line of facts
   * that starts with what kind of thing this is, anything extra (topics, relations), actions
   * on the right and the page's tabs along the bottom edge.
   */
  let {
    kind,
    title,
    badges,
    lead,
    meta,
    extra,
    actions,
    tabs,
    tabsLabel,
  }: {
    kind?: Snippet;
    title: string;
    badges?: Snippet;
    lead?: string;
    meta?: Snippet;
    extra?: Snippet;
    actions?: Snippet;
    tabs?: Snippet;
    tabsLabel?: string;
  } = $props();
</script>

<header class="ph" class:has-tabs={!!tabs}>
  <div class="row">
    <div class="head">
      <h1 class="page-title">{title}{#if badges}{' '}{@render badges()}{/if}</h1>
      {#if lead}<p class="lead">{lead}</p>{/if}
      {#if kind || meta}
        <div class="meta">
          {#if kind}<span class="kind-inline">{@render kind()}</span>{/if}
          {#if meta}{@render meta()}{/if}
        </div>
      {/if}
    </div>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
  {#if extra}<div class="extra">{@render extra()}</div>{/if}
  {#if tabs}<nav class="tabs" aria-label={tabsLabel}>{@render tabs()}</nav>{/if}
</header>

<style>
  .ph {
    margin: 0 0 28px;
    border-bottom: 1px solid var(--line);
    padding-bottom: 20px;
  }
  .ph.has-tabs {
    padding-bottom: 0;
  }
  .row {
    display: flex;
    align-items: flex-end;
    gap: 16px;
  }
  .head {
    flex: 1;
    min-width: 0;
  }
  .kind-inline {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--ink);
  }
  .page-title {
    margin: 0;
    overflow-wrap: break-word;
  }
  .meta {
    margin-top: 8px;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    color: var(--mute);
    font-size: 13px;
  }
  .page-title :global(.badge) {
    vertical-align: 0.2em;
  }
  .lead {
    margin: 6px 0 0;
    max-width: 72ch;
    color: var(--mute);
    font-size: 14px;
  }
  .meta :global(.mono) {
    font: 12px var(--font-mono);
    color: var(--faint);
  }
  .extra {
    margin-top: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
  .tabs {
    display: flex;
    gap: 4px;
    margin-top: 18px;
    overflow-x: auto;
  }
  .tabs :global(a) {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 10px;
    margin-bottom: -1px;
    border-bottom: 2px solid transparent;
    color: var(--mute);
    font-weight: 500;
    white-space: nowrap;
  }
  .tabs :global(a:hover) {
    color: var(--ink);
    text-decoration: none;
  }
  .tabs :global(a[aria-current='page']) {
    color: var(--ink);
    border-bottom-color: var(--accent);
  }
  .tabs :global(a .icon) {
    color: var(--faint);
  }
  .tabs :global(a[aria-current='page'] .icon) {
    color: var(--accent);
  }
  .tabs :global(.count) {
    font: 12px var(--font-mono);
    color: var(--faint);
  }
</style>
