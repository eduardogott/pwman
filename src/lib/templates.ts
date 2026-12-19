// Display names for the entry types (templates). The types come from the backend in English
// (crates/pwman-core/src/templates.rs); these give each one its own phrases, since words like
// "new" change with the noun in some languages ("Novo cartão", "Nova nota").

import { t, tData } from "./i18n.svelte";
import type { Template } from "./types";

/** The type's name: "Payment card". */
export function typeName(tpl: Template): string {
  return tData(tpl.label);
}

/** Plural, for the sidebar: "Payment cards". */
export function typePlural(tpl: Template): string {
  switch (tpl.id) {
    case "": return t("Logins");
    case "card": return t("Payment cards");
    case "wifi": return t("Wi-Fi networks");
    case "note": return t("Secure notes");
    case "identity": return t("Identities");
    case "bank": return t("Bank accounts");
    case "server": return t("Servers");
    case "license": return t("Software licenses");
    default: return typeName(tpl);
  }
}

/** Short name for the type chips in the editor: "Card". */
export function typeShort(tpl: Template): string {
  switch (tpl.id) {
    case "": return t("Login");
    case "card": return t("Card");
    case "wifi": return t("Wi-Fi");
    case "note": return t("Note");
    case "bank": return t("Bank");
    case "license": return t("License");
    default: return typeName(tpl);
  }
}

/** The editor's title: "New payment card", "Edit Wi-Fi network". */
export function editorTitle(tpl: Template, editing: boolean): string {
  switch (tpl.id) {
    case "card": return editing ? t("Edit payment card") : t("New payment card");
    case "wifi": return editing ? t("Edit Wi-Fi network") : t("New Wi-Fi network");
    case "note": return editing ? t("Edit secure note") : t("New secure note");
    case "identity": return editing ? t("Edit identity") : t("New identity");
    case "bank": return editing ? t("Edit bank account") : t("New bank account");
    case "server": return editing ? t("Edit server") : t("New server");
    case "license": return editing ? t("Edit software license") : t("New software license");
    default: return editing ? t("Edit entry") : t("New entry");
  }
}
