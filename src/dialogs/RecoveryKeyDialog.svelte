<script lang="ts">
  import { api } from "../lib/api";
  import * as A from "../lib/actions";
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";

  let { recoveryKey, first = false, close }: { recoveryKey: string; first?: boolean; close: () => void } = $props();

  let stored = $state(false);
  const groups = $derived(recoveryKey.split("-"));

  async function copy() {
    try {
      ui.toast(await api.recoveryKeyCopy());
    } catch (e) {
      ui.error(e);
    }
  }

  async function print() {
    await A.printEmergencySheet(recoveryKey);
  }

  async function save() {
    try {
      const path = await api.recoveryKeySave();
      if (path) {
        ui.toast(`Saved to ${path}. Move it somewhere safe (not next to your vault).`);
        stored = true;
      }
    } catch (e) {
      ui.error(e);
    }
  }
</script>

<Modal title="Save your recovery key" width={560} onclose={close} busy={!stored}>
  <p class="intro">
    This key is the only way back into your vault if you forget the master password. It will not be shown again - store
    it somewhere safe and offline.
  </p>
  <div class="key mono selectable" aria-label="Recovery key">
    {#each groups as g, i (i)}<span>{g}</span>{/each}
  </div>
  <div class="actions">
    <button class="btn" onclick={copy}><Icon name="copy" size={16} /> Copy</button>
    <button class="btn" onclick={save}><Icon name="file" size={16} /> Save to a text file…</button>
    <button class="btn" onclick={print} title="Print a sheet with this key and how to recover the vault">
      <Icon name="printer" size={16} /> Print emergency sheet…
    </button>
  </div>
  <p class="warning-box">
    PwMan never uploads anything - if you lose both your master password and this key, nobody can recover your data.
  </p>
  {#snippet footer()}
    <label class="check stored"><input type="checkbox" bind:checked={stored} /> I have stored my recovery key in a safe place</label>
    <button class="btn primary" disabled={!stored} onclick={close}>{first ? "Open my vault" : "Done"}</button>
  {/snippet}
</Modal>

<style>
  .intro {
    color: var(--muted);
    line-height: 1.55;
  }

  .key {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px 10px;
    margin: 18px 0 14px;
    padding: 16px 18px;
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius-lg);
    background: var(--surface-alt);
    font-size: 21px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-align: center;
  }

  .actions {
    display: flex;
    gap: 8px;
    margin-bottom: 16px;
  }

  .stored {
    margin-right: auto;
    font-size: 13.5px;
  }
</style>
