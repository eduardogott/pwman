<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import type { VaultView } from "../lib/types";
  import MasterPasswordFields from "../components/MasterPasswordFields.svelte";
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";

  let { close }: { close: (view: VaultView | null) => void } = $props();

  let step = $state<1 | 2>(1);
  let key = $state("");
  let password = $state("");
  let valid = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function checkKey(e?: Event) {
    e?.preventDefault();
    if (!key.trim() || busy) return;
    busy = true;
    error = null;
    try {
      await api.recoverBegin(key);
      key = "";
      step = 2;
    } catch (err) {
      error = errorMessage(err);
    } finally {
      busy = false;
    }
  }

  async function finish() {
    if (!valid || busy) return;
    busy = true;
    error = null;
    try {
      const view = await api.recoverFinish(password);
      password = "";
      close(view);
    } catch (err) {
      error = errorMessage(err);
    } finally {
      busy = false;
    }
  }

  async function cancel() {
    await api.recoverCancel().catch(() => {});
    close(null);
  }
</script>

<Modal title={step === 1 ? t("Forgot your master password?") : t("Choose a new master password")} width={520} onclose={cancel} {busy}>
  {#if step === 1}
    <form id="recover-form" onsubmit={checkKey}>
      <p class="intro">
        {t("Enter the recovery key you saved when you created this vault. Upper/lower case and dashes don't matter.")}
      </p>
      <label class="field-label" for="recovery-key">{t("Recovery key")}</label>
      <input
        id="recovery-key"
        class="input mono key"
        class:invalid={error !== null}
        bind:value={key}
        placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX"
        spellcheck="false"
        autocomplete="off"
        data-autofocus
      />
      {#if error}<p class="error-text err">{error}</p>{/if}
    </form>
  {:else}
    <p class="intro">
      {t("Your recovery key was accepted. Your existing recovery key keeps working; you can create a new one later in Settings.")}
    </p>
    <MasterPasswordFields bind:password bind:valid replacing onenter={finish} />
    {#if error}<p class="error-text err">{error}</p>{/if}
  {/if}
  {#snippet footer()}
    <button class="btn" onclick={cancel} disabled={busy}>{t("Cancel")}</button>
    {#if step === 1}
      <button class="btn primary" type="submit" form="recover-form" disabled={!key.trim() || busy}>
        {busy ? t("Checking…") : t("Continue")}
      </button>
    {:else}
      <button class="btn primary" onclick={finish} disabled={!valid || busy}>{busy ? t("Saving…") : t("Set password and unlock")}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .intro {
    color: var(--muted);
    margin-bottom: 16px;
    line-height: 1.55;
  }

  .key {
    font-size: 15px;
    letter-spacing: 0.04em;
  }

  .err {
    margin-top: 10px;
  }
</style>
