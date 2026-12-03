// Records results from the 0.1.0 outfit generator (packages/contracts/domain.js) so the Rust
// port in crates/fq-core can be checked against it. The 0.1.0 code is no longer on main; run it
// from a checkout of the frozen snapshot (git worktree add ../fq-legacy v0.1.0-legacy, npm ci):
//
//   node path/to/make-generation-vectors.mjs > crates/fq-core/tests/vectors/generation-0.1.0.json
//
// Cases are generated from a fixed seed, so the output is reproducible.
import { generate, itemSchema, categories, styles } from "../../packages/contracts/domain.js";

let s = 12345;
const rand = () => ((s = (Math.imul(s, 1103515245) + 12345) >>> 0) / 4294967296);
const pick = (a) => a[Math.floor(rand() * a.length)];
const hex = () => "#" + [0, 0, 0].map(() => Math.floor(rand() * 256).toString(16).padStart(2, "0")).join("");
const uuid = (n) => `00000000-0000-4000-8000-${String(n).padStart(12, "0")}`;
const occasions = ["", "Everyday", "Work", "Party", "Wedding"];
const cats = categories.map((c) => c.id);

function closet(n, friendly = false) {
  const items = [];
  for (let i = 0; i < n; i++) {
    const raw = {
      name: `item ${i}`,
      categoryId: friendly ? pick(["tops", "bottoms", "shorts", "skirts", "outerwear", "footwear", "accessories", "onepiece", "lips", "face"]) : rand() < 0.05 ? null : pick(cats),
      color: hex(),
      secondaryColor: rand() < 0.3 ? hex() : "",
      styles: Array.from({ length: Math.floor(rand() * 3) }, () => pick(styles)),
      occasion: friendly ? pick(["", "Everyday"]) : pick(occasions),
      status: rand() < 0.1 ? pick(["laundry", "unavailable", "archived"]) : "active",
      avoid: rand() < 0.05,
      expiresOn: rand() < 0.1 ? pick(["2000-01-01", "2999-01-01"]) : "",
    };
    // Keep only fields that differ from the schema defaults; both sides fill in defaults.
    const full = itemSchema.parse(raw), defaults = itemSchema.parse({ name: "x" });
    const lean = { id: uuid(i), name: full.name };
    for (const [k, v] of Object.entries(full))
      if (k !== "name" && JSON.stringify(v) !== JSON.stringify(defaults[k])) lean[k] = v;
    items.push(lean);
  }
  return items;
}

const cases = [];
for (let c = 0; c < 220; c++) {
  // The last 60 cases use well-stocked closets, so successful outfits are well covered too.
  const friendly = c >= 160;
  const items = closet(friendly ? 25 + Math.floor(rand() * 15) : Math.floor(rand() * 35), friendly);
  const useLayers = rand() < 0.6;
  const layers = {
    top: Math.floor(rand() * 3),
    outerwear: Math.floor(rand() * 2),
    bottom: Math.floor(rand() * 2),
    onepiece: 0,
    footwear: Math.floor(rand() * 2),
    accessory: Math.floor(rand() * 2),
  };
  if (rand() < 0.15) Object.assign(layers, { top: 0, bottom: 0, onepiece: 1 });
  const sum = Object.values(layers).reduce((a, b) => a + b, 0);
  const request = {
    seed: "case-" + c,
    occasion: pick(["Everyday", "", "Work", "Party"]),
    style: rand() < 0.5 ? "Any style" : pick(styles),
    lockedItemIds: items.length && rand() < 0.2 ? [pick(items).id] : [],
    excludedItemIds: items.length && rand() < 0.3 ? [pick(items).id] : [],
    allowPartial: rand() < 0.4,
    cohesion: friendly ? pick([0, 0, 25, 50]) : pick([0, 0, 25, 25, 50, 75, 100]),
    colorHarmony: pick(["automatic", "tonal", "analogous", "complementary", "triadic"]),
    anchorColor: rand() < 0.2 ? hex() : "",
    includeCosmetics: rand() < 0.5,
    pieces: useLayers ? Math.max(1, sum + Math.floor(rand() * 2)) : 3,
    ...(useLayers ? { layers } : {}),
    lowerType: pick(["any", "any", "bottoms", "shorts", "skirts"]),
  };
  let result;
  try {
    const r = generate(items.map((i) => ({ ...itemSchema.parse(i), id: i.id, photos: [] })), request);
    result = { error: null, itemIds: r.itemIds, status: r.status, missing: r.missing, search: r.search, cohesion: r.cohesion };
  } catch (e) {
    result = { error: e.message };
  }
  cases.push({ items, request, result });
}

// The first numbers of the seeded generator, to check the RNG port on its own.
let a = 2166136261;
for (const ch of "today") a = Math.imul(a ^ ch.charCodeAt(0), 16777619);
const rng = () => {
  a += 0x6d2b79f5;
  let t = a;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const note = "Recorded from the 0.1.0 generator by tests/legacy/make-generation-vectors.mjs. Do not edit.";
process.stdout.write(JSON.stringify({ note, rng: { today: [rng(), rng(), rng()] }, cases }) + "\n");
