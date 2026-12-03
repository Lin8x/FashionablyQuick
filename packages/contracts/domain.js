import { z } from "zod";
import {
  createCohesionScorer,
  cohesionLevels,
  styleAffinity,
} from "./cohesion.js";
export const categories = [
  ["tops", "Tops", "top"],
  ["bottoms", "Trousers / jeans", "bottom"],
  ["shorts", "Shorts", "bottom"],
  ["skirts", "Skirts", "bottom"],
  ["onepiece", "Dresses & one-pieces", "onepiece"],
  ["outerwear", "Jackets & coats (outer layers)", "outerwear"],
  ["footwear", "Shoes", "footwear"],
  ["accessories", "Accessories", "accessory"],
  ["intimates", "Base layers & intimates", "base"],
  ["activewear", "Activewear", "top"],
  ["swimwear", "Swimwear", "onepiece"],
  ["sleepwear", "Sleepwear", "onepiece"],
  ["face", "Face makeup", "cosmetic"],
  ["eyes", "Eyes & brows", "cosmetic"],
  ["lips", "Lips", "cosmetic"],
  ["nails", "Nails", "cosmetic"],
  ["skincare", "Skin & body care", "cosmetic"],
  ["hair", "Hair & grooming", "cosmetic"],
  ["fragrance", "Fragrance", "cosmetic"],
  ["tools", "Beauty tools", "cosmetic"],
  ["other", "Other", "other"],
].map(([id, label, slot]) => ({ id, label, slot }));
export const styles = [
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
const text = z.string().trim().max(160);
const optionalText = text.default("");
export const itemSchema = z.object({
  name: text.min(1),
  categoryId: z
    .enum(categories.map((c) => c.id))
    .nullable()
    .default(null),
  brand: optionalText,
  size: optionalText,
  fabric: optionalText,
  color: z
    .string()
    .regex(/^#[0-9a-fA-F]{6}$/)
    .default("#b8a596"),
  secondaryColor: z
    .union([z.literal(""), z.string().regex(/^#[0-9a-fA-F]{6}$/)])
    .default(""),
  tags: z.array(text.min(1).max(64)).max(50).default([]),
  styles: z.array(text.min(1).max(64)).max(20).default([]),
  occasion: optionalText,
  status: z
    .enum(["active", "laundry", "unavailable", "archived"])
    .default("active"),
  notes: z.string().max(10000).default(""),
  favorite: z.boolean().default(false),
  shade: optionalText,
  finish: optionalText,
  openedOn: z.string().date().or(z.literal("")).default(""),
  expiresOn: z.string().date().or(z.literal("")).default(""),
  avoid: z.boolean().default(false),
  removeBackground: z.boolean().default(true),
  garmentMeasurements: z.string().max(3000).default(""),
});
export const outfitSchema = z.object({
  name: text.min(1),
  itemIds: z
    .array(z.string().uuid())
    .max(30)
    .refine((a) => new Set(a).size === a.length, "Duplicate items"),
  occasion: optionalText,
  notes: z.string().max(10000).default(""),
});
export const profileSchema = z.object({
  unit: z.enum(["cm", "in"]).default("cm"),
  measurements: z
    .partialRecord(
      z.enum(["height", "chest", "waist", "hip", "inseam", "shoulder", "foot"]),
      z.number().finite().positive().max(5000),
    )
    .default({}),
});
export const generationSchema = z.object({
  seed: text.default("today"),
  occasion: text.default("Everyday"),
  style: text.default("Any style"),
  lockedItemIds: z.array(z.string().uuid()).max(30).default([]),
  excludedItemIds: z.array(z.string().uuid()).max(1000).default([]),
  allowPartial: z.boolean().default(false),
  cohesion: z
    .union(cohesionLevels.map((level) => z.literal(level.value)))
    .default(50),
  colorHarmony: z
    .enum(["automatic", "tonal", "analogous", "complementary", "triadic"])
    .default("automatic"),
  anchorColor: z
    .union([z.literal(""), z.string().regex(/^#[0-9a-fA-F]{6}$/)])
    .default(""),
  includeCosmetics: z.boolean().default(true),
  pieces: z.number().int().min(1).max(15).default(3),
  layers: z
    .object({
      top: z.number().int().min(0).max(3).default(1),
      outerwear: z.number().int().min(0).max(3).default(0),
      bottom: z.number().int().min(0).max(2).default(1),
      onepiece: z.number().int().min(0).max(1).default(0),
      footwear: z.number().int().min(0).max(1).default(1),
      accessory: z.number().int().min(0).max(5).default(0),
    })
    .optional(),
  lowerType: z.enum(["any", "bottoms", "shorts", "skirts"]).default("any"),
});
function random(seed) {
  let a = 2166136261;
  for (const c of seed) a = Math.imul(a ^ c.charCodeAt(0), 16777619);
  return () => {
    a += 0x6d2b79f5;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
export function generate(items, input) {
  if (new Set(input.lockedItemIds).size !== input.lockedItemIds.length)
    throw new Error("Each locked item can be selected only once.");
  const rng = random(input.seed),
    today = new Date().toISOString().slice(0, 10);
  const eligible = (i) =>
    i.status === "active" &&
    !i.avoid &&
    !(i.expiresOn && i.expiresOn < today) &&
    !input.excludedItemIds.includes(i.id);
  const matchesOccasion = (i) =>
    !input.occasion ||
    input.occasion === "Everyday" ||
    i.occasion.toLowerCase() === input.occasion.toLowerCase();
  const pool = items.filter(
      (i) => eligible(i) && (input.allowPartial || matchesOccasion(i)),
    ),
    locks = input.lockedItemIds.map((id) => items.find((i) => i.id === id));
  if (locks.some((i) => !i || !eligible(i)))
    throw new Error(
      "A locked item is missing, unavailable, expired, or excluded. Unlock it or change its availability.",
    );
  const slot = (i) => categories.find((c) => c.id === i.categoryId)?.slot;
  const counts = input.layers || {
    top: 1,
    bottom: 1,
    onepiece: 0,
    outerwear: 0,
    footwear: 1,
    accessory: 0,
  };
  const target =
    input.pieces ?? Object.values(counts).reduce((a, b) => a + b, 0);
  const sum = Object.values(counts).reduce((a, b) => a + b, 0);
  if (sum > target)
    throw new Error(
      `Layer counts require ${sum} pieces; increase the total or reduce layers.`,
    );
  if (counts.onepiece && (counts.top || counts.bottom))
    throw new Error(
      "Choose a one-piece or separate upper/lower pieces. Set shirts and bottoms to zero for a one-piece.",
    );
  const requiredCounts = {
    ...counts,
    accessory: (counts.accessory || 0) + target - sum,
  };
  if (locks.some((i) => slot(i) !== "cosmetic" && !(slot(i) in requiredCounts)))
    throw new Error(
      "A locked item has no requested clothing layer. Change its category or unlock it.",
    );
  for (const s of Object.keys(requiredCounts))
    if (locks.filter((i) => slot(i) === s).length > requiredCounts[s])
      throw new Error(
        `Locked ${s} items exceed the requested count. Unlock a piece or increase that count.`,
      );
  if (locks.some((i) => slot(i) === "cosmetic") && !input.includeCosmetics)
    throw new Error(
      "A locked cosmetic conflicts with cosmetics being disabled.",
    );
  if (
    locks.some(
      (i) =>
        slot(i) === "bottom" &&
        input.lowerType &&
        input.lowerType !== "any" &&
        i.categoryId !== input.lowerType,
    )
  )
    throw new Error(
      "A locked lower-half piece does not match the requested type.",
    );
  const assess = createCohesionScorer(input);
  const threshold = (input.cohesion ?? 50) / 100;
  const wearable = (list) => list.filter((i) => slot(i) !== "cosmetic");
  const quality = (list) => {
    const pieces = wearable(list),
      cohesion = assess(pieces);
    const occasionMisses = pieces.filter((i) => !matchesOccasion(i)).length;
    const lowerMisses = pieces.filter(
      (i) =>
        slot(i) === "bottom" &&
        input.lowerType &&
        input.lowerType !== "any" &&
        i.categoryId !== input.lowerType,
    ).length;
    return (
      pieces.length * 1000 -
      (occasionMisses + lowerMisses) * 100 +
      threshold *
        (cohesion.rank * 40 + (cohesion.style + cohesion.color) / 10) +
      rng()
    );
  };
  // At most 200 candidates/slot, 24 expansions/state, 12 retained states, 5,000 compositions.
  let bounded = false,
    evaluated = 0;
  const pools = Object.fromEntries(
    Object.keys(requiredCounts).map((s) => {
      const candidates = pool
        .filter(
          (i) =>
            slot(i) === s &&
            (s !== "bottom" ||
              !input.lowerType ||
              input.lowerType === "any" ||
              i.categoryId === input.lowerType ||
              input.allowPartial),
        )
        .map((i) => ({
          i,
          score:
            rng() +
            threshold *
              styleAffinity(
                i.styles,
                input.style && input.style !== "Any style"
                  ? [input.style]
                  : i.styles,
              ) *
              10 +
            (s === "bottom" && i.categoryId === input.lowerType ? 30 : 0) +
            (matchesOccasion(i) ? 20 : 0),
        }))
        .sort((a, b) => b.score - a.score);
      if (candidates.length > 200) bounded = true;
      return [s, candidates.slice(0, 200).map((c) => c.i)];
    }),
  );
  let beam = [{ items: [...locks], score: quality(locks) }];
  search: for (const [s, count] of Object.entries(requiredCounts)) {
    const needed = count - locks.filter((i) => slot(i) === s).length;
    for (let n = 0; n < needed; n++) {
      const next = [],
        seen = new Set();
      for (const state of beam) {
        const candidates = pools[s].filter((i) => !state.items.includes(i));
        if (candidates.length > 24) bounded = true;
        if (!candidates.length) next.push(state);
        for (const item of candidates.slice(0, 24)) {
          if (evaluated >= 5000) {
            bounded = true;
            break search;
          }
          const items = [...state.items, item];
          const key = items
            .map((i) => i.id)
            .sort()
            .join("|");
          if (seen.has(key)) continue;
          seen.add(key);
          evaluated++;
          next.push({ items, score: quality(items) });
        }
      }
      next.sort((a, b) => b.score - a.score);
      if (next.length > 12) bounded = true;
      beam = next.slice(0, 12);
    }
  }
  // Pick a passing composition before considering a higher-ranked near match.
  beam.sort(
    (a, b) =>
      Number(assess(wearable(b.items)).passed) -
        Number(assess(wearable(a.items)).passed) || b.score - a.score,
  );
  const selected = [...beam[0].items],
    clothing = wearable(selected),
    missing = [];
  for (const [s, count] of Object.entries(requiredCounts))
    for (let n = clothing.filter((i) => slot(i) === s).length; n < count; n++)
      missing.push(s);
  const cohesion = assess(clothing);
  missing.push(...cohesion.missing);
  if (clothing.some((i) => !matchesOccasion(i)))
    missing.push("requested occasion");
  if (
    clothing.some(
      (i) =>
        slot(i) === "bottom" &&
        input.lowerType &&
        input.lowerType !== "any" &&
        i.categoryId !== input.lowerType,
    )
  )
    missing.push("requested lower-half type");
  if (clothing.length !== target) missing.push("total clothing-piece count");
  const matched = missing.length === 0 && clothing.length === target;
  const blocked = !matched && !input.allowPartial;
  if (input.includeCosmetics)
    for (const category of ["face", "eyes", "lips", "nails", "fragrance"]) {
      const candidates = pool.filter(
        (i) => i.categoryId === category && !selected.includes(i),
      );
      if (candidates.length && !selected.some((i) => i.categoryId === category))
        selected.push(candidates[Math.floor(rng() * candidates.length)]);
    }
  const level = cohesionLevels.find((l) => l.value === (input.cohesion ?? 50));
  const notice = matched
    ? null
    : blocked
      ? "No outfit generated: no match was found for all selected parameters. Lower Outfit cohesion, adjust your choices, or enable Allow closest match."
      : "This outfit did not meet all parameters; this is the closest available match.";
  return {
    itemIds: blocked ? [] : selected.map((i) => i.id),
    status:
      !blocked && selected.length
        ? matched
          ? "complete"
          : "partial"
        : "noMatch",
    missing,
    matchedAllParameters: matched,
    notice,
    seed: input.seed,
    cohesion: {
      threshold: cohesion.threshold,
      style: cohesion.style,
      color: cohesion.color,
      passed: cohesion.passed,
      label: level?.label || "Balanced",
      colorHarmony: input.colorHarmony || "automatic",
    },
    search: { bounded, evaluated, maxCompositions: 5000 },
    reasons: [
      "Uses only your available inventory.",
      `Outfit cohesion: ${level?.label || "Balanced"} (${input.cohesion ?? 50}%).`,
      ...(clothing.length
        ? [
            `Style connection ${cohesion.style}% · color harmony ${cohesion.color}% (styling estimates).`,
          ]
        : []),
      ...(bounded
        ? ["Search is bounded; another seed may find a different combination."]
        : []),
    ],
    algorithmVersion: "cohesion-0.3",
    requestedPieces: target,
    clothingPieces: blocked ? 0 : clothing.length,
  };
}
