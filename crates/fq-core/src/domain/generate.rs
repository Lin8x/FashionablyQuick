//! Outfit generation: a seeded, bounded beam search over available inventory.
//!
//! Ported from the 0.1.0 app's `generate()` in `packages/contracts/domain.js` (algorithm
//! `cohesion-0.3`), keeping its random-number sequence and evaluation order, so the same seed and
//! closet give the same outfit as 0.1.0 did. Rules:
//!
//! - Only available items: active, not avoided, not expired, not excluded.
//! - Strict by default: if counts, layers, occasion, lower-half type, style or color can't all be
//!   met, no outfit is returned. `allow_partial` returns the closest match with its shortfalls.
//!   Exclusions, availability and contradictory locks stay hard either way.
//! - Bounded: at most 200 candidates per slot, 24 expansions per state, 12 retained states and
//!   5,000 evaluated compositions. A bounded failure is not proof no combination exists.
//! - Cosmetics never fill garment slots; they are added separately when enabled.

use super::cohesion::{
    COHESION_LEVELS, CohesionScore, CohesionSettings, ColorHarmony, Scorer, style_affinity,
};
use super::{Item, Slot, Status, ValidationErrors};
use serde::{Deserialize, Serialize};

/// The algorithm version reported with every result.
pub const ALGORITHM_VERSION: &str = "cohesion-0.3";
/// Candidates kept per slot.
pub const MAX_CANDIDATES_PER_SLOT: usize = 200;
/// Choices expanded from each search state.
pub const MAX_EXPANSIONS_PER_STATE: usize = 24;
/// States kept between steps.
pub const MAX_RETAINED_STATES: usize = 12;
/// Compositions evaluated per request.
pub const MAX_COMPOSITIONS: usize = 5000;

/// Explicit layer counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layers {
    /// Tops, 0 to 3.
    pub top: u8,
    /// Jackets and coats, 0 to 3.
    pub outerwear: u8,
    /// Lower-half pieces, 0 to 2.
    pub bottom: u8,
    /// One-pieces, 0 or 1.
    pub onepiece: u8,
    /// Shoes, 0 or 1.
    pub footwear: u8,
    /// Accessories, 0 to 5 (extra total pieces also become accessories).
    pub accessory: u8,
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            top: 1,
            outerwear: 0,
            bottom: 1,
            onepiece: 0,
            footwear: 1,
            accessory: 0,
        }
    }
}

/// Which kind of lower-half piece to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LowerType {
    /// Any lower-half piece.
    #[default]
    Any,
    /// Trousers and jeans.
    Bottoms,
    /// Shorts.
    Shorts,
    /// Skirts.
    Skirts,
}

impl LowerType {
    fn category(self) -> Option<&'static str> {
        match self {
            LowerType::Any => None,
            LowerType::Bottoms => Some("bottoms"),
            LowerType::Shorts => Some("shorts"),
            LowerType::Skirts => Some("skirts"),
        }
    }
}

fn s(v: &str) -> String {
    v.into()
}

/// What to generate. Saved per account as generation preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GenerationRequest {
    /// Seed; the same seed and closet give the same outfit. "Shuffle" changes it.
    pub seed: String,
    /// Occasion; "Everyday" or empty means any.
    pub occasion: String,
    /// A style, or "Any style".
    pub style: String,
    /// Items that must be included.
    pub locked_item_ids: Vec<String>,
    /// Items that must not be included.
    pub excluded_item_ids: Vec<String>,
    /// Return the closest match, with shortfalls, instead of nothing.
    pub allow_partial: bool,
    /// 0, 25, 50 (default), 75 or 100.
    pub cohesion: u8,
    /// Palette direction.
    pub color_harmony: ColorHarmony,
    /// `#rrggbb` the outfit should include, or empty.
    pub anchor_color: String,
    /// Add makeup, nails and fragrance suggestions.
    pub include_cosmetics: bool,
    /// Total garment pieces, 1 to 15.
    pub pieces: u8,
    /// Explicit layer counts; `None` uses one top, one bottom and shoes.
    pub layers: Option<Layers>,
    /// Lower-half type.
    pub lower_type: LowerType,
}

