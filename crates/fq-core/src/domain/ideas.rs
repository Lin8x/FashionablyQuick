//! Inspiration search requests.
//!
//! Ported from the 0.1.0 app's `packages/contracts/ideas.js`. A search goes to Wikimedia Commons
//! or Openverse only after an explicit tap (`online_consent`), and carries only the words and
//! filters typed here: never inventory, photos, measurements or account details.

use super::{FieldError, ValidationErrors};
use serde::{Deserialize, Serialize};

/// What to look for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum IdeaCategory {
    /// Whole outfits.
    #[default]
    Outfit,
    /// Tops.
    Tops,
    /// Bottoms.
    Bottoms,
    /// Dresses.
    Dresses,
    /// Outerwear.
    Outerwear,
    /// Footwear.
    Footwear,
    /// Accessories.
    Accessories,
    /// Cosmetics.
    Cosmetics,
}

impl IdeaCategory {
    fn search_words(self) -> &'static str {
        match self {
            IdeaCategory::Outfit => "outfit",
            IdeaCategory::Tops => "shirt",
            IdeaCategory::Bottoms => "pants shorts skirt",
            IdeaCategory::Dresses => "dress",
            IdeaCategory::Outerwear => "jacket coat",
            IdeaCategory::Footwear => "shoes",
            IdeaCategory::Accessories => "fashion accessories",
            IdeaCategory::Cosmetics => "makeup cosmetics",
        }
    }
}

/// Image source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    /// Wikimedia Commons.
    #[default]
    Wikimedia,
    /// Openverse.
    Openverse,
}

/// An Inspiration search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct IdeaSearch {
    /// Optional tags, 0 to 10, each 1 to 40 characters. None is required.
    pub tags: Vec<String>,
    /// Free text, up to 80 characters.
    pub keywords: String,
    /// Style, up to 40 characters.
    pub style: String,
    /// Occasion, up to 40 characters.
    pub occasion: String,
    /// Color, up to 30 characters.
    pub color: String,
    /// What to look for.
    pub category: IdeaCategory,
    /// Image source.
    pub provider: Provider,
    /// Result page, 1 to 20.
    pub page: u8,
    /// The person tapped Explore. Without it nothing is sent.
    pub online_consent: bool,
}

impl IdeaSearch {
    /// Trims, lowercases and de-duplicates tags, then checks every rule.
    pub fn normalize_and_validate(&mut self) -> Result<(), ValidationErrors> {
        let mut errs = Vec::new();
        let mut fail = |field: String, code| errs.push(FieldError { field, code });
        if self.page == 0 {
            self.page = 1;
        }
        let mut tags: Vec<String> = Vec::new();
        for (i, t) in self.tags.iter().enumerate() {
            let t = t.trim();
            if t.is_empty() {
                fail(format!("tags[{i}]"), "required");
            } else if t.chars().count() > 40 {
                fail(format!("tags[{i}]"), "too_long");
            }
            let lower = t.to_lowercase();
            if !tags.contains(&lower) {
                tags.push(lower);
            }
        }
        if self.tags.len() > 10 {
            fail("tags".into(), "too_many");
        }
        self.tags = tags;
        for (field, v, max) in [
            ("keywords", &mut self.keywords, 80),
            ("style", &mut self.style, 40),
            ("occasion", &mut self.occasion, 40),
            ("color", &mut self.color, 30),
        ] {
            *v = v.trim().to_owned();
            if v.chars().count() > max {
                fail(field.into(), "too_long");
            }
        }
        if !(1..=20).contains(&self.page) {
            fail("page".into(), "out_of_range");
        }
        if !self.online_consent {
            fail("onlineConsent".into(), "consent_required");
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(ValidationErrors(errs))
        }
    }

    /// The query text sent to the provider: category words, tags, then the filters.
    pub fn query(&self) -> String {
        std::iter::once(self.category.search_words())
            .chain(self.tags.iter().map(String::as_str))
            .chain([
                self.keywords.as_str(),
                self.style.as_str(),
                self.occasion.as_str(),
                self.color.as_str(),
            ])
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search() -> IdeaSearch {
        IdeaSearch {
            online_consent: true,
            ..Default::default()
        }
    }

    #[test]
    fn broad_searches_are_allowed_and_tags_are_optional() {
        let mut s = search();
        s.normalize_and_validate().unwrap();
        assert_eq!(s.query(), "outfit");
    }

    #[test]
    fn consent_is_required() {
        let mut s = IdeaSearch::default();
        assert_eq!(
            s.normalize_and_validate().unwrap_err().0[0].code,
            "consent_required"
        );
    }

    #[test]
    fn tags_are_bounded_lowercased_and_deduplicated() {
        let mut s = IdeaSearch {
            tags: vec![" Linen ".into(), "linen".into(), "Summer".into()],
            ..search()
        };
        s.normalize_and_validate().unwrap();
        assert_eq!(s.tags, ["linen", "summer"]);
        let mut many = IdeaSearch {
            tags: (0..11).map(|i| format!("t{i}")).collect(),
            ..search()
        };
        assert!(many.normalize_and_validate().is_err());
        let mut long = IdeaSearch {
            tags: vec!["x".repeat(41)],
            ..search()
        };
        assert!(long.normalize_and_validate().is_err());
    }

    #[test]
    fn query_carries_only_what_was_typed() {
        let mut s = IdeaSearch {
            category: IdeaCategory::Footwear,
            tags: vec!["Chelsea".into()],
            keywords: "boots".into(),
            color: "brown".into(),
            ..search()
        };
        s.normalize_and_validate().unwrap();
        assert_eq!(s.query(), "shoes chelsea boots brown");
    }

    #[test]
    fn unknown_fields_are_rejected() {
        assert!(
            serde_json::from_str::<IdeaSearch>(r#"{"onlineConsent":true,"inventory":[]}"#).is_err()
        );
    }
}
