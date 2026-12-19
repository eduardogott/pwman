<script lang="ts">
  import { tick } from "svelte";
  import * as A from "../lib/actions";
  import { avatarColor, avatarLetter, MOD, relativeDate, strengthVar } from "../lib/format";
  import { t } from "../lib/i18n.svelte";
  import { contextMenu } from "../lib/menu.svelte";
  import { typeName, typePlural } from "../lib/templates";
  import type { EntrySummary } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import Icon from "./Icon.svelte";

  let listEl: HTMLDivElement;
  const entries = $derived(ui.visibleEntries);

  const heading = $derived.by(() => {
    const f = ui.filter;
    switch (f.kind) {
      case "all": return t("All items");
      case "favorites": return t("Favorites");
      case "totp": return t("2FA codes");
      case "weak": return t("Weak passwords");
      case "reused": return t("Reused passwords");
      case "old": return t("Old passwords");
      case "nofolder": return t("No folder");
      case "folder": return f.path.split("/").pop() ?? f.path;
      case "tag": return `#${f.name}`;
      case "type": return typePlural(ui.template(f.id));
      case "archived": return t("Archived");
    }
  });

  function subtitle(e: EntrySummary): string {
    if (e.archived) return t("Archived {when}", { when: relativeDate(e.archived_at) });
    const tpl = ui.template(e.template);
    return e.username || e.host || (ui.filter.kind === "folder" ? "" : e.folder) || (tpl.id ? typeName(tpl) : "");
  }

  function newMenu(e: MouseEvent) {
    contextMenu.showBelow(e.currentTarget as HTMLElement, [
      ...ui.templates.map((tpl) => ({
        label: typeName(tpl),
        icon: tpl.icon,
        shortcut: tpl.id === "" ? `${MOD}+N` : undefined,
        action: () => A.newEntry(tpl.id),
      })),
    ]);
  }

  function issue(e: EntrySummary): string | null {
    if (e.weak) return t("Weak password ({score}/100)", { score: e.score });
    if (e.reused) return t("Password used in more than one entry");
    if (e.old) return t("Old password - consider changing it");
    return null;
  }

  async function select(id: string) {
    ui.selectedId = id;
    await tick();
    listEl?.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "nearest" });
  }

  function onkeydown(e: KeyboardEvent) {
    if (!entries.length) return;
    const idx = entries.findIndex((x) => x.id === ui.selectedId);
    const page = Math.max(1, Math.floor((listEl?.clientHeight ?? 600) / 58) - 1);
    let next: number | null = null;
    if (e.key === "ArrowDown") next = idx < 0 ? 0 : Math.min(entries.length - 1, idx + 1);
    else if (e.key === "ArrowUp") next = idx < 0 ? 0 : Math.max(0, idx - 1);
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = entries.length - 1;
    else if (e.key === "PageDown") next = Math.min(entries.length - 1, Math.max(idx, 0) + page);
    else if (e.key === "PageUp") next = Math.max(0, idx - page);
    else if (e.key === "Enter" && idx >= 0) {
      e.preventDefault();
      void A.editEntry(entries[idx].id);
      return;
    }
    if (next !== null) {
      e.preventDefault();
      void select(entries[next].id);
    }
  }

  function rowMenu(e: MouseEvent, entry: EntrySummary) {
    ui.selectedId = entry.id;
    if (entry.archived) {
      contextMenu.show(e, [
        { label: t("Restore"), icon: "restore", shortcut: "Del", action: () => A.restoreEntry(entry.id) },
        { separator: true },
        { label: t("Copy password"), icon: "key", action: () => A.copyPassword(entry.id), disabled: !entry.has_password },
        { label: t("Copy username"), icon: "user", action: () => A.copyUsername(entry.id), disabled: !entry.username },
        { label: t("Edit"), icon: "edit", shortcut: "Enter", action: () => A.editEntry(entry.id) },
      ]);
      return;
    }
    contextMenu.show(e, [
      { label: t("Copy password"), icon: "key", shortcut: `${MOD}+C`, action: () => A.copyPassword(entry.id), disabled: !entry.has_password },
      { label: t("Copy username"), icon: "user", shortcut: `${MOD}+B`, action: () => A.copyUsername(entry.id), disabled: !entry.username },
      { label: t("Copy 2FA code"), icon: "shield", shortcut: `${MOD}+T`, action: () => A.copyTotp(entry.id), disabled: !entry.has_totp },
      { label: t("Open website"), icon: "external", shortcut: `${MOD}+U`, action: () => A.openWebsite(entry.id), disabled: !entry.url },
      { separator: true },
      { label: t("Edit"), icon: "edit", shortcut: "Enter", action: () => A.editEntry(entry.id) },
      { label: entry.favorite ? t("Remove from favorites") : t("Add to favorites"), icon: entry.favorite ? "star-filled" : "star", action: () => A.toggleFavorite(entry.id) },
      { label: t("Move to folder…"), icon: "move", action: () => A.moveEntries([entry.id]) },
      { label: t("Show password in large type"), icon: "type", action: () => A.largeType(entry.id), disabled: !entry.has_password },
      { separator: true },
      { label: t("Archive"), icon: "archive", shortcut: "Del", action: () => A.archiveEntry(entry.id) },
    ]);
  }