impl Default for GenerationRequest {
    fn default() -> Self {
        Self {
            seed: s("today"),
            occasion: s("Everyday"),
            style: s("Any style"),
            locked_item_ids: Vec::new(),
            excluded_item_ids: Vec::new(),
            allow_partial: false,
            cohesion: 50,
            color_harmony: ColorHarmony::Automatic,
            anchor_color: String::new(),
            include_cosmetics: true,
            pieces: 3,
            layers: None,
            lower_type: LowerType::Any,
        }
    }
}

impl GenerationRequest {
    /// Checks the request's own ranges (not the closet).
    pub fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errs = Vec::new();
        let mut fail = |field: &str, code| {
            errs.push(super::FieldError {
                field: field.into(),
                code,
            })
        };
        for (f, v) in [
            ("seed", &self.seed),
            ("occasion", &self.occasion),
            ("style", &self.style),
        ] {
            if v.trim().chars().count() > 160 {
                fail(f, "too_long");
            }
        }
        if self.locked_item_ids.len() > 30 {
            fail("lockedItemIds", "too_many");
        }
        if self.excluded_item_ids.len() > 1000 {
            fail("excludedItemIds", "too_many");
        }
        if !COHESION_LEVELS.iter().any(|l| l.value == self.cohesion) {
            fail("cohesion", "invalid_choice");
        }
        if !self.anchor_color.is_empty() && !super::is_hex_color(&self.anchor_color) {
            fail("anchorColor", "invalid_color");
        }
        if !(1..=15).contains(&self.pieces) {
            fail("pieces", "out_of_range");
        }
        if let Some(l) = self.layers {
            for (f, v, max) in [
                ("layers.top", l.top, 3),
                ("layers.outerwear", l.outerwear, 3),
                ("layers.bottom", l.bottom, 2),
                ("layers.onepiece", l.onepiece, 1),
                ("layers.footwear", l.footwear, 1),
                ("layers.accessory", l.accessory, 5),
            ] {
                if v > max {
                    fail(f, "out_of_range");
                }
            }
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(ValidationErrors(errs))
        }
    }
}

/// A request that contradicts itself or the closet. Nothing is generated.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GenerationError {
    /// The same item is locked twice.
    #[error("each locked item can be selected only once")]
    DuplicateLock,
    /// A locked item is missing, unavailable, expired, avoided or excluded.
    #[error("a locked item is missing, unavailable, expired, or excluded")]
    LockUnavailable,
    /// Layer counts add up to more than the total.
    #[error("layer counts require {required} pieces; increase the total or reduce layers")]
    LayersExceedPieces {
        /// Pieces the layers need.
        required: u8,
    },
    /// A one-piece and separate top/bottom were both requested.
    #[error("choose a one-piece or separate upper and lower pieces")]
    OnepieceWithSeparates,
    /// A locked item's category has no requested layer.
    #[error("a locked item has no requested clothing layer")]
    LockWithoutLayer,
    /// More locked items in a slot than that slot's count.
    #[error("locked {slot:?} items exceed the requested count")]
    LocksExceedCount {
        /// The slot.
        slot: Slot,
    },
    /// A cosmetic is locked while cosmetics are off.
    #[error("a locked cosmetic conflicts with cosmetics being disabled")]
    CosmeticLockDisabled,
    /// A locked lower-half piece isn't the requested type.
    #[error("a locked lower-half piece does not match the requested type")]
    LockLowerTypeMismatch,
}

