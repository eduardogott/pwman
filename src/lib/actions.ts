// User actions shared by the menu bar, context menus, toolbar buttons and keyboard shortcuts.

import { api, ApiError } from "./api";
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
import LargeTypeDialog from "../dialogs/LargeTypeDialog.svelte";
import MoveToFolderDialog from "../dialogs/MoveToFolderDialog.svelte";
import NewRecoveryKeyDialog from "../dialogs/NewRecoveryKeyDialog.svelte";
import PromptDialog from "../dialogs/PromptDialog.svelte";
import RecoverDialog from "../dialogs/RecoverDialog.svelte";
import RecoveryKeyDialog from "../dialogs/RecoveryKeyDialog.svelte";
import SecurityReportDialog from "../dialogs/SecurityReportDialog.svelte";
import SettingsDialog from "../dialogs/SettingsDialog.svelte";
import ShortcutsDialog from "../dialogs/ShortcutsDialog.svelte";

/** Run an action and show any error as a toast. */
async function guard<T>(fn: () => Promise<T>): Promise<T | undefined> {
  try {
    return await fn();
  } catch (e) {
    ui.error(e);
    return undefined;
  }
}

export function confirm(title: string, message: string, confirmLabel = "OK", danger = false): Promise<boolean> {
  return ui.open<boolean>(ConfirmDialog, { title, message, confirmLabel, danger }).then((v) => v === true);
}

export function prompt(
  title: string,
  label: string,
  value = "",
  confirmLabel = "OK",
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

export async function recover() {
  const view = await ui.open<VaultView>(RecoverDialog);
  if (view) {
    ui.lockReason = null;
    ui.setView(view);
    await ui.refreshInfo();
    ui.toast("Your new master password is set.");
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

export async function newEntry() {
  if (!ui.unlocked) return;
  const id = await ui.open<string>(EntryEditor, { id: null, folder: ui.currentFolder });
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

export async function deleteEntry(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  const ok = await confirm(
    "Delete entry",
    `Delete “${entry.title}”? This cannot be undone (older encrypted backups still contain it).`,
    "Delete",
    true,
  );
  if (!ok) return;
  const list = ui.visibleEntries;
  const idx = list.findIndex((e) => e.id === entry.id);
  const view = await guard(() => api.deleteEntry(entry.id));
  if (view) {
    ui.setView(view);
    const next = ui.visibleEntries;
    ui.selectedId = next[Math.min(idx, next.length - 1)]?.id ?? null;
    ui.toast(`Deleted “${entry.title}”.`);
  }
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
  if (!entry.has_password) return ui.toast("This entry has no password.");
  await copySecret({ kind: "password" }, entry.id);
}

export async function copyUsername(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (!entry.username) return ui.toast("This entry has no username.");
  await copySecret({ kind: "username" }, entry.id);
}

export async function copyTotp(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (!entry.has_totp) return ui.toast("This entry has no 2FA code. Edit it to add one.");
  await copySecret({ kind: "totp" }, entry.id);
}

export async function openWebsite(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (!entry.url) return ui.toast("This entry has no website address.");
  await guard(() => api.openUrl(entry.url));
}

export async function largeType(id = ui.selectedId) {
  const entry = ui.view?.entries.find((e) => e.id === id);
  if (!entry) return;
  if (!entry.has_password) return ui.toast("This entry has no password.");
  const value = await guard(() => api.reveal(entry.id, { kind: "password" }));
  if (value !== undefined) await ui.open(LargeTypeDialog, { value, title: entry.title });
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
    ui.toast(folder ? `Moved to “${folder}”.` : "Moved out of folders.");
  }
}

// ------------------------------------------------------------------ folders & tags

export async function newFolder(parent = ui.currentFolder) {
  if (!ui.unlocked) return;
  const name = await prompt(
    parent ? `New folder in “${parent}”` : "New folder",
    "Folder name (use / for subfolders)",
    "",
    "Create",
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
  const value = await prompt("Rename folder", "Folder path (use / for subfolders)", path, "Rename");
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
      ? `Delete the folder “${path}” and its subfolders? The ${count === 1 ? "entry" : `${count} entries`} inside will not be deleted - ${count === 1 ? "it moves" : "they move"} to the parent folder.`
      : `Delete the empty folder “${path}”?`;
  if (!(await confirm("Delete folder", message, "Delete folder", true))) return;
  applyView(await guard(() => api.deleteFolder(path)));
}

export async function renameTag(tag: string) {
  const value = await prompt("Rename tag", "Tag", tag, "Rename");
  if (!value?.trim() || value.trim() === tag) return;
  const view = await guard(() => api.renameTag(tag, value.trim()));
  if (view) {
    ui.setView(view);
    ui.filter = { kind: "tag", name: value.trim() };
  }
}

export async function deleteTag(tag: string) {
  if (!(await confirm("Remove tag", `Remove the tag “${tag}” from all entries? The entries are kept.`, "Remove tag", true))) return;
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

export async function exportCsv() {
  if (ui.unlocked) await ui.open(ExportDialog);
}

export async function backupCopy() {
  if (!ui.unlocked) return;
  const msg = await guard(() => api.backupCopy());
  if (msg) ui.toast(msg);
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
