// Mirrors the Rust DTOs in src-tauri/src/dto.rs and commands.rs.

import type { Language, LanguageSetting } from "./i18n.svelte";

export type Theme = "system" | "light" | "dark";
export type StrengthLabel = "Empty" | "Very weak" | "Weak" | "Fair" | "Good" | "Strong";

export interface GeneratorOptions {
  length: number;
  use_lower: boolean;
  use_upper: boolean;
  use_digits: boolean;
  use_symbols: boolean;
  min_lower: number;
  min_upper: number;
  min_digits: number;
  min_symbols: number;
  exclude_ambiguous: boolean;
  symbols: string;
  exclude_chars: string;
}

export interface PassphraseOptions {
  words: number;
  separator: string;
  capitalize: boolean;
  include_number: boolean;
}

export interface GeneratorSettings {
  mode: "password" | "passphrase";
  password: GeneratorOptions;
  passphrase: PassphraseOptions;
}

export interface RecentVault {
  path: string;
  name: string;
  exists: boolean;
}

export interface AppInfo {
  version: string;
  platform: "windows" | "linux" | "macos";
  vault_path: string;
  vault_name: string;
  vault_exists: boolean;
  recent: RecentVault[];
  theme: Theme;
  /** The language in use. */
  language: Language;
  language_setting: LanguageSetting;
  unlocked: boolean;
  data_dir: string;
  portable: boolean;
  self_test: boolean;
  generator: GeneratorSettings;
  templates: Template[];
}

export type FieldKind =
  | "text"
  | "multiline"
  | "select"
  | "card-number"
  | "expiry"
  | "pin"
  | "email"
  | "phone"
  | "date";

export interface FieldSpec {
  name: string;
  kind: FieldKind;
  hidden: boolean;
  placeholder: string;
  options: string[];
}

/** An entry type ("" = login). Defined in crates/pwman-core/src/templates.rs. */
export interface Template {
  id: string;
  label: string;
  icon: string;
  title_placeholder: string;
  username: string | null;
  password: string | null;
  url: string | null;
  notes: string;
  totp: boolean;
  fields: FieldSpec[];
}

export interface VaultSettings {
  auto_lock_minutes: number;
  lock_on_minimize: boolean;
  lock_on_system_lock: boolean;
  clipboard_clear_seconds: number;
  password_max_age_days: number;
  screen_capture_protection: boolean;
  backup_count: number;
  backup_reminder_days: number;
  last_backup_copy: string;
  backup_reminder_snoozed_until: string;
  [key: string]: unknown;
}

export interface EntrySummary {
  id: string;
  title: string;
  username: string;
  url: string;
  host: string;
  favorite: boolean;
  folder: string;
  tags: string[];
  has_totp: boolean;
  has_password: boolean;
  label: StrengthLabel;
  score: number;
  weak: boolean;
  reused: boolean;
  old: boolean;
  search: string;
  updated_at: string;
  template: string;
  archived: boolean;
  archived_at: string;
}

export interface FolderInfo {
  path: string;
  name: string;
  depth: number;
  count: number;
  has_children: boolean;
}

export interface TagInfo {
  name: string;
  count: number;
}

export interface Counts {
  all: number;
  favorites: number;
  totp: number;
  weak: number;
  reused: number;
  old: number;
  no_folder: number;
  archived: number;
  types: Record<string, number>;
}

export interface BackupStatus {
  due: boolean;
  days_since: number | null;
  last: string;
  backups_dir: string;
}

export interface VaultView {
  name: string;
  path: string;
  entries: EntrySummary[];
  folders: FolderInfo[];
  tags: TagInfo[];
  counts: Counts;
  settings: VaultSettings;
  overall: number;
  backup: BackupStatus;
}

export interface StrengthReport {
  score: number;
  label: StrengthLabel;
  quality: number;
  strength_score: number;
  length_score: number;
  variety_score: number;
  age_score: number | null;
  age_days: number | null;
  reused_count: number;
  crack_time: string;
  feedback: string[];
}

export interface FieldView {
  index: number;
  name: string;
  hidden: boolean;
  value: string | null;
  length: number;
}

export interface TotpInfo {
  issuer: string;
  account: string;
  algorithm: string;
  digits: number;
  period: number;
}

export interface EntryDetail {
  id: string;
  title: string;
  username: string;
  url: string;
  host: string;
  notes: string;
  favorite: boolean;
  folder: string;
  tags: string[];
  fields: FieldView[];
  password_length: number;
  totp: TotpInfo | null;
  created_at: string;
  updated_at: string;
  password_changed_at: string;
  history_count: number;
  report: StrengthReport | null;
  template: string;
  archived_at: string;
}

export interface CustomField {
  name: string;
  value: string;
  hidden: boolean;
}

export interface EntryEdit {
  id: string | null;
  title: string;
  username: string;
  password: string;
  url: string;
  notes: string;
  favorite: boolean;
  folder: string;
  tags: string[];
  fields: CustomField[];
  totp: string;
  template: string;
}

export interface TotpPreview {
  uri: string;
  issuer: string;
  account: string;
  algorithm: string;
  digits: number;
  period: number;
  code: string;
  remaining: number;
}

export interface TotpCode {
  code: string;
  remaining: number;
  period: number;
}

export type SecretRef =
  | { kind: "username" }
  | { kind: "password" }
  | { kind: "url" }
  | { kind: "totp" }
  | { kind: "field"; index: number }
  | { kind: "history"; index: number };

export interface HistoryItem {
  index: number;
  changed_at: string;
  length: number;
}

export interface ReportItem {
  id: string;
  title: string;
  username: string;
  label: StrengthLabel;
  score: number;
  quality: number;
  detail: string;
}

export interface ReportView {
  overall: number;
  rated: number;
  issue_count: number;
  max_age_days: number;
  weak: ReportItem[];
  reused: ReportItem[];
  old: ReportItem[];
  without_2fa: ReportItem[];
}

export interface ImportPreview {
  file_name: string;
  path: string;
  new_count: number;
  with_2fa: number;
  duplicates: number;
  skipped: number;
  warnings: string[];
  sample: { title: string; username: string; folder: string; has_totp: boolean }[];
}

export interface Generated {
  value: string;
  entropy_bits: number;
  report: StrengthReport;
}

export interface MergeSummary {
  added: string[];
  updated: string[];
  kept: number;
  history_added: number;
  unchanged: number;
  duplicates: number;
  folders_added: string[];
}

export interface MergeFile {
  path: string;
  name: string;
}

export interface MergePreview {
  name: string;
  summary: MergeSummary;
}

export interface QrMatrix {
  size: number;
  /** size * size characters, row by row: "1" = dark. */
  modules: string;
}

export interface BackupDone {
  message: string;
  view: VaultView;
}

export interface SaveResult {
  id: string;
  view: VaultView;
  save_error: string | null;
}

export interface CmdError {
  code: "wrong_secret" | "error";
  message: string;
}
