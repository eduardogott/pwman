// User actions shared by the menu bar, context menus, toolbar buttons and keyboard shortcuts.

import { api, ApiError } from "./api";
import { t, tn, type LanguageSetting } from "./i18n.svelte";
import { ui } from "./ui.svelte";
import type { SecretRef, VaultView } from "./types";
import AboutDialog from "../dialogs/AboutDialog.svelte";
import ChangePasswordDialog from "../dialogs/ChangePasswordDialog.svelte";
import ConfirmDialog from "../dialogs/ConfirmDialog.svelte";
import CreateVaultDialog from "../dialogs/CreateVaultDialog.svelte";
import EntryEditor from "../dialogs/EntryEditor.svelte";
import ExportDialog from "../dialogs/ExportDialog.svelte";
import GeneratorDialog from "../dialogs/GeneratorDialog.svelte";
import HistoryDialog from "../dialogs/HistoryDialog.svelte";
import ImportDialog from "../dialogs/ImportDialog.svelte";
import MergeDialog from "../dialogs/MergeDialog.svelte";
import LargeTypeDialog from "../dialogs/LargeTypeDialog.svelte";
import MoveToFolderDialog from "../dialogs/MoveToFolderDialog.svelte";
import NewRecoveryKeyDialog from "../dialogs/NewRecoveryKeyDialog.svelte";
import PromptDialog from "../dialogs/PromptDialog.svelte";
import RecoverDialog from "../dialogs/RecoverDialog.svelte";
import RecoveryKeyDialog from "../dialogs/RecoveryKeyDialog.svelte";
import SecurityReportDialog from "../dialogs/SecurityReportDialog.svelte";
import SettingsDialog from "../dialogs/SettingsDialog.svelte";
import ShortcutsDialog from "../dialogs/ShortcutsDialog.svelte";
import WifiQrDialog from "../dialogs/WifiQrDialog.svelte";

/** Run an action and show any error as a toast. */
async function guard<T>(fn: () => Promise<T>): Promise<T | undefined> {
  try {
    return await fn();
  } catch (e) {
    ui.error(e);
    return undefined;
  }
}

export function confirm(title: string, message: string, confirmLabel = t("OK"), danger = false): Promise<boolean> {
  return ui.open<boolean>(ConfirmDialog, { title, message, confirmLabel, danger }).then((v) => v === true);
}

export function prompt(
  title: string,
  label: string,
  value = "",
  confirmLabel = t("OK"),
  placeholder = "",
): Promise<string | null> {
  return ui.open<string>(PromptDialog, { title, label, value, confirmLabel, placeholder });
}

function applyView(view: VaultView | undefined) {
  if (view) ui.setView(view);
}

// ------------------------------------------------------------------ vault files

export async function showRecoveryKey(key: string, first: boolean) {
  await ui.open(RecoveryKeyDialog, { recoveryKey: key, first });
  await guard(() => api.recoveryKeyDone());
}

export async function createVault() {
  const key = await ui.open<string>(CreateVaultDialog);
  if (!key) return;
  await showRecoveryKey(key, true);
  await ui.refreshInfo();
  const view = await guard(() => api.vaultState());
  if (view) {
    ui.lockReason = null;
    ui.filter = { kind: "all" };
    ui.setView(view);
  }
}

export async function openVault() {
  const info = await guard(() => api.pickVaultFile());
  if (info) {
    ui.onLocked(null);
    ui.info = info;
  }
}

export async function switchVault(path: string) {
  const info = await guard(() => api.selectVault(path));
  if (info) {
    ui.onLocked(null);
    ui.info = info;
  }
}

export async function setLanguage(setting: LanguageSetting) {
  const info = await guard(() => api.setLanguage(setting));
  if (info) ui.info = info;
}

export async function recover() {
  const view = await ui.open<VaultView>(RecoverDialog);
  if (view) {
    ui.lockReason = null;
    ui.setView(view);
    await ui.refreshInfo();
    ui.toast(t("Your new master password is set."));
  }
}

export async function lock() {
  await guard(() => api.lock());
  ui.onLocked(null);
}

export async function quit() {
  await guard(() => api.quit());
}

// ------------------------------------------------------------------ entries

/** New entry of a type ("" = login). Defaults to the type shown in the sidebar, if any. */
export async function newEntry(template?: string) {
  if (!ui.unlocked) return;
  const type = template ?? (ui.filter.kind === "type" ? ui.filter.id : "");
  const id = await ui.open<string>(EntryEditor, { id: null, folder: ui.currentFolder, template: type });
  if (id) {
    // Make sure the new entry is visible.
    if (!ui.visibleEntries.some((e) => e.id === id)) {
      ui.search = "";
      ui.filter = { kind: "all" };
    }
    ui.selectedId = id;
  }
}

