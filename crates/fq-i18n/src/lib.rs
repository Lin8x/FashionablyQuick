//! FashionablyQuick message catalogs.
//!
//! Every user-facing string lives in `i18n/<locale>/fashionablyquick.ftl` at the repository root,
//! in [Fluent](https://projectfluent.org/) format, and is looked up by message ID. The catalogs are
//! compiled into the binary. English is the only locale today and is the fallback for any message
//! a translation lacks.
//!
//! ```
//! use fq_i18n::{Catalog, FluentArgs};
//!
//! let en = Catalog::new("en-US");
//! assert_eq!(en.get("nav-closet"), "Closet");
//! let mut args = FluentArgs::new();
//! args.set("count", 3);
//! assert_eq!(en.format("closet-item-count", Some(&args)), "3 items");
//! ```

use fluent_bundle::FluentResource;
use fluent_bundle::concurrent::FluentBundle;
use fluent_syntax::ast::Entry;
use unic_langid::{CharacterDirection, LanguageIdentifier};

pub use fluent_bundle::{FluentArgs, FluentValue};

/// The locale every other locale falls back to.
pub const FALLBACK_LOCALE: &str = "en";

/// The catalogs compiled into this build: (locale, Fluent source). Add new locales here.
const SOURCES: &[(&str, &str)] = &[("en", include_str!("../../../i18n/en/fashionablyquick.ftl"))];

/// The locales this build has translations for.
pub fn available_locales() -> Vec<&'static str> {
    SOURCES.iter().map(|(locale, _)| *locale).collect()
}

/// Fluent source of a locale's catalog, if this build has it.
pub fn source(locale: &str) -> Option<&'static str> {
    SOURCES.iter().find(|(l, _)| *l == locale).map(|(_, s)| *s)
}

/// Message IDs defined in a Fluent source, in file order. Terms (`-name`) are not included.
pub fn message_ids(source: &str) -> Vec<String> {
    let resource = parse(source);
    resource
        .entries()
        .filter_map(|entry| match entry {
            Entry::Message(m) => Some(m.id.name.to_string()),
            _ => None,
        })
        .collect()
}

/// Parse errors in a Fluent source, as readable strings. Empty when the source is valid.
pub fn parse_errors(source: &str) -> Vec<String> {
    match FluentResource::try_new(source.to_owned()) {
        Ok(_) => Vec::new(),
        Err((_, errors)) => errors.iter().map(|e| format!("{e:?}")).collect(),
    }
}

fn parse(source: &str) -> FluentResource {
    // A catalog with errors still yields every message that parsed; tests keep catalogs clean.
    FluentResource::try_new(source.to_owned()).unwrap_or_else(|(resource, _)| resource)
}

fn bundle(locale: &str, source: &str) -> FluentBundle<FluentResource> {
    let id: LanguageIdentifier = locale.parse().unwrap_or_default();
    // Bidi isolation marks protect right-to-left text around inserted values; left-to-right
    // locales don't need them, and they would end up as invisible characters in labels.
    let isolate = id.character_direction() == CharacterDirection::RTL;
    let mut b = FluentBundle::new_concurrent(vec![id]);
    b.set_use_isolating(isolate);
    // Duplicate IDs keep the first definition; tests reject duplicates.
    let _ = b.add_resource(parse(source));
    b
}

/// Picks the best available locale for a requested one: an exact match, then the same language,
/// then [`FALLBACK_LOCALE`].
pub fn negotiate(requested: &str) -> &'static str {
    let wanted: Option<LanguageIdentifier> = requested.replace('_', "-").parse().ok();
    let Some(wanted) = wanted else {
        return FALLBACK_LOCALE;
    };
    let mut same_language = None;
    for (locale, _) in SOURCES {
        let Ok(have) = locale.parse::<LanguageIdentifier>() else {
            continue;
        };
        if have == wanted {
            return locale;
        }
        if have.language == wanted.language && same_language.is_none() {
            same_language = Some(*locale);
        }
    }
    same_language.unwrap_or(FALLBACK_LOCALE)
}

/// Messages for one locale, falling back to English for anything it lacks.
pub struct Catalog {
    locale: &'static str,
    bundles: Vec<FluentBundle<FluentResource>>,
}

impl Catalog {
    /// A catalog for the best match to `requested` (a BCP 47 tag such as `en-US` or `pt_BR`).
    pub fn new(requested: &str) -> Self {
        let locale = negotiate(requested);
        let mut bundles = vec![bundle(locale, source(locale).unwrap_or_default())];
        if locale != FALLBACK_LOCALE {
            bundles.push(bundle(
                FALLBACK_LOCALE,
                source(FALLBACK_LOCALE).unwrap_or_default(),
            ));
        }
        Self { locale, bundles }
    }

