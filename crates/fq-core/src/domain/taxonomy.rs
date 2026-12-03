//! Categories, generation slots and built-in style tags.
//!
//! Category IDs are stable and stored; labels are display text and live in the translation
//! catalog (`category-<id>`). This is a starter vocabulary, not every kind of garment: "other"
//! and free tags cover the rest.

use serde::{Deserialize, Serialize};

/// Where a category goes in an outfit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Slot {
    /// Upper-body layer.
    Top,
    /// Trousers, shorts, skirts.
    Bottom,
    /// Dresses, jumpsuits, swimwear, sleepwear.
    Onepiece,
    /// Jackets and coats.
    Outerwear,
    /// Shoes (a pair counts once).
    Footwear,
    /// Accessories.
    Accessory,
    /// Base layers and intimates (never generated automatically).
    Base,
    /// Makeup, skincare, fragrance, tools (separate from garment counts).
    Cosmetic,
    /// Anything else (never generated automatically).
    Other,
}

/// A category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Category {
    /// Stable ID.
    pub id: &'static str,
    /// English label (the apps use the translation catalog).
    pub label: &'static str,
    /// Generation slot.
    pub slot: Slot,
}

const fn c(id: &'static str, label: &'static str, slot: Slot) -> Category {
    Category { id, label, slot }
}

/// Every category, in display order.
pub const CATEGORIES: &[Category] = &[
    c("tops", "Tops", Slot::Top),
    c("bottoms", "Trousers / jeans", Slot::Bottom),
    c("shorts", "Shorts", Slot::Bottom),
    c("skirts", "Skirts", Slot::Bottom),
    c("onepiece", "Dresses & one-pieces", Slot::Onepiece),
    c(
        "outerwear",
        "Jackets & coats (outer layers)",
        Slot::Outerwear,
    ),
    c("footwear", "Shoes", Slot::Footwear),
    c("accessories", "Accessories", Slot::Accessory),
    c("intimates", "Base layers & intimates", Slot::Base),
    c("activewear", "Activewear", Slot::Top),
    c("swimwear", "Swimwear", Slot::Onepiece),
    c("sleepwear", "Sleepwear", Slot::Onepiece),
    c("face", "Face makeup", Slot::Cosmetic),
    c("eyes", "Eyes & brows", Slot::Cosmetic),
    c("lips", "Lips", Slot::Cosmetic),
    c("nails", "Nails", Slot::Cosmetic),
    c("skincare", "Skin & body care", Slot::Cosmetic),
    c("hair", "Hair & grooming", Slot::Cosmetic),
    c("fragrance", "Fragrance", Slot::Cosmetic),
    c("tools", "Beauty tools", Slot::Cosmetic),
    c("other", "Other", Slot::Other),
];

/// Looks up a category by ID.
pub fn category(id: &str) -> Option<&'static Category> {
    CATEGORIES.iter().find(|c| c.id == id)
}

/// Built-in style tags. People can add their own; these are editable descriptors, not an
/// industry classification.
pub const STYLES: &[&str] = &[
    "Classic",
    "Minimalist",
    "Casual",
    "Streetwear",
    "Cottagecore",
    "Alternative",
    "Vintage",
    "Romantic",
    "Sporty",
    "Formal",
    "Bohemian",
    "Gothic",
    "Preppy",
    "Techwear",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_lookups_work() {
        let mut ids: Vec<_> = CATEGORIES.iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CATEGORIES.len());
        assert_eq!(category("skirts").unwrap().slot, Slot::Bottom);
        assert_eq!(category("lips").unwrap().slot, Slot::Cosmetic);
        assert!(category("capes").is_none());
    }
}
