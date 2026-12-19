<script lang="ts">
  import { charClass } from "../lib/format";
  import Modal from "../components/Modal.svelte";
  import { t, tn } from "../lib/i18n.svelte";

  let { value, title, close }: { value: string; title: string; close: () => void } = $props();

  const chars = $derived([...value]);
  const size = $derived(chars.length <= 12 ? "xl" : chars.length <= 24 ? "lg" : "md");
  const cell = $derived(size === "xl" ? 60 : size === "lg" ? 50 : 40);
</script>

<Modal title={t("Large type - {title}", { title })} width={Math.max(420, Math.min(1000, 64 + chars.length * cell))} onclose={close} closeOnBackdrop>
  <div class="chars {size}">
    {#each chars as ch, i (i)}
      {@const cls = charClass(ch)}
      <div class="cell">
        <span class="ch mono {cls}">{ch === "\n" ? "↵" : cls === "space" ? "␣" : ch}</span>
        <span class="idx">{i + 1}</span>
      </div>
    {/each}
  </div>
  <p class="legend hint">
    <span class="digit">{t("Digits")}</span> · <span class="symbol">{t("Symbols")}</span> · {t("Letters")} · {tn("{n} character", "{n} characters", chars.length)}
  </p>
  {#snippet footer()}
    <button class="btn primary" data-autofocus onclick={close}>{t("Close")}</button>
  {/snippet}
</Modal>

<style>
  .chars {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    padding: 8px 0 4px;
  }

  .cell {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 54px;
    padding: 8px 4px 4px;
    border-radius: 8px;
    background: var(--surface-alt);
  }

  .ch {
    font-size: 46px;
    font-weight: 500;
    line-height: 1.15;
    white-space: pre;
  }

  .lg .cell {
    min-width: 44px;
  }

  .lg .ch {
    font-size: 36px;
  }

  .md .cell {
    min-width: 34px;
  }

  .md .ch {
    font-size: 26px;
  }

  .space {
    color: var(--faint);
  }

  .idx {
    font-size: 11px;
    color: var(--faint);
  }

  .legend {
    margin-top: 12px;
    text-align: center;
  }
</style>
