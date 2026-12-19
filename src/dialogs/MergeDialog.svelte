<script lang="ts">
  // Merge another copy of the vault: unlock it with its own password (or recovery key),
  // show what would change, then merge and save (after a fresh backup of this vault).
  import { api, errorMessage } from "../lib/api";
  import type { MergeFile, MergePreview } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import { t, tn } from "../lib/i18n.svelte";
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
      ui.toast(t("Merged {name}: {added} added, {updated} updated.", { name: file.name, added: s.added.length, updated: s.updated.length }));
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

  /** "A, B, C, … and 4 more" */
  function titles(list: string[]): string {
    const shown = list.slice(0, SHOWN).join(", ");
    return list.length > SHOWN ? t("{titles}, … and {n} more", { titles: shown, n: list.length - SHOWN }) : shown;
  }
  const nothing = $derived(
    !!s && !s.added.length && !s.updated.length && !s.history_added && !s.folders_added.length,
  );
</script>

<Modal title={t("Merge another vault")} width={600} onclose={cancel} {busy}>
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
        {t("Use this when you have a copy of your vault on another computer or a USB stick and changed both copies. Entries from that copy are added to this vault, and the most recent change of each entry wins. Nothing is deleted, and no password is lost: older ones go into the password history.")}
      </p>
      {#if useKey}
        <label class="field-label" for="merge-secret">{t("Recovery key of {name}", { name: file.name })}</label>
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
        <label class="field-label" for="merge-secret">{t("Master password of {name}", { name: file.name })}</label>
        <PasswordInput id="merge-secret" bind:value={secret} autofocus large invalid={error !== null} onenter={unlock} />
      {/if}
      <button type="button" class="btn link switch" onclick={switchMethod}>
        {useKey ? t("Use its master password instead") : t("Use its recovery key instead")}
      </button>
      {#if error}<p class="error-text">{error}</p>{/if}
    </form>
  {:else if s}
    {#if nothing}
      <p class="nothing"><Icon name="check" size={18} /> {t("This vault already has everything from {name}.", { name: preview.name })}</p>
    {:else}
      <ul class="changes">
        {#if s.added.length}
          <li>
            <strong>{tn("{n} new entry", "{n} new entries", s.added.length)}</strong>
            <span class="titles">{titles(s.added)}</span>
          </li>
        {/if}
        {#if s.updated.length}
          <li>
            <strong>{tn("{n} entry updated", "{n} entries updated", s.updated.length)}</strong>
            {t("with more recent changes from {name}", { name: preview.name })}
            <span class="titles">{titles(s.updated)}</span>
          </li>
        {/if}
        {#if s.folders_added.length}
          <li><strong>{tn("{n} new folder", "{n} new folders", s.folders_added.length)}</strong>
            <span class="titles">{s.folders_added.join(", ")}</span></li>
        {/if}
        {#if s.history_added}
          <li>{tn("{n} entry gets older passwords from the other copy for its password history", "{n} entries get older passwords from the other copy for their password history", s.history_added)}</li>
        {/if}
      </ul>
    {/if}
    <p class="hint stay">
      {#if s.kept}{tn("{n} entry is more recent here and stays as it is.", "{n} entries are more recent here and stay as they are.", s.kept)} {/if}
      {#if s.unchanged}{tn("{n} entry is the same in both.", "{n} entries are the same in both.", s.unchanged)} {/if}
      {#if s.duplicates}{tn("{n} identical copy of an entry you already have will be skipped.", "{n} identical copies of entries you already have will be skipped.", s.duplicates)}{/if}
    </p>
    {#if !nothing}
      <p class="hint">{t("A backup of this vault is saved first, and {name} itself isn't changed.", { name: preview.name })}</p>
    {/if}
    {#if error}<p class="error-text">{error}</p>{/if}
  {/if}

  {#snippet footer()}
    <button class="btn" onclick={cancel} disabled={busy}>{nothing ? t("Close") : t("Cancel")}</button>
    {#if !preview}
      <button class="btn primary" type="submit" form="merge-form" disabled={!secret.trim() || busy}>
        {busy ? t("Unlocking…") : t("Compare")}
      </button>
    {:else if !nothing}
      <button class="btn primary" onclick={merge} disabled={busy} data-autofocus>{busy ? t("Merging…") : t("Merge")}</button>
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
