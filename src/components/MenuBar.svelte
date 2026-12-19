<script lang="ts">
  import * as A from "../lib/actions";
  import { MOD } from "../lib/format";
  import { t } from "../lib/i18n.svelte";
  import type { MenuItem } from "../lib/menu.svelte";
  import { ui } from "../lib/ui.svelte";
  import Icon from "./Icon.svelte";
  import MenuList from "./MenuList.svelte";

  let open = $state<number | null>(null);
  let bar: HTMLDivElement;
  let anchors: HTMLButtonElement[] = $state([]);

  const sel = $derived(ui.selected);

  const menus = $derived.by((): { label: string; items: MenuItem[] }[] => {
    const unlocked = ui.unlocked;
    const noSel = !sel;
    return [
      {
        label: t("File"),
        items: [
          { label: t("New entry"), icon: "plus", shortcut: `${MOD}+N`, action: () => A.newEntry(), disabled: !unlocked },
          { label: t("New folder…"), icon: "folder-plus", shortcut: `${MOD}+Shift+N`, action: () => A.newFolder(), disabled: !unlocked },
          { separator: true },
          { label: t("Merge another vault…"), icon: "merge", action: A.mergeVault, disabled: !unlocked },
          { label: t("Import from CSV…"), icon: "import", action: A.importCsv, disabled: !unlocked },
          { label: t("Export to CSV…"), icon: "export", action: A.exportCsv, disabled: !unlocked },
          { label: t("Save encrypted backup copy…"), icon: "export", action: A.backupCopy, disabled: !unlocked },
          { label: t("Open backups folder"), icon: "folder-open", action: A.openBackupsFolder, disabled: !unlocked },
          { label: t("Print emergency sheet…"), icon: "printer", shortcut: `${MOD}+P`, action: () => A.printEmergencySheet(), disabled: !unlocked },
          { separator: true },
          { label: t("Create new vault…"), icon: "file", action: A.createVault },
          { label: t("Open vault…"), icon: "folder-open", shortcut: `${MOD}+O`, action: A.openVault },
          { separator: true },
          { label: t("Lock"), icon: "lock", shortcut: `${MOD}+L`, action: A.lock, disabled: !unlocked },
          { label: t("Quit"), icon: "power", shortcut: `${MOD}+Q`, action: A.quit },
        ],
      },
      {
        label: t("Entry"),
        items: [
          { label: t("Edit"), icon: "edit", shortcut: `${MOD}+E`, action: () => A.editEntry(), disabled: noSel },
          { separator: true },
          { label: t("Copy password"), icon: "key", shortcut: `${MOD}+C`, action: () => A.copyPassword(), disabled: noSel || !sel?.has_password },
          { label: t("Copy username"), icon: "user", shortcut: `${MOD}+B`, action: () => A.copyUsername(), disabled: noSel || !sel?.username },
          { label: t("Copy 2FA code"), icon: "shield", shortcut: `${MOD}+T`, action: () => A.copyTotp(), disabled: noSel || !sel?.has_totp },
          { label: t("Open website"), icon: "external", shortcut: `${MOD}+U`, action: () => A.openWebsite(), disabled: noSel || !sel?.url },
          { label: t("Show password in large type"), icon: "type", shortcut: `${MOD}+Shift+P`, action: () => A.largeType(), disabled: noSel || !sel?.has_password },
          { separator: true },
          { label: t("Favorite"), checked: !!sel?.favorite, icon: "star", action: () => A.toggleFavorite(), disabled: noSel },
          { label: t("Move to folder…"), icon: "move", action: () => sel && A.moveEntries([sel.id]), disabled: noSel },
          { label: t("Password history…"), icon: "history", action: () => A.showHistory(), disabled: noSel },
          ...(sel?.template === "wifi" ? [{ label: t("Show Wi-Fi QR code…"), icon: "qr", action: () => A.wifiQr() }] : []),
          { separator: true },
          sel?.archived
            ? { label: t("Restore from archive"), icon: "restore", shortcut: "Del", action: () => A.restoreEntry() }
            : { label: t("Archive"), icon: "archive", shortcut: "Del", action: () => A.archiveEntry(), disabled: noSel },
          { label: t("Show archive"), icon: "archive", action: A.showArchive, disabled: !unlocked },
        ],
      },
      {
        label: t("Tools"),
        items: [
          { label: t("Password generator"), icon: "dice", shortcut: `${MOD}+G`, action: A.generator },
          { label: t("Security report"), icon: "shield", action: A.securityReport, disabled: !unlocked },
          { separator: true },
          { label: t("Settings"), icon: "settings", shortcut: `${MOD}+,`, action: A.settings, disabled: !unlocked },
          { label: t("Change master password…"), icon: "key", action: A.changeMasterPassword, disabled: !unlocked },
          { label: t("Create new recovery key…"), icon: "refresh", action: A.newRecoveryKey, disabled: !unlocked },
        ],
      },
      {
        label: t("Help"),
        items: [
          { label: t("Keyboard shortcuts"), icon: "keyboard", shortcut: "F1", action: A.shortcuts },
          { label: t("Open data folder"), icon: "folder-open", action: A.openDataFolder },
          { separator: true },
          { label: t("About PwMan"), icon: "info", action: A.about },
        ],
      },
    ];
  });

  function toggle(i: number) {
    open = open === i ? null : i;
  }

  function move(delta: number) {
    if (open === null) return;
    open = (open + delta + menus.length) % menus.length;
  }

  function position(i: number): { x: number; y: number } {
    const a = anchors[i]?.getBoundingClientRect();
    return { x: a ? a.left : 0, y: a ? a.bottom + 2 : 30 };
  }
