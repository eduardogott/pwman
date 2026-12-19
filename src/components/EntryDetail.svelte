<script lang="ts">
  import { api } from "../lib/api";
  import * as A from "../lib/actions";
  import { avatarColor, avatarLetter, formatDate, formatDateTime, MOD } from "../lib/format";
  import { t, tData, tn } from "../lib/i18n.svelte";
  import { contextMenu } from "../lib/menu.svelte";
  import type { EntryDetail, FieldKind, SecretRef } from "../lib/types";
  import { typeName } from "../lib/templates";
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

  const template = $derived(ui.template(detail?.template));
  const archived = $derived(!!detail?.archived_at);

  function fieldKind(name: string): FieldKind {
    const lower = name.trim().toLowerCase();
    return template.fields.find((f) => f.name.toLowerCase() === lower)?.kind ?? "text";
  }

  /** Card numbers in groups of four: 4111 1111 1111 1111. */
  function display(value: string, kind: FieldKind): string {
    if (kind === "card-number" && /^[\d ]+$/.test(value)) return value.replace(/\s+/g, "").replace(/(\d{4})(?=\d)/g, "$1 ");
    return value;
  }

  function moreMenu(e: MouseEvent) {
    if (!detail) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    contextMenu.show(new MouseEvent("contextmenu", { clientX: r.right - 220, clientY: r.bottom + 4 }), [
      { label: t("Move to folder…"), icon: "move", action: () => A.moveEntries([id]), disabled: archived },
      { label: t("Show password in large type"), icon: "type", shortcut: `${MOD}+Shift+P`, action: () => A.largeType(id), disabled: !detail.password_length },
      ...(detail.template === "wifi" ? [{ label: t("Show QR code to join…"), icon: "qr", action: () => A.wifiQr(id) }] : []),
      { label: t("Password history…"), icon: "history", action: () => A.showHistory(id) },
      { separator: true },
      archived
        ? { label: t("Restore from archive"), icon: "restore", shortcut: "Del", action: () => A.restoreEntry(id) }
        : { label: t("Archive"), icon: "archive", shortcut: "Del", action: () => A.archiveEntry(id) },
    ]);
    e.stopPropagation();
  }

  const ageText = $derived.by(() => {
    const days = detail?.report?.age_days;
    if (days === null || days === undefined) return "";
    if (days < 1) return t("today");
    if (days < 60) return tn("{n} day ago", "{n} days ago", days);
    if (days < 730) return tn("{n} month ago", "{n} months ago", Math.round(days / 30.4));
    return tn("{n} year ago", "{n} years ago", Math.floor(days / 365));
  });

  const parts = $derived(
    detail?.report
      ? [
          { label: t("Strength"), value: detail.report.strength_score },
          { label: t("Length"), value: detail.report.length_score },
          { label: t("Variety"), value: detail.report.variety_score },
          ...(detail.report.age_score !== null ? [{ label: t("Age"), value: detail.report.age_score }] : []),
        ]
      : [],
  );
</script>

