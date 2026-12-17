<script lang="ts">
  import { onMount } from "svelte";
  import type { MenuItem } from "../lib/menu.svelte";
  import Icon from "./Icon.svelte";

  let {
    items,
    onclose,
    x = 0,
    y = 0,
    fixed = true,
    onleft = undefined,
    onright = undefined,
  }: {
    items: MenuItem[];
    onclose: () => void;
    x?: number;
    y?: number;
    fixed?: boolean;
    onleft?: () => void;
    onright?: () => void;
  } = $props();

  let el: HTMLDivElement;
  let left = $state(0);
  let top = $state(0);

  onMount(() => {
    // Keep the menu inside the window.
    const r = el.getBoundingClientRect();
    left = Math.max(4, Math.min(x, window.innerWidth - r.width - 6));
    top = Math.max(4, Math.min(y, window.innerHeight - r.height - 6));
    el.focus();
  });

  function buttons(): HTMLButtonElement[] {
    return [...el.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
  }

  function onkeydown(e: KeyboardEvent) {
    const list = buttons();
    const idx = list.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "ArrowDown") {
      e.preventDefault();
      list[(idx + 1) % list.length]?.focus();
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      list[(idx - 1 + list.length) % list.length]?.focus();
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    } else if (e.key === "ArrowLeft" && onleft) {
      e.preventDefault();
      onleft();
    } else if (e.key === "ArrowRight" && onright) {
      e.preventDefault();
      onright();
    } else if (e.key === "Tab") {
      e.preventDefault();
      onclose();
    }
  }

  function run(item: MenuItem) {
    onclose();
    item.action?.();
  }
</script>

<div
  class="menu"
  role="menu"
  tabindex="-1"
  bind:this={el}
  style:position={fixed ? "fixed" : "absolute"}
  style:left="{fixed ? left : x}px"
  style:top="{fixed ? top : y}px"
  {onkeydown}
>
  {#each items as item, i (i)}
    {#if item.separator}
      <div class="sep" role="separator"></div>
    {:else}
      <button role="menuitem" class:danger={item.danger} disabled={item.disabled} onclick={() => run(item)}>
        <span class="ico">
          {#if item.checked}<Icon name="check" size={15} />{:else if item.icon}<Icon name={item.icon} size={15} />{/if}
        </span>
        <span class="text">{item.label}</span>
        {#if item.shortcut}<span class="shortcut">{item.shortcut}</span>{/if}
      </button>
    {/if}
  {/each}
</div>

<style>
  .menu {
    z-index: 400;
    min-width: 210px;
    padding: 5px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    box-shadow: var(--shadow-lg);
    animation: drop 0.08s ease-out;
  }

  .menu:focus-visible {
    outline: none;
  }

  button {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    height: 32px;
    padding: 0 10px 0 8px;
    border: none;
    border-radius: 6px;
    background: transparent;
    text-align: left;
    cursor: pointer;
  }

  button:hover:not(:disabled),
  button:focus-visible {
    background: var(--hover);
    outline: none;
  }

  button:disabled {
    opacity: 0.45;
    cursor: default;
  }

  button.danger {
    color: var(--danger);
  }

  .ico {
    display: flex;
    width: 16px;
    color: var(--muted);
  }

  .danger .ico {
    color: var(--danger);
  }

  .text {
    flex: 1;
    white-space: nowrap;
  }

  .shortcut {
    margin-left: 24px;
    color: var(--faint);
    font-size: 12px;
  }

  .sep {
    height: 1px;
    margin: 5px 6px;
    background: var(--border);
  }

  @keyframes drop {
    from { opacity: 0; transform: translateY(-3px); }
  }
</style>
