<script lang="ts">
  import * as A from "../lib/actions";
  import { t, tn } from "../lib/i18n.svelte";
  import { contextMenu } from "../lib/menu.svelte";
  import { typePlural } from "../lib/templates";
  import type { FolderInfo } from "../lib/types";
  import { ui, type Filter } from "../lib/ui.svelte";
  import Icon from "./Icon.svelte";
  import Logo from "./Logo.svelte";
  import ScoreRing from "./ScoreRing.svelte";

  const view = $derived(ui.view!);
  let dropTarget = $state<string | null>(null);

  function same(a: Filter, b: Filter): boolean {
    if (a.kind !== b.kind) return false;
    if (a.kind === "folder" && b.kind === "folder") return a.path === b.path;
    if (a.kind === "tag" && b.kind === "tag") return a.name === b.name;
    if (a.kind === "type" && b.kind === "type") return a.id === b.id;
    return true;
  }

  function select(f: Filter) {
    ui.filter = f;
  }

  /** Folders whose ancestors are all expanded. */
  const visibleFolders = $derived(
    view.folders.filter((f) => {
      const parts = f.path.split("/");
      for (let i = 1; i < parts.length; i++) {
        if (ui.collapsed[parts.slice(0, i).join("/")]) return false;
      }
      return true;
    }),
  );

  function folderMenu(e: MouseEvent, f: FolderInfo) {
    contextMenu.show(e, [
      { label: t("New subfolder…"), icon: "folder-plus", action: () => A.newFolder(f.path) },
      { label: t("Rename…"), icon: "edit", action: () => A.renameFolder(f.path) },
      { separator: true },
      { label: t("Delete folder…"), icon: "trash", danger: true, action: () => A.deleteFolder(f.path) },
    ]);
  }

  function tagMenu(e: MouseEvent, tag: string) {
    contextMenu.show(e, [
      { label: t("Rename tag…"), icon: "edit", action: () => A.renameTag(tag) },
      { label: t("Remove tag from all entries…"), icon: "trash", danger: true, action: () => A.deleteTag(tag) },
    ]);
  }

  function dragOver(e: DragEvent, key: string) {
    if (!e.dataTransfer?.types.includes("application/x-pwman-entry")) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    dropTarget = key;
  }

  function dropOnArchive(e: DragEvent) {
    const id = e.dataTransfer?.getData("application/x-pwman-entry");
    dropTarget = null;
    if (!id) return;
    e.preventDefault();
    if (!ui.view?.entries.find((x) => x.id === id)?.archived) void A.archiveEntry(id);
  }

  function drop(e: DragEvent, folder: string) {
    const id = e.dataTransfer?.getData("application/x-pwman-entry");
    dropTarget = null;
    if (!id) return;
    e.preventDefault();
    const entry = ui.view?.entries.find((x) => x.id === id);
    if (entry && entry.folder !== folder) void A.moveTo([id], folder);
  }

  const categories = $derived([
    { f: { kind: "all" } as Filter, label: t("All items"), icon: "list", count: view.counts.all },
    { f: { kind: "favorites" } as Filter, label: t("Favorites"), icon: "star", count: view.counts.favorites },
    { f: { kind: "totp" } as Filter, label: t("2FA codes"), icon: "shield", count: view.counts.totp },
  ]);

  /** Entry types in use. Shown only once something other than logins exists. */
  const types = $derived.by(() => {
    const used = ui.templates
      .map((tpl) => ({ tpl, count: view.counts.types[tpl.id] ?? 0 }))
      .filter((x) => x.count > 0);
    return used.some((x) => x.tpl.id !== "") ? used : [];
  });

  const security = $derived([
    { f: { kind: "weak" } as Filter, label: t("Weak passwords"), icon: "alert", count: view.counts.weak },
    { f: { kind: "reused" } as Filter, label: t("Reused passwords"), icon: "repeat", count: view.counts.reused },
    { f: { kind: "old" } as Filter, label: t("Old passwords"), icon: "clock", count: view.counts.old },
  ]);