    /// The locale this catalog chose.
    pub fn locale(&self) -> &'static str {
        self.locale
    }

    /// Whether a message exists in this locale or the fallback.
    pub fn has(&self, id: &str) -> bool {
        self.bundles.iter().any(|b| b.has_message(id))
    }

    /// A message without arguments. See [`Catalog::format`].
    pub fn get(&self, id: &str) -> String {
        self.format(id, None)
    }

    /// A message with arguments. A missing message returns its ID, so a gap shows up in the
    /// interface instead of crashing it; tests check that every ID the code uses exists.
    pub fn format(&self, id: &str, args: Option<&FluentArgs>) -> String {
        for b in &self.bundles {
            if let Some(pattern) = b.get_message(id).and_then(|m| m.value()) {
                let mut errors = Vec::new();
                return b.format_pattern(pattern, args, &mut errors).into_owned();
            }
        }
        id.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// IDs the apps rely on from the start. Grows as screens are built.
    const REQUIRED: &[&str] = &[
        "app-name",
        "nav-closet",
        "nav-today",
        "nav-outfits",
        "nav-inspiration",
        "nav-settings",
        "action-save",
        "action-cancel",
        "action-delete",
        "action-retry",
        "closet-item-count",
        "error-generic",
    ];

    #[test]
    fn every_catalog_parses_without_errors() {
        for (locale, src) in SOURCES {
            assert!(
                parse_errors(src).is_empty(),
                "{locale}: {:?}",
                parse_errors(src)
            );
        }
    }

    #[test]
    fn no_duplicate_ids() {
        for (locale, src) in SOURCES {
            let ids = message_ids(src);
            let unique: HashSet<_> = ids.iter().collect();
            assert_eq!(ids.len(), unique.len(), "{locale} defines an ID twice");
        }
    }

    #[test]
    fn translations_only_use_ids_english_defines() {
        let en: HashSet<_> = message_ids(source(FALLBACK_LOCALE).unwrap())
            .into_iter()
            .collect();
        for (locale, src) in SOURCES {
            for id in message_ids(src) {
                assert!(
                    en.contains(&id),
                    "{locale} has {id}, which English doesn't define"
                );
            }
        }
    }

    #[test]
    fn english_has_every_required_message() {
        let en = Catalog::new("en");
        for id in REQUIRED {
            assert!(en.has(id), "missing {id}");
            assert_ne!(en.get(id), *id);
        }
    }

    #[test]
    fn plurals() {
        let en = Catalog::new("en");
        let n = |count: i64| {
            let mut args = FluentArgs::new();
            args.set("count", count);
            en.format("closet-item-count", Some(&args))
        };
        assert_eq!(n(0), "No items yet");
        assert_eq!(n(1), "1 item");
        assert_eq!(n(2), "2 items");
    }

    #[test]
    fn negotiation_falls_back_to_english() {
        assert_eq!(negotiate("en-GB"), "en");
        assert_eq!(negotiate("en_US"), "en");
        assert_eq!(negotiate("fr-FR"), "en");
        assert_eq!(negotiate("not a locale!"), "en");
        assert_eq!(Catalog::new("de").locale(), "en");
    }

    #[test]
    fn missing_message_returns_its_id() {
        assert_eq!(Catalog::new("en").get("no-such-message"), "no-such-message");
    }

    /// Every ID the core can hand to an app has an English message.
    #[test]
    fn every_core_message_id_has_english_text() {
        use fq_core::domain::{
            CATEGORIES, STYLES, VALIDATION_CODES, cohesion::COHESION_LEVELS, generate,
        };
        let en = Catalog::new("en");
        let mut ids: Vec<String> = Vec::new();
        ids.extend(CATEGORIES.iter().map(|c| format!("category-{}", c.id)));
        ids.extend(STYLES.iter().map(|s| format!("style-{}", s.to_lowercase())));
        for l in COHESION_LEVELS {
            ids.push(format!("cohesion-{}", l.key));
            ids.push(format!("cohesion-{}-description", l.key));
        }
        ids.extend(
            [
                "automatic",
                "tonal",
                "analogous",
                "complementary",
                "triadic",
            ]
            .map(|h| format!("harmony-{h}")),
        );
        ids.extend(
            generate::SHORTFALLS
                .iter()
                .map(|m| generate::shortfall_message_id(m)),
        );
        ids.extend(
            generate::GenerationError::all()
                .iter()
                .map(|e| e.message_id().to_string()),
        );
        ids.extend(
            [generate::Notice::NoMatch, generate::Notice::ClosestMatch]
                .map(|n| n.message_id().to_string()),
        );
        ids.extend(
            VALIDATION_CODES
                .iter()
                .map(|c| format!("validation-{}", c.replace('_', "-"))),
        );
        let missing: Vec<_> = ids.iter().filter(|id| !en.has(id)).collect();
        assert!(missing.is_empty(), "missing English messages: {missing:?}");
    }

    /// The web app's own catalog (i18n/en/web.ftl) parses and doesn't redefine core IDs.
    #[test]
    fn web_catalog_is_valid_and_separate() {
        let web = include_str!("../../../i18n/en/web.ftl");
        assert!(parse_errors(web).is_empty(), "{:?}", parse_errors(web));
        let core: HashSet<_> = message_ids(source(FALLBACK_LOCALE).unwrap())
            .into_iter()
            .collect();
        let mut seen = HashSet::new();
        for id in message_ids(web) {
            assert!(!core.contains(&id), "web.ftl redefines {id}");
            assert!(seen.insert(id.clone()), "web.ftl defines {id} twice");
        }
    }

    #[test]
    fn catalog_is_send_and_sync() {
        fn check<T: Send + Sync>() {}
        check::<Catalog>();
    }
}
