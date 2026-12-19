<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import { ui } from "../lib/ui.svelte";
  import MasterPasswordFields from "../components/MasterPasswordFields.svelte";
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";
  import PasswordInput from "../components/PasswordInput.svelte";

  let { close }: { close: () => void } = $props();

  let current = $state("");
  let password = $state("");
  let valid = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function save() {
    if (!valid || !current || busy) return;
    busy = true;
    error = null;
    try {
      await api.changeMasterPassword(current, password);
      current = password = "";
      ui.toast(t("Master password changed."));
      close();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title={t("Change master password")} width={500} onclose={close} {busy}>
  <div class="current">
    <label class="field-label" for="cp-current">{t("Current master password")}</label>
    <PasswordInput id="cp-current" bind:value={current} autofocus large invalid={error !== null && !valid} />
  </div>
  <MasterPasswordFields bind:password bind:valid replacing autofocus={false} onenter={save} />
  <p class="hint note">
    {t("Your recovery key keeps working. Encrypted backups made before this change still open with the old password.")}
  </p>
  {#if error}<p class="error-text">{error}</p>{/if}
  {#snippet footer()}
    <button class="btn" onclick={close} disabled={busy}>{t("Cancel")}</button>
    <button class="btn primary" onclick={save} disabled={!valid || !current || busy}>{busy ? t("Saving…") : t("Change password")}</button>
  {/snippet}
</Modal>

<style>
  .current {
    margin-bottom: 18px;
    padding-bottom: 18px;
    border-bottom: 1px solid var(--border);
  }

  .note {
    margin: 14px 0 6px;
  }
</style>
