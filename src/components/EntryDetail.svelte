<script lang="ts">
  import { api } from "../lib/api";
  import * as A from "../lib/actions";
  import { avatarColor, avatarLetter, formatDate, MOD, plural } from "../lib/format";
  import { contextMenu } from "../lib/menu.svelte";
  import type { EntryDetail, SecretRef } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import ColoredText from "./ColoredText.svelte";
  import Icon from "./Icon.svelte";
  import StrengthBar from "./StrengthBar.svelte";
  import TotpDisplay from "./TotpDisplay.svelte";

  let { id }: { id: string } = $props();

  let detail = $state<EntryDetail | null>(null);
  let revealed = $state<Record<string, string>>({});
  let hideTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    const target = id;
    void ui.revision;
    let cancelled = false;
    api.entryDetail(target).then(
      (d) => {
        if (cancelled) return;
        if (detail?.id !== d.id) revealed = {};
        detail = d;
      },
      (e) => !cancelled && ui.error(e),
    );
    return () => {
      cancelled = true;
    };
  });

  // Hide revealed secrets when switching entries.
  $effect(() => {
    void id;
    revealed = {};
    clearTimeout(hideTimer);
  });

  function key(what: SecretRef): string {
    return what.kind === "field" || what.kind === "history" ? `${what.kind}:${what.index}` : what.kind;
  }

  async function toggleReveal(what: SecretRef) {
    const k = key(what);
    if (revealed[k] !== undefined) {
      const { [k]: _, ...rest } = revealed;
      revealed = rest;
      return;
    }
    try {
      revealed = { ...revealed, [k]: await api.reveal(id, what) };
      // Hide again after a minute.
      clearTimeout(hideTimer);
      hideTimer = setTimeout(() => (revealed = {}), 60_000);
    } catch (e) {
      ui.error(e);
    }
  }

  function moreMenu(e: MouseEvent) {
    if (!detail) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    contextMenu.show(new MouseEvent("contextmenu", { clientX: r.right - 220, clientY: r.bottom + 4 }), [
      { label: "Move to folder…", icon: "move", action: () => A.moveEntries([id]) },
      { label: "Show password in large type", icon: "type", shortcut: `${MOD}+Shift+P`, action: () => A.largeType(id), disabled: !detail.password_length },
      { label: "Password history…", icon: "history", action: () => A.showHistory(id) },
      { separator: true },
      { label: "Delete…", icon: "trash", danger: true, action: () => A.deleteEntry(id) },
    ]);
    e.stopPropagation();
  }

  const ageText = $derived.by(() => {
    const days = detail?.report?.age_days;
    if (days === null || days === undefined) return "";
    if (days < 1) return "today";
    if (days < 60) return `${plural(days, "day")} ago`;
    if (days < 730) return `${plural(Math.round(days / 30.4), "month")} ago`;
    return `${plural(Math.floor(days / 365), "year")} ago`;
  });

  const parts = $derived(
    detail?.report
      ? [
          { label: "Strength", value: detail.report.strength_score },
          { label: "Length", value: detail.report.length_score },
          { label: "Variety", value: detail.report.variety_score },
          ...(detail.report.age_score !== null ? [{ label: "Age", value: detail.report.age_score }] : []),
        ]
      : [],
  );
</script>

