//! The closet's data model: taxonomy, items, outfits, profile, wear history, and validation.
//!
//! Ported from the 0.1.0 app's `packages/contracts/domain.js` (zod schemas). Field names
//! serialize in camelCase so JSON v0 exports read directly. Validation reports every problem
//! with a field path and a stable code; apps turn codes into translated text.

pub mod cohesion;
pub mod generate;
pub mod ideas;
pub mod palette;
pub mod taxonomy;

use serde::{Deserialize, Serialize};
pub use taxonomy::{CATEGORIES, Category, STYLES, Slot, category};

/// Default primary color when none is set (a neutral warm grey).
pub const DEFAULT_COLOR: &str = "#b8a596";

/// One validation problem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldError {
    /// Field path, for example `name` or `tags[3]`.
    pub field: String,
    /// Stable code, for example `required`, `too_long`, `invalid_color`.
    pub code: &'static str,
}

/// Every validation code, for checking translations (`validation-<code with hyphens>`).
pub const VALIDATION_CODES: &[&str] = &[
    "required",
    "too_long",
    "too_many",
    "invalid_color",
    "invalid_date",
    "unknown_category",
    "invalid_id",
    "duplicate",
    "out_of_range",
    "invalid_choice",
    "unknown_measurement",
    "consent_required",
];

/// All problems found in a value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid: {}", .0.iter().map(|e| format!("{} ({})", e.field, e.code)).collect::<Vec<_>>().join(", "))]
pub struct ValidationErrors(pub Vec<FieldError>);

#[derive(Default)]
struct Check(Vec<FieldError>);

impl Check {
    fn fail(&mut self, field: impl Into<String>, code: &'static str) {
        self.0.push(FieldError {
            field: field.into(),
            code,
        });
    }
    fn max_chars(&mut self, field: &str, v: &str, max: usize) {
        if v.chars().count() > max {
            self.fail(field, "too_long");
        }
    }
    fn color(&mut self, field: &str, v: &str, optional: bool) {
        if !(optional && v.is_empty()) && !is_hex_color(v) {
            self.fail(field, "invalid_color");
        }
    }
    fn date(&mut self, field: &str, v: &str) {
        if !v.is_empty() && !is_date(v) {
            self.fail(field, "invalid_date");
        }
    }
    fn done(self) -> Result<(), ValidationErrors> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(ValidationErrors(self.0))
        }
    }
}

/// `#rrggbb` (either case).
pub fn is_hex_color(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// A real calendar date written `YYYY-MM-DD`.
pub fn is_date(v: &str) -> bool {
    let b = v.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !digits(0..4)
        || !digits(5..7)
        || !digits(8..10)
    {
        return false;
    }
    // All ASCII from here, so slicing is safe.
    let n = |r: std::ops::Range<usize>| v[r].parse::<u32>().unwrap_or(0);
    let (y, m, d) = (n(0..4), n(5..7), n(8..10));
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

/// Trims and collapses surrounding whitespace the way the 0.1.0 schemas did (`trim()`).
fn trimmed(v: &mut String) {
    let t = v.trim();
    if t.len() != v.len() {
        *v = t.to_owned();
    }
}

/// Availability of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Available to wear.
    #[default]
    Active,
    /// In the wash.
    Laundry,
    /// Lent out, at the tailor, packed away.
    Unavailable,
    /// Kept for history, no longer worn.
    Archived,
}

/// A photo attached to an item. The image itself is stored separately, encrypted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoRef {
    /// Photo ID (UUID).
    pub id: String,
    /// MIME type of the original.
    #[serde(default = "png")]
    pub mime: String,
}

fn png() -> String {
    "image/png".into()
}

fn default_color() -> String {
    DEFAULT_COLOR.into()
}

fn yes() -> bool {
    true
}