impl GenerationError {
    /// Translation ID of this error's message.
    pub fn message_id(&self) -> &'static str {
        match self {
            GenerationError::DuplicateLock => "generation-error-duplicate-lock",
            GenerationError::LockUnavailable => "generation-error-lock-unavailable",
            GenerationError::LayersExceedPieces { .. } => "generation-error-layers-exceed-pieces",
            GenerationError::OnepieceWithSeparates => "generation-error-onepiece-with-separates",
            GenerationError::LockWithoutLayer => "generation-error-lock-without-layer",
            GenerationError::LocksExceedCount { .. } => "generation-error-locks-exceed-count",
            GenerationError::CosmeticLockDisabled => "generation-error-cosmetic-lock-disabled",
            GenerationError::LockLowerTypeMismatch => "generation-error-lock-lower-type-mismatch",
        }
    }

    /// Every variant, for checking translations.
    pub fn all() -> Vec<GenerationError> {
        vec![
            GenerationError::DuplicateLock,
            GenerationError::LockUnavailable,
            GenerationError::LayersExceedPieces { required: 0 },
            GenerationError::OnepieceWithSeparates,
            GenerationError::LockWithoutLayer,
            GenerationError::LocksExceedCount { slot: Slot::Top },
            GenerationError::CosmeticLockDisabled,
            GenerationError::LockLowerTypeMismatch,
        ]
    }
}

/// Translation ID for a shortfall in [`GenerationResult::missing`]: `shortfall-` plus the text
/// with spaces as hyphens (`shortfall-top`, `shortfall-color-harmony`).
pub fn shortfall_message_id(missing: &str) -> String {
    format!("shortfall-{}", missing.replace(' ', "-"))
}

/// Every shortfall the generator can report.
pub const SHORTFALLS: &[&str] = &[
    "top",
    "bottom",
    "onepiece",
    "outerwear",
    "footwear",
    "accessory",
    "style cohesion",
    "color harmony",
    "requested occasion",
    "requested lower-half type",
    "total clothing-piece count",
];

/// How the result turned out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// Every parameter was met.
    Complete,
    /// Closest match (only with `allow_partial`); see `missing`.
    Partial,
    /// Nothing returned.
    NoMatch,
}

/// The notice shown with a result that didn't meet everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Notice {
    /// Strict mode found no match for all parameters.
    NoMatch,
    /// The closest available match is shown.
    ClosestMatch,
}

impl Notice {
    /// Translation ID of this notice.
    pub fn message_id(self) -> &'static str {
        match self {
            Notice::NoMatch => "generation-notice-no-match",
            Notice::ClosestMatch => "generation-notice-closest-match",
        }
    }
}

/// Search work done, for honesty about bounded search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchInfo {
    /// A limit cut the search short; another seed may find something else.
    pub bounded: bool,
    /// Compositions evaluated.
    pub evaluated: usize,
    /// The composition limit.
    pub max_compositions: usize,
}

/// A generated outfit.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationResult {
    /// Chosen items (garments first, then cosmetics). Empty for `NoMatch`.
    pub item_ids: Vec<String>,
    /// Outcome.
    pub status: Outcome,
    /// Shortfalls: slot names (`top`, `bottom`, ...), `style cohesion`, `color harmony`,
    /// `requested occasion`, `requested lower-half type`, `total clothing-piece count`.
    pub missing: Vec<String>,
    /// Everything was met.
    pub matched_all_parameters: bool,
    /// Notice when not everything was met.
    pub notice: Option<Notice>,
    /// The seed used.
    pub seed: String,
    /// Cohesion of the chosen garments.
    pub cohesion: CohesionScore,
    /// The cohesion stop's key (`balanced`, ...).
    pub cohesion_level: &'static str,
    /// The palette direction used.
    pub color_harmony: ColorHarmony,
    /// Search work.
    pub search: SearchInfo,
    /// Algorithm version.
    pub algorithm_version: &'static str,
    /// Garment pieces requested.
    pub requested_pieces: u8,
    /// Garment pieces returned.
    pub clothing_pieces: usize,
}

/// The 0.1.0 seeded generator: an FNV-1a-style hash of the seed feeding mulberry32.
struct Rng(u32);

