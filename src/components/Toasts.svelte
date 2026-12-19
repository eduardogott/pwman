<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { ui } from "../lib/ui.svelte";
  import Icon from "./Icon.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each ui.toasts as toast (toast.id)}
    <div class="toast" class:error={toast.kind === "error"} role={toast.kind === "error" ? "alert" : "status"}>
      <Icon name={toast.kind === "error" ? "alert" : "check"} size={16} />
      <span>{toast.message}</span>
      {#if toast.action}
        {@const action = toast.action}
        <button
          class="action"
          onclick={() => {
            ui.dismissToast(toast.id);
            action.run();
          }}>{action.label}</button>
      {/if}
      <button class="close" title={t("Dismiss")} onclick={() => ui.dismissToast(toast.id)}><Icon name="x" size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    left: 50%;
    bottom: 22px;
    z-index: 300;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    transform: translateX(-50%);
    pointer-events: none;
  }

  .toast {
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: min(560px, calc(100vw - 40px));
    padding: 10px 10px 10px 14px;
    border-radius: 10px;
    background: #1f2330;
    color: #f2f3f7;
    box-shadow: var(--shadow-lg);
    font-size: 13.5px;
    white-space: pre-line;
    pointer-events: auto;
    animation: rise 0.16s ease-out;
  }

  .toast :global(svg) {
    color: #7ee2a8;
  }

  .toast.error {
    background: #4a1d1f;
  }

  .toast.error :global(svg) {
    color: #ff9d96;
  }

  .action {
    padding: 4px 10px;
    border: 1px solid rgb(255 255 255 / 28%);
    border-radius: 6px;
    background: transparent;
    color: #f2f3f7;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }

  .action:hover {
    background: rgb(255 255 255 / 12%);
  }

  .close {
    display: flex;
    padding: 3px;
    border: none;
    border-radius: 5px;
    background: transparent;
    cursor: pointer;
    opacity: 0.7;
  }

  .close :global(svg) {
    color: #f2f3f7 !important;
  }

  .close:hover {
    opacity: 1;
    background: rgb(255 255 255 / 12%);
  }

  @keyframes rise {
    from { opacity: 0; transform: translateY(8px); }
  }
</style>