/// A piece of clothing, footwear, accessory or cosmetic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Immutable ID (UUID).
    pub id: String,
    /// Required, 1 to 160 characters.
    pub name: String,
    /// Category ID from [`CATEGORIES`], if set.
    #[serde(default)]
    pub category_id: Option<String>,
    /// Brand.
    #[serde(default)]
    pub brand: String,
    /// Size label, kept as written ("M", "38", "W32 L30").
    #[serde(default)]
    pub size: String,
    /// Material, as the person describes it.
    #[serde(default)]
    pub fabric: String,
    /// Primary color, `#rrggbb`.
    #[serde(default = "default_color")]
    pub color: String,
    /// Secondary color, `#rrggbb`, or empty for a single-color piece.
    #[serde(default)]
    pub secondary_color: String,
    /// Free tags, up to 50 of up to 64 characters.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Style tags, up to 20.
    #[serde(default)]
    pub styles: Vec<String>,
    /// Occasion, free text.
    #[serde(default)]
    pub occasion: String,
    /// Availability.
    #[serde(default)]
    pub status: Status,
    /// Notes, up to 10,000 characters.
    #[serde(default)]
    pub notes: String,
    /// Marked as a favorite.
    #[serde(default)]
    pub favorite: bool,
    /// Cosmetic shade name or number.
    #[serde(default)]
    pub shade: String,
    /// Cosmetic finish (matte, satin, ...).
    #[serde(default)]
    pub finish: String,
    /// Date opened, `YYYY-MM-DD` or empty.
    #[serde(default)]
    pub opened_on: String,
    /// Printed expiry date, `YYYY-MM-DD` or empty. Expired items are never suggested.
    #[serde(default)]
    pub expires_on: String,
    /// The person avoids this product; never suggested.
    #[serde(default)]
    pub avoid: bool,
    /// Show the background-removed cutout (on by default).
    #[serde(default = "yes")]
    pub remove_background: bool,
    /// Garment measurements as the person wrote them, up to 3,000 characters.
    #[serde(default)]
    pub garment_measurements: String,
    /// Photos, at most eight.
    #[serde(default)]
    pub photos: Vec<PhotoRef>,
}

impl Item {
    /// A new item with defaults and a fresh ID.
    pub fn new(name: &str) -> Self {
        Self {
            id: new_id(),
            name: name.into(),
            category_id: None,
            brand: String::new(),
            size: String::new(),
            fabric: String::new(),
            color: default_color(),
            secondary_color: String::new(),
            tags: Vec::new(),
            styles: Vec::new(),
            occasion: String::new(),
            status: Status::Active,
            notes: String::new(),
            favorite: false,
            shade: String::new(),
            finish: String::new(),
            opened_on: String::new(),
            expires_on: String::new(),
            avoid: false,
            remove_background: true,
            garment_measurements: String::new(),
            photos: Vec::new(),
        }
    }

    /// The generation slot of this item's category.
    pub fn slot(&self) -> Option<Slot> {
        self.category_id
            .as_deref()
            .and_then(category)
            .map(|c| c.slot)
    }

    /// Trims text fields and checks every rule. Returns all problems at once.
    pub fn normalize_and_validate(&mut self) -> Result<(), ValidationErrors> {
        for f in [
            &mut self.name,
            &mut self.brand,
            &mut self.size,
            &mut self.fabric,
            &mut self.occasion,
            &mut self.shade,
            &mut self.finish,
        ] {
            trimmed(f);
        }
        for t in self.tags.iter_mut().chain(self.styles.iter_mut()) {
            trimmed(t);
        }
        let mut c = Check::default();
        if uuid::Uuid::parse_str(&self.id).is_err() {
            c.fail("id", "invalid_id");
        }
        if self.name.is_empty() {
            c.fail("name", "required");
        }
        c.max_chars("name", &self.name, 160);
        if let Some(cat) = &self.category_id
            && category(cat).is_none()
        {
            c.fail("categoryId", "unknown_category");
        }
        for (field, v) in [
            ("brand", &self.brand),
            ("size", &self.size),
            ("fabric", &self.fabric),
            ("occasion", &self.occasion),
            ("shade", &self.shade),
            ("finish", &self.finish),
        ] {
            c.max_chars(field, v, 160);
        }
        c.color("color", &self.color, false);
        c.color("secondaryColor", &self.secondary_color, true);
        if self.tags.len() > 50 {
            c.fail("tags", "too_many");
        }
        for (i, t) in self.tags.iter().enumerate() {
            if t.is_empty() {
                c.fail(format!("tags[{i}]"), "required");
            }
            c.max_chars(&format!("tags[{i}]"), t, 64);
        }
        if self.styles.len() > 20 {
            c.fail("styles", "too_many");
        }
        for (i, t) in self.styles.iter().enumerate() {
            if t.is_empty() {
                c.fail(format!("styles[{i}]"), "required");
            }
            c.max_chars(&format!("styles[{i}]"), t, 64);
        }
        c.max_chars("notes", &self.notes, 10_000);
        c.date("openedOn", &self.opened_on);
        c.date("expiresOn", &self.expires_on);
        c.max_chars("garmentMeasurements", &self.garment_measurements, 3_000);
        if self.photos.len() > 8 {
            c.fail("photos", "too_many");
        }
        for (i, p) in self.photos.iter().enumerate() {
            if uuid::Uuid::parse_str(&p.id).is_err() {
                c.fail(format!("photos[{i}].id"), "invalid_id");
            }
        }
        c.done()
    }
}

