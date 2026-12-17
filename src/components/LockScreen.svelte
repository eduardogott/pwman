<script lang="ts">
  import { tick } from "svelte";
  import { api, ApiError, errorMessage } from "../lib/api";
  import * as A from "../lib/actions";
  import { contextMenu, type MenuItem } from "../lib/menu.svelte";
  import { ui } from "../lib/ui.svelte";
  import Icon from "./Icon.svelte";
  import Logo from "./Logo.svelte";
  import PasswordInput from "./PasswordInput.svelte";

  let password = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);
  let failures = $state(0);

  const info = $derived(ui.info!);
  const others = $derived(info.recent.filter((r) => r.path !== info.vault_path));
  let root: HTMLDivElement;

  // Put the cursor in the password field (or on the main button) whenever this screen appears.
  $effect(() => {
    void info.vault_path;
    void info.vault_exists;
    void tick().then(() => {
      if (!ui.dialogs.length) root?.querySelector<HTMLElement>("[data-autofocus]")?.focus();
    });
  });

  async function unlock() {
    if (!password || busy) return;
    busy = true;
    error = null;
    try {
      const view = await api.unlock(password);
      password = "";
      failures = 0;
      ui.lockReason = null;
      ui.setView(view);
      void ui.refreshInfo();
    } catch (e) {
      if (e instanceof ApiError && e.code === "wrong_secret") {
        failures += 1;
        error = "Incorrect master password." + (failures >= 3 ? " Forgot it? Use your recovery key below." : "");
      } else {
        error = errorMessage(e);
      }
      setTimeout(() => (document.getElementById("master") as HTMLInputElement | null)?.select());
    } finally {
      busy = false;
    }
  }

  function vaultMenu(e: MouseEvent) {
    const items: MenuItem[] = [
      ...info.recent.map((r) => ({
        label: r.name + (r.exists ? "" : " (missing)"),
        icon: r.path === info.vault_path ? "check" : "file",
        disabled: !r.exists && r.path !== info.vault_path,
        action: () => r.path !== info.vault_path && A.switchVault(r.path),
      })),
      ...(info.recent.length ? [{ separator: true }] : []),
      { label: "Open another vault…", icon: "folder-open", action: A.openVault },
      { label: "Create a new vault…", icon: "plus", action: A.createVault },
    ];
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    contextMenu.show(new MouseEvent("contextmenu", { clientX: r.left, clientY: r.bottom + 4 }), items);
    e.stopPropagation();
  }
</script>

<div class="lock-screen" bind:this={root}>
  <div class="panel">
    <Logo size={76} />
    <h1>PwMan</h1>

    {#if info.vault_exists}
      <button class="vault-name" onclick={vaultMenu} title={info.vault_path}>
        <Icon name="file" size={15} /> {info.vault_name} <Icon name="chevron-down" size={14} />
      </button>

      {#if ui.lockReason}
        <p class="reason"><Icon name="lock" size={15} /> {ui.lockReason}</p>
      {/if}

      <form
        class="form"
        onsubmit={(e) => {
          e.preventDefault();
          void unlock();
        }}
      >
        <label class="field-label" for="master">Master password</label>
        <PasswordInput id="master" bind:value={password} autofocus large invalid={error !== null} disabled={busy} oninput={() => (error = null)} />
        <p class="error-text err" aria-live="polite">{error ?? ""}</p>
        <button class="btn primary large unlock" type="submit" disabled={!password || busy}>
          {#if busy}Unlocking…{:else}<Icon name="lock" size={17} /> Unlock{/if}
        </button>
      </form>
      <button class="btn link forgot" onclick={A.recover}>Forgot master password? Use your recovery key</button>
    {:else}
      <p class="welcome">
        {#if info.recent.length}
          The vault <strong>{info.vault_name}</strong> was not found at <span class="path">{info.vault_path}</span>.
        {:else}
          Welcome! Create a vault to start storing your passwords and 2FA codes securely on this computer.
        {/if}
      </p>
      <div class="start">
        <button class="btn primary large" onclick={A.createVault} data-autofocus><Icon name="plus" size={17} /> Create a new vault</button>
        <button class="btn large" onclick={A.openVault}><Icon name="folder-open" size={17} /> Open an existing vault file…</button>
      </div>
      {#if others.some((r) => r.exists)}
        <div class="recent">
          <span class="field-label">Recent vaults</span>
          {#each others.filter((r) => r.exists) as r (r.path)}
            <button class="recent-item" onclick={() => A.switchVault(r.path)} title={r.path}>
              <Icon name="file" size={16} /> {r.name}
            </button>
          {/each}
        </div>
      {/if}
    {/if}
  </div>
  <p class="footer">
    <Icon name="shield" size={14} /> Offline · encrypted with AES-256 + Argon2id · your data never leaves this computer
  </p>
</div>

<style>
  .lock-screen {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    flex: 1;
    min-height: 0;
    padding: 24px;
    background:
      radial-gradient(1200px 600px at 50% -10%, color-mix(in srgb, var(--accent) 12%, transparent), transparent 70%),
      var(--bg);
    overflow-y: auto;
  }

  .panel {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 380px;
    max-width: 100%;
    margin-bottom: 40px;
  }

  h1 {
    margin-top: 14px;
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }

  .vault-name {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
    padding: 4px 10px;
    border: none;
    border-radius: 14px;
    background: none;
    color: var(--muted);
    font-weight: 500;
    cursor: pointer;
  }

  .vault-name:hover {
    background: var(--hover);
    color: var(--text);
  }

  .reason {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 14px;
    padding: 6px 12px;
    border-radius: 16px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 13px;
    font-weight: 500;
  }

  .form {
    width: 100%;
    margin-top: 26px;
  }

  .err {
    min-height: 22px;
    margin: 6px 0 4px;
    font-size: 13px;
  }

  .unlock {
    width: 100%;
  }

  .forgot {
    margin-top: 16px;
    font-size: 13px;
  }

  .welcome {
    margin: 18px 0 24px;
    color: var(--muted);
    text-align: center;
    line-height: 1.6;
  }

  .path {
    font-family: var(--mono);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .start {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 100%;
  }

  .recent {
    width: 100%;
    margin-top: 26px;
  }

  .recent-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 8px 10px;
    border: none;
    border-radius: var(--radius);
    background: none;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }

  .recent-item:hover {
    background: var(--hover);
  }

  .footer {
    position: absolute;
    bottom: 16px;
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--faint);
    font-size: 12px;
  }
</style>
