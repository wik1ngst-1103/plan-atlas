<script lang="ts">
  import Icon from './Icon.svelte';
  import { dockOpen, setDock } from '../lib/dock';
  import { drawer } from '../lib/drawer';
  import { t } from '../lib/i18n';
  import { activity } from '../lib/live';
  import Crumbs from './Crumbs.svelte';
  import Search from './Search.svelte';

  /** Page header: where you are, search, and the switch for the live-activity dock. */
  const working = $derived(new Set($activity.map((a) => `${a.plan_id}/${a.task_id}`)).size);
  let wide = $state(true);
  $effect(() => {
    const mq = matchMedia('(min-width: 1280px)');
    const on = () => (wide = mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  });

  // The dock needs width; narrower screens open the same view in the drawer.
  const toggle = () => (wide ? setDock(!$dockOpen) : drawer.open({ type: 'activity' }));
  const pressed = $derived(wide && $dockOpen);
  const label = $derived(
    working > 0
      ? working === 1
        ? $t('live.workingOne')
        : $t('live.working', { n: working })
      : $t('live.idle'),
  );
</script>

<header class="top">
  <Crumbs />
  <div class="search-slot"><Search /></div>
  <button
    class="live-toggle"
    class:busy={working > 0}
    aria-pressed={wide ? pressed : undefined}
    title={pressed ? $t('dock.hide') : $t('dock.show')}
    onclick={toggle}
  >
    <span class="pulse" aria-hidden="true"></span>
    <span class="txt">{label}</span>
    <Icon name="bot" size={15} />
  </button>
</header>

<style>
  .top {
    grid-area: top;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 0 20px 0 28px;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
    min-width: 0;
  }
  .top :global(.crumbs) {
    flex: 1;
    min-width: 0;
  }
  .search-slot {
    width: min(340px, 34vw);
  }
  .live-toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--line);
    background: none;
    color: var(--mute);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .live-toggle:hover {
    border-color: var(--line-strong);
    color: var(--ink);
  }
  .live-toggle[aria-pressed='true'] {
    background: var(--raised);
    color: var(--ink);
  }
  .pulse {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--faint);
  }
  .busy .pulse {
    background: var(--run);
    box-shadow: 0 0 0 3px var(--run-soft);
    animation: pulse 1.6s ease-in-out infinite;
  }
  .busy {
    color: var(--ink);
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .busy .pulse {
      animation: none;
    }
  }
  @media (max-width: 900px) {
    .top {
      padding: 10px 16px;
      flex-wrap: wrap;
      gap: 10px;
    }
    .top :global(.crumbs) {
      flex-basis: 100%;
    }
    .search-slot {
      flex: 1;
      width: auto;
    }
    .txt {
      display: none;
    }
  }
</style>