/// An item an outfit once referenced that has since been deleted. Keeps the name visible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingItem {
    /// The deleted item's ID.
    pub id: String,
    /// Its name at deletion.
    pub name: String,
}

/// A named composition of items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outfit {
    /// Immutable ID (UUID).
    pub id: String,
    /// Required, 1 to 160 characters.
    pub name: String,
    /// Item IDs, unique, at most 30.
    #[serde(default)]
    pub item_ids: Vec<String>,
    /// Occasion, free text.
    #[serde(default)]
    pub occasion: String,
    /// Notes, up to 10,000 characters.
    #[serde(default)]
    pub notes: String,
    /// Items that were deleted after the outfit was saved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_items: Vec<MissingItem>,
}

impl Outfit {
    /// Trims text and checks every rule.
    pub fn normalize_and_validate(&mut self) -> Result<(), ValidationErrors> {
        trimmed(&mut self.name);
        trimmed(&mut self.occasion);
        let mut c = Check::default();
        if uuid::Uuid::parse_str(&self.id).is_err() {
            c.fail("id", "invalid_id");
        }
        if self.name.is_empty() {
            c.fail("name", "required");
        }
        c.max_chars("name", &self.name, 160);
        c.max_chars("occasion", &self.occasion, 160);
        c.max_chars("notes", &self.notes, 10_000);
        if self.item_ids.len() > 30 {
            c.fail("itemIds", "too_many");
        }
        let mut seen = std::collections::HashSet::new();
        for (i, id) in self.item_ids.iter().enumerate() {
            if uuid::Uuid::parse_str(id).is_err() {
                c.fail(format!("itemIds[{i}]"), "invalid_id");
            }
            if !seen.insert(id) {
                c.fail(format!("itemIds[{i}]"), "duplicate");
            }
        }
        if self.missing_items.len() > 1000 {
            c.fail("missingItems", "too_many");
        }
        for (i, m) in self.missing_items.iter().enumerate() {
            c.max_chars(&format!("missingItems[{i}].name"), &m.name, 160);
        }
        c.done()
    }
}

/// Length unit for body measurements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    /// Centimeters.
    #[default]
    Cm,
    /// Inches.
    In,
}

/// Body measurement names the profile accepts.
pub const MEASUREMENTS: &[&str] = &[
    "height", "chest", "waist", "hip", "inseam", "shoulder", "foot",
];

/// Optional body measurements. Reference data only: nothing requires them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// Unit the values are in.
    #[serde(default)]
    pub unit: Unit,
    /// Measurement name to positive value (at most 5,000).
    #[serde(default)]
    pub measurements: std::collections::BTreeMap<String, f64>,
}

impl Profile {
    /// Checks every rule.
    pub fn validate(&self) -> Result<(), ValidationErrors> {
        let mut c = Check::default();
        for (k, v) in &self.measurements {
            if !MEASUREMENTS.contains(&k.as_str()) {
                c.fail(format!("measurements.{k}"), "unknown_measurement");
            } else if !(v.is_finite() && *v > 0.0 && *v <= 5000.0) {
                c.fail(format!("measurements.{k}"), "out_of_range");
            }
        }
        c.done()
    }
}

/// An item as it was when worn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WornItem {
    /// Item ID.
    pub id: String,
    /// Item name at the time.
    pub name: String,
}

/// A day something was worn. Snapshots stay intact if items are later deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WearEvent {
    /// Immutable ID (UUID).
    pub id: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// What was worn, 1 to 30 items.
    pub items: Vec<WornItem>,
}

