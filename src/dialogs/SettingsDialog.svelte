<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import { backupCopy, changeMasterPassword, newRecoveryKey, openBackupsFolder, printEmergencySheet, setLanguage } from "../lib/actions";
  import { formatDate } from "../lib/format";
  import type { Theme, VaultSettings } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import { LANGUAGES, t, tn, type LanguageSetting } from "../lib/i18n.svelte";

  let { close }: { close: () => void } = $props();

  let s = $state<VaultSettings>({ ...(ui.view!.settings) });
  let busy = $state(false);
  let error = $state<string | null>(null);
  const windows = ui.info?.platform === "windows";

  const lockOptions = [0, 1, 2, 5, 10, 15, 30, 60];
  const clipOptions = [0, 10, 20, 30, 45, 60, 90, 120];
  const ageOptions = [90, 180, 365, 730];
  const backupOptions = [0, 3, 5, 10, 20, 50];
  const reminderOptions = [0, 7, 14, 30, 60, 90];

  function withCurrent(options: number[], current: number): number[] {
    return options.includes(current) ? options : [...options, current].sort((a, b) => a - b);
  }

  async function setTheme(theme: Theme) {
    if (!ui.info) return;
    ui.info.theme = theme;
    try {
      await api.setTheme(theme);
    } catch (e) {
      ui.error(e);
    }
  }

  async function save() {
    busy = true;
    error = null;
    try {
      ui.setView(await api.updateSettings($state.snapshot(s)));
      ui.toast(t("Settings saved."));
      close();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  async function then(action: () => Promise<void>) {
    close();
    await action();
  }
</script>

<Modal title={t("Settings")} width={600} onclose={close} {busy}>
  <section>
    <h3><Icon name="lock" size={16} /> {t("Locking")}</h3>
    <div class="row">
      <label for="set-lock">{t("Lock after inactivity")}</label>
      <select id="set-lock" class="input" bind:value={s.auto_lock_minutes}>
        {#each withCurrent(lockOptions, s.auto_lock_minutes) as m (m)}
          <option value={m}>{m === 0 ? t("Never") : tn("{n} minute", "{n} minutes", m)}</option>
        {/each}
      </select>
    </div>
    <label class="check"><input type="checkbox" bind:checked={s.lock_on_minimize} /> {t("Lock when the window is minimized")}</label>
    {#if windows}
      <label class="check"><input type="checkbox" bind:checked={s.lock_on_system_lock} /> {t("Lock when Windows is locked (Win+L)")}</label>
      <label class="check">
        <input type="checkbox" bind:checked={s.screen_capture_protection} /> {t("Hide PwMan from screenshots and screen sharing")}
      </label>
    {/if}
  </section>

  <section>
    <h3><Icon name="clipboard" size={16} /> {t("Clipboard")}</h3>
    <div class="row">
      <label for="set-clip">{t("Clear copied passwords after")}</label>
      <select id="set-clip" class="input" bind:value={s.clipboard_clear_seconds}>
        {#each withCurrent(clipOptions, s.clipboard_clear_seconds) as c (c)}
          <option value={c}>{c === 0 ? t("Never") : tn("{n} second", "{n} seconds", c)}</option>
        {/each}
      </select>
    </div>
    {#if windows}<p class="hint">{t("Copied passwords are also kept out of Windows clipboard history and cloud sync.")}</p>{/if}
  </section>

  <section>
    <h3><Icon name="shield" size={16} /> {t("Password ratings")}</h3>
    <div class="row">
      <label for="set-age">{t("Recommend changing passwords after")}</label>
      <select id="set-age" class="input" bind:value={s.password_max_age_days}>
        {#each withCurrent(ageOptions, s.password_max_age_days).filter((d) => d > 0) as d (d)}
          <option value={d}>{d % 365 === 0 ? tn("{n} year", "{n} years", d / 365) : tn("{n} day", "{n} days", d)}</option>
        {/each}
        <option value={0}>{t("Ignore age")}</option>
      </select>
    </div>
    <p class="hint">{t("Old passwords lose up to 25% of their score - a mild nudge, not an alarm.")}</p>
  </section>

  <section>
    <h3><Icon name="archive" size={16} /> {t("Backups")}</h3>
    <div class="row">
      <label for="set-backups">{t("Encrypted backups to keep")}</label>
      <select id="set-backups" class="input" bind:value={s.backup_count}>
        {#each withCurrent(backupOptions, s.backup_count) as b (b)}
          <option value={b}>{b === 0 ? t("None") : b}</option>
        {/each}
      </select>
    </div>
    <p class="hint">
      {t("Before each save, the previous version of the vault is kept (still encrypted).")}
      <button class="btn link" onclick={openBackupsFolder}>{t("Open backups folder")}</button>
    </p>
    <div class="row">
      <label for="set-reminder">{t("Remind me to save a backup copy")}</label>
      <select id="set-reminder" class="input" bind:value={s.backup_reminder_days}>
        {#each withCurrent(reminderOptions, s.backup_reminder_days) as d (d)}
          <option value={d}>{d === 0 ? t("Never") : d === 7 ? t("Every week") : t("Every {n} days", { n: d })}</option>
        {/each}
      </select>
    </div>
    <p class="hint">
      {t("The backups above sit on the same disk as the vault. A copy on a USB stick or another drive survives a broken computer.")}
      {t("Last copy: {date}.", { date: s.last_backup_copy ? formatDate(s.last_backup_copy) : t("never") })}
      <button class="btn link" onclick={() => then(backupCopy)}>{t("Save backup copy…")}</button>
    </p>
  </section>

  <section>
    <h3><Icon name="printer" size={16} /> {t("Emergency sheet")}</h3>
    <p class="hint">
      {t("A printed page with where your vault is, how to recover it on another computer, and boxes for your recovery key. Keep it with your important papers.")}
    </p>
    <div class="buttons">
      <button class="btn" onclick={() => then(() => printEmergencySheet())}><Icon name="printer" size={16} /> {t("Print emergency sheet…")}</button>
    </div>
  </section>

  <section>
    <h3><Icon name="sun" size={16} /> {t("Appearance")}</h3>
    <div class="segmented" role="radiogroup" aria-label={t("Theme")}>
      {#each [["system", t("System"), "monitor"], ["light", t("Light"), "sun"], ["dark", t("Dark"), "moon"]] as [value, label, icon] (value)}
        <button role="radio" aria-checked={ui.info?.theme === value} class:active={ui.info?.theme === value} onclick={() => setTheme(value as Theme)}>
          <Icon name={icon} size={15} /> {label}
        </button>
      {/each}
    </div>
    <div class="row language">
      <label for="set-language"><Icon name="globe" size={15} /> {t("Language")}</label>
      <select
        id="set-language"
        class="input"
        value={ui.info?.language_setting ?? "system"}
        onchange={(e) => setLanguage((e.currentTarget as HTMLSelectElement).value as LanguageSetting)}
      >
        {#each LANGUAGES as l (l.value)}<option value={l.value}>{l.label()}</option>{/each}
      </select>
    </div>
  </section>

  <section>
    <h3><Icon name="key" size={16} /> {t("Master password")}</h3>
    <div class="buttons">
      <button class="btn" onclick={() => then(changeMasterPassword)}>{t("Change master password…")}</button>
      <button class="btn" onclick={() => then(newRecoveryKey)}>{t("Create new recovery key…")}</button>
    </div>
  </section>

  {#if error}<p class="error-text">{error}</p>{/if}

  {#snippet footer()}
    <button class="btn" onclick={close} disabled={busy}>{t("Cancel")}</button>
    <button class="btn primary" onclick={save} disabled={busy}>{t("Save")}</button>
  {/snippet}
</Modal>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 0;
  }

  section + section {
    border-top: 1px solid var(--border);
  }

  section:first-child {
    padding-top: 4px;
  }

  h3 {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    font-weight: 650;
  }

  h3 :global(svg) {
    color: var(--accent);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .row select {
    width: 170px;
  }

  .language {
    margin-top: 12px;
  }

  .language label {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .hint {
    margin-top: -4px;
  }

  .buttons {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
</style>
