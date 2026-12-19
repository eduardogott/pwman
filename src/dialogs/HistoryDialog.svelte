<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { formatDateTime } from "../lib/format";
  import type { HistoryItem } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import { t, tn } from "../lib/i18n.svelte";

  let { id, title, close }: { id: string; title: string; close: () => void } = $props();

  let items = $state<HistoryItem[]>([]);
  let loaded = $state(false);
  let show = $state(false);
  let values = $state<Record<number, string>>({});

  onMount(async () => {
    try {
      items = (await api.passwordHistory(id)).reverse();
    } catch (e) {
      ui.error(e);
    }
    loaded = true;
  });

  $effect(() => {
    if (!show) {
      values = {};
      return;
    }
    for (const item of items) {
      if (values[item.index] === undefined) {
        api.reveal(id, { kind: "history", index: item.index }).then((v) => (values[item.index] = v), ui.error.bind(ui));
      }
    }
  });

  async function copy(index: number) {
    try {
      ui.toast(await api.copySecret(id, { kind: "history", index }));
    } catch (e) {
      ui.error(e);
    }
  }
</script>

<Modal title={t("Password history - {title}", { title })} width={560} onclose={close}>
  {#if loaded && items.length === 0}
    <p class="muted empty">{t("This entry has no older passwords yet. PwMan keeps the last 20 when you change a password.")}</p>
  {:else}
    <div class="list">
      {#each items as item (item.index)}
        <div class="row">
          <div class="when">
            <span>{t("Replaced {date}", { date: formatDateTime(item.changed_at) })}</span>
            <span class="hint">{tn("{n} character", "{n} characters", item.length)}</span>
          </div>
          <span class="value mono selectable">{show ? (values[item.index] ?? "…") : "•".repeat(Math.min(item.length, 16))}</span>
          <button class="icon-btn" title={t("Copy")} onclick={() => copy(item.index)}><Icon name="copy" size={16} /></button>
        </div>
      {/each}
    </div>
  {/if}
  {#snippet footer()}
    {#if items.length}<label class="check show"><input type="checkbox" bind:checked={show} /> {t("Show passwords")}</label>{/if}
    <button class="btn primary" data-autofocus onclick={close}>{t("Close")}</button>
  {/snippet}
</Modal>

<style>
  .empty {
    padding: 12px 0;
  }

  .list {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    max-height: 380px;
    overflow-y: auto;
  }

  .row {
    display: grid;
    grid-template-columns: 200px 1fr auto;
    align-items: center;
    gap: 12px;
    padding: 8px 8px 8px 14px;
  }

  .row + .row {
    border-top: 1px solid var(--border);
  }

  .when {
    display: flex;
    flex-direction: column;
    font-size: 13px;
  }

  .value {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .show {
    margin-right: auto;
  }
</style>
