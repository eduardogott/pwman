<script lang="ts">
  import * as A from "../lib/actions";
  import { MOD } from "../lib/format";
  import { ui } from "../lib/ui.svelte";
  import EntryDetail from "./EntryDetail.svelte";
  import EntryList from "./EntryList.svelte";
  import Icon from "./Icon.svelte";
  import Sidebar from "./Sidebar.svelte";
</script>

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
    height: 100%;
    min-height: 0;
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
