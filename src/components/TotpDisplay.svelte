<script lang="ts">
  import { onDestroy } from "svelte";
  import { api } from "../lib/api";
  import { copyTotp } from "../lib/actions";
  import { formatCode } from "../lib/format";
  import { t, tn } from "../lib/i18n.svelte";
  import type { TotpCode } from "../lib/types";
  import Icon from "./Icon.svelte";

  let { id }: { id: string } = $props();

  let code = $state<TotpCode | null>(null);
  let fetchedAt = 0;
  let now = $state(Date.now());
  let error = $state<string | null>(null);
  let loading = false;

  async function load() {
    if (loading) return;
    loading = true;
    try {
      code = await api.totpCode(id);
      fetchedAt = Date.now();
      error = null;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void id;
    code = null;
    void load();
  });

  const timer = setInterval(() => {
    now = Date.now();
    if (code && remaining <= 0) void load();
  }, 250);
  onDestroy(() => clearInterval(timer));

  const remaining = $derived(code ? Math.max(0, code.remaining - Math.floor((now - fetchedAt) / 1000)) : 0);
  const fraction = $derived(code ? remaining / code.period : 0);
  const R = 9;
  const C = 2 * Math.PI * R;
</script>

{#if error}
  <span class="error-text">{error}</span>
{:else if code}
  <div class="totp">
    <button class="code mono" class:ending={remaining <= 5} title={t("Click to copy")} onclick={() => copyTotp(id)}>
      {formatCode(code.code)}
    </button>
    <span class="timer" class:ending={remaining <= 5} title={tn("{n} second left", "{n} seconds left", remaining)}>
      <svg width="24" height="24" viewBox="0 0 24 24">
        <circle cx="12" cy="12" r={R} fill="none" stroke="var(--surface-alt)" stroke-width="3" />
        <circle
          cx="12"
          cy="12"
          r={R}
          fill="none"
          stroke="currentColor"
          stroke-width="3"
          stroke-dasharray={C}
          stroke-dashoffset={C * (1 - fraction)}
          transform="rotate(-90 12 12)"
          stroke-linecap="round"
        />
      </svg>
      <span>{remaining}s</span>
    </span>
    <button class="icon-btn" title={`${t("Copy 2FA code")} (Ctrl+T)`} onclick={() => copyTotp(id)}><Icon name="copy" size={17} /></button>
  </div>
{/if}

<style>
  .totp {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .code {
    padding: 0 4px;
    border: none;
    border-radius: 6px;
    background: none;
    color: var(--accent);
    font-size: 24px;
    font-weight: 600;
    letter-spacing: 0.06em;
    cursor: pointer;
  }

  .code:hover {
    background: var(--accent-soft);
  }

  .code.ending,
  .timer.ending {
    color: var(--danger);
  }

  .timer {
    display: flex;
    align-items: center;
    gap: 5px;
    color: var(--accent);
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
  }

  .timer span {
    min-width: 24px;
    color: var(--muted);
  }

  .timer circle {
    transition: stroke-dashoffset 0.25s linear;
  }

  .totp .icon-btn {
    margin-left: auto;
  }
</style>
