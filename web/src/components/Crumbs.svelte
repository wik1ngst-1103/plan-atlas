<script lang="ts">
  import Icon from './Icon.svelte';
  import { knownPlans } from '../lib/planProject';
  import { t } from '../lib/i18n';
  import { route } from '../lib/router';

  // The Plan page loads the plan and records it; the breadcrumb only reads that.
  const info = $derived(
    $route.page === 'plan'
      ? $knownPlans[$route.plan]
      : $route.page === 'feature'
        ? $knownPlans[$route.feature]
        : undefined,
  );
  const project = $derived(info?.project ?? null);
  const title = $derived(info?.title ?? null);
</script>

<nav class="crumbs" aria-label="Breadcrumb">
  {#if $route.page === 'home'}
    <b>{$t('nav.overview')}</b>
  {:else}
    <a href="#/home">{$t('nav.overview')}</a><span class="sep">›</span>
    {#if $route.page === 'project'}
      <b>{$route.project}</b>
    {:else if $route.page === 'plan'}
      {#if project}
        <a href="#/project/{encodeURIComponent(project)}">
          {project}
        </a><span class="sep">›</span>
      {/if}<b><Icon name="file" size={14} /> <span>{title ?? $route.plan}</span></b>
    {:else if $route.page === 'feature'}
      {#if project}
        <a href="#/project/{encodeURIComponent(project)}">
          {project}
        </a><span class="sep">›</span>
      {/if}<b><Icon name="feature" size={14} /> <span>{title ?? $route.feature}</span></b>
    {:else if $route.page === 'board'}
      <b>{$t('nav.board')}</b>
    {:else}
      <b>{$t('nav.map')}</b>
    {/if}
  {/if}
</nav>

<style>
  /* The leaf keeps its room; the ancestors give way first. */
  .crumbs {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    color: var(--mute);
    white-space: nowrap;
  }
  a {
    flex: 0 4 auto;
    min-width: 4em;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  b {
    flex: 0 1 auto;
    min-width: 0;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--ink);
    font-weight: 600;
  }
  a:first-child {
    flex: none;
  }
  b span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sep {
    flex: none;
    margin: 0 8px;
    color: var(--faint);
  }
</style>
