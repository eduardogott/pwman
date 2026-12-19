<script lang="ts">
  import { openDataFolder } from "../lib/actions";
  import { ui } from "../lib/ui.svelte";
  import Logo from "../components/Logo.svelte";
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";

  let { close }: { close: () => void } = $props();
</script>

<Modal title={t("About PwMan")} width={480} onclose={close} closeOnBackdrop>
  <div class="head">
    <Logo size={64} />
    <div>
      <h3>PwMan</h3>
      <p class="muted">{t("Version {version} · Free and open source (MIT License)", { version: ui.info?.version ?? "" })}</p>
    </div>
  </div>
  <p>
    {t("An offline password manager with built-in 2FA codes. Your vault is a single file on this computer, encrypted with AES-256-GCM using a key derived from your master password with Argon2id. PwMan never connects to the internet.")}
  </p>
  <div class="data">
    <span class="field-label">{t("Settings and default vault folder")}</span>
    <div class="path">
      <code class="selectable">{ui.info?.data_dir}</code>
      <button class="btn" onclick={openDataFolder}>{t("Open folder")}</button>
    </div>
    {#if ui.info?.portable}
      <p class="hint portable">
        {t("Portable mode: everything is kept in this folder next to PwMan.exe, nothing in your user profile. Delete portable.txt next to PwMan.exe to use the normal folder instead.")}
      </p>
    {/if}
  </div>
  <p class="hint">
    Copyright (c) 2026 eduardogott. {t("Source code: {url}.", { url: "github.com/eduardogott/pwman" })}
    {t("Passphrases use the EFF Large Wordlist (CC BY 3.0). Fonts: Inter and JetBrains Mono (SIL Open Font License). Built with Rust, Tauri and Svelte.")}
  </p>
  {#snippet footer()}
    <button class="btn primary" data-autofocus onclick={close}>{t("Close")}</button>
  {/snippet}
</Modal>

<style>
  .portable {
    margin-top: 6px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-bottom: 16px;
  }

  h3 {
    font-size: 22px;
  }

  p {
    line-height: 1.55;
  }

  .data {
    margin: 16px 0;
  }

  .path {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  code {
    flex: 1;
    padding: 7px 10px;
    border-radius: var(--radius);
    background: var(--surface-alt);
    font-family: var(--mono);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }
</style>