impl Rng {
    fn new(seed: &str) -> Self {
        let mut a: u32 = 2_166_136_261;
        // JavaScript iterated code points and took each one's first UTF-16 unit.
        for ch in seed.chars() {
            let mut buf = [0u16; 2];
            let unit = ch.encode_utf16(&mut buf)[0];
            a = (a ^ u32::from(unit)).wrapping_mul(16_777_619);
        }
        Rng(a)
    }

    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

const SLOTS_DEFAULT: [Slot; 6] = [
    Slot::Top,
    Slot::Bottom,
    Slot::Onepiece,
    Slot::Outerwear,
    Slot::Footwear,
    Slot::Accessory,
];
const SLOTS_LAYERED: [Slot; 6] = [
    Slot::Top,
    Slot::Outerwear,
    Slot::Bottom,
    Slot::Onepiece,
    Slot::Footwear,
    Slot::Accessory,
];

fn slot_name(s: Slot) -> &'static str {
    match s {
        Slot::Top => "top",
        Slot::Bottom => "bottom",
        Slot::Onepiece => "onepiece",
        Slot::Outerwear => "outerwear",
        Slot::Footwear => "footwear",
        Slot::Accessory => "accessory",
        Slot::Base => "base",
        Slot::Cosmetic => "cosmetic",
        Slot::Other => "other",
    }
}

#[derive(Clone)]
struct State {
    items: Vec<usize>,
    score: f64,
}

