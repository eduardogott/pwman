<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, onLocked } from "./lib/api";
  import * as A from "./lib/actions";
  import { runSelfTest } from "./lib/selftest";
  import { ui } from "./lib/ui.svelte";
  import ContextMenu from "./components/ContextMenu.svelte";
  import LockScreen from "./components/LockScreen.svelte";
  import MenuBar from "./components/MenuBar.svelte";
  import PrintSheet from "./components/PrintSheet.svelte";
  import Toasts from "./components/Toasts.svelte";
  import VaultScreen from "./components/VaultScreen.svelte";

  let ready = $state(false);
  let lastPing = 0;

  onMount(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    ui.systemDark = media.matches;
    const onScheme = (e: MediaQueryListEvent) => (ui.systemDark = e.matches);
    media.addEventListener("change", onScheme);

    let unlisten: (() => void) | undefined;
    (async () => {
      try {
        await ui.refreshInfo();
        if (ui.info?.unlocked) ui.setView(await api.vaultState());
      } catch (e) {
        ui.error(e);
      }
      unlisten = await onLocked((reason) => ui.onLocked(reason));
      ready = true;
      await tick();
      await api.appReady();
      if (ui.info?.self_test) void runSelfTest();
    })();

    return () => {
      media.removeEventListener("change", onScheme);
      unlisten?.();
    };
  });

  $effect(() => {
    document.documentElement.dataset.theme = ui.dark ? "dark" : "light";
  });

  /** Tell the backend the user is active (resets auto-lock), at most every 15 s. */
  function activity() {
    if (!ui.unlocked) return;
    const now = Date.now();
    if (now - lastPing < 15_000) return;
    lastPing = now;
    void api.activity().catch(() => {});
  }

  function editable(el: Element | null): boolean {
    if (!el) return false;
    const tag = el.tagName;
    return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (el as HTMLElement).isContentEditable;
  }

  /** Block browser behaviour that makes no sense in an app (reload, print, zoom...). */
  function blockBrowserKeys(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    if (["F3", "F5", "F7", "F12"].includes(e.key) || (mod && !e.altKey && ["r", "p", "s", "j", "h", "d", "o", "+", "-", "=", "0"].includes(k))) {
      e.preventDefault();
    }
  }

  function onkeydown(e: KeyboardEvent) {
    activity();
    const mod = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();

    if (ui.dialogs.length) return; // dialogs handle their own keys

    const inField = editable(document.activeElement);
    const run = (fn: () => unknown) => {
      e.preventDefault();
      void fn();
    };

    if (e.key === "F1") return run(A.shortcuts);
    if (mod && k === "q") return run(A.quit);
    if (mod && k === "o") return run(A.openVault);
    if (mod && k === "g") return run(A.generator);
    if (!ui.unlocked) return;

    if (mod && e.shiftKey && k === "n") return run(() => A.newFolder());
    if (mod && e.shiftKey && k === "p") return run(() => A.largeType());
    if (mod && k === "f") return run(A.focusSearch);
    if (mod && k === "n") return run(() => A.newEntry());
    if (mod && k === "p") return run(() => A.printEmergencySheet());
    if (mod && k === "e") return run(() => A.editEntry());
    if (mod && k === "l") return run(A.lock);
    if (mod && k === ",") return run(A.settings);
    if (mod && k === "b" && !inField) return run(() => A.copyUsername());
    if (mod && k === "t") return run(() => A.copyTotp());
    if (mod && k === "u") return run(() => A.openWebsite());
    if (mod && k === "c" && !inField && !window.getSelection()?.toString()) return run(() => A.copyPassword());
    if (e.key === "Delete" && !inField) return run(() => A.archiveEntry());
  }

  function oncontextmenu(e: MouseEvent) {
    // Keep the native menu (cut/copy/paste) only in text fields.
    if (!editable(e.target as Element)) e.preventDefault();
  }
</script>

<svelte:window
  onkeydowncapture={blockBrowserKeys}
  {onkeydown}
  onmousedown={activity}
  onwheel={activity}
  {oncontextmenu}
  ondragover={(e) => e.preventDefault()}
  ondrop={(e) => e.preventDefault()}
/>

<div class="app">
  <MenuBar />
  <div class="content">
    {#if ui.view}
      <VaultScreen />
    {:else if ready && ui.info}
      <LockScreen />
    {/if}
  </div>
</div>

{#if ui.printSheet}<PrintSheet sheet={ui.printSheet} />{/if}
{#each ui.dialogs as d (d.id)}
  <d.component {...d.props} close={(v: unknown) => ui.close(d.id, v)} />
{/each}
<ContextMenu />
<Toasts />

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .content {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
</style>
