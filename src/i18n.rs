//! Embedded catalogs for the AppKit thread. English is the default and fallback.
use objc2::rc::Retained;
use objc2_foundation::{NSLocale, NSString};
use serde::{Deserialize, Serialize};
use std::{cell::Cell, collections::BTreeMap, sync::LazyLock};

type Catalog = BTreeMap<String, String>;
fn catalog(json: &'static str) -> Catalog {
    serde_json::from_str(json).expect("Invalid embedded language catalog")
}

static EN: LazyLock<Catalog> = LazyLock::new(|| catalog(include_str!("../locales/en.json")));
static TR: LazyLock<Catalog> = LazyLock::new(|| catalog(include_str!("../locales/tr.json")));
static DE: LazyLock<Catalog> = LazyLock::new(|| catalog(include_str!("../locales/de.json")));
static ES: LazyLock<Catalog> = LazyLock::new(|| catalog(include_str!("../locales/es.json")));
static FR: LazyLock<Catalog> = LazyLock::new(|| catalog(include_str!("../locales/fr.json")));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Language {
    #[default]
    En,
    Tr,
    De,
    Es,
    Fr,
    System,
}

thread_local! {
    static ACTIVE: Cell<Language> = const { Cell::new(Language::En) };
}

impl Language {
    pub const OPTIONS: [(Self, &'static str); 6] = [
        (Self::En, "settings.english"),
        (Self::Tr, "settings.turkish"),
        (Self::De, "settings.german"),
        (Self::Es, "settings.spanish"),
        (Self::Fr, "settings.french"),
        (Self::System, "settings.system"),
    ];

    fn from_locale(locale: &str) -> Self {
        let code = locale.split(['-', '_']).next().unwrap_or_default();
        match code.to_ascii_lowercase().as_str() {
            "tr" => Self::Tr,
            "de" => Self::De,
            "es" => Self::Es,
            "fr" => Self::Fr,
            _ => Self::En,
        }
    }

    fn catalog(self) -> &'static Catalog {
        match self {
            Self::En | Self::System => &EN,
            Self::Tr => &TR,
            Self::De => &DE,
            Self::Es => &ES,
            Self::Fr => &FR,
        }
    }

    pub fn apply(self) {
        ACTIVE.set(match self {
            Self::System => {
                let preferred = NSLocale::preferredLanguages()
                    .firstObject()
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                Self::from_locale(&preferred)
            }
            lang => lang,
        });
    }
}

pub(crate) fn t(key: &'static str) -> &'static str {
    ACTIVE
        .get()
        .catalog()
        .get(key)
        .or_else(|| EN.get(key))
        .map(String::as_str)
        .unwrap_or(key)
}

pub(crate) fn ns(key: &'static str) -> Retained<NSString> {
    NSString::from_str(t(key))
}

pub(crate) fn text(key: &'static str, values: &[(&str, String)]) -> String {
    let mut result = t(key).to_owned();
    for (name, value) in values {
        result = result.replace(&format!("{{{name}}}"), value);
    }
    result
}

pub(crate) fn pages(count: usize) -> String {
    text(
        if count == 1 {
            "pages.one"
        } else {
            "pages.other"
        },
        &[("count", count.to_string())],
    )
}

#[cfg(test)]
pub(crate) fn check_catalogs() {
    assert_eq!(Language::from_locale("tr-TR"), Language::Tr);
    assert_eq!(Language::from_locale("DE-at"), Language::De);
    assert_eq!(Language::from_locale("es-419"), Language::Es);
    assert_eq!(Language::from_locale("fr_CA"), Language::Fr);
    assert_eq!(Language::from_locale("it-IT"), Language::En);
    let placeholders = |value: &str| {
        let mut fields: Vec<_> = value
            .split('{')
            .skip(1)
            .map(|part| part.split_once('}').unwrap().0.to_owned())
            .collect();
        fields.sort();
        fields
    };
    for (index, (lang, name)) in Language::OPTIONS.into_iter().enumerate() {
        assert_eq!(lang as usize, index);
        let translations = lang.catalog();
        assert!(translations.contains_key(name));
        assert!(EN.keys().eq(translations.keys()), "{lang:?}");
        for (key, value) in EN.iter() {
            assert!(!translations[key].trim().is_empty(), "{lang:?} {key}");
            assert_eq!(
                placeholders(value),
                placeholders(&translations[key]),
                "{lang:?} {key}"
            );
        }
    }
    assert_eq!(pages(1), "1 page");
    assert_eq!(pages(3), "3 pages");
}
