<script lang="ts">
  import { api } from '../lib/api';
  import type { Checklist } from '../lib/generated/Checklist';
  import type { Feature } from '../lib/generated/Feature';
  import { t } from '../lib/i18n';
  import { toast } from '../lib/toast';

  /**
   * The checklists of a feature, one checkbox per item. A click shows the new state at once,
   * saves it, and puts it back (with a toast) when the save fails.
   */
  let {
    featureId,
    checklists,
    onUpdate,
  }: { featureId: string; checklists: Checklist[]; onUpdate?: (f: Feature) => void } = $props();

  const enc = encodeURIComponent;
  /** Optimistic values by "domain/id"; dropped whenever fresh data arrives. */
  let local = $state<Record<string, boolean>>({});
  $effect(() => {
    void checklists;
    local = {};
  });

  const checked = (domain: string, id: string, server: boolean) =>
    local[`${domain}/${id}`] ?? server;

  async function toggle(domain: string, id: string, next: boolean) {
    const k = `${domain}/${id}`;
    local[k] = next;
    try {
      const f = await api.patch<Feature>(
        `/api/features/${enc(featureId)}/checklists/${enc(domain)}/${enc(id)}`,
        { checked: next },
      );
      onUpdate?.(f);
    } catch (e) {
      delete local[k];
      toast($t('checklist.failed', { message: (e as Error).message }), { error: true });
    }
  }
</script>

{#if !checklists.length}
  <div class="empty">{$t('checklist.empty')}</div>
{:else}
  {#each checklists as c (c.domain)}
    {@const done = c.items.filter((i) => checked(c.domain, i.id, i.checked)).length}
    <section class="cl">
      <h3>
        {c.title}
        <small>{$t('checklist.progress', { done, total: c.items.length })}</small>
      </h3>
      <ul>
        {#each c.items as i, idx (`${c.domain}/${i.id}/${idx}`)}
          <li>
            <label>
              <input
                type="checkbox"
                checked={checked(c.domain, i.id, i.checked)}
                onchange={(e) => toggle(c.domain, i.id, e.currentTarget.checked)}
              />
              <span class="txt">
                <code>{i.id}</code>
                {i.text}
                {#if i.refs.length}
                  <small class="refs">{$t('checklist.refs', { refs: i.refs.join(', ') })}</small>
                {/if}
              </span>
            </label>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
{/if}

<style>
  .cl {
    max-width: 760px;
    margin-top: 24px;
  }
  h3 {
    font-size: 17px;
    margin: 0 0 8px;
  }
  h3 small {
    color: var(--mute);
    font-weight: 400;
    font-size: 13px;
    margin-left: 8px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li + li {
    border-top: 1px solid var(--line);
  }
  label {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 9px 4px;
    cursor: pointer;
  }
  input {
    margin-top: 4px;
    flex: none;
  }
  code {
    font-size: 12px;
    color: var(--faint);
    margin-right: 6px;
  }
  .refs {
    display: block;
    color: var(--mute);
    font-size: 12px;
  }
</style>
