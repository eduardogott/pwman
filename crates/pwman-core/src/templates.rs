//! Entry types ("templates"): a login, a payment card, a Wi-Fi network, a secure note...
//!
//! A template only decides how an entry is shown and edited: which of the standard fields
//! (username, password, website, 2FA) it uses and which custom fields it starts with. The
//! data itself is stored like any other entry, with the type's id in `Entry::template` and
//! the extra values as ordinary custom fields, so nothing is lost if a type is changed.

use serde::Serialize;

/// How a custom field is edited and displayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldKind {
    Text,
    Multiline,
    /// One of `options`.
    Select,
    /// Digits shown in groups of four.
    CardNumber,
    /// MM/YY.
    Expiry,
    /// Short numeric secret.
    Pin,
    Email,
    Phone,
    Date,
}

#[derive(Clone, Debug, Serialize)]
pub struct FieldSpec {
    pub name: &'static str,
    pub kind: FieldKind,
    pub hidden: bool,
    pub placeholder: &'static str,
    pub options: &'static [&'static str],
}

const fn field(name: &'static str, kind: FieldKind, hidden: bool, placeholder: &'static str) -> FieldSpec {
    FieldSpec { name, kind, hidden, placeholder, options: &[] }
}

const fn select(name: &'static str, options: &'static [&'static str]) -> FieldSpec {
    FieldSpec { name, kind: FieldKind::Select, hidden: false, placeholder: "", options }
}

#[derive(Clone, Debug, Serialize)]
pub struct Template {
    /// Stored in `Entry::template`; "" for logins.
    pub id: &'static str,
    pub label: &'static str,
    /// Icon name used by the UI.
    pub icon: &'static str,
    pub title_placeholder: &'static str,
    /// Label for each standard field, or `None` when this type doesn't use it.
    pub username: Option<&'static str>,
    pub password: Option<&'static str>,
    pub url: Option<&'static str>,
    pub notes: &'static str,
    pub totp: bool,
    pub fields: &'static [FieldSpec],
}

use FieldKind::*;

pub const TEMPLATES: &[Template] = &[
    Template {
        id: "",
        label: "Login",
        icon: "key",
        title_placeholder: "e.g. Email, Online bank",
        username: Some("Username"),
        password: Some("Password"),
        url: Some("Website"),
        notes: "Notes",
        totp: true,
        fields: &[],
    },
    Template {
        id: "card",
        label: "Payment card",
        icon: "card",
        title_placeholder: "e.g. Visa (personal)",
        username: None,
        password: None,
        url: Some("Card issuer website"),
        notes: "Notes",
        totp: false,
        fields: &[
            field("Cardholder name", Text, false, "Name as printed on the card"),
            field("Card number", CardNumber, true, "0000 0000 0000 0000"),
            field("Expiry date", Expiry, false, "MM/YY"),
            field("Security code", Pin, true, "CVV / CVC"),
            field("PIN", Pin, true, ""),
            field("Issuer", Text, false, "e.g. bank name"),
        ],
    },
    Template {
        id: "wifi",
        label: "Wi-Fi network",
        icon: "wifi",
        title_placeholder: "e.g. Home Wi-Fi",
        username: None,
        password: Some("Wi-Fi password"),
        url: None,
        notes: "Notes",
        totp: false,
        fields: &[
            field("Network name", Text, false, "SSID"),
            select("Security", &["WPA2/WPA3", "WPA3", "WPA2", "WPA", "WEP", "Open"]),
            select("Hidden network", &["No", "Yes"]),
        ],
    },
    Template {
        id: "note",
        label: "Secure note",
        icon: "note",
        title_placeholder: "e.g. Safe combination",
        username: None,
        password: None,
        url: None,
        notes: "Note",
        totp: false,
        fields: &[],
    },
    Template {
        id: "identity",
        label: "Identity",
        icon: "id",
        title_placeholder: "e.g. Passport, Driver's license",
        username: None,
        password: None,
        url: None,
        notes: "Notes",
        totp: false,
        fields: &[
            field("Full name", Text, false, ""),
            field("Document number", Text, true, ""),
            field("Issued by", Text, false, ""),
            field("Issue date", Date, false, "YYYY-MM-DD"),
            field("Expiry date", Date, false, "YYYY-MM-DD"),
            field("Date of birth", Date, false, "YYYY-MM-DD"),
            field("Tax number", Text, true, ""),
            field("Email", Email, false, ""),
            field("Phone", Phone, false, ""),
            field("Address", Multiline, false, ""),
        ],
    },
    Template {
        id: "bank",
        label: "Bank account",
        icon: "bank",
        title_placeholder: "e.g. Checking account",
        username: Some("Online banking username"),
        password: Some("Online banking password"),
        url: Some("Online banking website"),
        notes: "Notes",
        totp: true,
        fields: &[
            field("Account holder", Text, false, ""),
            field("Account number", Text, true, ""),
            field("Branch / routing number", Text, false, ""),
            field("IBAN", Text, false, ""),
            field("SWIFT / BIC", Text, false, ""),
            field("PIN", Pin, true, ""),
        ],
    },
    Template {
        id: "server",
        label: "Server",
        icon: "server",
        title_placeholder: "e.g. Home NAS",
        username: Some("Username"),
        password: Some("Password"),
        url: Some("Host / address"),
        notes: "Notes",
        totp: true,
        fields: &[field("Port", Text, false, "22"), field("SSH private key", Multiline, true, "")],
    },
    Template {
        id: "license",
        label: "Software license",
        icon: "license",
        title_placeholder: "e.g. Photo editor",
        username: None,
        password: None,
        url: Some("Product website"),
        notes: "Notes",
        totp: false,
        fields: &[
            field("License key", Multiline, true, ""),
            field("Licensed to", Text, false, ""),
            field("Registered email", Email, false, ""),
            field("Order number", Text, false, ""),
            field("Purchase date", Date, false, "YYYY-MM-DD"),
        ],
    },
];

/// The template for a (normalized) id. Unknown ids from newer versions fall back to "Login".
pub fn find(id: &str) -> &'static Template {
    TEMPLATES.iter().find(|t| t.id == id).unwrap_or(&TEMPLATES[0])
}

/// Whether the field `name` is a secret in this type (e.g. "Card number" on a card).
pub fn is_hidden_field(template_id: &str, name: &str) -> bool {
    let name = name.trim();
    find(template_id).fields.iter().any(|f| f.hidden && f.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{TEMPLATES as IDS, normalize_template};

    #[test]
    fn every_known_type_has_a_template() {
        for id in IDS {
            let id = normalize_template(id);
            assert_eq!(find(&id).id, id, "{id}");
        }
        assert_eq!(TEMPLATES.len(), IDS.len());
        assert_eq!(find("something-new").label, "Login");
        assert!(is_hidden_field("card", " card NUMBER "));
        assert!(!is_hidden_field("card", "Issuer"));
        assert!(!is_hidden_field("", "PIN"));
    }

    #[test]
    fn templates_match_totp_support() {
        for t in TEMPLATES {
            let e = crate::models::Entry { template: t.id.into(), ..crate::models::Entry::new("x") };
            assert_eq!(e.supports_totp(), t.totp, "{}", t.label);
        }
    }

    #[test]
    fn field_names_are_unique() {
        for t in TEMPLATES {
            let mut names: Vec<String> = t.fields.iter().map(|f| f.name.to_lowercase()).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), t.fields.len(), "{}", t.label);
        }
    }
}
