<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import type { ImportPreview } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import { t, tn } from "../lib/i18n.svelte";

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

<Modal title={t("Import from CSV")} width={640} onclose={cancel} {busy}>
  <div class="summary">
    <Icon name="file" size={20} />
    <div>
      <strong>{preview.file_name}</strong>
      <p class="hint">
        {tn("{n} new entry", "{n} new entries", preview.new_count)}{preview.with_2fa ? ` (${t("{n} with 2FA", { n: preview.with_2fa })})` : ""}
        {#if preview.duplicates}· {t("{n} already in your vault (skipped)", { n: preview.duplicates })}{/if}
        {#if preview.skipped}· {tn("{n} empty or unreadable row skipped", "{n} empty or unreadable rows skipped", preview.skipped)}{/if}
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
      <div class="thead"><span>{t("Name")}</span><span>{t("Username")}</span><span>{t("Folder")}</span><span>2FA</span></div>
      {#each preview.sample as s, i (i)}
        <div class="tr">
          <span>{s.title}</span><span class="muted">{s.username}</span><span class="muted">{s.folder}</span>
          <span>{#if s.has_totp}<Icon name="check" size={15} />{/if}</span>
        </div>
      {/each}
      {#if preview.new_count > preview.sample.length}
        <div class="tr more muted">{t("… and {n} more", { n: preview.new_count - preview.sample.length })}</div>
      {/if}
    </div>
    <label class="check del"><input type="checkbox" bind:checked={deleteFile} /> {t("Delete the CSV file after importing")}</label>
    <p class="hint">{t("The CSV file is not encrypted: anyone who finds it can read your passwords.")}</p>
  {:else}
    <p class="muted nothing">{t("Nothing new to import - every entry in this file is already in your vault.")}</p>
  {/if}
  {#if error}<p class="error-text">{error}</p>{/if}

  {#snippet footer()}
    <button class="btn" onclick={cancel} disabled={busy}>{preview.new_count ? t("Cancel") : t("Close")}</button>
    {#if preview.new_count}
      <button class="btn primary" onclick={run} disabled={busy} data-autofocus>
        {busy ? t("Importing…") : tn("Import {n} entry", "Import {n} entries", preview.new_count)}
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
