<script lang="ts">
  import Icon from './Icon.svelte';
  import { ApiError, api } from '../lib/api';
  import type { Doc } from '../lib/generated/Doc';
  import { t } from '../lib/i18n';
  import DocView from './DocView.svelte';

  /** One feature document inside the drawer. */
  let { feature, path }: { feature: string; path: string } = $props();

  let doc = $state<Doc | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const f = feature;
    const p = path;
    doc = null;
    error = null;
    api
      .get<Doc>(`/api/features/${encodeURIComponent(f)}/doc?path=${encodeURIComponent(p)}`)
      .then((d) => (doc = d))
      .catch((e) => {
        error =
          e instanceof ApiError && e.status === 404 ? $t('fdocs.notFound') : (e as Error).message;
      });
  });
</script>

{#if error}
  <div class="empty">{error}</div>
{:else if !doc}
  <p class="muted">{$t('common.loading')}</p>
{:else}
  <div class="kind"><Icon name="file" size={13} /> {$t('drawer.doc')} · {doc.path}</div>
  <h2>{doc.title}</h2>
  <DocView planId="" sections={doc.sections} tasks={[]} />
{/if}