export async function editEntry(id = ui.selectedId) {
  if (!id || !ui.unlocked) return;
  await ui.open<string>(EntryEditor, { id, folder: "" });
}

/** Select the entry that took the place of one that left the current list. */
function selectNeighbor(idx: number) {
  const next = ui.visibleEntries;
  ui.selectedId = next[Math.min(idx, next.length - 1)]?.id ?? null;
}

/** Nothing is ever deleted: entries go to the archive and can be restored from there. */
export async function archiveEntry(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (entry.archived) return restoreEntry(entry.id);
  const idx = ui.visibleEntries.findIndex((e) => e.id === entry.id);
  const view = await guard(() => api.archiveEntries([entry.id]));
  if (!view) return;
  ui.setView(view);
  if (ui.selectedId === entry.id) selectNeighbor(idx);
  ui.toast(t("Archived “{title}”.", { title: entry.title }), "info", {
    label: t("Undo"),
    run: async () => {
      const back = await guard(() => api.restoreEntries([entry.id]));
      if (back) {
        ui.setView(back);
        if (ui.visibleEntries.some((e) => e.id === entry.id)) ui.selectedId = entry.id;
      }
    },
  });
}

export async function restoreEntry(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry?.archived) return;
  const idx = ui.visibleEntries.findIndex((e) => e.id === entry.id);
  const view = await guard(() => api.restoreEntries([entry.id]));
  if (!view) return;
  ui.setView(view);
  if (ui.selectedId === entry.id) selectNeighbor(idx);
  ui.toast(t("Restored “{title}”.", { title: entry.title }), "info", {
    label: t("Show"),
    run: () => {
      ui.search = "";
      ui.filter = { kind: "all" };
      ui.selectedId = entry.id;
    },
  });
}

export function showArchive() {
  if (!ui.unlocked) return;
  ui.filter = { kind: "archived" };
  ui.selectedId = null;
}

export async function toggleFavorite(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  applyView(await guard(() => api.setFavorite(entry.id, !entry.favorite)));
}

export async function copySecret(what: SecretRef, id = ui.selectedId) {
  if (!id) return;
  const msg = await guard(() => api.copySecret(id, what));
  if (msg) ui.toast(msg);
}

export async function copyPassword(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (!entry.has_password) return ui.toast(t("This entry has no password."));
  await copySecret({ kind: "password" }, entry.id);
}

export async function copyUsername(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (!entry.username) return ui.toast(t("This entry has no username."));
  await copySecret({ kind: "username" }, entry.id);
}

export async function copyTotp(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (!entry.has_totp) return ui.toast(t("This entry has no 2FA code. Edit it to add one."));
  await copySecret({ kind: "totp" }, entry.id);
}

export async function openWebsite(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (!entry.url) return ui.toast(t("This entry has no website address."));
  await guard(() => api.openUrl(entry.url));
}

export async function largeType(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (!entry.has_password) return ui.toast(t("This entry has no password."));
  const value = await guard(() => api.reveal(entry.id, { kind: "password" }));
  if (value !== undefined) await ui.open(LargeTypeDialog, { value, title: entry.title });
}

/** Large type for a custom field (hidden ones too: a PIN, a card number, a license key). */
export async function largeTypeField(id: string, index: number, name: string) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  const value = await guard(() => api.reveal(entry.id, { kind: "field", index }));
  if (value === undefined) return;
  if (!value) return ui.toast(t("“{name}” is empty.", { name }));
  await ui.open(LargeTypeDialog, { value, title: `${entry.title} · ${name}` });
}

export async function wifiQr(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  const qr = await guard(() => api.wifiQr(entry.id));
  if (qr) await ui.open(WifiQrDialog, { qr, title: entry.title });
}

export async function showHistory(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  await ui.open(HistoryDialog, { id: entry.id, title: entry.title });
}

export async function moveEntries(ids: string[]) {
  if (!ids.length || !ui.view) return;
  const current = ui.view.entries.find((e) => e.id === ids[0])?.folder ?? "";
  const folder = await ui.open<string>(MoveToFolderDialog, { current, count: ids.length });
  if (folder === null) return;
  await moveTo(ids, folder);
}

export async function moveTo(ids: string[], folder: string) {
  const view = await guard(() => api.moveEntries(ids, folder));
  if (view) {
    ui.setView(view);
    ui.toast(folder ? t("Moved to “{folder}”.", { folder }) : t("Moved out of folders."));
  }
}

// ------------------------------------------------------------------ folders & tags

export async function newFolder(parent = ui.currentFolder) {
  if (!ui.unlocked) return;
  const name = await prompt(
    parent ? t("New folder in “{folder}”", { folder: parent }) : t("New folder"),
    t("Folder name (use / for subfolders)"),
    "",
    t("Create"),
  );
  if (!name?.trim()) return;
  const path = parent ? `${parent}/${name.trim()}` : name.trim();
  const view = await guard(() => api.addFolder(path));
  if (view) {
    ui.setView(view);
    const created = view.folders.find((f) => f.path.toLowerCase() === path.toLowerCase().replace(/\s*\/\s*/g, "/"));
    if (created) ui.filter = { kind: "folder", path: created.path };
  }
}

