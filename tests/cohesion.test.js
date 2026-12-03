import { test } from "node:test";
import assert from "node:assert/strict";
import {
  createCohesionScorer,
  styleAffinity,
} from "../packages/contracts/cohesion.js";
import {
  generate,
  generationSchema,
  itemSchema,
} from "../packages/contracts/domain.js";
const item = (
  id,
  categoryId,
  color = "#000000",
  styles = ["Casual"],
  extra = {},
) => ({
  ...itemSchema.parse({ name: id, categoryId, color, styles, ...extra }),
  id,
});
const input = (extra) => ({
  seed: "cohesion-test",
  style: "Casual",
  occasion: "Everyday",
  lockedItemIds: [],
  excludedItemIds: [],
  includeCosmetics: false,
  pieces: 2,
  layers: {
    top: 1,
    bottom: 1,
    onepiece: 0,
    outerwear: 0,
    footwear: 0,
    accessory: 0,
  },
  ...extra,
});

test("cohesion has five saved API stops and defaults to Balanced with no color anchor", () => {
  const defaults = generationSchema.parse({});
  assert.equal(defaults.cohesion, 50);
  assert.equal(defaults.colorHarmony, "automatic");
  assert.equal(defaults.anchorColor, "");
  for (const cohesion of [0, 25, 50, 75, 100])
    assert.equal(generationSchema.parse({ cohesion }).cohesion, cohesion);
  for (const cohesion of [-1, 1, 55, 101, NaN, "50"])
    assert.equal(generationSchema.safeParse({ cohesion }).success, false);
  assert.equal(
    generationSchema.safeParse({ anchorColor: "red" }).success,
    false,
  );
});

test("style cohesion distinguishes exact, related, unrelated and untagged pieces", () => {
  assert.equal(styleAffinity(["classic"], ["Formal"]), 0.7);
  assert.equal(styleAffinity(["Formal"], ["formal"]), 1);
  assert.equal(styleAffinity(["Casual"], ["Formal"]), 0.15);
  assert.equal(styleAffinity([], ["Formal"]), 0.5);
  const pieces = [
    item("top", "tops", "#ffffff", ["Classic"]),
    item("pants", "bottoms", "#000000", ["Formal"]),
  ];
  assert.equal(
    generate(pieces, input({ style: "Formal", cohesion: 50 })).status,
    "complete",
  );
  assert.equal(
    generate(pieces, input({ style: "Formal", cohesion: 75 })).status,
    "noMatch",
  );
  assert.equal(
    generate(pieces, input({ style: "Gothic", cohesion: 0 })).status,
    "complete",
  );
  const untagged = pieces.map((i) => ({ ...i, styles: [] }));
  assert.equal(generate(untagged, input({ cohesion: 50 })).status, "complete");
  assert.equal(generate(untagged, input({ cohesion: 75 })).status, "noMatch");
});

test("color harmony recognizes tonal, analogous, traditional complementary and triadic palettes", () => {
  const red = item("red", "tops", "#ff0000"),
    green = item("green", "bottoms", "#00ff00"),
    blue = item("blue", "footwear", "#0000ff"),
    yellow = item("yellow", "bottoms", "#ffff00");
  const score = (pieces, colorHarmony) =>
    createCohesionScorer({ cohesion: 100, style: "Casual", colorHarmony })(
      pieces,
    );
  assert.equal(score([red, green], "complementary").passed, true);
  assert.equal(score([red, green], "tonal").passed, false);
  assert.equal(
    score([red, { ...red, id: "red2", color: "#ee2020" }], "tonal").passed,
    true,
  );
  assert.equal(
    score([red, { ...red, id: "orange-red", color: "#ff4000" }], "analogous")
      .passed,
    true,
  );
  assert.equal(score([red, yellow, blue], "triadic").passed, true);
  assert.equal(
    score([red, yellow], "triadic").passed,
    false,
    "two colors do not make a triadic palette",
  );
  assert.equal(
    score([red], "complementary").passed,
    false,
    "one hue does not make complementary contrast",
  );
  assert.equal(
    score([red, item("black", "footwear", "#000000")], "automatic").passed,
    true,
  );
});

test("an anchor must appear in the garment palette, including a secondary accent", () => {
  const anchor = createCohesionScorer({
    cohesion: 100,
    style: "Casual",
    anchorColor: "#ff0000",
    colorHarmony: "complementary",
  });
  const green = item("green", "bottoms", "#00ff00"),
    black = item("black", "tops", "#000000");
  assert.equal(anchor([black, green]).passed, false);
  assert.equal(
    anchor([{ ...black, secondaryColor: "#ff0000" }, green]).passed,
    true,
  );
  const whiteAnchor = createCohesionScorer({
    cohesion: 100,
    anchorColor: "#ffffff",
    colorHarmony: "automatic",
  });
  assert.equal(
    whiteAnchor([black]).passed,
    false,
    "a black neutral is not a white anchor",
  );
});

test("bounded search finds coordinated alternatives, respects exclusions and explains closest matches", () => {
  const red = item("red", "tops", "#ff0000"),
    orange = item("orange", "tops", "#ff9f00"),
    green = item("green", "bottoms", "#00ff00");
  const params = input({ cohesion: 100, colorHarmony: "complementary" });
  const result = generate([orange, red, green], params);
  assert.equal(result.status, "complete");
  assert.deepEqual(new Set(result.itemIds), new Set(["red", "green"]));
  assert.equal(result.cohesion.passed, true);
  assert.equal(result.cohesion.color, 100);
  assert.deepEqual(
    generate([orange, red, green], params),
    result,
    "same seed reproduces the composition",
  );
  assert.equal(
    generate([orange, red, green], { ...params, excludedItemIds: ["red"] })
      .status,
    "noMatch",
  );
  const partial = generate([orange, red, green], {
    ...params,
    excludedItemIds: ["red"],
    allowPartial: true,
  });
  assert.equal(partial.status, "partial");
  assert.equal(partial.cohesion.passed, false);
  assert.ok(partial.missing.includes("color harmony"));
  assert.ok(!partial.itemIds.includes("red"));
  assert.throws(() =>
    generate([orange, red, green], {
      ...params,
      excludedItemIds: ["red"],
      lockedItemIds: ["red"],
    }),
  );
});

test("large wardrobes have bounded search work without fabricated matches", () => {
  const wardrobe = [];
  for (const category of [
    "tops",
    "bottoms",
    "outerwear",
    "footwear",
    "accessories",
  ])
    for (let n = 0; n < 250; n++)
      wardrobe.push(item(`${category}-${n}`, category));
  const result = generate(
    wardrobe,
    input({
      pieces: 15,
      cohesion: 0,
      layers: {
        top: 3,
        outerwear: 3,
        bottom: 2,
        onepiece: 0,
        footwear: 1,
        accessory: 5,
      },
    }),
  );
  assert.equal(result.status, "complete");
  assert.equal(result.clothingPieces, 15);
  assert.equal(new Set(result.itemIds).size, 15);
  assert.equal(result.search.bounded, true);
  assert.ok(result.search.evaluated <= 5000);
});
