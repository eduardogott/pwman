<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import { t, tParts } from "../lib/i18n.svelte";
  import PasswordInput from "../components/PasswordInput.svelte";

  let { close }: { close: () => void } = $props();

  let password = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function run() {
    if (!password || busy) return;
    busy = true;
    error = null;
    try {
      const msg = await api.exportCsv(password);
      if (msg) {
        password = "";
        ui.toast(msg);
        close();
      }
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t("Export to CSV")} width={480} onclose={close} {busy}>
  <div class="danger-box">
    <Icon name="alert" size={20} />
    <p>
      {#each tParts("The exported file will contain {all}. Anyone who can read it can log in to your accounts. Delete it as soon as you are done.") as part, i (i)}{#if part.slot}<strong>{t("all your passwords in plain text")}</strong>{:else}{part.text}{/if}{/each}
    </p>
  </div>
  <p class="hint">
    {#each tParts("For a safe copy, use {menu} instead.") as part, i (i)}{#if part.slot}<em>{t("File")} → {t("Save encrypted backup copy…")}</em>{:else}{part.text}{/if}{/each}
  </p>
  <div class="pw">
    <label class="field-label" for="export-pw">{t("Enter your master password to continue")}</label>
    <PasswordInput id="export-pw" bind:value={password} autofocus invalid={error !== null} onenter={run} />
    {#if error}<p class="error-text err">{error}</p>{/if}
  </div>
  {#snippet footer()}
    <button class="btn" onclick={close} disabled={busy}>{t("Cancel")}</button>
    <button class="btn danger" onclick={run} disabled={!password || busy}>{t("Export…")}</button>
  {/snippet}
</Modal>

<style>
  .danger-box {
    display: flex;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--radius);
    background: var(--danger-soft);
    color: var(--danger);
    line-height: 1.5;
  }

  .danger-box p {
    color: var(--text);
  }

  .hint {
    margin-top: 10px;
  }

  .pw {
    margin-top: 16px;
  }

  .err {
    margin-top: 8px;
  }
</style>
