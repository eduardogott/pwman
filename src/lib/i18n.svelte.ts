// Interface language. English text is the key; translations live in src/locales/<code>.json,
// a catalog shared with the Rust backend (pwman_core::i18n), so each message is translated once.
//
//   t("Save")                                    -> "Salvar"
//   t("Added “{title}”.", { title })             -> "“GitHub” adicionado."
//   tn("{n} entry", "{n} entries", count)        -> "1 item" / "3 itens"
//
// Keys must be string literals (scripts/check-i18n.mjs finds them in the source). Stored data
// stays in English: template field names, select options and strength labels are translated
// only where they are shown.

import ptBR from "../locales/pt-BR.json";

export type Language = "en" | "pt-BR";
export type LanguageSetting = "system" | Language;

const catalogs: Record<Language, Record<string, string>> = { en: {}, "pt-BR": ptBR };

let current = $state<Language>("en");

export function language(): Language {
  return current;
}

/** The locale for dates and numbers. */
export function locale(): string {
  return current === "pt-BR" ? "pt-BR" : "en-US";
}

export function setLanguage(lang: string | null | undefined) {
  const next: Language = lang === "pt-BR" ? "pt-BR" : "en";
  current = next;
  if (typeof document !== "undefined") document.documentElement.lang = next;
}

type Params = Record<string, string | number>;

function fill(text: string, params?: Params): string {
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (match, name: string) => (name in params ? String(params[name]) : match));
}

/** Translate `key` (English text), filling in `{name}` placeholders. */
export function t(key: string, params?: Params): string {
  return fill(catalogs[current][key] ?? key, params);
}

/** Translate text that comes from data (e.g. a template field name); unknown text is shown as is. */
export function tData(text: string): string {
  return catalogs[current][text] ?? text;
}

/** Translate with a count; `{n}` is replaced by the count. */
export function tn(one: string, other: string, n: number, params?: Params): string {
  const singular = current === "pt-BR" ? n === 0 || n === 1 : n === 1;
  return t(singular ? one : other, { n, ...params });
}

export interface TextPart {
  text: string;
  /** Set for a `{name}` placeholder that the caller renders itself (e.g. in bold). */
  slot?: string;
}

/**
 * Translate a sentence with placeholders the caller renders as markup:
 * `tParts("The vault {name} was not found.")` -> [{text: "The vault "}, {slot: "name"}, {text: " was not found."}]
 */
export function tParts(key: string, params?: Params): TextPart[] {
  const text = fill(catalogs[current][key] ?? key, params);
  const parts: TextPart[] = [];
  let last = 0;
  for (const m of text.matchAll(/\{(\w+)\}/g)) {
    if (m.index > last) parts.push({ text: text.slice(last, m.index) });
    parts.push({ text: "", slot: m[1] });
    last = m.index + m[0].length;
  }
  if (last < text.length) parts.push({ text: text.slice(last) });
  return parts;
}

/** The language picker's choices; each language is named in itself. */
export const LANGUAGES: { value: LanguageSetting; label: () => string }[] = [
  { value: "system", label: () => t("Same as Windows") },
  { value: "en", label: () => "English" },
  { value: "pt-BR", label: () => "Português (Brasil)" },
];
