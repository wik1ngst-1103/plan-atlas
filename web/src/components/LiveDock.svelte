<script lang="ts">
  import Icon from './Icon.svelte';
  import ActivityPanel from './ActivityPanel.svelte';
  import { setDock } from '../lib/dock';
  import { t } from '../lib/i18n';
</script>

<!-- What Claude is doing, beside the page on wide screens; the same panel the drawer shows. -->
<aside class="dock" aria-label={$t('nav.activity')}>
  <div class="dh">
    <span>{$t('nav.activity')}</span>
    <button onclick={() => setDock(false)} title={$t('dock.hide')} aria-label={$t('dock.hide')}>
      <Icon name="x" size={15} />
    </button>
  </div>
  <div class="db">
    <ActivityPanel />
  </div>
</aside>

<style>
  .dock {
    grid-area: dock;
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-left: 1px solid var(--line);
    background: var(--bg);
  }
  .dh {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 52px;
    flex: none;
    padding: 0 12px 0 20px;
    border-bottom: 1px solid var(--line);
    font-weight: 500;
    font-size: 13px;
  }
  .dh button {
    border: 0;
    background: none;
    color: var(--faint);
    padding: 6px;
  }
  .dh button:hover {
    color: var(--ink);
  }
  .db {
    flex: 1;
    overflow: auto;
    padding: 16px 20px 32px;
    font-size: 13.5px;
  }
  /* ActivityPanel's own heading repeats the dock title. */
  .db :global(h2) {
    display: none;
  }
  .db :global(.lead) {
    margin: 0 0 14px;
    color: var(--faint);
    font-size: 12.5px;
  }
  .db :global(.box) {
    border: 1px solid var(--line);
    border-radius: var(--r);
    padding: 12px;
    margin: 0 0 12px;
    background: var(--panel);
  }
  .db :global(.empty) {
    padding: 16px;
    font-size: 13px;
  }
</style>