export async function renameFolder(path: string) {
  const value = await prompt(t("Rename folder"), t("Folder path (use / for subfolders)"), path, t("Rename"));
  if (!value?.trim() || value.trim() === path) return;
  const view = await guard(() => api.renameFolder(path, value.trim()));
  if (view) {
    ui.setView(view);
    const renamed = view.folders.find((f) => f.path.toLowerCase() === value.trim().toLowerCase());
    if (renamed) ui.filter = { kind: "folder", path: renamed.path };
  }
}

export async function deleteFolder(path: string) {
  const count = ui.view?.folders.find((f) => f.path === path)?.count ?? 0;
  const message =
    count > 0
      ? tn(
          "Delete the folder “{path}” and its subfolders? The entry inside will not be deleted - it moves to the parent folder.",
          "Delete the folder “{path}” and its subfolders? The {n} entries inside will not be deleted - they move to the parent folder.",
          count,
          { path },
        )
      : t("Delete the empty folder “{path}”?", { path });
  if (!(await confirm(t("Delete folder"), message, t("Delete folder"), true))) return;
  applyView(await guard(() => api.deleteFolder(path)));
}

export async function renameTag(tag: string) {
  const value = await prompt(t("Rename tag"), t("Tag"), tag, t("Rename"));
  if (!value?.trim() || value.trim() === tag) return;
  const view = await guard(() => api.renameTag(tag, value.trim()));
  if (view) {
    ui.setView(view);
    ui.filter = { kind: "tag", name: value.trim() };
  }
}

export async function deleteTag(tag: string) {
  if (!(await confirm(t("Remove tag"), t("Remove the tag “{tag}” from all entries? The entries are kept.", { tag }), t("Remove tag"), true))) return;
  applyView(await guard(() => api.deleteTag(tag)));
}

// ------------------------------------------------------------------ tools

export async function generator() {
  await ui.open(GeneratorDialog, { picker: false });
}

export async function securityReport() {
  if (ui.unlocked) await ui.open(SecurityReportDialog);
}

export async function settings() {
  if (ui.unlocked) await ui.open(SettingsDialog);
}

export async function changeMasterPassword() {
  if (ui.unlocked) await ui.open(ChangePasswordDialog);
}

export async function newRecoveryKey() {
  if (!ui.unlocked) return;
  const key = await ui.open<string>(NewRecoveryKeyDialog);
  if (key) await showRecoveryKey(key, false);
}

export async function importCsv() {
  if (!ui.unlocked) return;
  const preview = await guard(() => api.importPick());
  if (preview) await ui.open(ImportDialog, { preview });
}

/** Merge another copy of the vault (from another computer, a USB stick or a backup). */
export async function mergeVault() {
  if (!ui.unlocked) return;
  const file = await guard(() => api.mergePick());
  if (file) await ui.open(MergeDialog, { file });
}

export async function exportCsv() {
  if (ui.unlocked) await ui.open(ExportDialog);
}

export async function backupCopy() {
  if (!ui.unlocked) return;
  const done = await guard(() => api.backupCopy());
  if (done) {
    ui.setView(done.view);
    ui.toast(done.message);
  }
}

export async function snoozeBackupReminder() {
  const view = await guard(() => api.snoozeBackupReminder());
  if (view) {
    ui.setView(view);
    ui.toast(t("OK - you'll be reminded again in a week."));
  }
}

/**
 * Print the emergency sheet: where the vault is, how to recover it, and a box for the
 * recovery key (filled in only when called right after the key was shown).
 */
export async function printEmergencySheet(recoveryKey: string | null = null) {
  if (!ui.unlocked && !recoveryKey) return;
  ui.printSheet = { recoveryKey };
  // The sheet is only visible when printing (see PrintSheet.svelte). Remove it, and the
  // recovery key with it, once the print dialog closes (or when the vault locks).
  window.addEventListener("afterprint", () => (ui.printSheet = null), { once: true });
  // Let Svelte render the sheet, then open the system print dialog (which can also save a PDF).
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  window.print();
}

export async function openBackupsFolder() {
  await guard(() => api.openBackupsFolder());
}

export async function openDataFolder() {
  await guard(() => api.openDataFolder());
}

export async function shortcuts() {
  await ui.open(ShortcutsDialog);
}

export async function about() {
  await ui.open(AboutDialog);
}

export function focusSearch() {
  const el = document.getElementById("search") as HTMLInputElement | null;
  el?.focus();
  el?.select();
}

export function isWrongSecret(e: unknown): boolean {
  return e instanceof ApiError && e.code === "wrong_secret";
}
