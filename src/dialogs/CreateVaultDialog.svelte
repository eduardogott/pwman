<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import Icon from "../components/Icon.svelte";
  import MasterPasswordFields from "../components/MasterPasswordFields.svelte";
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";

  let { close }: { close: (recoveryKey: string | null) => void } = $props();

  let path = $state("");
  let password = $state("");
  let valid = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  onMount(async () => {
    path = await api.suggestVaultPath();
  });

  async function change() {
    const picked = await api.pickNewVaultPath(path);
    if (picked) path = picked;
  }

  async function create() {
    if (!valid || busy) return;
    busy = true;
    error = null;
    try {
      const key = await api.createVault(path, password);
      password = "";
      close(key);
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t("Create a new vault")} width={520} onclose={() => close(null)} {busy}>
  <p class="intro">
    {t("Your vault is one encrypted file on this computer. Choose a strong master password - it is the only thing that opens the vault (plus the recovery key you will get next).")}
  </p>
  <div class="location">
    <span class="field-label">{t("Vault file")}</span>
    <div class="path-row">
      <div class="path input" title={path}><Icon name="file" size={16} /><span>{path}</span></div>
      <button class="btn" onclick={change} disabled={busy}>{t("Change…")}</button>
    </div>
  </div>
  <MasterPasswordFields bind:password bind:valid onenter={create} />
  {#if error}<p class="error-text err">{error}</p>{/if}
  {#snippet footer()}
    <button class="btn" onclick={() => close(null)} disabled={busy}>{t("Cancel")}</button>
    <button class="btn primary" onclick={create} disabled={!valid || busy}>{busy ? t("Creating…") : t("Create vault")}</button>
  {/snippet}
</Modal>

<style>
  .intro {
    color: var(--muted);
    margin-bottom: 16px;
    line-height: 1.55;
  }

  .location {
    margin-bottom: 16px;
  }

  .path-row {
    display: flex;
    gap: 8px;
  }

  .path {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    color: var(--muted);
    background: var(--surface-alt);
  }

  .path span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
  }

  .err {
    margin-top: 12px;
  }
</style>
