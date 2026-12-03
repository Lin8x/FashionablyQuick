import sharp from "sharp";
// CIELAB (D65), with Euclidean delta-E 1976 for clustering/separation.
export function lab(rgb) {
  const linear = rgb.map((v) => {
    v /= 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  const [r, g, b] = linear;
  const f = (t) => (t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116);
  const x = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047),
    y = f(0.2126729 * r + 0.7151522 * g + 0.072175 * b),
    z = f((0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
}
const distance = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]));
export function paletteFromPixels(bytes, width, height) {
  const bins = new Map();
  let total = 0;
  for (let y = 1; y < height - 1; y++)
    for (let x = 1; x < width - 1; x++) {
      const p = (y * width + x) * 4;
      if (
        bytes[p + 3] < 245 ||
        bytes[p - 4 + 3] < 245 ||
        bytes[p + 4 + 3] < 245 ||
        bytes[p - width * 4 + 3] < 245 ||
        bytes[p + width * 4 + 3] < 245
      )
        continue;
      const rgb = [bytes[p], bytes[p + 1], bytes[p + 2]],
        key = rgb.map((v) => v >> 4).join(",");
      const bin = bins.get(key) || { sum: [0, 0, 0], n: 0 };
      for (let i = 0; i < 3; i++) bin.sum[i] += rgb[i];
      bin.n++;
      total++;
      bins.set(key, bin);
    }
  if (!total)
    throw new Error("Not enough opaque foreground pixels to estimate colors.");
  const samples = [...bins.values()]
    .sort((a, b) => b.n - a.n)
    .map((b) => ({ rgb: b.sum.map((v) => v / b.n), n: b.n }));
  const clusters = [];
  // Merge lighting variations into prominent perceptual clusters, not separate swatches.
  for (const s of samples) {
    const color = lab(s.rgb);
    let nearest = null,
      best = Infinity;
    for (const c of clusters) {
      const d = distance(color, c.lab);
      if (d < best) {
        best = d;
        nearest = c;
      }
    }
    if (nearest && best < 18) {
      const n = nearest.n + s.n;
      nearest.rgb = nearest.rgb.map(
        (v, i) => (v * nearest.n + s.rgb[i] * s.n) / n,
      );
      nearest.n = n;
      nearest.lab = lab(nearest.rgb);
    } else if (clusters.length < 48) clusters.push({ ...s, lab: color });
  }
  clusters.sort((a, b) => b.n - a.n);
  const primary = clusters[0];
  const secondary = clusters
    .filter(
      (c) =>
        c !== primary &&
        c.n / total >= 0.025 &&
        distance(primary.lab, c.lab) >= 25,
    )
    .sort((a, b) => b.n - a.n)[0];
  const swatch = (c) => ({
    hex:
      "#" +
      c.rgb.map((v) => Math.round(v).toString(16).padStart(2, "0")).join(""),
    proportion: Math.round((c.n / total) * 1000) / 1000,
  });
  return {
    primary: swatch(primary),
    secondary: secondary ? swatch(secondary) : null,
    method: "foreground-Lab-clusters-v1",
    sampledPixels: total,
  };
}
export async function extractPalette(path) {
  const { data, info } = await sharp(path, { limitInputPixels: 16000000 })
    .resize({
      width: 160,
      height: 160,
      fit: "inside",
      withoutEnlargement: true,
    })
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  return paletteFromPixels(data, info.width, info.height);
}
