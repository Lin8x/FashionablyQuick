//! Tests ported from the 0.1.0 suites (tests/cohesion.test.js and tests/app.test.js), plus a
//! cross-check against results recorded from the 0.1.0 JavaScript implementation.

use super::*;
use crate::domain::Item;

const TODAY: &str = "2026-12-03";

fn item(id: &str, cat: &str) -> Item {
    let mut i = Item::new(id);
    i.id = id.into();
    i.category_id = Some(cat.into());
    i
}

fn colored(id: &str, cat: &str, color: &str, styles: &[&str]) -> Item {
    let mut i = item(id, cat);
    i.color = color.into();
    i.styles = styles.iter().map(|s| s.to_string()).collect();
    i
}

fn layers(
    top: u8,
    outerwear: u8,
    bottom: u8,
    onepiece: u8,
    footwear: u8,
    accessory: u8,
) -> Option<Layers> {
    Some(Layers {
        top,
        outerwear,
        bottom,
        onepiece,
        footwear,
        accessory,
    })
}

fn cohesion_input() -> GenerationRequest {
    GenerationRequest {
        seed: "cohesion-test".into(),
        style: "Casual".into(),
        include_cosmetics: false,
        pieces: 2,
        layers: layers(1, 0, 1, 0, 0, 0),
        ..Default::default()
    }
}

fn run(items: &[Item], req: &GenerationRequest) -> GenerationResult {
    generate(items, req, TODAY).unwrap()
}

