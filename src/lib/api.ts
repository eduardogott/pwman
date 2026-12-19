// Typed wrappers around the Rust commands (src-tauri/src/commands.rs).

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { LanguageSetting } from "./i18n.svelte";
import type {
  AppInfo,
  BackupDone,
  CmdError,
  EntryDetail,
  EntryEdit,
  Generated,
  GeneratorOptions,
  GeneratorSettings,
  HistoryItem,
  ImportPreview,
  MergeFile,
  MergePreview,
  MergeSummary,
  PassphraseOptions,
  QrMatrix,
  ReportView,
  SaveResult,
  SecretRef,
  StrengthReport,
  Theme,
  TotpCode,
  TotpPreview,
  VaultSettings,
  VaultView,
} from "./types";

export class ApiError extends Error {
  code: CmdError["code"];
  constructor(code: CmdError["code"], message: string) {
    super(message);
    this.code = code;
  }
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    if (e && typeof e === "object" && "message" in e) {
      const err = e as CmdError;
      throw new ApiError(err.code ?? "error", String(err.message));
    }
    throw new ApiError("error", String(e));
  }
}

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  appReady: () => call<void>("app_ready"),
  setTheme: (theme: Theme) => call<void>("set_theme", { theme }),
  setLanguage: (setting: LanguageSetting) => call<AppInfo>("set_language", { setting }),
  activity: () => call<void>("activity"),
  lock: () => call<void>("lock"),
  quit: () => call<void>("quit"),

  suggestVaultPath: () => call<string>("suggest_vault_path"),
  pickNewVaultPath: (current: string) => call<string | null>("pick_new_vault_path", { current }),
  pickVaultFile: () => call<AppInfo | null>("pick_vault_file"),
  selectVault: (path: string) => call<AppInfo>("select_vault", { path }),
  forgetRecentVault: (path: string) => call<AppInfo>("forget_recent_vault", { path }),
  createVault: (path: string, password: string) => call<string>("create_vault", { path, password }),
  unlock: (password: string) => call<VaultView>("unlock", { password }),
  recoverBegin: (key: string) => call<void>("recover_begin", { key }),
  recoverFinish: (newPassword: string) => call<VaultView>("recover_finish", { newPassword }),
  recoverCancel: () => call<void>("recover_cancel"),
  recoveryKeyCopy: () => call<string>("recovery_key_copy"),
  recoveryKeySave: () => call<string | null>("recovery_key_save"),
  recoveryKeyDone: () => call<void>("recovery_key_done"),
  changeMasterPassword: (current: string, newPassword: string) =>
    call<void>("change_master_password", { current, newPassword }),
  newRecoveryKey: (password: string) => call<string>("new_recovery_key", { password }),

  vaultState: () => call<VaultView>("vault_state"),
  entryDetail: (id: string) => call<EntryDetail>("entry_detail", { id }),
  reveal: (id: string, what: SecretRef) => call<string>("reveal", { id, what }),
  copySecret: (id: string, what: SecretRef) => call<string>("copy_secret", { id, what }),
  copyText: (text: string, label: string) => call<string>("copy_text", { text, label }),
  totpCode: (id: string) => call<TotpCode>("totp_code", { id }),
  entryForEdit: (id: string) => call<EntryEdit>("entry_for_edit", { id }),
  saveEntry: (edit: EntryEdit) => call<SaveResult>("save_entry", { edit }),
  archiveEntries: (ids: string[]) => call<VaultView>("archive_entries", { ids }),
  restoreEntries: (ids: string[]) => call<VaultView>("restore_entries", { ids }),
  wifiQr: (id: string) => call<QrMatrix>("wifi_qr", { id }),
  setFavorite: (id: string, favorite: boolean) => call<VaultView>("set_favorite", { id, favorite }),
  moveEntries: (ids: string[], folder: string) => call<VaultView>("move_entries", { ids, folder }),
  addFolder: (path: string) => call<VaultView>("add_folder", { path }),
  renameFolder: (old: string, newPath: string) => call<VaultView>("rename_folder", { old, new: newPath }),
  deleteFolder: (path: string) => call<VaultView>("delete_folder", { path }),
  renameTag: (old: string, newName: string) => call<VaultView>("rename_tag", { old, new: newName }),
  deleteTag: (tag: string) => call<VaultView>("delete_tag", { tag }),
  passwordHistory: (id: string) => call<HistoryItem[]>("password_history", { id }),

  ratePassword: (password: string, entryId?: string | null, username?: string, title?: string) =>
    call<StrengthReport>("rate_password", { password, entryId: entryId ?? null, username: username ?? null, title: title ?? null }),
  checkMasterPassword: (password: string) => call<string | null>("check_master_password", { password }),
  parseTotp: (text: string) => call<TotpPreview[]>("parse_totp", { text }),
  scanQr: (source: "screen" | "clipboard" | "file") => call<TotpPreview[] | null>("scan_qr", { source }),
  generate: (mode: "password" | "passphrase", password: GeneratorOptions, passphrase: PassphraseOptions) =>
    call<Generated>("generate", { request: { mode, password, passphrase } }),
  generatorDefaults: () => call<GeneratorSettings>("generator_defaults"),

  securityReport: () => call<ReportView>("security_report"),
  updateSettings: (settings: VaultSettings) => call<VaultView>("update_settings", { settings }),

  importPick: () => call<ImportPreview | null>("import_pick"),
  importCommit: (deleteFile: boolean) => call<{ message: string; view: VaultView }>("import_commit", { deleteFile }),
  importCancel: () => call<void>("import_cancel"),
  verifyMasterPassword: (password: string) => call<boolean>("verify_master_password", { password }),
  exportCsv: (password: string) => call<string | null>("export_csv", { password }),
  backupCopy: () => call<BackupDone | null>("backup_copy"),
  mergePick: () => call<MergeFile | null>("merge_pick"),
  mergeUnlock: (path: string, secret: string, recovery: boolean) =>
    call<MergePreview>("merge_unlock", { path, secret, recovery }),
  mergeApply: () => call<{ summary: MergeSummary; view: VaultView }>("merge_apply"),
  mergeCancel: () => call<void>("merge_cancel"),
  snoozeBackupReminder: () => call<VaultView>("snooze_backup_reminder"),
  openBackupsFolder: () => call<void>("open_backups_folder"),
  openDataFolder: () => call<void>("open_data_folder"),
  openUrl: (url: string) => call<void>("open_url", { url }),

  selfTestReport: (ok: boolean, details: string) => call<void>("self_test_report", { ok, details }),
};

export function onLocked(handler: (reason: string | null) => void): Promise<UnlistenFn> {
  return listen<{ reason: string | null }>("locked", (event) => handler(event.payload.reason));
}

export function errorMessage(e: unknown): string {
  if (e instanceof Error) return e.message;
  return String(e);
}
