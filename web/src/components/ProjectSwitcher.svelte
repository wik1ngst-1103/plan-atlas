<script lang="ts">
  import Icon from './Icon.svelte';
  import type { ProjectSummary } from '../lib/generated/ProjectSummary';
  import { t } from '../lib/i18n';
  import { projectColor } from '../lib/projectColor';
  import { navigate } from '../lib/router';
  import { scope, setScope } from '../lib/scope';

  /** The workspace's scope: pick one project, or all of them. A filter field appears past eight. */
  let { projects }: { projects: ProjectSummary[] } = $props();

  let open = $state(false);
  let query = $state('');
  let root: HTMLElement;
  let field = $state<HTMLInputElement | null>(null);

  const shown = $derived(
    projects.filter((p) => p.name.toLowerCase().includes(query.trim().toLowerCase())),
  );

  function toggle() {
    open = !open;
    query = '';
  }
  $effect(() => {
    if (open) field?.focus();
  });

  function pick(name: string | null) {
    setScope(name);
    open = false;
    navigate(name ? { page: 'project', project: name } : { page: 'home' });
  }

  const outside = (e: MouseEvent) => {
    if (open && !root.contains(e.target as Node)) open = false;
  };
  const key = (e: KeyboardEvent) => {
    if (e.key === 'Escape' && open) {
      e.stopPropagation();
      open = false;
      (root.querySelector('.current') as HTMLElement | null)?.focus();
    }
  };
</script>

<svelte:window onclick={outside} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="switcher" bind:this={root} onkeydown={key}>
  <button
    class="current"
    aria-haspopup="listbox"
    aria-expanded={open}
    title={$t('nav.switchProject')}
    onclick={toggle}
  >
    {#if $scope}
      <span class="swatch" style="background:{$projectColor($scope)}"></span>
      <span class="name">{$scope}</span>
    {:else}
      <span class="swatch all"><Icon name="overview" size={11} /></span>
      <span class="name">{$t('nav.allProjects')}</span>
    {/if}
    <Icon name="down" size={14} />
  </button>
  {#if open}
    <div class="pop">
      {#if projects.length > 8}
        <label class="find">
          <Icon name="search" size={14} />
          <input bind:this={field} bind:value={query} placeholder={$t('nav.findProject')} />
        </label>
      {/if}
      <ul role="listbox" aria-label={$t('nav.projects')}>
        <li>
          <button role="option" aria-selected={!$scope} class:on={!$scope} onclick={() => pick(null)}>
            <span class="swatch all"><Icon name="overview" size={11} /></span>
            <span class="name">{$t('nav.allProjects')}</span>
          </button>
        </li>
        {#each shown as p (p.name)}
          <li>
            <button
              role="option"
              aria-selected={$scope === p.name}
              class:on={$scope === p.name}
              onclick={() => pick(p.name)}
            >
              <span class="swatch" style="background:{$projectColor(p.name)}"></span>
              <span class="name">{p.name}</span>
              <span class="n">{p.done_count}/{p.task_count}</span>
            </button>
          </li>
        {:else}
          <li class="none">{projects.length ? $t('nav.noMatch') : $t('nav.noProjects')}</li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

<style>
  .switcher {
    position: relative;
  }
  .current {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 36px;
    padding: 0 10px;
    border: 1px solid var(--line);
    background: var(--panel);
    font-weight: 500;
    color: var(--ink);
  }
  .current:hover {
    border-color: var(--line-strong);
    background: var(--raised);
  }
  .current :global(.icon:last-child) {
    color: var(--faint);
  }
  .name {
    flex: 1;
    min-width: 0;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .swatch {
    flex: none;
    width: 18px;
    height: 18px;
    border-radius: var(--r-xs);
    display: grid;
    place-items: center;
  }
  .swatch.all {
    background: var(--raised);
    color: var(--mute);
    box-shadow: inset 0 0 0 1px var(--line-strong);
  }
  .pop {
    position: absolute;
    z-index: 20;
    top: calc(100% + 6px);
    left: 0;
    right: 0;
    background: var(--panel);
    border: 1px solid var(--line-strong);
    border-radius: var(--r);
    box-shadow: var(--shadow);
    padding: 4px;
  }
  .find {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 8px;
    margin-bottom: 4px;
    border-bottom: 1px solid var(--line);
    color: var(--faint);
  }
  .find input {
    flex: 1;
    min-width: 0;
    height: 32px;
    border: 0;
    background: none;
    color: var(--ink);
    font: inherit;
    outline: none;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 320px;
    overflow: auto;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 32px;
    padding: 0 8px;
    border: 0;
    background: none;
    color: var(--mute);
    font-size: 13.5px;
  }
  li button:hover,
  li button:focus-visible {
    background: var(--raised);
    color: var(--ink);
  }
  li button.on {
    color: var(--ink);
    font-weight: 500;
  }
  .n {
    font: 12px var(--font-mono);
    color: var(--faint);
  }
  .none {
    padding: 8px;
    color: var(--faint);
    font-size: 13px;
  }
</style>
