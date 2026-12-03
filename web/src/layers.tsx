import { t } from "./i18n";
import { CohesionControls, cohesionDefaults } from "./cohesion";
export const defaultPlan = {
  ...cohesionDefaults,
  pieces: 3,
  allowPartial: false,
  lowerType: "any",
  includeCosmetics: true,
  layers: {
    top: 1,
    outerwear: 0,
    bottom: 1,
    onepiece: 0,
    footwear: 1,
    accessory: 0,
  },
};
export function LayerControls({
  value,
  onChange,
}: {
  value: typeof defaultPlan;
  onChange: (v: typeof defaultPlan) => void;
}) {
  function layer(key: string, n: number) {
    const previousTotal = Object.values(value.layers).reduce(
      (a, b) => a + b,
      0,
    );
    const layers = { ...value.layers, [key]: n };
    if (key === "onepiece" && n) {
      layers.top = 0;
      layers.bottom = 0;
    }
    if ((key === "top" || key === "bottom") && n) layers.onepiece = 0;
    onChange({
      ...value,
      layers,
      pieces: Math.max(
        1,
        value.pieces === previousTotal
          ? Object.values(layers).reduce((a, b) => a + b, 0)
          : Math.max(
              value.pieces,
              Object.values(layers).reduce((a, b) => a + b, 0),
            ),
      ),
    });
  }
  return (
    <div className="layer-controls">
      <CohesionControls
        value={value}
        onChange={(next) => onChange({ ...value, ...next })}
      />
      <label>
        {t("layers-total-clothing-pieces")}<input
          type="number"
          min={1}
          max={15}
          value={value.pieces}
          onChange={(e) =>
            onChange({ ...value, pieces: Number(e.target.value) })
          }
        />
      </label>
      <p className="hint">
        {t("layers-a-pair-of-shoes-counts")}</p>
      <div className="layer-presets" role="group" aria-label={t("layers-layer-presets")}>
        {[
          [t("layers-preset-separates"), 1, 1, 0, 0],
          [t("layers-preset-with-jacket"), 1, 1, 0, 1],
          [t("layers-preset-one-piece"), 0, 0, 1, 0],
        ].map(([name, top, bottom, onepiece, outerwear]) => (
          <button
            type="button"
            className="button secondary"
            key={name}
            onClick={() =>
              onChange({
                ...value,
                pieces:
                  Number(top) +
                  Number(bottom) +
                  Number(onepiece) +
                  Number(outerwear) +
                  1,
                layers: {
                  top: Number(top),
                  bottom: Number(bottom),
                  onepiece: Number(onepiece),
                  outerwear: Number(outerwear),
                  footwear: 1,
                  accessory: 0,
                },
              })
            }
          >
            {name}
          </button>
        ))}
      </div>
      <details className="advanced-options">
        <summary>
          {t("layers-layers-categories")}<span>
            {Object.entries(value.layers)
              .filter(([, n]) => n > 0)
              .map(
                ([key, n]) =>
                  `${n} ${{ top: n === 1 ? "top" : "tops", bottom: n === 1 ? "lower-half piece" : "lower-half pieces", onepiece: "one-piece", outerwear: n === 1 ? "outer layer" : "outer layers", footwear: "pair of shoes", accessory: n === 1 ? "accessory" : "accessories" }[key as keyof typeof value.layers]}`,
              )
              .join(" · ") || t("layers-no-layers-selected")}
          </span>
        </summary>
        <div className="two-col">
          {[
            ["top", t("layers-count-top"), 3],
            ["outerwear", t("layers-count-outerwear"), 3],
            ["bottom", t("layers-count-bottom"), 2],
            ["onepiece", t("layers-count-onepiece"), 1],
            ["footwear", t("layers-count-footwear"), 1],
            ["accessory", t("layers-count-accessory"), 5],
          ].map(([key, label, max]) => (
            <label key={key}>
              {label}
              <select
                value={value.layers[key as keyof typeof value.layers]}
                onChange={(e) => layer(String(key), Number(e.target.value))}
              >
                {Array.from({ length: Number(max) + 1 }, (_, n) => (
                  <option value={n} key={n}>
                    {n === 0 ? t("layers-none") : n}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </div>
        <p className="hint">
          {t("layers-outer-layers-means-jackets-coats")}</p>
        <label>
          {t("layers-lower-half-type")}<select
            value={value.lowerType}
            onChange={(e) => onChange({ ...value, lowerType: e.target.value })}
          >
            <option value="any">{t("layers-any-lower-half-piece")}</option>
            <option value="bottoms">{t("layers-trousers-jeans")}</option>
            <option value="shorts">{t("layers-shorts")}</option>
            <option value="skirts">{t("layers-skirt")}</option>
          </select>
        </label>
      </details>
      <label className="check-label">
        <input
          type="checkbox"
          checked={value.includeCosmetics}
          onChange={(e) =>
            onChange({ ...value, includeCosmetics: e.target.checked })
          }
        />
        {t("layers-include-cosmetics-not-counted")}</label>
      <label className="check-label">
        <input
          type="checkbox"
          checked={value.allowPartial}
          onChange={(e) =>
            onChange({ ...value, allowPartial: e.target.checked })
          }
        />
        {t("layers-allow-closest-match")}</label>
      <p className="hint">
        {t("layers-when-enabled-show-a-best")}</p>
    </div>
  );
}
