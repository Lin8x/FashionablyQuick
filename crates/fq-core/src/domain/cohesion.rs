//! Outfit cohesion: style and color heuristics.
//!
//! Ported from the 0.1.0 app's `packages/contracts/cohesion.js` (algorithm `cohesion-0.3`).
//! These are styling estimates, not a measure of fashion quality: the thresholds, style
//! neighborhoods, neutral cutoffs and RGB-to-wheel mapping are app-specific editorial choices.
//! See docs/RECOMMENDATIONS.md in the 0.1.0 tree.

use super::Item;
use serde::{Deserialize, Serialize};

/// The five cohesion stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CohesionLevel {
    /// 0, 25, 50, 75 or 100.
    pub value: u8,
    /// Translation ID suffix: `cohesion-<key>`.
    pub key: &'static str,
}

/// The five stops; Balanced (50) is the default.
pub const COHESION_LEVELS: &[CohesionLevel] = &[
    CohesionLevel {
        value: 0,
        key: "free-mix",
    },
    CohesionLevel {
        value: 25,
        key: "relaxed",
    },
    CohesionLevel {
        value: 50,
        key: "balanced",
    },
    CohesionLevel {
        value: 75,
        key: "coordinated",
    },
    CohesionLevel {
        value: 100,
        key: "closely-matched",
    },
];

/// Palette direction for generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ColorHarmony {
    /// Tonal, nearby, complementary or triadic, whichever fits.
    #[default]
    Automatic,
    /// Similar hues.
    Tonal,
    /// Neighboring hues.
    Analogous,
    /// Opposite hue families (needs an actual contrasting pair).
    Complementary,
    /// Three spaced hue families (needs all three).
    Triadic,
}

/// Overlapping editorial neighborhoods: intentionally subjective, not a universal taxonomy.
const NEIGHBORHOODS: &[&[&str]] = &[
    &["classic", "minimalist", "formal", "preppy"],
    &["casual", "streetwear", "sporty", "techwear"],
    &["vintage", "romantic", "cottagecore", "bohemian"],
    &["alternative", "gothic", "techwear", "streetwear"],
];

fn clamp(n: f64) -> f64 {
    n.clamp(0.0, 1.0)
}

fn norm(tags: &[String]) -> Vec<String> {
    tags.iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// How closely two sets of style tags relate: 1 for a shared tag, 0.7 for a shared
/// neighborhood, 0.15 for unrelated tags, 0.5 when either side has no tags (unknown).
pub fn style_affinity(a: &[String], b: &[String]) -> f64 {
    let (left, right) = (norm(a), norm(b));
    if left.is_empty() || right.is_empty() {
        return 0.5;
    }
    if left.iter().any(|s| right.contains(s)) {
        return 1.0;
    }
    let in_group = |side: &[String], g: &[&str]| side.iter().any(|s| g.contains(&s.as_str()));
    if NEIGHBORHOODS
        .iter()
        .any(|g| in_group(&left, g) && in_group(&right, g))
    {
        return 0.7;
    }
    0.15
}

/// A color on the approximate traditional (red/yellow/blue) styling wheel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swatch {
    /// Hue on the styling wheel, degrees.
    pub hue: f64,
    /// HSV saturation, 0 to 1.
    pub saturation: f64,
    /// HSV value, 0 to 1.
    pub value: f64,
    /// Black, white, grey and muted warm earth tones support any palette.
    pub neutral: bool,
}

