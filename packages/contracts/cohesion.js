// Styling heuristics, not a measure of fashion quality. No external processing.
export const cohesionLevels = [
  {
    value: 0,
    label: "Free mix",
    description: "Mix freely; style and color do not limit the result.",
  },
  {
    value: 25,
    label: "Relaxed",
    description:
      "Keep a loose connection with room for unexpected combinations.",
  },
  {
    value: 50,
    label: "Balanced",
    description: "Balance a shared style with a harmonious color palette.",
  },
  {
    value: 75,
    label: "Coordinated",
    description: "Favor closely related styles and a deliberate palette.",
  },
  {
    value: 100,
    label: "Closely matched",
    description:
      "Require matching style tags and a close fit to your color direction.",
  },
];
export const colorHarmonies = [
  ["automatic", "Automatic harmony"],
  ["tonal", "Tonal · similar hues"],
  ["analogous", "Analogous · neighboring hues"],
  ["complementary", "Complementary · opposite hues"],
  ["triadic", "Triadic · three color families"],
];
// Overlapping editorial neighborhoods, intentionally editable rather than universal taxonomy.
const neighborhoods = [
  ["classic", "minimalist", "formal", "preppy"],
  ["casual", "streetwear", "sporty", "techwear"],
  ["vintage", "romantic", "cottagecore", "bohemian"],
  ["alternative", "gothic", "techwear", "streetwear"],
];
const clamp = (n) => Math.max(0, Math.min(1, n));
export function styleAffinity(a, b) {
  const left = (a || []).map((s) => s.trim().toLowerCase()).filter(Boolean);
  const right = (b || []).map((s) => s.trim().toLowerCase()).filter(Boolean);
  if (!left.length || !right.length) return 0.5;
  if (left.some((s) => right.includes(s))) return 1;
  if (
    neighborhoods.some(
      (group) =>
        left.some((s) => group.includes(s)) &&
        right.some((s) => group.includes(s)),
    )
  )
    return 0.7;
  return 0.15;
}
function swatch(hex) {
  if (!/^#[\da-f]{6}$/i.test(hex || "")) return null;
  const [r, g, b] = hex
    .slice(1)
    .match(/../g)
    .map((v) => parseInt(v, 16) / 255);
  const max = Math.max(r, g, b),
    min = Math.min(r, g, b),
    delta = max - min;
  let hue =
    delta === 0
      ? 0
      : max === r
        ? ((g - b) / delta) % 6
        : max === g
          ? (b - r) / delta + 2
          : (r - g) / delta + 4;
  hue = (hue * 60 + 360) % 360;
  const saturation = max === 0 ? 0 : delta / max;
  // Approximate traditional red/yellow/blue styling wheel, rather than screen-light complements.
  const rgb = [0, 30, 60, 120, 180, 240, 270, 300, 360],
    ryb = [0, 60, 120, 180, 210, 240, 300, 330, 360];
  const k = rgb.findIndex((n, i) => i > 0 && hue <= n);
  const wheelHue =
    ryb[k - 1] +
    ((hue - rgb[k - 1]) / (rgb[k] - rgb[k - 1])) * (ryb[k] - ryb[k - 1]);
  const neutral =
    saturation < 0.16 ||
    max < 0.18 ||
    (hue >= 20 && hue <= 65 && saturation < 0.36);
  return { hue: wheelHue, saturation, value: max, neutral };
}
const distance = (a, b) =>
  Math.min(Math.abs(a.hue - b.hue), 360 - Math.abs(a.hue - b.hue));
function hueAffinity(a, b, mode) {
  if (!a || !b) return 0.5;
  if (a.neutral || b.neutral) return 1;
  const d = distance(a, b);
  const deviation =
    mode === "tonal"
      ? d
      : mode === "analogous"
        ? Math.max(0, d - 45)
        : mode === "complementary"
          ? Math.min(d, 180 - d)
          : mode === "triadic"
            ? Math.min(d, Math.abs(120 - d))
            : Math.min(d, Math.abs(30 - d), Math.abs(120 - d), 180 - d);
  return clamp(1 - Math.max(0, deviation - 12) / 60);
}
function anchorAffinity(a, b) {
  if (!a || !b) return 0.5;
  if (a.neutral || b.neutral) {
    if (a.neutral !== b.neutral) return 0.25;
    return clamp(1 - Math.max(0, Math.abs(a.value - b.value) - 0.1) / 0.65);
  }
  return hueAffinity(a, b, "tonal");
}
export function createCohesionScorer(input) {
  const threshold = (input.cohesion ?? 50) / 100;
  const mode = input.colorHarmony || "automatic";
  const anchor = swatch(input.anchorColor);
  const requested =
    input.style && input.style !== "Any style" ? [input.style] : null;
  const palettes = new WeakMap(),
    pairs = new WeakMap();
  const palette = (item) => {
    if (!palettes.has(item))
      palettes.set(item, [
        { color: swatch(item.color), weight: item.secondaryColor ? 0.8 : 1 },
        ...(item.secondaryColor
          ? [{ color: swatch(item.secondaryColor), weight: 0.2 }]
          : []),
      ]);
    return palettes.get(item);
  };
  const pair = (a, b) => {
    let matches = pairs.get(a);
    if (!matches) {
      matches = new WeakMap();
      pairs.set(a, matches);
    }
    if (!matches.has(b)) {
      let color = 0;
      for (const x of palette(a))
        for (const y of palette(b))
          color += x.weight * y.weight * hueAffinity(x.color, y.color, mode);
      matches.set(b, { style: styleAffinity(a.styles, b.styles), color });
    }
    return matches.get(b);
  };
  return (items) => {
    let style = items.length ? 1 : 0,
      color = items.length ? 1 : 0;
    if (requested)
      for (const item of items)
        style = Math.min(style, styleAffinity(item.styles, requested));
    for (let i = 0; i < items.length; i++)
      for (let j = i + 1; j < items.length; j++) {
        const affinity = pair(items[i], items[j]);
        if (!requested) style = Math.min(style, affinity.style);
        color = Math.min(color, affinity.color);
      }
    const colors = items
      .flatMap((i) => palette(i).map((p) => p.color))
      .filter(Boolean);
    if (anchor && items.length)
      color = Math.min(
        color,
        Math.max(...colors.map((c) => anchorAffinity(c, anchor)), 0),
      );
    const chromatic = colors.filter((c) => !c.neutral);
    // Repeated hues are allowed, but a specific contrast palette needs an actual contrast too.
    if (["complementary", "triadic"].includes(mode)) {
      let contrast = 0;
      if (mode === "complementary") {
        for (let i = 0; i < chromatic.length; i++)
          for (let j = i + 1; j < chromatic.length; j++)
            contrast = Math.max(
              contrast,
              clamp(
                1 -
                  Math.max(0, 180 - distance(chromatic[i], chromatic[j]) - 12) /
                    60,
              ),
            );
      } else {
        for (const base of chromatic) {
          const support = [120, 240].map((offset) => {
            const target = { hue: (base.hue + offset) % 360 };
            return Math.max(
              0,
              ...chromatic.map((c) =>
                clamp(1 - Math.max(0, distance(c, target) - 12) / 60),
              ),
            );
          });
          contrast = Math.max(contrast, Math.min(...support));
        }
      }
      color = Math.min(color, contrast);
    }
    const passed = style + 1e-9 >= threshold && color + 1e-9 >= threshold;
    return {
      threshold: Math.round(threshold * 100),
      style: Math.floor((style + 1e-9) * 100),
      color: Math.floor((color + 1e-9) * 100),
      passed,
      rank: Math.min(style, color),
      missing: [
        ...(style + 1e-9 < threshold ? ["style cohesion"] : []),
        ...(color + 1e-9 < threshold ? ["color harmony"] : []),
      ],
    };
  };
}