</script>

<section class="list-pane">
  <div class="search-row">
    <div class="search input">
      <Icon name="search" size={16} />
      <input
        id="search"
        bind:value={ui.search}
        placeholder={t("Search")}
        spellcheck="false"
        autocomplete="off"
        onkeydown={(e) => {
          if (e.key === "Escape" && ui.search) {
            e.preventDefault();
            ui.search = "";
          } else if (e.key === "ArrowDown" || e.key === "Enter") {
            e.preventDefault();
            if (entries.length) void select(ui.selectedId && entries.some((x) => x.id === ui.selectedId) ? ui.selectedId : entries[0].id);
            listEl?.focus();
          }
        }}
      />
      {#if ui.search}
        <button class="clear" title={t("Clear search (Esc)")} onclick={() => (ui.search = "")}><Icon name="x" size={14} /></button>
      {:else}
        <kbd class="hint-key">{MOD}+F</kbd>
      {/if}
    </div>
    <div class="new-group">
      <button class="btn primary new" title={`${t("New entry")} (${MOD}+N)`} onclick={() => A.newEntry()}><Icon name="plus" size={17} /> {t("New")}</button>
      <button class="btn primary new-more" title={t("New card, Wi-Fi network, note…")} aria-label={t("Choose the type of the new entry")} onclick={newMenu}>
        <Icon name="chevron-down" size={15} />
      </button>
    </div>
  </div>

  <div class="heading">
    <span class="heading-title">{heading}</span>
    <span class="heading-count">{entries.length}</span>
  </div>

  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="entries" role="listbox" aria-label={t("Entries")} tabindex="0" bind:this={listEl} {onkeydown}>
    {#each entries as e (e.id)}
      {@const problem = issue(e)}
      {@const tpl = ui.template(e.template)}
      <div
        class="entry-row"
        class:selected={ui.selectedId === e.id}
        data-id={e.id}
        role="option"
        aria-selected={ui.selectedId === e.id}
        tabindex="-1"
        draggable={!e.archived}
        onmousedown={() => (ui.selectedId = e.id)}
        ondblclick={() => A.editEntry(e.id)}
        oncontextmenu={(ev) => rowMenu(ev, e)}
        ondragstart={(ev) => {
          ev.dataTransfer?.setData("application/x-pwman-entry", e.id);
          if (ev.dataTransfer) ev.dataTransfer.effectAllowed = "move";
        }}
      >
        <span class="avatar" class:faded={e.archived} style="background: {avatarColor(e.title)}">
          {#if tpl.id}<Icon name={tpl.icon} size={18} stroke={1.9} />{:else}{avatarLetter(e.title)}{/if}
        </span>
        <span class="text">
          <span class="title">{e.title}</span>
          <span class="sub">{subtitle(e) || "\u00a0"}</span>
        </span>
        <span class="marks">
          {#if e.favorite}<span class="fav" title={t("Favorite")}><Icon name="star-filled" size={14} /></span>{/if}
          {#if e.has_totp}<span title={t("Has 2FA code")}><Icon name="shield" size={14} /></span>{/if}
          {#if problem}<span class="dot" style="background: {e.weak ? strengthVar(e.label) : 'var(--strength-fair)'}" title={problem}></span>{/if}
        </span>
      </div>
    {:else}
      <div class="empty">
        {#if ui.filter.kind === "archived" && !ui.search}
          <Icon name="archive" size={34} stroke={1.4} />
          <strong>{t("The archive is empty")}</strong>
          <p>
            {t("Nothing in PwMan is ever deleted. Archive entries you no longer use (select one and press Del) and they wait here, out of the way, until you restore them.")}
          </p>
        {:else if ui.view?.counts.all === 0}
          <Icon name="key" size={34} stroke={1.4} />
          <strong>{t("Your vault is empty")}</strong>
          <p>{t("Add your first password, or bring them over from your browser or another password manager.")}</p>
          <button class="btn primary" onclick={() => A.newEntry()}><Icon name="plus" size={16} /> {t("Add a password")}</button>
          <button class="btn" onclick={A.importCsv}><Icon name="import" size={16} /> {t("Import from CSV…")}</button>
        {:else if ui.search}
          <Icon name="search" size={30} stroke={1.4} />
          <strong>{t("No matches")}</strong>
          <p>{ui.filter.kind !== "all" ? t("Nothing matches “{search}” in {list}.", { search: ui.search, list: heading }) : t("Nothing matches “{search}”.", { search: ui.search })}</p>
          {#if ui.filter.kind !== "all"}<button class="btn" onclick={() => (ui.filter = { kind: "all" })}>{t("Search all items")}</button>{/if}
        {:else}
          <Icon name="check" size={30} stroke={1.4} />
          <strong>{t("Nothing here")}</strong>
          <p>
            {#if ui.filter.kind === "weak" || ui.filter.kind === "reused" || ui.filter.kind === "old"}{t("No problems in this list. Nice work!")}{:else if ui.filter.kind === "favorites"}{t("Mark entries with a star to see them here.")}{:else}{t("No entries yet.")}{/if}
          </p>
        {/if}
      </div>
    {/each}
  </div>
</section>

<style>
  .list-pane {
    display: flex;
    flex-direction: column;
    width: 330px;
    flex: none;
    border-right: 1px solid var(--border);
    background: var(--surface);
  }

  .search-row {
    display: flex;
    gap: 8px;
    padding: 12px 12px 8px;
  }

  .search {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 8px 0 10px;
    color: var(--faint);
  }

  .search input {
    flex: 1;
    min-width: 0;
    height: 34px;
    border: none;
    background: none;
    outline: none;
    color: var(--text);
  }

  .hint-key {
    font-size: 11px;
    color: var(--faint);
    white-space: nowrap;
  }

  .clear {
    display: flex;
    padding: 3px;
    border: none;
    border-radius: 50%;
    background: var(--surface-alt);
    color: var(--muted);
    cursor: pointer;
  }

  .new-group {
    display: flex;
    gap: 1px;
  }

  .new {
    height: 36px;
    padding: 0 10px 0 12px;
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
  }

  .new-more {
    height: 36px;
    padding: 0 7px;
    border-top-left-radius: 0;
    border-bottom-left-radius: 0;
  }

  .avatar.faded {
    opacity: 0.55;
    filter: grayscale(0.6);
  }

  .heading {
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 6px 16px 8px;
  }

  .heading-title {
    font-weight: 650;
    font-size: 15px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .heading-count {
    color: var(--faint);
    font-size: 13px;
  }

  .entries {
    flex: 1;
    overflow-y: auto;
    padding: 0 8px 10px;
  }

  .entries:focus-visible {
    outline: none;
  }

  .entry-row {
    display: flex;
    align-items: center;
    gap: 11px;
    height: 54px;
    padding: 0 10px;
    border-radius: 9px;
    cursor: default;
  }

  .entry-row:hover {
    background: var(--hover);
  }

  .entry-row.selected {
    background: var(--selection);
  }

  .entries:focus-visible .entry-row.selected {
    box-shadow: inset 0 0 0 2px color-mix(in srgb, var(--accent) 55%, transparent);
  }

  .text {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    line-height: 1.3;
  }

  .title {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sub {
    color: var(--muted);
    font-size: 12.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .marks {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--faint);
  }

  .fav {
    color: #e3a008;
    display: flex;
  }

  .marks span {
    display: flex;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 50px 24px;
    color: var(--faint);
    text-align: center;
  }

  .empty strong {
    color: var(--text);
    font-size: 15px;
  }

  .empty p {
    color: var(--muted);
    font-size: 13px;
    margin-bottom: 8px;
  }

  .empty .btn {
    width: 200px;
  }
</style>