/// Converts `#rrggbb` to a [`Swatch`]; `None` for anything else.
pub fn swatch(hex: &str) -> Option<Swatch> {
    if !super::is_hex_color(hex) {
        return None;
    }
    let ch = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .ok()
            .map(|v| f64::from(v) / 255.0)
    };
    let (r, g, b) = (ch(1)?, ch(3)?, ch(5)?);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let mut hue = if delta == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / delta) % 6.0
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    hue = (hue * 60.0 + 360.0) % 360.0;
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    // Approximate traditional red/yellow/blue styling wheel, rather than screen-light complements.
    const RGB: [f64; 9] = [0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 270.0, 300.0, 360.0];
    const RYB: [f64; 9] = [0.0, 60.0, 120.0, 180.0, 210.0, 240.0, 300.0, 330.0, 360.0];
    let k = (1..RGB.len())
        .find(|&i| hue <= RGB[i])
        .unwrap_or(RGB.len() - 1);
    let wheel = RYB[k - 1] + ((hue - RGB[k - 1]) / (RGB[k] - RGB[k - 1])) * (RYB[k] - RYB[k - 1]);
    let neutral =
        saturation < 0.16 || max < 0.18 || ((20.0..=65.0).contains(&hue) && saturation < 0.36);
    Some(Swatch {
        hue: wheel,
        saturation,
        value: max,
        neutral,
    })
}

fn distance(a: f64, b: f64) -> f64 {
    let d = (a - b).abs();
    d.min(360.0 - d)
}

fn hue_affinity(a: Option<Swatch>, b: Option<Swatch>, mode: ColorHarmony) -> f64 {
    let (Some(a), Some(b)) = (a, b) else {
        return 0.5;
    };
    if a.neutral || b.neutral {
        return 1.0;
    }
    let d = distance(a.hue, b.hue);
    let deviation = match mode {
        ColorHarmony::Tonal => d,
        ColorHarmony::Analogous => (d - 45.0).max(0.0),
        ColorHarmony::Complementary => d.min(180.0 - d),
        ColorHarmony::Triadic => d.min((120.0 - d).abs()),
        ColorHarmony::Automatic => d
            .min((30.0 - d).abs())
            .min((120.0 - d).abs())
            .min(180.0 - d),
    };
    clamp(1.0 - (deviation - 12.0).max(0.0) / 60.0)
}

fn anchor_affinity(a: Option<Swatch>, b: Option<Swatch>) -> f64 {
    let (Some(sa), Some(sb)) = (a, b) else {
        return 0.5;
    };
    if sa.neutral || sb.neutral {
        if sa.neutral != sb.neutral {
            return 0.25;
        }
        return clamp(1.0 - ((sa.value - sb.value).abs() - 0.1).max(0.0) / 0.65);
    }
    hue_affinity(a, b, ColorHarmony::Tonal)
}

/// What the scorer needs from a generation request.
#[derive(Debug, Clone)]
pub struct CohesionSettings {
    /// 0, 25, 50, 75 or 100.
    pub cohesion: u8,
    /// Palette direction.
    pub harmony: ColorHarmony,
    /// `#rrggbb` that must appear in the outfit, or empty.
    pub anchor_color: String,
    /// A specific style, or `None` for "Any style".
    pub style: Option<String>,
}

/// Result of scoring a set of garments.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CohesionScore {
    /// Requested threshold, percent.
    pub threshold: u8,
    /// Weakest style connection, percent (floored).
    pub style: u32,
    /// Weakest color relationship, percent (floored).
    pub color: u32,
    /// Both meet the threshold.
    pub passed: bool,
    /// min(style, color), 0 to 1, for ranking.
    #[serde(skip)]
    pub rank: f64,
    /// `style cohesion` and/or `color harmony` when below the threshold.
    pub missing: Vec<&'static str>,
}

struct Palette {
    entries: Vec<(Option<Swatch>, f64)>,
}

/// Scores garment sets for one request. Cosmetics should be filtered out before scoring.
pub struct Scorer {
    threshold: f64,
    mode: ColorHarmony,
    anchor: Option<Swatch>,
    requested: Option<Vec<String>>,
}

impl Scorer {
    /// A scorer for these settings.
    pub fn new(s: &CohesionSettings) -> Self {
        Self {
            threshold: f64::from(s.cohesion) / 100.0,
            mode: s.harmony,
            anchor: swatch(&s.anchor_color),
            requested: s.style.clone().map(|st| vec![st]),
        }
    }

