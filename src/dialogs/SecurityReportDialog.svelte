<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { avatarColor, avatarLetter, strengthLabel, strengthVar } from "../lib/format";
  import { t, tn } from "../lib/i18n.svelte";
  import type { ReportItem, ReportView } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import ScoreRing from "../components/ScoreRing.svelte";

  let { close }: { close: () => void } = $props();

  type Tab = "weak" | "reused" | "old" | "without_2fa";
  let report = $state<ReportView | null>(null);
  let tab = $state<Tab>("weak");

  const tabs: { key: Tab; label: string; icon: string; empty: string }[] = $derived([
    { key: "weak", label: t("Weak"), icon: "alert", empty: t("No weak passwords. Nice work!") },
    { key: "reused", label: t("Reused"), icon: "repeat", empty: t("Every password is unique. Nice work!") },
    { key: "old", label: t("Old"), icon: "clock", empty: t("No old passwords.") },
    { key: "without_2fa", label: t("Without 2FA"), icon: "shield", empty: t("Every entry has a 2FA code.") },
  ]);

  onMount(async () => {
    try {
      report = await api.securityReport();
      tab = tabs.find((x) => report![x.key].length > 0)?.key ?? "weak";
    } catch (e) {
      ui.error(e);
      close();
    }
  });

  const items = $derived<ReportItem[]>(report ? report[tab] : []);

  function summary(r: ReportView): string {
    if (r.rated === 0) return t("Add some passwords to see how safe they are.");
    if (r.issue_count === 0) return tn("Your password looks good.", "All {n} passwords look good.", r.rated);
    const passwords = tn("{n} password", "{n} passwords", r.rated);
    return tn("{n} issue found in {passwords}.", "{n} issues found in {passwords}.", r.issue_count, { passwords });
  }

  function open(id: string) {
    ui.search = "";
    ui.filter = { kind: "all" };
    ui.selectedId = id;
    close();
  }
</script>

<Modal title={t("Security report")} width={680} onclose={close} closeOnBackdrop>
  {#if report}
    <div class="head">
      <ScoreRing score={report.overall} size={78} stroke={7} />
      <div>
        <h3>{t("Overall security")}</h3>
        <p class="muted">{summary(report)}</p>
        <p class="hint">
          {report.max_age_days
            ? t("Each password is scored from its strength, length, character variety and age (change recommended after {n} days). Reused passwords lose points.", { n: report.max_age_days })
            : t("Each password is scored from its strength, length and character variety. Reused passwords lose points.")}
        </p>
      </div>
    </div>

    <div class="tabs" role="tablist">
      {#each tabs as x (x.key)}
        <button role="tab" aria-selected={tab === x.key} class:active={tab === x.key} onclick={() => (tab = x.key)}>
          <Icon name={x.icon} size={15} />
          {x.label}
          <span class="count" class:zero={report[x.key].length === 0 || x.key === "without_2fa"}>{report[x.key].length}</span>
        </button>
      {/each}
    </div>

    <div class="list">
      {#if items.length === 0}
        <p class="empty muted"><Icon name="check" size={18} /> {tabs.find((x) => x.key === tab)?.empty}</p>
      {:else}
        {#each items as item (item.id)}
          <button class="item" onclick={() => open(item.id)}>
            <span class="avatar" style="background: {avatarColor(item.title)}">{avatarLetter(item.title)}</span>
            <span class="text">
              <span class="title">{item.title}</span>
              <span class="sub">{item.username || "-"}{item.detail ? ` · ${item.detail}` : ""}</span>
            </span>
            {#if tab !== "without_2fa"}
              <span class="label" style="color: {strengthVar(item.label)}">{strengthLabel(item.label)} · {item.score}</span>
            {/if}
            <Icon name="chevron-right" size={16} />
          </button>
        {/each}
      {/if}
    </div>
  {:else}
    <p class="muted loading">{t("Checking your passwords…")}</p>
  {/if}
  {#snippet footer()}
    <button class="btn primary" data-autofocus onclick={close}>{t("Close")}</button>
  {/snippet}
</Modal>

<style>
  .head {
    display: flex;
    gap: 18px;
    align-items: center;
    margin-bottom: 18px;
  }

  h3 {
    font-size: 16px;
    margin-bottom: 2px;
  }

  .hint {
    margin-top: 4px;
  }

  .tabs {
    display: flex;
    gap: 4px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 10px;
  }

  .tabs button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 12px;
    border: none;
    border-bottom: 2px solid transparent;
    margin-bottom: -1px;
    background: none;
    color: var(--muted);
    font-weight: 600;
    cursor: pointer;
  }

  .tabs button:hover {
    color: var(--text);
  }

  .tabs button.active {
    color: var(--accent);
    border-bottom-color: var(--accent);
  }

  .count {
    padding: 0 6px;
    border-radius: 9px;
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 11.5px;
  }

  .count.zero {
    background: var(--surface-alt);
    color: var(--faint);
  }

  .list {
    height: 300px;
    overflow-y: auto;
  }

  .empty {
    display: flex;
    align-items: center;
    gap: 8px;
    justify-content: center;
    padding: 60px 0;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 8px 10px;
    border: none;
    border-radius: var(--radius);
    background: none;
    color: var(--faint);
    text-align: left;
    cursor: pointer;
  }

  .item:hover {
    background: var(--hover);
  }

  .text {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }

  .title {
    color: var(--text);
    font-weight: 600;
  }

  .sub {
    color: var(--muted);
    font-size: 12.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .label {
    font-size: 12.5px;
    font-weight: 650;
    white-space: nowrap;
  }

  .loading {
    padding: 40px 0;
    text-align: center;
  }
</style>
