<script lang="ts">
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import { t, tn } from "../lib/i18n.svelte";

  let { current = "", count = 1, close }: { current?: string; count?: number; close: (folder: string | null) => void } = $props();

  // svelte-ignore state_referenced_locally
  let chosen = $state(current);
  let newName = $state("");
  const folders = $derived(ui.view?.folders ?? []);

  function submit() {
    const target = newName.trim() ? (chosen ? `${chosen}/${newName.trim()}` : newName.trim()) : chosen;
    close(target);
  }
</script>

<Modal title={count === 1 ? t("Move to folder") : tn("Move {n} entry", "Move {n} entries", count)} width={440} onclose={() => close(null)}>
  <div class="list" role="listbox" aria-label={t("Folders")}>
    <button class="item" class:active={chosen === ""} role="option" aria-selected={chosen === ""} onclick={() => (chosen = "")}>
      <Icon name="inbox" size={16} /> {t("No folder")}
    </button>
    {#each folders as f (f.path)}
      <button
        class="item"
        class:active={chosen === f.path}
        role="option"
        aria-selected={chosen === f.path}
        style="padding-left: {12 + f.depth * 18}px"
        onclick={() => (chosen = f.path)}
        ondblclick={() => close(f.path)}
      >
        <Icon name="folder" size={16} /> {f.name}
      </button>
    {/each}
  </div>
  <label class="field-label new" for="mtf-new">{chosen ? t("Or create a new folder inside “{folder}”", { folder: chosen }) : t("Or create a new folder")}</label>
  <input id="mtf-new" class="input" bind:value={newName} placeholder={t("New folder name")} spellcheck="false" />
  {#snippet footer()}
    <button class="btn" onclick={() => close(null)}>{t("Cancel")}</button>
    <button class="btn primary" data-autofocus onclick={submit}>{t("Move")}</button>
  {/snippet}
</Modal>

<style>
  .list {
    max-height: 280px;
    overflow-y: auto;
    padding: 4px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    height: 32px;
    padding: 0 12px;
    border: none;
    border-radius: 6px;
    background: none;
    text-align: left;
    cursor: pointer;
    color: var(--text);
  }

  .item :global(svg) {
    color: var(--muted);
  }

  .item:hover {
    background: var(--hover);
  }

  .item.active {
    background: var(--selection);
    font-weight: 600;
  }

  .new {
    margin-top: 14px;
  }
</style>