/// Generates an outfit from `items` (the closet) for `req`. `today` is the local date
/// (`YYYY-MM-DD`) used to skip expired products.
pub fn generate(
    items: &[Item],
    req: &GenerationRequest,
    today: &str,
) -> Result<GenerationResult, GenerationError> {
    let mut seen_locks = std::collections::HashSet::new();
    if !req.locked_item_ids.iter().all(|id| seen_locks.insert(id)) {
        return Err(GenerationError::DuplicateLock);
    }
    let mut rng = Rng::new(&req.seed);
    let eligible = |i: &Item| {
        i.status == Status::Active
            && !i.avoid
            && !(!i.expires_on.is_empty() && i.expires_on.as_str() < today)
            && !req.excluded_item_ids.contains(&i.id)
    };
    let occasion_lower = req.occasion.to_lowercase();
    let matches_occasion = |i: &Item| {
        req.occasion.is_empty()
            || req.occasion == "Everyday"
            || i.occasion.to_lowercase() == occasion_lower
    };
    let pool: Vec<usize> = (0..items.len())
        .filter(|&i| eligible(&items[i]) && (req.allow_partial || matches_occasion(&items[i])))
        .collect();
    let mut locks = Vec::with_capacity(req.locked_item_ids.len());
    for id in &req.locked_item_ids {
        match items.iter().position(|i| &i.id == id) {
            Some(i) if eligible(&items[i]) => locks.push(i),
            _ => return Err(GenerationError::LockUnavailable),
        }
    }
    let slot = |i: usize| items[i].slot();
    let (order, counts) = match req.layers {
        Some(l) => (SLOTS_LAYERED, l),
        None => (SLOTS_DEFAULT, Layers::default()),
    };
    let count_of = |s: Slot, c: &Layers| match s {
        Slot::Top => c.top,
        Slot::Outerwear => c.outerwear,
        Slot::Bottom => c.bottom,
        Slot::Onepiece => c.onepiece,
        Slot::Footwear => c.footwear,
        Slot::Accessory => c.accessory,
        _ => 0,
    };
    let sum: u8 = order.iter().map(|s| count_of(*s, &counts)).sum();
    let target = req.pieces;
    if sum > target {
        return Err(GenerationError::LayersExceedPieces { required: sum });
    }
    if counts.onepiece > 0 && (counts.top > 0 || counts.bottom > 0) {
        return Err(GenerationError::OnepieceWithSeparates);
    }
    let mut required = counts;
    required.accessory += target - sum;
    let required_of = |s: Slot| count_of(s, &required);
    if locks
        .iter()
        .any(|&i| slot(i) != Some(Slot::Cosmetic) && !slot(i).is_some_and(|s| order.contains(&s)))
    {
        return Err(GenerationError::LockWithoutLayer);
    }
    for s in order {
        if locks.iter().filter(|&&i| slot(i) == Some(s)).count() > usize::from(required_of(s)) {
            return Err(GenerationError::LocksExceedCount { slot: s });
        }
    }
    if locks.iter().any(|&i| slot(i) == Some(Slot::Cosmetic)) && !req.include_cosmetics {
        return Err(GenerationError::CosmeticLockDisabled);
    }
    let lower_cat = req.lower_type.category();
    let lower_miss = |i: usize| {
        slot(i) == Some(Slot::Bottom)
            && lower_cat.is_some_and(|c| items[i].category_id.as_deref() != Some(c))
    };
    if locks.iter().any(|&i| lower_miss(i)) {
        return Err(GenerationError::LockLowerTypeMismatch);
    }

    let requested_style =
        (!req.style.is_empty() && req.style != "Any style").then(|| req.style.clone());
    let scorer = Scorer::new(&CohesionSettings {
        cohesion: req.cohesion,
        harmony: req.color_harmony,
        anchor_color: req.anchor_color.clone(),
        style: requested_style.clone(),
    });
    let threshold = f64::from(req.cohesion) / 100.0;
    let wearable = |list: &[usize]| -> Vec<usize> {
        list.iter()
            .copied()
            .filter(|&i| slot(i) != Some(Slot::Cosmetic))
            .collect()
    };
    let assess = |list: &[usize]| {
        let refs: Vec<&Item> = list.iter().map(|&i| &items[i]).collect();
        scorer.score(&refs)
    };
    let quality = |list: &[usize], rng: &mut Rng| {
        let pieces = wearable(list);
        let c = assess(&pieces);
        let occasion_misses = pieces
            .iter()
            .filter(|&&i| !matches_occasion(&items[i]))
            .count();
        let lower_misses = pieces.iter().filter(|&&i| lower_miss(i)).count();
        pieces.len() as f64 * 1000.0 - ((occasion_misses + lower_misses) as f64) * 100.0
            + threshold * (c.rank * 40.0 + f64::from(c.style + c.color) / 10.0)
            + rng.next()
    };

    let mut bounded = false;
    let mut evaluated = 0usize;
    let mut pools: Vec<(Slot, Vec<usize>)> = Vec::with_capacity(6);
    for s in order {
        let mut candidates: Vec<(usize, f64)> = pool
            .iter()
            .copied()
            .filter(|&i| {
                slot(i) == Some(s)
                    && (s != Slot::Bottom
                        || lower_cat.is_none()
                        || items[i].category_id.as_deref() == lower_cat
                        || req.allow_partial)
            })
            .map(|i| {
                let affinity = match &requested_style {
                    Some(st) => style_affinity(&items[i].styles, std::slice::from_ref(st)),
                    None => style_affinity(&items[i].styles, &items[i].styles),
                };
                let lower_bonus = if s == Slot::Bottom
                    && lower_cat.is_some()
                    && items[i].category_id.as_deref() == lower_cat
                {
                    30.0
                } else {
                    0.0
                };
                let occasion_bonus = if matches_occasion(&items[i]) {
                    20.0
                } else {
                    0.0
                };
                (
                    i,
                    rng.next() + threshold * affinity * 10.0 + lower_bonus + occasion_bonus,
                )
            })
            .collect();
        candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
        if candidates.len() > MAX_CANDIDATES_PER_SLOT {
            bounded = true;
        }
        candidates.truncate(MAX_CANDIDATES_PER_SLOT);
        pools.push((s, candidates.into_iter().map(|(i, _)| i).collect()));
    }

    let mut beam = vec![State {
        items: locks.clone(),
        score: quality(&locks, &mut rng),
    }];
    'search: for (s, slot_pool) in &pools {
        let needed = usize::from(required_of(*s))
            .saturating_sub(locks.iter().filter(|&&i| slot(i) == Some(*s)).count());
        for _ in 0..needed {
            let mut next: Vec<State> = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for state in &beam {
                let candidates: Vec<usize> = slot_pool
                    .iter()
                    .copied()
                    .filter(|i| !state.items.contains(i))
                    .collect();
                if candidates.len() > MAX_EXPANSIONS_PER_STATE {
                    bounded = true;
                }
                if candidates.is_empty() {
                    next.push(state.clone());
                }
                for &item in candidates.iter().take(MAX_EXPANSIONS_PER_STATE) {
                    if evaluated >= MAX_COMPOSITIONS {
                        bounded = true;
                        break 'search;
                    }
                    let mut list = state.items.clone();
                    list.push(item);
                    let mut ids: Vec<&str> = list.iter().map(|&i| items[i].id.as_str()).collect();
                    ids.sort_unstable();
                    if !seen.insert(ids.join("|")) {
                        continue;
                    }
                    evaluated += 1;
                    let score = quality(&list, &mut rng);
                    next.push(State { items: list, score });
                }
            }
            next.sort_by(|a, b| b.score.total_cmp(&a.score));
            if next.len() > MAX_RETAINED_STATES {
                bounded = true;
            }
            next.truncate(MAX_RETAINED_STATES);
            beam = next;
        }
    }
    // Pick a passing composition before considering a higher-ranked near match.
    let mut ranked: Vec<(bool, State)> = beam
        .into_iter()
        .map(|st| (assess(&wearable(&st.items)).passed, st))
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.score.total_cmp(&a.1.score)));
    let mut selected = ranked
        .into_iter()
        .next()
        .map(|(_, st)| st.items)
        .unwrap_or_default();
    let clothing = wearable(&selected);
    let mut missing: Vec<String> = Vec::new();
    for s in order {
        let have = clothing.iter().filter(|&&i| slot(i) == Some(s)).count();
        for _ in have..usize::from(required_of(s)) {
            missing.push(slot_name(s).into());
        }
    }
    let cohesion = assess(&clothing);
    missing.extend(cohesion.missing.iter().map(|m| m.to_string()));
    if clothing.iter().any(|&i| !matches_occasion(&items[i])) {
        missing.push("requested occasion".into());
    }
    if clothing.iter().any(|&i| lower_miss(i)) {
        missing.push("requested lower-half type".into());
    }
    if clothing.len() != usize::from(target) {
        missing.push("total clothing-piece count".into());
    }
    let matched = missing.is_empty() && clothing.len() == usize::from(target);
    let blocked = !matched && !req.allow_partial;
    if req.include_cosmetics {
        for cat in ["face", "eyes", "lips", "nails", "fragrance"] {
            let candidates: Vec<usize> = pool
                .iter()
                .copied()
                .filter(|&i| items[i].category_id.as_deref() == Some(cat) && !selected.contains(&i))
                .collect();
            if !candidates.is_empty()
                && !selected
                    .iter()
                    .any(|&i| items[i].category_id.as_deref() == Some(cat))
            {
                let pick = (rng.next() * candidates.len() as f64).floor() as usize;
                selected.push(candidates[pick.min(candidates.len() - 1)]);
            }
        }
    }
    let level = COHESION_LEVELS
        .iter()
        .find(|l| l.value == req.cohesion)
        .map_or("balanced", |l| l.key);
    let status = if !blocked && !selected.is_empty() {
        if matched {
            Outcome::Complete
        } else {
            Outcome::Partial
        }
    } else {
        Outcome::NoMatch
    };
    Ok(GenerationResult {
        item_ids: if blocked {
            Vec::new()
        } else {
            selected.iter().map(|&i| items[i].id.clone()).collect()
        },
        status,
        missing,
        matched_all_parameters: matched,
        notice: if matched {
            None
        } else if blocked {
            Some(Notice::NoMatch)
        } else {
            Some(Notice::ClosestMatch)
        },
        seed: req.seed.clone(),
        cohesion,
        cohesion_level: level,
        color_harmony: req.color_harmony,
        search: SearchInfo {
            bounded,
            evaluated,
            max_compositions: MAX_COMPOSITIONS,
        },
        algorithm_version: ALGORITHM_VERSION,
        requested_pieces: target,
        clothing_pieces: if blocked { 0 } else { clothing.len() },
    })
}

#[cfg(test)]
mod tests;