{#if detail}
  <article class="detail">
    <header>
      <span class="avatar big" style="background: {avatarColor(detail.title)}">{avatarLetter(detail.title)}</span>
      <div class="head-text">
        <h1 class="selectable">{detail.title}</h1>
        <div class="crumbs">
          {#if detail.folder}
            <button class="crumb" onclick={() => (ui.filter = { kind: "folder", path: detail!.folder })}>
              <Icon name="folder" size={14} /> {detail.folder.replaceAll("/", " / ")}
            </button>
          {/if}
          {#each detail.tags as tag (tag)}
            <button class="chip" onclick={() => (ui.filter = { kind: "tag", name: tag })}><Icon name="tag" size={12} /> {tag}</button>
          {/each}
        </div>
      </div>
      <div class="head-actions">
        <button class="icon-btn lg" class:fav={detail.favorite} title={detail.favorite ? "Remove from favorites" : "Add to favorites"} onclick={() => A.toggleFavorite(id)}>
          <Icon name={detail.favorite ? "star-filled" : "star"} size={19} />
        </button>
        <button class="btn" onclick={() => A.editEntry(id)}><Icon name="edit" size={16} /> Edit</button>
        <button class="icon-btn lg" title="More" onclick={moreMenu}><Icon name="more" size={19} /></button>
      </div>
    </header>

    <div class="card fields">
      {#if detail.username}
        <div class="field">
          <span class="name">Username</span>
          <span class="value selectable">{detail.username}</span>
          <span class="actions">
            <button class="icon-btn" title="Copy username ({MOD}+B)" onclick={() => A.copySecret({ kind: "username" }, id)}><Icon name="copy" size={17} /></button>
          </span>
        </div>
      {/if}

      {#if detail.password_length > 0}
        <div class="field">
          <span class="name">Password</span>
          <span class="value password selectable">
            {#if revealed.password !== undefined}<ColoredText text={revealed.password} />{:else}<span class="dots">{"•".repeat(Math.min(detail.password_length, 18))}</span>{/if}
          </span>
          <span class="actions">
            <button class="icon-btn" title={revealed.password !== undefined ? "Hide" : "Show"} onclick={() => toggleReveal({ kind: "password" })}>
              <Icon name={revealed.password !== undefined ? "eye-off" : "eye"} size={17} />
            </button>
            <button class="icon-btn" title="Show in large type ({MOD}+Shift+P)" onclick={() => A.largeType(id)}><Icon name="type" size={17} /></button>
            <button class="icon-btn" title="Copy password ({MOD}+C)" onclick={() => A.copySecret({ kind: "password" }, id)}><Icon name="copy" size={17} /></button>
          </span>
        </div>
        {#if detail.report}
          <div class="field rating">
            <span class="name">Security</span>
            <div class="value rating-body">
              <StrengthBar score={detail.report.score} label={detail.report.label} />
              <div class="parts">
                {#each parts as p (p.label)}
                  <span class="part" title="{p.label}: {p.value}/100">
                    <span class="part-label">{p.label}</span>
                    <span class="part-bar"><span style="width: {p.value}%"></span></span>
                  </span>
                {/each}
              </div>
              <ul class="notes">
                {#if detail.report.reused_count > 0}
                  <li class="warn">Also used by {detail.report.reused_count === 1 ? "another entry" : `${detail.report.reused_count} other entries`} - use a unique password for every site.</li>
                {/if}
                {#each detail.report.feedback.slice(0, 2) as f (f)}<li>{f}</li>{/each}
                <li class="muted">Would take {detail.report.crack_time} to crack{ageText ? ` · changed ${ageText}` : ""}</li>
              </ul>
            </div>
          </div>
        {/if}
      {/if}

      {#if detail.totp}
        <div class="field">
          <span class="name">2FA code</span>
          <div class="value"><TotpDisplay {id} /></div>
        </div>
      {/if}

      {#if detail.url}
        <div class="field">
          <span class="name">Website</span>
          <button class="value link selectable" title="Open {detail.url}" onclick={() => A.openWebsite(id)}>{detail.url}</button>
          <span class="actions">
            <button class="icon-btn" title="Open website ({MOD}+U)" onclick={() => A.openWebsite(id)}><Icon name="external" size={17} /></button>
            <button class="icon-btn" title="Copy address" onclick={() => A.copySecret({ kind: "url" }, id)}><Icon name="copy" size={17} /></button>
          </span>
        </div>
      {/if}

      {#each detail.fields as f (f.index)}
        {@const k = `field:${f.index}`}
        <div class="field">
          <span class="name" title={f.name}>{f.name}</span>
          <span class="value selectable" class:mono={f.hidden && revealed[k] !== undefined}>
            {#if !f.hidden}{f.value}{:else if revealed[k] !== undefined}{revealed[k]}{:else}<span class="dots">{"•".repeat(Math.min(f.length, 18))}</span>{/if}
          </span>
          <span class="actions">
            {#if f.hidden}
              <button class="icon-btn" title={revealed[k] !== undefined ? "Hide" : "Show"} onclick={() => toggleReveal({ kind: "field", index: f.index })}>
                <Icon name={revealed[k] !== undefined ? "eye-off" : "eye"} size={17} />
              </button>
            {/if}
            <button class="icon-btn" title="Copy" onclick={() => A.copySecret({ kind: "field", index: f.index }, id)}><Icon name="copy" size={17} /></button>
          </span>
        </div>
      {/each}

      {#if !detail.username && !detail.password_length && !detail.totp && !detail.url && !detail.fields.length}
        <p class="nothing muted">This entry has no login details yet. <button class="btn link" onclick={() => A.editEntry(id)}>Add some</button></p>
      {/if}
    </div>

    {#if detail.notes}
      <div class="card notes-card">
        <span class="name">Notes</span>
        <p class="notes-text selectable">{detail.notes}</p>
      </div>
    {/if}

    <footer class="meta">
      <span>Created {formatDate(detail.created_at)}</span>
      <span>Modified {formatDate(detail.updated_at)}</span>
      {#if detail.password_length}<span>Password changed {formatDate(detail.password_changed_at)}</span>{/if}
      {#if detail.history_count}
        <button class="btn link" onclick={() => A.showHistory(id)}><Icon name="history" size={14} /> {plural(detail.history_count, "older password")}</button>
      {/if}
    </footer>
  </article>
{/if}

<style>
  .detail {
    max-width: 760px;
    margin: 0 auto;
    padding: 26px 30px 30px;
  }

  header {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-bottom: 22px;
  }

  .avatar.big {
    width: 56px;
    height: 56px;
    border-radius: 14px;
    font-size: 24px;
  }

  .head-text {
    flex: 1;
    min-width: 0;
  }

  h1 {
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.01em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .crumbs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
  }

  .crumb {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 4px;
    border: none;
    border-radius: 5px;
    background: none;
    color: var(--muted);
    font-size: 13px;
    cursor: pointer;
  }

  .crumb:hover {
    background: var(--hover);
    color: var(--text);
  }

  .chip {
    height: 22px;
    padding: 0 8px;
    font-size: 12px;
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .icon-btn.fav {
    color: #e3a008;
  }

  .fields {
    padding: 4px 0;
  }

  .field {
    display: grid;
    grid-template-columns: 120px 1fr auto;
    align-items: center;
    gap: 12px;
    min-height: 56px;
    padding: 8px 12px 8px 20px;
  }

  .field + .field {
    border-top: 1px solid var(--border);
  }

  .name {
    color: var(--muted);
    font-size: 13px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .value {
    min-width: 0;
    font-size: 14.5px;
    overflow-wrap: anywhere;
  }

  .password {
    font-size: 15.5px;
  }

  .dots {
    letter-spacing: 0.12em;
    color: var(--muted);
  }

  .actions {
    display: flex;
    gap: 2px;
  }

  .link {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    text-align: left;
    cursor: pointer;
  }

  .link:hover {
    text-decoration: underline;
  }

  .rating {
    align-items: start;
    padding-top: 14px;
    padding-bottom: 14px;
  }

  .rating .name {
    padding-top: 0;
  }

  .rating-body {
    grid-column: 2 / 4;
    padding-right: 8px;
  }

  .parts {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 14px;
    margin-top: 12px;
  }

  .part {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .part-label {
    color: var(--muted);
    font-size: 12px;
  }

  .part-bar {
    height: 4px;
    border-radius: 2px;
    background: var(--surface-alt);
    overflow: hidden;
  }

  .part-bar span {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--accent);
    opacity: 0.75;
  }

  .notes {
    margin: 10px 0 0;
    padding-left: 18px;
    font-size: 13px;
  }

  .notes li + li {
    margin-top: 2px;
  }

  .warn {
    color: var(--danger);
  }

  .nothing {
    padding: 18px 20px;
  }

  .notes-card {
    margin-top: 14px;
    padding: 14px 20px 16px;
  }

  .notes-text {
    margin-top: 6px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.55;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 18px;
    margin-top: 16px;
    padding: 0 4px;
    color: var(--faint);
    font-size: 12.5px;
  }

  .meta .btn.link {
    font-size: 12.5px;
    gap: 4px;
  }
</style>
