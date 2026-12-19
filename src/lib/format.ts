import { locale, t, tn } from "./i18n.svelte";
import type { StrengthLabel } from "./types";

const AVATAR_COLORS = [
  "#4f46e5", "#0891b2", "#059669", "#d97706", "#dc2626",
  "#7c3aed", "#db2777", "#2563eb", "#65a30d", "#ea580c",
];

export function avatarColor(text: string): string {
  let sum = 0;
  for (const ch of text || "?") sum += ch.codePointAt(0) ?? 0;
  return AVATAR_COLORS[sum % AVATAR_COLORS.length];
}

export function avatarLetter(text: string): string {
  const first = [...(text || "?").trim()][0] ?? "?";
  return first.toUpperCase();
}

/** A strength label ("Very weak"...; English in the data, as it names a CSS colour) for display. */
export function strengthLabel(label: StrengthLabel | string): string {
  switch (label) {
    case "Empty": return t("Empty");
    case "Very weak": return t("Very weak");
    case "Weak": return t("Weak");
    case "Fair": return t("Fair");
    case "Good": return t("Good");
    case "Strong": return t("Strong");
    default: return label;
  }
}

/** CSS variable holding the colour for a strength label. */
export function strengthVar(label: StrengthLabel | string): string {
  const key = label.toLowerCase().replace(/\s+/g, "-");
  return `var(--strength-${key || "empty"})`;
}

export function formatDate(iso: string | null | undefined): string {
  if (!iso) return "-";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "-";
  return d.toLocaleDateString(locale(), { day: "numeric", month: "short", year: "numeric" });
}

export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return "-";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "-";
  return d.toLocaleString(locale(), {
    day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit",
  });
}

/** "today", "yesterday", "5 days ago", or a date for anything older than a month. */
export function relativeDate(iso: string | null | undefined): string {
  if (!iso) return "-";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "-";
  const days = Math.floor((Date.now() - d.getTime()) / 86_400_000);
  if (days <= 0) return t("today");
  if (days === 1) return t("yesterday");
  if (days < 31) return tn("{n} day ago", "{n} days ago", days);
  return formatDate(iso);
}

/** "123456" -> "123 456" */
export function formatCode(code: string): string {
  if (code.length < 6) return code;
  const mid = Math.floor(code.length / 2);
  return `${code.slice(0, mid)} ${code.slice(mid)}`;
}

/** Classify a character for colouring passwords (digits, symbols, letters). */
export function charClass(ch: string): "digit" | "symbol" | "upper" | "lower" | "space" {
  if (/\s/.test(ch)) return "space";
  if (/\p{Nd}/u.test(ch)) return "digit";
  if (/\p{Lu}/u.test(ch)) return "upper";
  if (/\p{L}/u.test(ch)) return "lower";
  return "symbol";
}

export const isMac = typeof navigator !== "undefined" && /Mac/.test(navigator.platform);
export const MOD = isMac ? "⌘" : "Ctrl";
