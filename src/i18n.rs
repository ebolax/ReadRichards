//! Embedded catalogs for the AppKit thread. English is the default and fallback.
use objc2::rc::Retained;
use objc2_foundation::{NSLocale, NSString};
use serde::{Deserialize, Serialize};
use std::{cell::Cell, collections::BTreeMap, sync::LazyLock};

type Catalog = BTreeMap<String, String>;
static EN: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../locales/en.json")).expect("Invalid English catalog")
});
static TR: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../locales/tr.json")).expect("Invalid Turkish catalog")
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Language {
    #[default]
    En,
    Tr,
    System,
}

thread_local! {
    static ACTIVE: Cell<Language> = const { Cell::new(Language::En) };
}

impl Language {
    pub const OPTIONS: [(Self, &'static str); 3] = [
        (Self::En, "settings.english"),
        (Self::Tr, "settings.turkish"),
        (Self::System, "settings.system"),
    ];

    fn from_locale(locale: &str) -> Self {
        match locale.split(['-', '_']).next() {
            Some(code) if code.eq_ignore_ascii_case("tr") => Self::Tr,
            _ => Self::En,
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
    let catalog = if ACTIVE.get() == Language::Tr {
        &TR
    } else {
        &EN
    };
    catalog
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
    assert_eq!(Language::from_locale("fr_FR"), Language::En);
    assert!(EN.keys().eq(TR.keys()));
    let placeholders = |value: &str| {
        let mut fields: Vec<_> = value
            .split('{')
            .skip(1)
            .map(|part| part.split_once('}').unwrap().0.to_owned())
            .collect();
        fields.sort();
        fields
    };
    for (key, value) in EN.iter() {
        assert!(
            !value.trim().is_empty() && !TR[key].trim().is_empty(),
            "{key}"
        );
        assert_eq!(placeholders(value), placeholders(&TR[key]), "{key}");
    }
    assert_eq!(pages(1), "1 page");
    assert_eq!(pages(3), "3 pages");
}
