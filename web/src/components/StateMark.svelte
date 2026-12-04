<script lang="ts" module>
  /** How far along a thing is, drawn rather than typed: empty, half, three quarters, full, ticked, skipped. */
  export type Mark = 'empty' | 'half' | 'most' | 'full' | 'check' | 'skip';
</script>

<script lang="ts">
  let { mark, size = 10, x, y }: { mark: Mark; size?: number; x?: number; y?: number } = $props();
</script>

<svg class="smark" width={size} height={size} {x} {y} viewBox="0 0 12 12" aria-hidden="true">
  {#if mark === 'check'}
    <path d="M2.2 6.4 4.8 9 9.8 3.2" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
  {:else if mark === 'skip'}
    <circle cx="6" cy="6" r="4.6" fill="none" stroke="currentColor" stroke-width="1.4" stroke-dasharray="2 1.6" />
  {:else}
    <circle cx="6" cy="6" r="4.6" fill={mark === 'full' ? 'currentColor' : 'none'} stroke="currentColor" stroke-width="1.4" />
    {#if mark === 'half'}
      <path d="M6 1.4a4.6 4.6 0 0 1 0 9.2z" fill="currentColor" />
    {:else if mark === 'most'}
      <path d="M6 1.4a4.6 4.6 0 1 1-4.6 4.6H6z" fill="currentColor" />
    {/if}
  {/if}
</svg>

<style>
  .smark {
    flex: none;
    display: inline-block;
    vertical-align: -0.05em;
    overflow: visible;
  }
</style>
