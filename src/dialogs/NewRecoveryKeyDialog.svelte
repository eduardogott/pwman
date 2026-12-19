<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";
  import PasswordInput from "../components/PasswordInput.svelte";

  let { close }: { close: (key: string | null) => void } = $props();

  let password = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function create() {
    if (!password || busy) return;
    busy = true;
    error = null;
    try {
      const key = await api.newRecoveryKey(password);
      password = "";
      close(key);
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t("Create a new recovery key")} width={460} onclose={() => close(null)} {busy}>
  <p class="warning-box">{t("Your current recovery key will stop working immediately.")}</p>
  <div class="pw">
    <label class="field-label" for="nrk-pw">{t("Master password")}</label>
    <PasswordInput id="nrk-pw" bind:value={password} autofocus invalid={error !== null} onenter={create} />
    {#if error}<p class="error-text err">{error}</p>{/if}
  </div>
  {#snippet footer()}
    <button class="btn" onclick={() => close(null)} disabled={busy}>{t("Cancel")}</button>
    <button class="btn primary" onclick={create} disabled={!password || busy}>{busy ? t("Creating…") : t("Create new key")}</button>
  {/snippet}
</Modal>

<style>
  .pw {
    margin-top: 16px;
  }

  .err {
    margin-top: 8px;
  }
</style>