    fn palette(item: &Item) -> Palette {
        let mut entries = vec![(
            swatch(&item.color),
            if item.secondary_color.is_empty() {
                1.0
            } else {
                0.8
            },
        )];
        if !item.secondary_color.is_empty() {
            entries.push((swatch(&item.secondary_color), 0.2));
        }
        Palette { entries }
    }

    /// Scores a set of garments.
    pub fn score(&self, items: &[&Item]) -> CohesionScore {
        let palettes: Vec<Palette> = items.iter().map(|i| Self::palette(i)).collect();
        let nonempty: f64 = if items.is_empty() { 0.0 } else { 1.0 };
        let (mut style, mut color) = (nonempty, nonempty);
        if let Some(req) = &self.requested {
            for item in items {
                style = style.min(style_affinity(&item.styles, req));
            }
        }
        for i in 0..items.len() {
            for j in i + 1..items.len() {
                if self.requested.is_none() {
                    style = style.min(style_affinity(&items[i].styles, &items[j].styles));
                }
                let mut c = 0.0;
                for (x, wx) in &palettes[i].entries {
                    for (y, wy) in &palettes[j].entries {
                        c += wx * wy * hue_affinity(*x, *y, self.mode);
                    }
                }
                color = color.min(c);
            }
        }
        let colors: Vec<Swatch> = palettes
            .iter()
            .flat_map(|p| p.entries.iter().filter_map(|(s, _)| *s))
            .collect();
        if self.anchor.is_some() && !items.is_empty() {
            let best = colors
                .iter()
                .map(|c| anchor_affinity(Some(*c), self.anchor))
                .fold(0.0, f64::max);
            color = color.min(best);
        }
        let chromatic: Vec<&Swatch> = colors.iter().filter(|c| !c.neutral).collect();
        // Repeated hues are allowed, but a specific contrast palette needs an actual contrast too.
        if matches!(
            self.mode,
            ColorHarmony::Complementary | ColorHarmony::Triadic
        ) {
            let mut contrast: f64 = 0.0;
            if self.mode == ColorHarmony::Complementary {
                for i in 0..chromatic.len() {
                    for j in i + 1..chromatic.len() {
                        let d = distance(chromatic[i].hue, chromatic[j].hue);
                        contrast = contrast.max(clamp(1.0 - (180.0 - d - 12.0).max(0.0) / 60.0));
                    }
                }
            } else {
                for base in &chromatic {
                    let support = [120.0, 240.0].map(|offset| {
                        let target = (base.hue + offset) % 360.0;
                        chromatic
                            .iter()
                            .map(|c| clamp(1.0 - (distance(c.hue, target) - 12.0).max(0.0) / 60.0))
                            .fold(0.0, f64::max)
                    });
                    contrast = contrast.max(support[0].min(support[1]));
                }
            }
            color = color.min(contrast);
        }
        let t = self.threshold;
        let style_ok = style + 1e-9 >= t;
        let color_ok = color + 1e-9 >= t;
        let mut missing = Vec::new();
        if !style_ok {
            missing.push("style cohesion");
        }
        if !color_ok {
            missing.push("color harmony");
        }
        CohesionScore {
            threshold: (t * 100.0).round() as u8,
            style: ((style + 1e-9) * 100.0).floor() as u32,
            color: ((color + 1e-9) * 100.0).floor() as u32,
            passed: style_ok && color_ok,
            rank: style.min(color),
            missing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, cat: &str, color: &str, styles: &[&str]) -> Item {
        let mut i = Item::new(id);
        i.id = id.into();
        i.category_id = Some(cat.into());
        i.color = color.into();
        i.styles = styles.iter().map(|s| s.to_string()).collect();
        i
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn scorer(cohesion: u8, harmony: ColorHarmony, anchor: &str, style: Option<&str>) -> Scorer {
        Scorer::new(&CohesionSettings {
            cohesion,
            harmony,
            anchor_color: anchor.into(),
            style: style.map(Into::into),
        })
    }

    // Ported from tests/cohesion.test.js: "style cohesion distinguishes exact, related, unrelated and untagged pieces".
    #[test]
    fn style_affinity_levels() {
        assert_eq!(style_affinity(&s(&["classic"]), &s(&["Formal"])), 0.7);
        assert_eq!(style_affinity(&s(&["Formal"]), &s(&["formal"])), 1.0);
        assert_eq!(style_affinity(&s(&["Casual"]), &s(&["Formal"])), 0.15);
        assert_eq!(style_affinity(&s(&[]), &s(&["Formal"])), 0.5);
    }

    // Ported: "color harmony recognizes tonal, analogous, traditional complementary and triadic palettes".
    #[test]
    fn color_harmonies() {
        let red = item("red", "tops", "#ff0000", &["Casual"]);
        let green = item("green", "bottoms", "#00ff00", &["Casual"]);
        let blue = item("blue", "footwear", "#0000ff", &["Casual"]);
        let yellow = item("yellow", "bottoms", "#ffff00", &["Casual"]);
        let red2 = item("red2", "tops", "#ee2020", &["Casual"]);
        let orange_red = item("orange-red", "tops", "#ff4000", &["Casual"]);
        let black = item("black", "footwear", "#000000", &["Casual"]);
        let pass = |items: &[&Item], h| scorer(100, h, "", Some("Casual")).score(items).passed;
        assert!(pass(&[&red, &green], ColorHarmony::Complementary));
        assert!(!pass(&[&red, &green], ColorHarmony::Tonal));
        assert!(pass(&[&red, &red2], ColorHarmony::Tonal));
        assert!(pass(&[&red, &orange_red], ColorHarmony::Analogous));
        assert!(pass(&[&red, &yellow, &blue], ColorHarmony::Triadic));
        assert!(
            !pass(&[&red, &yellow], ColorHarmony::Triadic),
            "two colors do not make a triadic palette"
        );
        assert!(
            !pass(&[&red], ColorHarmony::Complementary),
            "one hue does not make complementary contrast"
        );
        assert!(pass(&[&red, &black], ColorHarmony::Automatic));
    }

    // Ported: "an anchor must appear in the garment palette, including a secondary accent".
    #[test]
    fn anchor_color() {
        let anchor = scorer(100, ColorHarmony::Complementary, "#ff0000", Some("Casual"));
        let green = item("green", "bottoms", "#00ff00", &["Casual"]);
        let black = item("black", "tops", "#000000", &["Casual"]);
        assert!(!anchor.score(&[&black, &green]).passed);
        let mut black_red = black.clone();
        black_red.secondary_color = "#ff0000".into();
        assert!(anchor.score(&[&black_red, &green]).passed);
        let white_anchor = scorer(100, ColorHarmony::Automatic, "#ffffff", None);
        assert!(
            !white_anchor.score(&[&black]).passed,
            "a black neutral is not a white anchor"
        );
    }

    #[test]
    fn neutrals_and_bad_colors() {
        assert!(swatch("#000000").unwrap().neutral);
        assert!(swatch("#ffffff").unwrap().neutral);
        assert!(swatch("#808080").unwrap().neutral);
        assert!(!swatch("#ff0000").unwrap().neutral);
        assert_eq!(swatch("red"), None);
        assert_eq!(swatch("#gg0000"), None);
    }

    #[test]
    fn zero_cohesion_never_restricts() {
        let a = item("a", "tops", "#ff0000", &["Gothic"]);
        let b = item("b", "bottoms", "#00ff00", &["Cottagecore"]);
        assert!(
            scorer(0, ColorHarmony::Tonal, "", Some("Formal"))
                .score(&[&a, &b])
                .passed
        );
    }
}