#[test]
fn request_defaults_and_cohesion_stops() {
    let d = GenerationRequest::default();
    assert_eq!(d.cohesion, 50);
    assert_eq!(d.color_harmony, ColorHarmony::Automatic);
    assert_eq!(d.anchor_color, "");
    for c in [0, 25, 50, 75, 100] {
        assert!(
            GenerationRequest {
                cohesion: c,
                ..Default::default()
            }
            .validate()
            .is_ok()
        );
    }
    for c in [1, 55, 101] {
        assert!(
            GenerationRequest {
                cohesion: c,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
    }
    assert!(
        GenerationRequest {
            anchor_color: "red".into(),
            ..Default::default()
        }
        .validate()
        .is_err()
    );
    let parsed: GenerationRequest = serde_json::from_str("{}").unwrap();
    assert_eq!(parsed, d);
}

#[test]
fn style_cohesion_gates_generation() {
    let pieces = [
        colored("top", "tops", "#ffffff", &["Classic"]),
        colored("pants", "bottoms", "#000000", &["Formal"]),
    ];
    let formal = |cohesion| GenerationRequest {
        style: "Formal".into(),
        cohesion,
        ..cohesion_input()
    };
    assert_eq!(run(&pieces, &formal(50)).status, Outcome::Complete);
    assert_eq!(run(&pieces, &formal(75)).status, Outcome::NoMatch);
    assert_eq!(
        run(
            &pieces,
            &GenerationRequest {
                style: "Gothic".into(),
                cohesion: 0,
                ..cohesion_input()
            }
        )
        .status,
        Outcome::Complete
    );
    let untagged: Vec<Item> = pieces
        .iter()
        .cloned()
        .map(|mut i| {
            i.styles.clear();
            i
        })
        .collect();
    assert_eq!(
        run(
            &untagged,
            &GenerationRequest {
                cohesion: 50,
                ..cohesion_input()
            }
        )
        .status,
        Outcome::Complete
    );
    assert_eq!(
        run(
            &untagged,
            &GenerationRequest {
                cohesion: 75,
                ..cohesion_input()
            }
        )
        .status,
        Outcome::NoMatch
    );
}

#[test]
fn bounded_search_finds_coordinated_alternatives() {
    let red = colored("red", "tops", "#ff0000", &["Casual"]);
    let orange = colored("orange", "tops", "#ff9f00", &["Casual"]);
    let green = colored("green", "bottoms", "#00ff00", &["Casual"]);
    let closet = [orange, red, green];
    let params = GenerationRequest {
        cohesion: 100,
        color_harmony: ColorHarmony::Complementary,
        ..cohesion_input()
    };
    let result = run(&closet, &params);
    assert_eq!(result.status, Outcome::Complete);
    let mut ids = result.item_ids.clone();
    ids.sort();
    assert_eq!(ids, ["green", "red"]);
    assert!(result.cohesion.passed);
    assert_eq!(result.cohesion.color, 100);
    assert_eq!(
        run(&closet, &params),
        result,
        "same seed reproduces the composition"
    );
    let excl = GenerationRequest {
        excluded_item_ids: vec!["red".into()],
        ..params.clone()
    };
    assert_eq!(run(&closet, &excl).status, Outcome::NoMatch);
    let partial = run(
        &closet,
        &GenerationRequest {
            allow_partial: true,
            ..excl.clone()
        },
    );
    assert_eq!(partial.status, Outcome::Partial);
    assert!(!partial.cohesion.passed);
    assert!(partial.missing.contains(&"color harmony".to_string()));
    assert!(!partial.item_ids.contains(&"red".to_string()));
    assert_eq!(
        generate(
            &closet,
            &GenerationRequest {
                locked_item_ids: vec!["red".into()],
                ..excl
            },
            TODAY
        ),
        Err(GenerationError::LockUnavailable)
    );
}

#[test]
fn large_wardrobes_are_bounded_without_fabricated_matches() {
    let mut closet = Vec::new();
    for cat in ["tops", "bottoms", "outerwear", "footwear", "accessories"] {
        for n in 0..250 {
            closet.push(colored(&format!("{cat}-{n}"), cat, "#000000", &["Casual"]));
        }
    }
    let r = run(
        &closet,
        &GenerationRequest {
            pieces: 15,
            cohesion: 0,
            layers: layers(3, 3, 2, 0, 1, 5),
            ..cohesion_input()
        },
    );
    assert_eq!(r.status, Outcome::Complete);
    assert_eq!(r.clothing_pieces, 15);
    let unique: std::collections::HashSet<_> = r.item_ids.iter().collect();
    assert_eq!(unique.len(), 15);
    assert!(r.search.bounded);
    assert!(r.search.evaluated <= MAX_COMPOSITIONS);
}

#[test]
fn partial_wardrobes_locks_and_unavailable_items() {
    let mut laundry = item("laundry", "tops");
    laundry.status = Status::Laundry;
    let closet = [
        item("top", "tops"),
        item("bottom", "bottoms"),
        item("shoe", "footwear"),
        laundry,
    ];
    let input = GenerationRequest {
        seed: "same".into(),
        include_cosmetics: true,
        ..Default::default()
    };
    assert_eq!(run(&closet, &input), run(&closet, &input));
    let g = run(&closet, &input);
    assert_eq!(g.status, Outcome::Complete);
    assert!(!g.item_ids.contains(&"laundry".to_string()));
    assert_eq!(run(&[], &input).status, Outcome::NoMatch);
    assert_eq!(run(&closet[..1], &input).status, Outcome::NoMatch);
    assert_eq!(
        run(
            &closet[..1],
            &GenerationRequest {
                allow_partial: true,
                ..input.clone()
            }
        )
        .status,
        Outcome::Partial
    );
    assert_eq!(
        generate(
            &closet,
            &GenerationRequest {
                locked_item_ids: vec!["laundry".into()],
                ..input.clone()
            },
            TODAY
        ),
        Err(GenerationError::LockUnavailable)
    );
    assert_eq!(
        generate(
            &closet,
            &GenerationRequest {
                locked_item_ids: vec!["top".into()],
                excluded_item_ids: vec!["top".into()],
                ..input.clone()
            },
            TODAY
        ),
        Err(GenerationError::LockUnavailable)
    );
    assert_eq!(
        generate(
            &closet,
            &GenerationRequest {
                locked_item_ids: vec!["top".into(), "top".into()],
                ..input
            },
            TODAY
        ),
        Err(GenerationError::DuplicateLock)
    );
}

#[test]
fn layer_counts_no_shirt_and_lower_half_types() {
    let pool = [
        item("tops1", "tops"),
        item("outerwear1", "outerwear"),
        item("outerwear2", "outerwear"),
        item("bottoms1", "bottoms"),
        item("shorts1", "shorts"),
        item("footwear1", "footwear"),
    ];
    let input = GenerationRequest {
        seed: "layers".into(),
        include_cosmetics: false,
        pieces: 4,
        layers: layers(0, 2, 1, 0, 1, 0),
        lower_type: LowerType::Shorts,
        ..Default::default()
    };
    let r = run(&pool, &input);
    assert_eq!(r.status, Outcome::Complete);
    assert_eq!(r.item_ids.len(), 4);
    assert!(!r.item_ids.contains(&"tops1".to_string()));
    assert!(r.item_ids.contains(&"shorts1".to_string()));
    assert_eq!(
        r.item_ids
            .iter()
            .filter(|i| i.starts_with("outerwear"))
            .count(),
        2
    );
    assert_eq!(
        generate(
            &pool,
            &GenerationRequest {
                pieces: 2,
                ..input.clone()
            },
            TODAY
        ),
        Err(GenerationError::LayersExceedPieces { required: 4 })
    );
    assert_eq!(
        generate(
            &pool,
            &GenerationRequest {
                locked_item_ids: vec!["tops1".into()],
                ..input
            },
            TODAY
        ),
        Err(GenerationError::LocksExceedCount { slot: Slot::Top })
    );
}

#[test]
fn strict_never_returns_an_unmet_outfit() {
    let mut shirt = item("shirt", "tops");
    shirt.styles = vec!["Casual".into()];
    let closet = [shirt];
    let base = GenerationRequest {
        seed: "strict".into(),
        include_cosmetics: false,
        pieces: 3,
        ..Default::default()
    };
    let strict = run(&closet, &base);
    assert_eq!(strict.status, Outcome::NoMatch);
    assert!(strict.item_ids.is_empty());
    assert!(!strict.matched_all_parameters);
    assert_eq!(strict.notice, Some(Notice::NoMatch));
    let partial = run(
        &closet,
        &GenerationRequest {
            allow_partial: true,
            ..base.clone()
        },
    );
    assert_eq!(partial.status, Outcome::Partial);
    assert_eq!(partial.item_ids, ["shirt"]);
    assert_eq!(partial.notice, Some(Notice::ClosestMatch));
    assert!(
        run(
            &closet,
            &GenerationRequest {
                allow_partial: true,
                excluded_item_ids: vec!["shirt".into()],
                ..base.clone()
            }
        )
        .item_ids
        .is_empty()
    );
    let one = GenerationRequest {
        pieces: 1,
        layers: layers(1, 0, 0, 0, 0, 0),
        ..base
    };
    assert_eq!(run(&closet, &one).status, Outcome::Complete);
    assert_eq!(
        run(
            &closet,
            &GenerationRequest {
                style: "Formal".into(),
                ..one.clone()
            }
        )
        .status,
        Outcome::NoMatch
    );
    assert_eq!(
        run(
            &closet,
            &GenerationRequest {
                style: "Formal".into(),
                allow_partial: true,
                ..one.clone()
            }
        )
        .status,
        Outcome::Partial
    );
    assert_eq!(
        run(
            &closet,
            &GenerationRequest {
                occasion: "Wedding".into(),
                ..one
            }
        )
        .status,
        Outcome::NoMatch
    );
}

#[test]
fn expired_avoided_and_cosmetics() {
    let mut expired = item("old-lipstick", "lips");
    expired.expires_on = "2020-01-01".into();
    let mut avoided = item("avoid-blush", "face");
    avoided.avoid = true;
    let fresh = item("lipstick", "lips");
    let closet = [
        item("t", "tops"),
        item("b", "bottoms"),
        item("s", "footwear"),
        expired,
        avoided,
        fresh,
    ];
    let r = run(&closet, &GenerationRequest::default());
    assert_eq!(r.status, Outcome::Complete);
    assert!(r.item_ids.contains(&"lipstick".to_string()));
    assert!(!r.item_ids.contains(&"old-lipstick".to_string()));
    assert!(!r.item_ids.contains(&"avoid-blush".to_string()));
    assert_eq!(r.clothing_pieces, 3, "cosmetics never count as garments");
    let off = run(
        &closet,
        &GenerationRequest {
            include_cosmetics: false,
            ..Default::default()
        },
    );
    assert!(!off.item_ids.contains(&"lipstick".to_string()));
    assert_eq!(
        generate(
            &closet,
            &GenerationRequest {
                include_cosmetics: false,
                locked_item_ids: vec!["lipstick".into()],
                ..Default::default()
            },
            TODAY
        ),
        Err(GenerationError::CosmeticLockDisabled)
    );
}

#[test]
fn rng_matches_the_0_1_0_sequence() {
    // First values of the 0.1.0 generator for seed "today", recorded from Node.
    let mut r = Rng::new("today");
    let got: Vec<f64> = (0..3).map(|_| r.next()).collect();
    let want = crate::domain::generate::tests::recorded_rng();
    assert_eq!(got, want);
}

fn recorded_rng() -> Vec<f64> {
    let path = format!(
        "{}/tests/vectors/generation-0.1.0.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    v["rng"]["today"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

/// Every case recorded from the 0.1.0 JavaScript generator must give the same result here.
#[test]
fn matches_recorded_0_1_0_results() {
    let path = format!(
        "{}/tests/vectors/generation-0.1.0.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 100, "expected the recorded cases");
    for (n, case) in cases.iter().enumerate() {
        let items: Vec<Item> = serde_json::from_value(case["items"].clone()).unwrap();
        let req: GenerationRequest = serde_json::from_value(case["request"].clone()).unwrap();
        let want = &case["result"];
        match generate(&items, &req, TODAY) {
            Err(_) => assert!(
                want["error"].is_string(),
                "case {n}: Rust refused, JS gave {want}"
            ),
            Ok(got) => {
                assert!(
                    want["error"].is_null(),
                    "case {n}: JS refused ({}), Rust gave {:?}",
                    want["error"],
                    got.status
                );
                let ids: Vec<String> = serde_json::from_value(want["itemIds"].clone()).unwrap();
                assert_eq!(got.item_ids, ids, "case {n} itemIds");
                assert_eq!(
                    serde_json::to_value(got.status).unwrap(),
                    want["status"],
                    "case {n} status"
                );
                let missing: Vec<String> = serde_json::from_value(want["missing"].clone()).unwrap();
                assert_eq!(got.missing, missing, "case {n} missing");
                assert_eq!(
                    got.search.evaluated as u64,
                    want["search"]["evaluated"].as_u64().unwrap(),
                    "case {n} evaluated"
                );
                assert_eq!(
                    got.search.bounded,
                    want["search"]["bounded"].as_bool().unwrap(),
                    "case {n} bounded"
                );
                assert_eq!(
                    u64::from(got.cohesion.style),
                    want["cohesion"]["style"].as_u64().unwrap(),
                    "case {n} style"
                );
                assert_eq!(
                    u64::from(got.cohesion.color),
                    want["cohesion"]["color"].as_u64().unwrap(),
                    "case {n} color"
                );
            }
        }
    }
}
