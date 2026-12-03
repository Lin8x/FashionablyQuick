// The five cohesion stops and palette directions (labels match i18n/en/fashionablyquick.ftl).
export const cohesionLevels = [
  { value: 0, label: "Free mix", description: "Mix freely; style and color do not limit the result." },
  { value: 25, label: "Relaxed", description: "Keep a loose connection with room for unexpected combinations." },
  { value: 50, label: "Balanced", description: "Balance a shared style with a harmonious color palette." },
  { value: 75, label: "Coordinated", description: "Favor closely related styles and a deliberate palette." },
  { value: 100, label: "Closely matched", description: "Require matching style tags and a close fit to your color direction." },
];

export const colorHarmonies: [string, string][] = [
  ["automatic", "Automatic harmony"],
  ["tonal", "Tonal · similar hues"],
  ["analogous", "Analogous · neighboring hues"],
  ["complementary", "Complementary · opposite hues"],
  ["triadic", "Triadic · three color families"],
];