</script>

<aside class="sidebar">
  <div class="brand">
    <Logo size={28} />
    <div class="brand-text">
      <strong title={view.path}>{view.name}</strong>
      <span>{tn("{n} entry", "{n} entries", view.counts.all)}</span>
    </div>
  </div>

  <nav class="scroll">
    {#each categories as c (c.icon)}
      <button class="item" class:active={same(ui.filter, c.f)} onclick={() => select(c.f)}>
        <Icon name={c.icon} size={17} /><span class="label">{c.label}</span><span class="count">{c.count}</span>
      </button>
    {/each}

    {#if types.length}
      <h4>{t("Types")}</h4>
      {#each types as { tpl, count } (tpl.id)}
        {@const f = { kind: "type", id: tpl.id } as Filter}
        <button class="item" class:active={same(ui.filter, f)} onclick={() => select(f)}>
          <Icon name={tpl.icon} size={17} /><span class="label">{typePlural(tpl)}</span>
          <span class="count">{count}</span>
        </button>
      {/each}
    {/if}

    <h4>{t("Security")}</h4>
    {#each security as c (c.icon)}
      <button class="item" class:active={same(ui.filter, c.f)} class:zero={c.count === 0} onclick={() => select(c.f)}>
        <Icon name={c.icon} size={17} /><span class="label">{c.label}</span>
        <span class="count" class:issue={c.count > 0}>{c.count}</span>
      </button>
    {/each}

    <h4>
      {t("Folders")}
      <button class="icon-btn mini" title={t("New folder")} onclick={() => A.newFolder("")}><Icon name="plus" size={15} /></button>
    </h4>
    {#if view.folders.length === 0}
      <p class="empty">{t("Organize entries into folders. Right-click a folder to rename it.")}</p>
    {:else}
      {#each visibleFolders as f (f.path)}
        <div
          class="item folder"
          class:active={ui.filter.kind === "folder" && ui.filter.path === f.path}
          class:drop={dropTarget === f.path}
          style="padding-left: {8 + f.depth * 16}px"
          role="treeitem"
          aria-selected={ui.filter.kind === "folder" && ui.filter.path === f.path}
          aria-expanded={f.has_children ? !ui.collapsed[f.path] : undefined}
          tabindex="0"
          onclick={() => select({ kind: "folder", path: f.path })}
          onkeydown={(e) => e.key === "Enter" && select({ kind: "folder", path: f.path })}
          oncontextmenu={(e) => folderMenu(e, f)}
          ondragover={(e) => dragOver(e, f.path)}
          ondragleave={() => dropTarget === f.path && (dropTarget = null)}
          ondrop={(e) => drop(e, f.path)}
        >
          {#if f.has_children}
            <button
              class="twisty"
              tabindex="-1"
              aria-label={ui.collapsed[f.path] ? t("Expand") : t("Collapse")}
              onclick={(e) => {
                e.stopPropagation();
                ui.collapsed[f.path] = !ui.collapsed[f.path];
              }}
            >
              <Icon name={ui.collapsed[f.path] ? "chevron-right" : "chevron-down"} size={14} />
            </button>
          {:else}
            <span class="twisty"></span>
          {/if}
          <Icon name="folder" size={17} /><span class="label" title={f.path}>{f.name}</span><span class="count">{f.count}</span>
        </div>
      {/each}
      <button
        class="item"
        class:active={ui.filter.kind === "nofolder"}
        class:drop={dropTarget === ""}
        onclick={() => select({ kind: "nofolder" })}
        ondragover={(e) => dragOver(e, "")}
        ondragleave={() => dropTarget === "" && (dropTarget = null)}
        ondrop={(e) => drop(e, "")}
      >
        <Icon name="inbox" size={17} /><span class="label">{t("No folder")}</span><span class="count">{view.counts.no_folder}</span>
      </button>
    {/if}

    {#if view.tags.length}
      <h4>{t("Tags")}</h4>
      {#each view.tags as tag (tag.name)}
        <button
          class="item"
          class:active={ui.filter.kind === "tag" && ui.filter.name === tag.name}
          onclick={() => select({ kind: "tag", name: tag.name })}
          oncontextmenu={(e) => tagMenu(e, tag.name)}
        >
          <Icon name="tag" size={17} /><span class="label">{tag.name}</span><span class="count">{tag.count}</span>
        </button>
      {/each}
    {/if}

    <div class="spacer"></div>
    <button
      class="item archive"
      class:active={ui.filter.kind === "archived"}
      class:drop={dropTarget === "\u0000archive"}
      title={t("Archived entries are kept forever and can be restored at any time")}
      onclick={() => select({ kind: "archived" })}
      ondragover={(e) => dragOver(e, "\u0000archive")}
      ondragleave={() => dropTarget === "\u0000archive" && (dropTarget = null)}
      ondrop={dropOnArchive}
    >
      <Icon name="archive" size={17} /><span class="label">{t("Archived")}</span><span class="count">{view.counts.archived}</span>
    </button>
  </nav>

  <button class="score" onclick={A.securityReport} title={t("Open the security report")}>
    <ScoreRing score={view.overall} size={40} stroke={4} />
    <span class="score-text">
      <strong>{t("Security score")}</strong>
      <span>{view.counts.weak + view.counts.reused + view.counts.old === 0 ? t("No issues found") : t("See what to improve")}</span>
    </span>
    <Icon name="chevron-right" size={16} />
  </button>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    width: 236px;
    flex: none;
    border-right: 1px solid var(--border);
    background: var(--surface-alt);
    background: color-mix(in srgb, var(--surface-alt) 60%, var(--bg));
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 14px 10px;
  }

  .brand-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.25;
  }

  .brand-text strong {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .brand-text span {
    color: var(--muted);
    font-size: 12px;
  }

  .scroll {
    display: flex;
    flex: 1;
    flex-direction: column;
    overflow-y: auto;
    padding: 4px 8px 8px;
  }

  .scroll > :global(*) {
    flex: none;
  }

  .scroll > .spacer {
    flex: 1;
    min-height: 12px;
  }

  h4 {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 28px;
    margin: 14px 0 2px;
    padding: 0 8px 0 10px;
    color: var(--faint);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.07em;
    text-transform: uppercase;
  }

  .mini {
    width: 24px;
    height: 24px;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    height: 32px;
    padding: 0 10px;
    border: none;
    border-radius: 7px;
    background: none;
    color: var(--text);
    font-size: 13.5px;
    text-align: left;
    cursor: pointer;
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

  .item.active > :global(svg) {
    color: var(--accent);
  }

  .item.drop {
    outline: 2px dashed var(--accent);
    outline-offset: -2px;
    background: var(--accent-soft);
  }

  .item.zero {
    color: var(--muted);
  }

  .folder {
    gap: 6px;
  }

  .twisty {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    flex: none;
    padding: 0;
    border: none;
    border-radius: 4px;
    background: none;
    cursor: pointer;
  }

  .twisty:hover {
    background: var(--border);
  }

  .label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .count {
    color: var(--faint);
    font-size: 12px;
    font-weight: 500;
  }

  .count.issue {
    padding: 0 6px;
    border-radius: 9px;
    background: var(--danger-soft);
    color: var(--danger);
    font-weight: 600;
  }

  .empty {
    padding: 2px 10px;
    color: var(--faint);
    font-size: 12.5px;
  }

  .score {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 8px;
    padding: 10px 10px 10px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: var(--faint);
    text-align: left;
    cursor: pointer;
  }

  .score:hover {
    border-color: var(--border-strong);
  }

  .score :global(.ring span) {
    color: var(--text);
  }

  .score-text {
    display: flex;
    flex-direction: column;
    flex: 1;
    line-height: 1.3;
  }

  .score-text strong {
    color: var(--text);
    font-size: 13px;
  }

  .score-text span {
    color: var(--muted);
    font-size: 12px;
  }
</style>
