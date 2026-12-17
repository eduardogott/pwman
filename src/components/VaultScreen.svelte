<script lang="ts">
  import { onMount } from "svelte";
  import * as A from "../lib/actions";
  import { MOD, plural } from "../lib/format";
  import { ui } from "../lib/ui.svelte";
  import EntryDetail from "./EntryDetail.svelte";
  import EntryList from "./EntryList.svelte";
  import Icon from "./Icon.svelte";
  import Sidebar from "./Sidebar.svelte";

  // Ready to type a search right after unlocking (Enter or the down arrow moves into the list).
  onMount(() => {
    if (!ui.dialogs.length) document.getElementById("search")?.focus();
  });
</script>

{#if ui.view?.backup.due}
  {@const days = ui.view.backup.days_since}
  <div class="backup-banner" role="status">
    <Icon name="alert" size={18} />
    <span>
      <strong>{days === null ? "You haven't saved a backup copy of this vault yet." : `Your last backup copy is ${plural(days, "day")} old.`}</strong>
      Save one to a USB stick or another drive, in case this computer breaks or is lost.
    </span>
    <button class="btn primary" onclick={A.backupCopy}><Icon name="export" size={16} /> Save backup copy…</button>
    <button class="btn" onclick={A.snoozeBackupReminder}>Remind me later</button>
  </div>
{/if}
<div class="vault">
  <Sidebar />
  <EntryList />
  <main class="detail-pane">
    {#if ui.selected}
      <EntryDetail id={ui.selected.id} />
    {:else}
      <div class="placeholder">
        <Icon name="key" size={40} stroke={1.3} />
        <p>Select an entry to see its details</p>
        <p class="tips">
          <span><kbd>{MOD}+F</kbd> search</span>
          <span><kbd>{MOD}+N</kbd> new entry</span>
          <span><kbd>{MOD}+G</kbd> generator</span>
        </p>
        <button class="btn link" onclick={A.shortcuts}>All keyboard shortcuts</button>
      </div>
    {/if}
  </main>
</div>

<style>
  .vault {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  .backup-banner {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px 8px 16px;
    border-bottom: 1px solid var(--border);
    background: color-mix(in srgb, var(--strength-fair) 14%, var(--surface));
    font-size: 13px;
  }

  .backup-banner > :global(svg) {
    flex: none;
    color: var(--strength-fair);
  }

  .backup-banner span {
    flex: 1;
    min-width: 0;
    color: var(--muted);
  }

  .backup-banner strong {
    color: var(--text);
    font-weight: 600;
  }

  .backup-banner .btn {
    flex: none;
    height: 30px;
  }

  .detail-pane {
    flex: 1;
    min-width: 0;
    overflow-y: auto;
    background: var(--bg);
  }

  .placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    height: 100%;
    color: var(--faint);
  }

  .placeholder p {
    color: var(--muted);
  }

  .tips {
    display: flex;
    gap: 16px;
    font-size: 12.5px;
  }
</style>
