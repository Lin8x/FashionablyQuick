import { z } from "zod";
export const ideaCategories = [
  "outfit",
  "tops",
  "bottoms",
  "dresses",
  "outerwear",
  "footwear",
  "accessories",
  "cosmetics",
];
const text = (max) => z.string().trim().max(max).default("");
export const ideaSearchSchema = z
  .object({
    tags: z
      .array(z.string().trim().min(1).max(40))
      .max(10)
      .transform((tags) => [...new Set(tags.map((t) => t.toLowerCase()))])
      .default([]),
    keywords: text(80),
    style: text(40),
    occasion: text(40),
    color: text(30),
    category: z.enum(ideaCategories).default("outfit"),
    provider: z.enum(["wikimedia", "openverse"]).default("wikimedia"),
    page: z.number().int().min(1).max(20).default(1),
    onlineConsent: z.literal(true),
  })
  .strict();
export function ideaQuery(input) {
  const names = {
    outfit: "outfit",
    tops: "shirt",
    bottoms: "pants shorts skirt",
    dresses: "dress",
    outerwear: "jacket coat",
    footwear: "shoes",
    accessories: "fashion accessories",
    cosmetics: "makeup cosmetics",
  };
  return [
    names[input.category],
    ...input.tags,
    input.keywords,
    input.style,
    input.occasion,
    input.color,
  ]
    .filter(Boolean)
    .join(" ");
}
