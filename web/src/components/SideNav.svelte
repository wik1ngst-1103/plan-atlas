<script lang="ts">
  import Icon, { type IconName } from './Icon.svelte';
  import ProjectSwitcher from './ProjectSwitcher.svelte';
  import { api } from '../lib/api';
  import { ALL, boardFilter } from '../lib/board';
  import { drawer } from '../lib/drawer';
  import type { ProjectSummary } from '../lib/generated/ProjectSummary';
  import { locale, setLocale, t } from '../lib/i18n';
  import { onDataChange } from '../lib/refetch';
  import { projectColor, setKnownProjects } from '../lib/projectColor';
  import { route } from '../lib/router';
  import { scope, setScope } from '../lib/scope';

  /** Wordmark, project switcher, the scope's views, then the projects; import and language at the foot. */
  let projects = $state<ProjectSummary[]>([]);
  const load = () =>
    api.get<ProjectSummary[]>('/api/projects').then(
      (p) => {
        projects = p;
        setKnownProjects(p.map((x) => x.name));
      },
      () => {},
    );

  $effect(() => {
    void load();
    return onDataChange(() => void load());
  });

  const LIMIT = 12;

  type Item = { href: string; label: string; icon: IconName; on: boolean; n?: string; go?: () => void };
  const items = $derived.by<Item[]>(() => {
    const r = $route;
    const toBoard = () => boardFilter.update((f) => ({ ...f, project: $scope ?? ALL }));
    const shared: Item[] = [
      { href: '#/board', label: $t('nav.board'), icon: 'board', on: r.page === 'board', go: toBoard },
      { href: '#/map', label: $t('nav.map'), icon: 'map', on: r.page === 'map' },
    ];
    if (!$scope) {
      return [{ href: '#/home', label: $t('nav.overview'), icon: 'overview', on: r.page === 'home' }, ...shared];
    }
    const base = `#/project/${encodeURIComponent($scope)}`;
    const tab = r.page === 'project' && r.project === $scope ? (r.tab ?? 'overview') : null;
    return [
      { href: base, label: $t('nav.overview'), icon: 'overview', on: tab === 'overview' },
      { href: `${base}/features`, label: $t('nav.features'), icon: 'feature', on: tab === 'features' || r.page === 'feature' },
      {
        href: `${base}/plans`,
        label: $t('nav.plans'),
        icon: 'file',
        on: tab === 'plans' || r.page === 'plan',
      },
      ...shared,
    ];
  });
</script>

<aside class="side" aria-label={$t('nav.menu')}>
  <a class="logo" href="#/home" onclick={() => setScope(null)}>
    <svg class="mark" width="20" height="20" viewBox="0 0 24 24" aria-hidden="true">
      <rect x="1.5" y="1.5" width="21" height="21" rx="5" fill="none" stroke="currentColor" stroke-width="1.6" />
      <path d="M6 16.5 10.2 10l3.4 3.6L18 7" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
      <rect x="15.5" y="4.5" width="5" height="5" rx="1.2" class="stop" />
    </svg>
    <span>{$t('app.name')}</span>
  </a>

  <ProjectSwitcher {projects} />

  <nav class="group" aria-label={$t('nav.workspace')}>
    {#each items as it (it.href)}
      <a class="nav" class:on={it.on} href={it.href} aria-current={it.on ? 'page' : undefined} onclick={it.go}>
        <Icon name={it.icon} size={15} />{it.label}
        {#if it.n}<span class="n">{it.n}</span>{/if}
      </a>
    {/each}
  </nav>

  <div class="group grow">
    <h6>{$t('nav.projects')}</h6>
    {#each projects.slice(0, LIMIT) as p (p.name)}
      <a
        class="nav proj"
        class:on={$scope === p.name}
        href="#/project/{encodeURIComponent(p.name)}"
        onclick={() => setScope(p.name)}
      >
        <span class="swatch" style="background:{$projectColor(p.name)}"></span>
        <span class="label">{p.name}</span>
        <span class="n">{p.done_count}/{p.task_count}</span>
      </a>
    {:else}
      <div class="none">{$t('nav.noProjects')}</div>
    {/each}
    {#if projects.length > LIMIT}
      <a class="nav more" href="#/home" onclick={() => setScope(null)}>
        {$t('nav.allProjects')} <span class="n">{projects.length}</span>
      </a>
    {/if}
  </div>

  <div class="foot">
    <button class="nav import" onclick={() => drawer.open({ type: 'import' })}>
      <Icon name="plus" size={15} />{$t('import.open')}
    </button>
    <div class="lang" role="group" aria-label={$t('topbar.language')}>
      <button class:on={$locale === 'en'} aria-pressed={$locale === 'en'} onclick={() => setLocale('en')}>EN</button>
      <button class:on={$locale === 'vi'} aria-pressed={$locale === 'vi'} onclick={() => setLocale('vi')}>VI</button>
    </div>
  </div>
</aside>

<style>
  .side {
    grid-area: side;
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-height: 0;
    border-right: 1px solid var(--line);
    padding: 12px 12px 12px;
    overflow: auto;
    background: var(--bg);
  }
  .logo {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 28px;
    padding: 0 6px;
    color: var(--ink);
    font-weight: 600;
    font-size: 14.5px;
    letter-spacing: -0.01em;
  }
  .logo:hover {
    text-decoration: none;
  }
  .mark :global(.stop) {
    fill: var(--accent);
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .grow {
    flex: 1;
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px;
    height: 32px;
    border-radius: var(--r-sm);
    color: var(--mute);
    font-weight: 500;
    cursor: pointer;
  }
  .nav :global(.icon) {
    color: var(--faint);
  }
  .nav:hover {
    background: var(--panel);
    color: var(--ink);
    text-decoration: none;
  }
  .nav.on {
    background: var(--raised);
    color: var(--ink);
  }
  .nav.on :global(.icon) {
    color: var(--accent);
  }
  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .n {
    margin-left: auto;
    color: var(--faint);
    font: 400 11.5px var(--font-mono);
    font-variant-numeric: tabular-nums;
  }
  h6 {
    font-size: 12px;
    font-weight: 500;
    color: var(--faint);
    margin: 0 10px 6px;
  }
  .proj {
    font-weight: 400;
  }
  .swatch {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 2px;
    margin-inline: 4px 2px;
  }
  .more {
    font-weight: 400;
    color: var(--faint);
  }
  .none {
    color: var(--faint);
    font-size: 12.5px;
    padding: 4px 10px;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  .import {
    flex: 1;
    border: 0;
    background: none;
    font-size: 13px;
    text-align: left;
  }
  .lang {
    display: flex;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--line);
    border-radius: var(--r-sm);
  }
  .lang button {
    border: 0;
    background: none;
    padding: 0 7px;
    height: 24px;
    font: 500 11.5px var(--font-mono);
    color: var(--faint);
    border-radius: var(--r-xs);
  }
  .lang button.on {
    background: var(--raised);
    color: var(--ink);
  }
  @media (max-width: 900px) {
    .side {
      border-right: 0;
      border-bottom: 1px solid var(--line);
      gap: 10px;
      overflow: visible;
    }
    .group:not(.grow) {
      flex-direction: row;
      overflow-x: auto;
      scrollbar-width: none;
    }
    .group:not(.grow) .nav {
      flex: none;
    }
    .grow {
      display: none;
    }
  }
</style>
