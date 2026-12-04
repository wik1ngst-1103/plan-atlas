<script lang="ts">
  import type { TaskStatus } from '../lib/generated/TaskStatus';
  import { t } from '../lib/i18n';

  let { status }: { status: TaskStatus } = $props();
</script>

<span class="status st-{status}">{$t(`status.${status}`)}</span>
