<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { t } from "../lib/i18n.svelte";
  import Icon from "./Icon.svelte";

  let {
    title,
    width = 460,
    onclose,
    children,
    footer,
    busy = false,
    closeOnBackdrop = false,
  }: {
    title: string;
    width?: number;
    onclose: () => void;
    children: Snippet;
    footer?: Snippet;
    busy?: boolean;
    closeOnBackdrop?: boolean;
  } = $props();

  let panel: HTMLDivElement;
  const titleId = `dlg-${Math.random().toString(36).slice(2)}`;

  const FOCUSABLE = 'input:not([disabled]):not([type="hidden"]), textarea:not([disabled]), select:not([disabled]), button:not([disabled]), [tabindex]:not([tabindex="-1"])';

  onMount(() => {
    const previous = document.activeElement as HTMLElement | null;
    const target =
      panel.querySelector<HTMLElement>("[data-autofocus]") ??
      panel.querySelector<HTMLElement>('input:not([type="checkbox"]):not([disabled]), textarea') ??
      panel.querySelector<HTMLElement>(".modal-footer .primary") ??
      panel;
    target.focus();
    return () => previous?.focus?.();
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      if (!busy) onclose();
      return;
    }
    if (e.key === "Tab") {
      const items = [...panel.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => el.offsetParent !== null);
      if (!items.length) return;
      const first = items[0];
      const last = items[items.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
    // Keep app shortcuts from firing behind the dialog.
    if (e.ctrlKey || e.metaKey || e.key === "Delete") e.stopPropagation();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onmousedown={(e) => { if (closeOnBackdrop && e.target === e.currentTarget && !busy) onclose(); }}>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    aria-labelledby={titleId}
    tabindex="-1"
    bind:this={panel}
    style="width: min({width}px, calc(100vw - 32px))"
    {onkeydown}
  >
    <header class="modal-header">
      <h2 id={titleId}>{title}</h2>
      <button class="icon-btn" title={t("Close (Esc)")} onclick={onclose} disabled={busy}><Icon name="x" /></button>
    </header>
    <div class="modal-body">
      {@render children()}
    </div>
    {#if footer}
      <footer class="modal-footer">
        {@render footer()}
      </footer>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
    background: var(--overlay);
    animation: fade 0.12s ease-out;
  }

  .modal {
    display: flex;
    flex-direction: column;
    max-height: calc(100vh - 32px);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 14px;
    box-shadow: var(--shadow-lg);
    animation: pop 0.14s ease-out;
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 16px 16px 4px 22px;
  }

  .modal-header h2 {
    font-size: 17px;
    font-weight: 650;
  }

  .modal-body {
    padding: 10px 22px 18px;
    overflow-y: auto;
    user-select: text;
  }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 8px;
    padding: 14px 22px;
    border-top: 1px solid var(--border);
    background: var(--bg);
    border-radius: 0 0 14px 14px;
  }

  @keyframes fade {
    from { opacity: 0; }
  }

  @keyframes pop {
    from { opacity: 0; transform: translateY(6px) scale(0.985); }
  }
</style>
