<script lang="ts">
  import { drawer } from '../lib/drawer';
  import type { Doc } from '../lib/generated/Doc';
  import { t } from '../lib/i18n';

  /** The documents of a feature, grouped by their top folder. A click opens the document in the drawer. */
  let { featureId, docs }: { featureId: string; docs: Doc[] } = $props();

  const groups = $derived.by(() => {
    const m = new Map<string, Doc[]>();
    for (const d of [...docs].sort((a, b) => a.path.localeCompare(b.path))) {
      const i = d.path.indexOf('/');
      const k = i < 0 ? '' : d.path.slice(0, i);
      m.set(k, [...(m.get(k) ?? []), d]);
    }
    return [...m.entries()].sort(([a], [b]) =>
      a === '' ? -1 : b === '' ? -1 : a.localeCompare(b),
    );
  });
  const open = (path: string) => drawer.open({ type: 'doc', feature: featureId, path });
</script>

{#if !docs.length}
  <div class="empty">{$t('fdocs.empty')}</div>
{:else}
  {#each groups as [folder, list] (folder)}
    <section class="grp">
      <h3>{folder || $t('fdocs.root')}</h3>
      <ul>
        {#each list as d (d.path)}
          <li>
            <button
              class="doc"
              title={$t('fdocs.open', { title: d.title })}
              onclick={() => open(d.path)}
            >
              <b>{d.title}</b>
              <small>
                {d.path}{#if d.task}
                  · {$t('fdocs.task', { task: d.task })}{/if}
              </small>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
{/if}

<style>
  .grp {
    max-width: 760px;
    margin-top: 24px;
  }
  h3 {
    font-size: 13px;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    color: var(--faint);
    margin: 0 0 8px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .doc {
    display: block;
    width: 100%;
    text-align: left;
    padding: 10px 12px;
    margin-bottom: 8px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: none;
    cursor: pointer;
  }
  .doc:hover,
  .doc:focus-visible {
    border-color: var(--accent);
    background: var(--accent-soft);
    outline: none;
  }
  small {
    display: block;
    color: var(--mute);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
</style>
