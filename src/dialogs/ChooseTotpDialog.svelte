<script lang="ts">
  import type { TotpPreview } from "../lib/types";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";

  let { previews, close }: { previews: TotpPreview[]; close: (uri: string | null) => void } = $props();
</script>

<Modal title={t("Choose an account")} width={460} onclose={() => close(null)}>
  <p class="muted intro">{t("This code contains {n} accounts. Which one belongs to this entry?", { n: previews.length })}</p>
  <div class="list">
    {#each previews as p, i (i)}
      <button class="item" onclick={() => close(p.uri)} data-autofocus={i === 0 ? "" : undefined}>
        <Icon name="shield" size={18} />
        <span class="text">
          <strong>{p.issuer || t("Unknown service")}</strong>
          <span class="muted">{p.account || "-"}</span>
        </span>
        <Icon name="chevron-right" size={16} />
      </button>
    {/each}
  </div>
  {#snippet footer()}
    <button class="btn" onclick={() => close(null)}>{t("Cancel")}</button>
  {/snippet}
</Modal>

<style>
  .intro {
    margin-bottom: 12px;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 340px;
    overflow-y: auto;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--muted);
    text-align: left;
    cursor: pointer;
  }

  .item:hover {
    border-color: var(--accent);
  }

  .text {
    display: flex;
    flex-direction: column;
    flex: 1;
    color: var(--text);
  }
</style>
