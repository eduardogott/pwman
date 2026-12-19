<script lang="ts">
  // Merge another copy of the vault: unlock it with its own password (or recovery key),
  // show what would change, then merge and save (after a fresh backup of this vault).
  import { api, errorMessage } from "../lib/api";
  import type { MergeFile, MergePreview } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import PasswordInput from "../components/PasswordInput.svelte";

  let { file, close }: { file: MergeFile; close: () => void } = $props();

  const SHOWN = 8;
  let useKey = $state(false);
  let secret = $state("");
  let preview = $state<MergePreview | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function unlock(event?: Event) {
    event?.preventDefault();
    if (!secret.trim() || busy) return;
    busy = true;
    error = null;
    try {
      preview = await api.mergeUnlock(file.path, secret, useKey);
      secret = "";
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  async function merge() {
    busy = true;
    error = null;
    try {
      const done = await api.mergeApply();
      ui.setView(done.view);
      const s = done.summary;
      ui.toast(`Merged ${file.name}: ${s.added.length} added, ${s.updated.length} updated.`);
      close();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  async function cancel() {
    secret = "";
    await api.mergeCancel().catch(() => {});
    close();
  }

  function switchMethod() {
    useKey = !useKey;
    secret = "";
    error = null;
  }

  const s = $derived(preview?.summary);
  const nothing = $derived(
    !!s && !s.added.length && !s.updated.length && !s.history_added && !s.folders_added.length,
  );
</script>

<Modal title="Merge another vault" width={600} onclose={cancel} {busy}>
  <div class="file">
    <Icon name="merge" size={20} />
    <div>
      <strong>{file.name}</strong>
      <p class="hint path">{file.path}</p>
    </div>
  </div>

  {#if !preview}
    <form id="merge-form" onsubmit={unlock}>
      <p class="intro">
        Use this when you have a copy of your vault on another computer or a USB stick and changed both copies.
        Entries from that copy are added to this vault, and the most recent change of each entry wins. Nothing is
        deleted, and no password is lost: older ones go into the password history.
      </p>
      {#if useKey}
        <label class="field-label" for="merge-secret">Recovery key of {file.name}</label>
        <input
          id="merge-secret"
          class="input mono"
          class:invalid={error !== null}
          bind:value={secret}
          placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX"
          spellcheck="false"
          autocomplete="off"
          data-autofocus
        />
      {:else}
        <label class="field-label" for="merge-secret">Master password of {file.name}</label>
        <PasswordInput id="merge-secret" bind:value={secret} autofocus large invalid={error !== null} onenter={unlock} />
      {/if}
      <button type="button" class="btn link switch" onclick={switchMethod}>
        {useKey ? "Use its master password instead" : "Use its recovery key instead"}
      </button>
      {#if error}<p class="error-text">{error}</p>{/if}
    </form>
  {:else if s}
    {#if nothing}
      <p class="nothing"><Icon name="check" size={18} /> This vault already has everything from {preview.name}.</p>
    {:else}
      <ul class="changes">
        {#if s.added.length}
          <li>
            <strong>{s.added.length === 1 ? "1 new entry" : `${s.added.length} new entries`}</strong>
            <span class="titles">{s.added.slice(0, SHOWN).join(", ")}{s.added.length > SHOWN ? `, … and ${s.added.length - SHOWN} more` : ""}</span>
          </li>
        {/if}
        {#if s.updated.length}
          <li>
            <strong>{s.updated.length === 1 ? "1 entry updated" : `${s.updated.length} entries updated`}</strong> with more recent changes from {preview.name}
            <span class="titles">{s.updated.slice(0, SHOWN).join(", ")}{s.updated.length > SHOWN ? `, … and ${s.updated.length - SHOWN} more` : ""}</span>
          </li>
        {/if}
        {#if s.folders_added.length}
          <li><strong>{s.folders_added.length === 1 ? "1 new folder" : `${s.folders_added.length} new folders`}</strong>
            <span class="titles">{s.folders_added.join(", ")}</span></li>
        {/if}
        {#if s.history_added}
          <li>{s.history_added === 1 ? "1 entry gets" : `${s.history_added} entries get`} older passwords from the other copy for its password history</li>
        {/if}
      </ul>
    {/if}
    <p class="hint stay">
      {#if s.kept}{s.kept === 1 ? "1 entry is" : `${s.kept} entries are`} more recent here and stay as they are. {/if}
      {#if s.unchanged}{s.unchanged === 1 ? "1 entry is" : `${s.unchanged} entries are`} the same in both. {/if}
      {#if s.duplicates}{s.duplicates === 1 ? "1 identical copy" : `${s.duplicates} identical copies`} of entries you already have will be skipped.{/if}
    </p>
    {#if !nothing}
      <p class="hint">A backup of this vault is saved first, and {preview.name} itself isn't changed.</p>
    {/if}
    {#if error}<p class="error-text">{error}</p>{/if}
  {/if}

  {#snippet footer()}
    <button class="btn" onclick={cancel} disabled={busy}>{nothing ? "Close" : "Cancel"}</button>
    {#if !preview}
      <button class="btn primary" type="submit" form="merge-form" disabled={!secret.trim() || busy}>
        {busy ? "Unlocking…" : "Compare"}
      </button>
    {:else if !nothing}
      <button class="btn primary" onclick={merge} disabled={busy} data-autofocus>{busy ? "Merging…" : "Merge"}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .file {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    margin-bottom: 14px;
    color: var(--muted);
  }

  .file strong {
    color: var(--text);
  }

  .path {
    margin-top: 2px;
    word-break: break-all;
  }

  .intro {
    margin: 0 0 14px;
    color: var(--muted);
    line-height: 1.5;
  }

  .switch {
    margin-top: 8px;
    padding-left: 0;
  }

  .changes {
    margin: 0 0 12px;
    padding-left: 20px;
    line-height: 1.5;
  }

  .changes li + li {
    margin-top: 8px;
  }

  .titles {
    display: block;
    color: var(--muted);
    font-size: 13px;
  }

  .stay {
    margin: 0 0 8px;
  }

  .nothing {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 4px 0 12px;
  }
</style>