</script>

<svelte:window
  onmousedown={(e) => {
    if (open !== null && !bar.contains(e.target as Node)) open = null;
  }}
  onblur={() => (open = null)}
/>

<div class="menubar" bind:this={bar}>
  <nav class="menus" aria-label={t("Main menu")}>
    {#each menus as menu, i (i)}
      <button
        bind:this={anchors[i]}
        class="menu-btn"
        class:open={open === i}
        aria-haspopup="menu"
        aria-expanded={open === i}
        onmousedown={(e) => {
          e.preventDefault();
          toggle(i);
        }}
        onmouseenter={() => open !== null && (open = i)}
        onkeydown={(e) => {
          if (e.key === "Enter" || e.key === " " || e.key === "ArrowDown") {
            e.preventDefault();
            open = i;
          }
        }}
      >
        {menu.label}
      </button>
    {/each}
  </nav>
  {#if open !== null}
    {#key open}
      {@const p = position(open)}
      <MenuList items={menus[open].items} x={p.x} y={p.y} onclose={() => (open = null)} onleft={() => move(-1)} onright={() => move(1)} />
    {/key}
  {/if}

  {#if ui.unlocked}
    <div class="quick">
      <button class="icon-btn" title={`${t("Password generator")} (${MOD}+G)`} onclick={A.generator}><Icon name="dice" size={17} /></button>
      <button class="icon-btn" title={t("Security report")} onclick={A.securityReport}><Icon name="shield" size={17} /></button>
      <button class="icon-btn" title={`${t("Settings")} (${MOD}+,)`} onclick={A.settings}><Icon name="settings" size={17} /></button>
      <button class="icon-btn" title={`${t("Lock")} (${MOD}+L)`} onclick={A.lock}><Icon name="lock" size={17} /></button>
    </div>
  {/if}
</div>

<style>
  .menubar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 36px;
    padding: 0 6px;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }

  .menus {
    display: flex;
    gap: 2px;
  }

  .menu-btn {
    height: 28px;
    padding: 0 10px;
    border: none;
    border-radius: 6px;
    background: none;
    color: var(--text);
    font-size: 13.5px;
    cursor: pointer;
  }

  .menu-btn:hover,
  .menu-btn.open {
    background: var(--hover);
  }

  .quick {
    display: flex;
    gap: 2px;
  }

  .quick .icon-btn {
    width: 30px;
    height: 30px;
  }
</style>