impl WearEvent {
    /// Checks every rule.
    pub fn validate(&self) -> Result<(), ValidationErrors> {
        let mut c = Check::default();
        if uuid::Uuid::parse_str(&self.id).is_err() {
            c.fail("id", "invalid_id");
        }
        if !is_date(&self.date) {
            c.fail("date", "invalid_date");
        }
        if self.items.is_empty() {
            c.fail("items", "required");
        }
        if self.items.len() > 30 {
            c.fail("items", "too_many");
        }
        for (i, w) in self.items.iter().enumerate() {
            c.max_chars(&format!("items[{i}].name"), &w.name, 160);
        }
        c.done()
    }
}

/// A new random ID (UUID v4), the format every record uses.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_defaults_match_the_0_1_0_schema() {
        let i: Item =
            serde_json::from_str(r#"{"id":"7d3f1b0a-9c55-4a51-9f0e-5c2a1d7b8e11","name":"Shirt"}"#)
                .unwrap();
        assert_eq!(i.color, "#b8a596");
        assert_eq!(i.status, Status::Active);
        assert!(i.remove_background);
        assert_eq!(i.category_id, None);
        assert!(i.secondary_color.is_empty());
    }

    #[test]
    fn item_validation() {
        let mut i = Item::new("  Favorite shirt  ");
        i.normalize_and_validate().unwrap();
        assert_eq!(i.name, "Favorite shirt");
        let mut blank = Item::new("   ");
        let e = blank.normalize_and_validate().unwrap_err();
        assert_eq!(
            e.0[0],
            FieldError {
                field: "name".into(),
                code: "required"
            }
        );
        let mut bad = Item::new("x");
        bad.color = "red".into();
        bad.secondary_color = "#12345".into();
        bad.category_id = Some("capes".into());
        bad.expires_on = "2026-02-30".into();
        bad.tags = vec!["ok".into(), " ".into(), "x".repeat(65)];
        let codes: Vec<_> = bad
            .normalize_and_validate()
            .unwrap_err()
            .0
            .into_iter()
            .map(|e| (e.field, e.code))
            .collect();
        assert!(codes.contains(&("color".into(), "invalid_color")));
        assert!(codes.contains(&("secondaryColor".into(), "invalid_color")));
        assert!(codes.contains(&("categoryId".into(), "unknown_category")));
        assert!(codes.contains(&("expiresOn".into(), "invalid_date")));
        assert!(codes.contains(&("tags[1]".into(), "required")));
        assert!(codes.contains(&("tags[2]".into(), "too_long")));
    }

    #[test]
    fn dates() {
        assert!(is_date("2024-02-29"));
        assert!(!is_date("2023-02-29"));
        assert!(!is_date("2026-13-01"));
        assert!(!is_date("2026-1-01"));
        assert!(!is_date("26-01-01xx"));
        assert!(!is_date("2026-01-+1"));
        assert!(!is_date("2026-\u{e9}-01"), "multibyte input must not panic");
        assert!(!is_date("2026-00-10"));
    }

    #[test]
    fn outfits_reject_duplicates_and_bad_ids() {
        let id = new_id();
        let mut o = Outfit {
            id: new_id(),
            name: "Work".into(),
            item_ids: vec![id.clone(), id],
            occasion: String::new(),
            notes: String::new(),
            missing_items: vec![],
        };
        assert_eq!(
            o.normalize_and_validate().unwrap_err().0[0].code,
            "duplicate"
        );
        o.item_ids = vec!["nope".into()];
        assert_eq!(
            o.normalize_and_validate().unwrap_err().0[0].code,
            "invalid_id"
        );
    }

    #[test]
    fn profile_measurements_are_optional_and_bounded() {
        let mut p = Profile::default();
        p.validate().unwrap();
        p.measurements.insert("waist".into(), 80.0);
        p.validate().unwrap();
        p.measurements.insert("weight".into(), 70.0);
        p.measurements.insert("hip".into(), -1.0);
        assert_eq!(p.validate().unwrap_err().0.len(), 2);
    }

    #[test]
    fn wear_events_need_a_real_date_and_items() {
        let w = WearEvent {
            id: new_id(),
            date: "2026-12-03".into(),
            items: vec![WornItem {
                id: new_id(),
                name: "Shirt".into(),
            }],
        };
        w.validate().unwrap();
        let bad = WearEvent {
            date: "yesterday".into(),
            items: vec![],
            ..w
        };
        assert_eq!(bad.validate().unwrap_err().0.len(), 2);
    }
}