{#if detail}
  <article class="detail">
    {#if archived}
      <div class="archived-banner" role="status">
        <Icon name="archive" size={18} />
        <span>
          <strong>{t("Archived {when}.", { when: formatDateTime(detail.archived_at) })}</strong>
          {t("It's kept, but hidden everywhere else and left out of the security report.")}
        </span>
        <button class="btn" onclick={() => A.restoreEntry(id)}><Icon name="restore" size={16} /> {t("Restore")}</button>
      </div>
    {/if}
    <header>
      <span class="avatar big" class:faded={archived} style="background: {avatarColor(detail.title)}">
        {#if template.id}<Icon name={template.icon} size={28} stroke={1.8} />{:else}{avatarLetter(detail.title)}{/if}
      </span>
      <div class="head-text">
        <h1 class="selectable">{detail.title}</h1>
        <div class="crumbs">
          {#if template.id}
            <button class="crumb" onclick={() => (ui.filter = { kind: "type", id: template.id })}>
              <Icon name={template.icon} size={14} /> {typeName(template)}
            </button>
          {/if}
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
        <button class="icon-btn lg" class:fav={detail.favorite} title={detail.favorite ? t("Remove from favorites") : t("Add to favorites")} onclick={() => A.toggleFavorite(id)}>
          <Icon name={detail.favorite ? "star-filled" : "star"} size={19} />
        </button>
        <button class="btn" onclick={() => A.editEntry(id)}><Icon name="edit" size={16} /> {t("Edit")}</button>
        <button class="icon-btn lg" title={t("More")} onclick={moreMenu}><Icon name="more" size={19} /></button>
      </div>
    </header>

    {#if detail.username || detail.password_length || detail.totp || detail.url || detail.fields.length || !detail.notes || (template.id === "wifi" && !archived)}
    <div class="card fields">
      {#if detail.username}
        <div class="field">
          <span class="name" title={tData(template.username ?? "Username")}>{tData(template.username ?? "Username")}</span>
          <span class="value selectable">{detail.username}</span>
          <span class="actions">
            <button class="icon-btn" title={`${t("Copy username")} (${MOD}+B)`} onclick={() => A.copySecret({ kind: "username" }, id)}><Icon name="copy" size={17} /></button>
          </span>
        </div>
      {/if}

      {#if detail.password_length > 0}
        <div class="field">
          <span class="name" title={tData(template.password ?? "Password")}>{tData(template.password ?? "Password")}</span>
          <span class="value password selectable">
            {#if revealed.password !== undefined}<ColoredText text={revealed.password} />{:else}<span class="dots">{"•".repeat(Math.min(detail.password_length, 18))}</span>{/if}
          </span>
          <span class="actions">
            <button class="icon-btn" title={revealed.password !== undefined ? t("Hide") : t("Show")} onclick={() => toggleReveal({ kind: "password" })}>
              <Icon name={revealed.password !== undefined ? "eye-off" : "eye"} size={17} />
            </button>
            <button class="icon-btn" title={`${t("Show in large type")} (${MOD}+Shift+P)`} onclick={() => A.largeType(id)}><Icon name="type" size={17} /></button>
            <button class="icon-btn" title={`${t("Copy password")} (${MOD}+C)`} onclick={() => A.copySecret({ kind: "password" }, id)}><Icon name="copy" size={17} /></button>
          </span>
        </div>
        {#if detail.report}
          <div class="field rating">
            <span class="name">{t("Rating")}</span>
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
                  <li class="warn">{tn("Also used by another entry - use a unique password for every site.", "Also used by {n} other entries - use a unique password for every site.", detail.report.reused_count)}</li>
                {/if}
                {#each detail.report.feedback.slice(0, 2) as f (f)}<li>{f}</li>{/each}
                <li class="muted">{t("Would take {time} to crack", { time: detail.report.crack_time })}{ageText ? ` · ${t("changed {when}", { when: ageText })}` : ""}</li>
              </ul>
            </div>
          </div>
        {/if}
      {/if}

      {#if detail.totp}
        <div class="field">
          <span class="name">{t("2FA code")}</span>
          <div class="value"><TotpDisplay {id} /></div>
        </div>
      {/if}

      {#if detail.url}
        <div class="field">
          <span class="name" title={tData(template.url ?? "Website")}>{tData(template.url ?? "Website")}</span>
          <button class="value link selectable" title={t("Open {url}", { url: detail.url })} onclick={() => A.openWebsite(id)}>{detail.url}</button>
          <span class="actions">
            <button class="icon-btn" title={`${t("Open website")} (${MOD}+U)`} onclick={() => A.openWebsite(id)}><Icon name="external" size={17} /></button>
            <button class="icon-btn" title={t("Copy address")} onclick={() => A.copySecret({ kind: "url" }, id)}><Icon name="copy" size={17} /></button>
          </span>
        </div>
      {/if}

      {#each detail.fields as f (f.index)}
        {@const k = `field:${f.index}`}
        {@const kind = fieldKind(f.name)}
        {@const shown = f.hidden ? revealed[k] : (f.value ?? "")}
        <div class="field" class:tall={shown !== undefined && shown.includes("\n")}>
          <span class="name" title={tData(f.name)}>{tData(f.name)}</span>
          <span class="value selectable" class:mono={(f.hidden && shown !== undefined) || kind === "card-number"} class:multi={shown?.includes("\n")}>
            {#if shown !== undefined}{display(shown, kind)}{:else}<span class="dots">{"•".repeat(Math.min(f.length, 18))}</span>{/if}
          </span>
          <span class="actions">
            {#if f.hidden}
              <button class="icon-btn" title={revealed[k] !== undefined ? t("Hide") : t("Show")} onclick={() => toggleReveal({ kind: "field", index: f.index })}>
                <Icon name={revealed[k] !== undefined ? "eye-off" : "eye"} size={17} />
              </button>
              <button class="icon-btn" title={t("Show in large type")} onclick={() => A.largeTypeField(id, f.index, tData(f.name))}><Icon name="type" size={17} /></button>
            {/if}
            <button class="icon-btn" title={t("Copy {name}", { name: tData(f.name) })} onclick={() => A.copySecret({ kind: "field", index: f.index }, id)}><Icon name="copy" size={17} /></button>
          </span>
        </div>
      {/each}

      {#if template.id === "wifi" && !archived}
        <div class="field">
          <span class="name">{t("Share")}</span>
          <span class="value muted small">{t("Let a phone join by scanning a code.")}</span>
          <span class="actions">
            <button class="btn" onclick={() => A.wifiQr(id)}><Icon name="qr" size={16} /> {t("Show QR code")}</button>
          </span>
        </div>
      {/if}

      {#if !detail.username && !detail.password_length && !detail.totp && !detail.url && !detail.fields.length && !detail.notes}
        <p class="nothing muted">{t("This entry has no details yet.")} <button class="btn link" onclick={() => A.editEntry(id)}>{t("Add some")}</button></p>
      {/if}
    </div>
    {/if}

    {#if detail.notes}
      <div class="card notes-card">
        <span class="name">{tData(template.notes)}</span>
        <p class="notes-text selectable">{detail.notes}</p>
      </div>
    {/if}

    <footer class="meta">
      <span>{t("Created {date}", { date: formatDate(detail.created_at) })}</span>
      <span>{t("Modified {date}", { date: formatDate(detail.updated_at) })}</span>
      {#if detail.password_length}<span>{t("Password changed {date}", { date: formatDate(detail.password_changed_at) })}</span>{/if}
      {#if detail.history_count}
        <button class="btn link" onclick={() => A.showHistory(id)}><Icon name="history" size={14} /> {tn("{n} older password", "{n} older passwords", detail.history_count)}</button>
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

  .archived-banner {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 18px;
    padding: 10px 12px 10px 16px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface-alt);
    color: var(--muted);
    font-size: 13px;
  }

  .archived-banner strong {
    color: var(--text);
    font-weight: 600;
  }

  .archived-banner span {
    flex: 1;
  }

  .avatar.faded {
    opacity: 0.55;
    filter: grayscale(0.6);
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
    grid-template-columns: 136px 1fr auto;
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
    line-height: 1.3;
    overflow-wrap: anywhere;
  }

  .value {
    min-width: 0;
    font-size: 14.5px;
    overflow-wrap: anywhere;
  }

  .password {
    font-size: 15.5px;
  }

  .value.multi {
    white-space: pre-wrap;
    max-height: 240px;
    overflow-y: auto;
    font-size: 13px;
    line-height: 1.45;
  }

  .field.tall {
    align-items: start;
    padding-top: 14px;
    padding-bottom: 14px;
  }

  .small {
    font-size: 13px;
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

  .fields + .notes-card {
    margin-top: 14px;
  }

  .notes-card {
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
