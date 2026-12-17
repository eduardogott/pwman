<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import type { ImportPreview } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";

  let { preview, close }: { preview: ImportPreview; close: () => void } = $props();

  let deleteFile = $state(true);
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function run() {
    busy = true;
    error = null;
    try {
      const done = await api.importCommit(deleteFile);
      ui.setView(done.view);
      ui.filter = { kind: "all" };
      ui.search = "";
      ui.toast(done.message);
      close();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  async function cancel() {
    await api.importCancel().catch(() => {});
    close();
  }
</script>

<Modal title="Import from CSV" width={640} onclose={cancel} {busy}>
  <div class="summary">
    <Icon name="file" size={20} />
    <div>
      <strong>{preview.file_name}</strong>
      <p class="hint">
        {preview.new_count === 1 ? "1 new entry" : `${preview.new_count} new entries`}{preview.with_2fa ? ` (${preview.with_2fa} with 2FA)` : ""}
        {#if preview.duplicates}· {preview.duplicates} already in your vault (skipped){/if}
        {#if preview.skipped}· {preview.skipped} empty or unreadable {preview.skipped === 1 ? "row" : "rows"} skipped{/if}
      </p>
    </div>
  </div>

  {#if preview.warnings.length}
    <ul class="warnings warning-box">
      {#each preview.warnings as w, i (i)}<li>{w}</li>{/each}
    </ul>
  {/if}

  {#if preview.new_count > 0}
    <div class="table">
      <div class="thead"><span>Name</span><span>Username</span><span>Folder</span><span>2FA</span></div>
      {#each preview.sample as s, i (i)}
        <div class="tr">
          <span>{s.title}</span><span class="muted">{s.username}</span><span class="muted">{s.folder}</span>
          <span>{#if s.has_totp}<Icon name="check" size={15} />{/if}</span>
        </div>
      {/each}
      {#if preview.new_count > preview.sample.length}
        <div class="tr more muted">… and {preview.new_count - preview.sample.length} more</div>
      {/if}
    </div>
    <label class="check del"><input type="checkbox" bind:checked={deleteFile} /> Delete the CSV file after importing</label>
    <p class="hint">The CSV file is not encrypted: anyone who finds it can read your passwords.</p>
  {:else}
    <p class="muted nothing">Nothing new to import - every entry in this file is already in your vault.</p>
  {/if}
  {#if error}<p class="error-text">{error}</p>{/if}

  {#snippet footer()}
    <button class="btn" onclick={cancel} disabled={busy}>{preview.new_count ? "Cancel" : "Close"}</button>
    {#if preview.new_count}
      <button class="btn primary" onclick={run} disabled={busy} data-autofocus>
        {busy ? "Importing…" : preview.new_count === 1 ? "Import 1 entry" : `Import ${preview.new_count} entries`}
      </button>
    {/if}
  {/snippet}
</Modal>

<style>
  .summary {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    margin-bottom: 14px;
    color: var(--muted);
  }

  .summary strong {
    color: var(--text);
  }

  .warnings {
    margin: 0 0 14px;
    padding-left: 30px;
  }

  .table {
    max-height: 260px;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    font-size: 13px;
  }

  .thead,
  .tr {
    display: grid;
    grid-template-columns: 1.4fr 1.2fr 1fr 40px;
    gap: 10px;
    padding: 6px 12px;
  }

  .thead {
    position: sticky;
    top: 0;
    background: var(--surface-alt);
    font-weight: 600;
    color: var(--muted);
  }

  .tr span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tr + .tr {
    border-top: 1px solid var(--border);
  }

  .tr.more {
    display: block;
  }

  .del {
    margin-top: 14px;
  }

  .hint {
    margin-top: 4px;
  }

  .nothing {
    padding: 8px 0;
  }
</style>
