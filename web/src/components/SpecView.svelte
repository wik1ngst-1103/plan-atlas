<script lang="ts">
  import { highlightedRequirement, highlightRequirement } from '../lib/highlight';
  import type { Spec } from '../lib/generated/Spec';
  import { t } from '../lib/i18n';
  import DocView from './DocView.svelte';
  import SpecChanges from './SpecChanges.svelte';

  /**
   * The spec of a feature. FR-/SC- ids in the text are buttons that highlight the requirement
   * in the list on top (see `lib/highlight.ts`, which the flow map reuses).
   */
  let { spec }: { spec: Spec } = $props();

  const ID = /\b(?:FR|SC)-\d{3}\b/g;

  /** Turn requirement ids in rendered text into buttons (text nodes only; code blocks are left alone). */
  function idButtons(node: HTMLElement) {
    const run = () => {
      const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
      const hits: Text[] = [];
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        const el = n.parentElement;
        if (
          el &&
          !el.closest('button, a, code, pre') &&
          /\b(?:FR|SC)-\d{3}\b/.test(n.nodeValue ?? '')
        )
          hits.push(n as Text);
      }
      for (const text of hits) {
        const frag = document.createDocumentFragment();
        const s = text.nodeValue ?? '';
        let last = 0;
        for (const m of s.matchAll(ID)) {
          frag.append(s.slice(last, m.index));
          const b = document.createElement('button');
          b.type = 'button';
          b.className = 'reqid';
          b.dataset.req = m[0];
          b.textContent = m[0];
          frag.append(b);
          last = (m.index ?? 0) + m[0].length;
        }
        frag.append(s.slice(last));
        text.replaceWith(frag);
      }
    };
    run();
    const mo = new MutationObserver(() => {
      mo.disconnect();
      run();
      mo.observe(node, { childList: true, subtree: true });
    });
    mo.observe(node, { childList: true, subtree: true });
    const on = (e: MouseEvent) => {
      const id = (e.target as HTMLElement).closest<HTMLElement>('button.reqid')?.dataset.req;
      if (id) highlightRequirement(id);
    };
    node.addEventListener('click', on);
    return {
      destroy() {
        mo.disconnect();
        node.removeEventListener('click', on);
      },
    };
  }

  // Scroll to and flash the requested requirement, then clear the request.
  $effect(() => {
    const id = $highlightedRequirement;
    if (!id) return;
    const el = document.getElementById(`req-${id}`);
    el?.scrollIntoView?.({ block: 'center' });
    const timer = setTimeout(() => highlightedRequirement.set(null), 2500);
    return () => clearTimeout(timer);
  });

  const empty = $derived(
    !spec.sections.length && !spec.requirements.length && !spec.stories.length,
  );
</script>

<SpecChanges changes={spec.meta.changes} />
{#if empty}
  <div class="empty">{$t('spec.empty')}</div>
{:else}
  {#if spec.stories.length || spec.requirements.length}
    <aside class="reqs">
      {#if spec.stories.length}
        <h3>{$t('spec.stories')}</h3>
        <ul>
          {#each spec.stories as s (s.id)}
            <li>
              <code>{s.id}</code>
              {s.title}{#if s.priority}
                <small>{s.priority}</small>{/if}
            </li>
          {/each}
        </ul>
      {/if}
      {#if spec.requirements.length}
        <h3>{$t('spec.requirements')}</h3>
        <ul>
          {#each spec.requirements as r (r.id)}
            <li id="req-{r.id}" class:flash={$highlightedRequirement === r.id}>
              <button
                class="reqid"
                title={$t('spec.jump', { id: r.id })}
                onclick={() => highlightRequirement(r.id)}
              >
                {r.id}
              </button>
              {r.text}
            </li>
          {/each}
        </ul>
      {/if}
    </aside>
  {/if}
  <div class="specdoc" use:idButtons>
    <DocView planId="" sections={spec.sections} tasks={[]} />
  </div>
{/if}

<style>
  .reqs {
    max-width: 70ch;
    margin: 28px 0 8px;
    padding: 4px 16px 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--panel);
  }
  h3 {
    font-size: 12px;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    color: var(--faint);
    margin: 14px 0 6px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: 14px;
  }
  li {
    padding: 5px 6px;
    border-radius: 6px;
  }
  li.flash {
    background: var(--accent-soft);
    outline: 2px solid var(--accent);
  }
  small {
    color: var(--mute);
  }
  .specdoc {
    margin-top: 32px;
  }
  .reqs :global(.reqid),
  .specdoc :global(.reqid) {
    font: inherit;
    font-size: 0.85em;
    font-weight: 600;
    padding: 0 6px;
    border-radius: 99px;
    border: 1px solid var(--line);
    background: var(--accent-soft);
    color: var(--accent);
    cursor: pointer;
  }
  code {
    font-size: 12px;
    color: var(--faint);
  }
</style>
