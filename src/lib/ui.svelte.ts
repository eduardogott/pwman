// Global UI state: app info, the unlocked vault view, selection, filters, dialogs, toasts.

import type { Component } from "svelte";
import { api, errorMessage } from "./api";
import { setLanguage } from "./i18n.svelte";
import type { AppInfo, EntrySummary, Template, VaultView } from "./types";

export type Filter =
  | { kind: "all" }
  | { kind: "favorites" }
  | { kind: "totp" }
  | { kind: "weak" }
  | { kind: "reused" }
  | { kind: "old" }
  | { kind: "nofolder" }
  | { kind: "folder"; path: string }
  | { kind: "tag"; name: string }
  | { kind: "type"; id: string }
  | { kind: "archived" };

export interface ToastAction {
  label: string;
  run: () => void;
}

export interface Toast {
  id: number;
  message: string;
  kind: "info" | "error";
  action?: ToastAction;
}

/** What the printable emergency sheet shows (see PrintSheet.svelte). */
export interface PrintSheet {
  /** Fill in the recovery key (only right after it was shown); otherwise blank boxes. */
  recoveryKey: string | null;
}

const LOGIN_TEMPLATE: Template = {
  id: "",
  label: "Login",
  icon: "key",
  title_placeholder: "",
  username: "Username",
  password: "Password",
  url: "Website",
  notes: "Notes",
  totp: true,
  fields: [],
};

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type AnyComponent = Component<any>;

export interface DialogEntry {
  id: number;
  component: AnyComponent;
  props: Record<string, unknown>;
  resolve: (value: unknown) => void;
}

let nextId = 1;

class Ui {
  #info = $state<AppInfo | null>(null);
  view = $state.raw<VaultView | null>(null);
  lockReason = $state<string | null>(null);
  selectedId = $state<string | null>(null);
  filter = $state<Filter>({ kind: "all" });
  search = $state("");
  toasts = $state<Toast[]>([]);
  dialogs = $state.raw<DialogEntry[]>([]);
  systemDark = $state(false);
  /** Bumped whenever entry details may have changed (forces the detail pane to reload). */
  revision = $state(0);
  collapsed = $state<Record<string, boolean>>({});
  /** Set while the emergency sheet is being printed. */
  printSheet = $state<PrintSheet | null>(null);

  get info(): AppInfo | null {
    return this.#info;
  }

  /** Also switches the interface language to the one the backend uses. */
  set info(info: AppInfo | null) {
    this.#info = info;
    if (info) setLanguage(info.language);
  }

  get templates(): Template[] {
    return this.info?.templates ?? [LOGIN_TEMPLATE];
  }

  /** The entry type for an id; unknown ids (from newer versions) show as logins. */
  template(id: string | null | undefined): Template {
    return this.templates.find((t) => t.id === (id ?? "")) ?? this.templates[0] ?? LOGIN_TEMPLATE;
  }

  get unlocked(): boolean {
    return this.view !== null;
  }

  get dark(): boolean {
    const theme = this.info?.theme ?? "system";
    return theme === "dark" || (theme === "system" && this.systemDark);
  }

  get visibleEntries(): EntrySummary[] {
    const view = this.view;
    if (!view) return [];
    const f = this.filter;
    let list = view.entries.filter((e) => {
      // The archive is a separate view: archived entries show up nowhere else.
      if (e.archived !== (f.kind === "archived")) return false;
      switch (f.kind) {
        case "archived": return true;
        case "type": return e.template === f.id;
        case "all": return true;
        case "favorites": return e.favorite;
        case "totp": return e.has_totp;
        case "weak": return e.weak;
        case "reused": return e.reused;
        case "old": return e.old;
        case "nofolder": return !e.folder;
        case "folder": return e.folder === f.path || e.folder.startsWith(f.path + "/");
        case "tag": return e.tags.some((t) => t.toLowerCase() === f.name.toLowerCase());
      }
    });
    const terms = this.search.toLowerCase().split(/\s+/).filter(Boolean);
    if (terms.length) list = list.filter((e) => terms.every((t) => e.search.includes(t)));
    // Archive: most recently archived first. Elsewhere: favorites first, then by title.
    if (f.kind === "archived") return [...list].sort((a, b) => b.archived_at.localeCompare(a.archived_at));
    return [...list].sort((a, b) => Number(b.favorite) - Number(a.favorite));
  }

  get selected(): EntrySummary | null {
    return this.view?.entries.find((e) => e.id === this.selectedId) ?? null;
  }

  /** The folder selected in the sidebar ("" if none): the default for new entries. */
  get currentFolder(): string {
    return this.filter.kind === "folder" ? this.filter.path : "";
  }

  setView(view: VaultView | null) {
    this.view = view;
    this.revision++;
    if (!view) {
      this.selectedId = null;
      return;
    }
    // Keep the filter valid after folders/tags change.
    const f = this.filter;
    if (f.kind === "folder" && !view.folders.some((x) => x.path === f.path)) this.filter = { kind: "all" };
    if (f.kind === "tag" && !view.tags.some((t) => t.name.toLowerCase() === f.name.toLowerCase())) this.filter = { kind: "all" };
    if (f.kind === "type" && !view.counts.types[f.id]) this.filter = { kind: "all" };
    if (this.selectedId && !view.entries.some((e) => e.id === this.selectedId)) this.selectedId = null;
  }

  async refreshInfo() {
    this.info = await api.appInfo();
  }

  toast(message: string, kind: Toast["kind"] = "info", action?: ToastAction) {
    const id = nextId++;
    this.toasts = [...this.toasts.slice(-2), { id, message, kind, action }];
    setTimeout(() => this.dismissToast(id), kind === "error" ? 7000 : action ? 8000 : 3500);
  }

  dismissToast(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  error(e: unknown) {
    this.toast(errorMessage(e), "error");
  }

  open<T = unknown>(component: AnyComponent, props: Record<string, unknown> = {}): Promise<T | null> {
    return new Promise((resolve) => {
      const entry: DialogEntry = { id: nextId++, component, props, resolve: resolve as (v: unknown) => void };
      this.dialogs = [...this.dialogs, entry];
    });
  }

  close(id: number, value: unknown = null) {
    const entry = this.dialogs.find((d) => d.id === id);
    this.dialogs = this.dialogs.filter((d) => d.id !== id);
    entry?.resolve(value);
  }

  closeAllDialogs() {
    const all = this.dialogs;
    this.dialogs = [];
    for (const d of all) d.resolve(null);
  }

  /** Called when the backend locked the vault (or the user locked it). */
  onLocked(reason: string | null) {
    this.closeAllDialogs();
    this.printSheet = null;
    this.setView(null);
    this.search = "";
    this.filter = { kind: "all" };
    this.lockReason = reason;
    void this.refreshInfo();
  }
}

export const ui = new Ui();
