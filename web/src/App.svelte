<script lang="ts">
  import Drawer from './components/Drawer.svelte';
  import LiveDock from './components/LiveDock.svelte';
  import SideNav from './components/SideNav.svelte';
  import Toast from './components/Toast.svelte';
  import TopBar from './components/TopBar.svelte';
  import { dockOpen } from './lib/dock';
  import { startLive } from './lib/live';
  import { route } from './lib/router';
  import Board from './pages/Board.svelte';
  import Feature from './pages/Feature.svelte';
  import Home from './pages/Home.svelte';
  import Map from './pages/Map.svelte';
  import Plan from './pages/Plan.svelte';
  import Project from './pages/Project.svelte';

  $effect(() => startLive());
</script>

<div class="shell" class:docked={$dockOpen}>
  <SideNav />
  <TopBar />
  <main>
    {#if $route.page === 'project'}
      <Project />
    {:else if $route.page === 'feature'}
      <Feature />
    {:else if $route.page === 'plan'}
      <Plan />
    {:else if $route.page === 'board'}
      <Board />
    {:else if $route.page === 'map'}
      <Map />
    {:else}
      <Home />
    {/if}
  </main>
  {#if $dockOpen}<LiveDock />{/if}
</div>
<Drawer />
<Toast />

<style>
  /* Sidebar the full height; header and page in the middle; the live dock on the right when open. */
  .shell {
    display: grid;
    grid-template-columns: 248px minmax(0, 1fr);
    grid-template-rows: 52px minmax(0, 1fr);
    grid-template-areas:
      'side top'
      'side main';
    height: 100vh;
  }
  main {
    grid-area: main;
    min-height: 0;
  }
  .shell :global(.dock) {
    display: none;
  }
  @media (min-width: 1280px) {
    .shell.docked {
      --dock-w: 340px;
      grid-template-columns: 248px minmax(0, 1fr) 340px;
      grid-template-areas:
        'side top dock'
        'side main dock';
    }
    .shell.docked :global(.dock) {
      display: flex;
    }
  }
  @media (max-width: 900px) {
    .shell {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto auto 1fr;
      grid-template-areas: 'side' 'top' 'main';
      height: auto;
    }
  }
</style>
