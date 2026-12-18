//! Catalog i18n (`vi` / `en`) nhúng vào binary từ `i18n/{vi,en}.toml`.

use std::collections::BTreeMap;

use crate::config::Language;

const VI_TOML: &str = include_str!("../../../i18n/vi.toml");
const EN_TOML: &str = include_str!("../../../i18n/en.toml");

#[derive(Debug, Clone)]
pub struct I18n {
    language: Language,
    entries: BTreeMap<String, String>,
}

impl I18n {
    pub fn new(language: Language) -> Self {
        let raw = match language {
            Language::Vi => VI_TOML,
            Language::En => EN_TOML,
        };
        let entries = parse_flat(raw);
        Self { language, entries }
    }

    pub const fn language(&self) -> Language {
        self.language
    }

    /// Tra chuỗi hiển thị theo khoá `section.key`; thiếu khoá trả lại chính khoá đó.
    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.entries.get(key).map(String::as_str).unwrap_or(key)
    }
}

fn parse_flat(raw: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(value) = raw.parse::<toml::Value>() else {
        return out;
    };
    if let Some(table) = value.as_table() {
        flatten_table("", table, &mut out);
    }
    out
}

fn flatten_table(prefix: &str, table: &toml::map::Map<String, toml::Value>, out: &mut BTreeMap<String, String>) {
    for (k, v) in table {
        let full = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        match v {
            toml::Value::String(s) => {
                out.insert(full, s.clone());
            }
            toml::Value::Table(sub) => flatten_table(&full, sub, out),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vi_and_en_have_identical_keys_and_no_ellipsis() {
        let vi = parse_flat(VI_TOML);
        let en = parse_flat(EN_TOML);
        assert!(!vi.is_empty());
        let vi_keys: Vec<_> = vi.keys().collect();
        let en_keys: Vec<_> = en.keys().collect();
        assert_eq!(vi_keys, en_keys, "vi.toml và en.toml phải cùng bộ khoá");

        // D-34: cấm dấu ba chấm trong mọi chuỗi giao diện.
        for (k, v) in vi.iter().chain(en.iter()) {
            assert!(!v.contains("...") && !v.contains('…'), "D-34: khoá '{k}' chứa dấu ba chấm: '{v}'");
        }
    }
}
