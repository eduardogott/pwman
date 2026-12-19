<script lang="ts">
  import { MOD } from "../lib/format";
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";

  let { close }: { close: () => void } = $props();

  const groups: [string, [string, string][]][] = $derived([
    [
      t("Entries"),
      [
        [`${MOD}+N`, t("New entry")],
        ["Enter / " + `${MOD}+E`, t("Edit the selected entry")],
        [`${MOD}+C`, t("Copy password")],
        [`${MOD}+B`, t("Copy username")],
        [`${MOD}+T`, t("Copy 2FA code")],
        [`${MOD}+U`, t("Open website")],
        [`${MOD}+Shift+P`, t("Show password in large type")],
        ["Delete", t("Archive (or restore) the selected entry")],
        ["↑ / ↓", t("Move through the list")],
      ],
    ],
    [
      t("Vault"),
      [
        [`${MOD}+F`, t("Search")],
        [`${MOD}+Shift+N`, t("New folder")],
        [`${MOD}+G`, t("Password generator")],
        [`${MOD}+,`, t("Settings")],
        [`${MOD}+P`, t("Print emergency sheet")],
        [`${MOD}+L`, t("Lock")],
        [`${MOD}+O`, t("Open another vault")],
        [`${MOD}+Q`, t("Quit")],
        ["F1", t("Keyboard shortcuts")],
      ],
    ],
  ]);
</script>

<Modal title={t("Keyboard shortcuts")} width={620} onclose={close} closeOnBackdrop>
  <div class="cols">
    {#each groups as [name, items], g (g)}
      <section>
        <h3>{name}</h3>
        {#each items as [keys, what], r (r)}
          <div class="row">
            <span class="keys">{#each keys.split(" / ") as k, i (i)}{#if i}<span class="or">{t("or")}</span>{/if}<kbd>{k}</kbd>{/each}</span>
            <span>{what}</span>
          </div>
        {/each}
      </section>
    {/each}
  </div>
  {#snippet footer()}
    <button class="btn primary" data-autofocus onclick={close}>{t("Close")}</button>
  {/snippet}
</Modal>

<style>
  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 26px;
  }

  h3 {
    margin-bottom: 8px;
    font-size: 12px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--faint);
  }

  .row {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 6px 0;
    font-size: 13.5px;
  }

  .keys {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .or {
    font-size: 12px;
    color: var(--faint);
  }
</style>
