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
        Total clothing pieces
        <input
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
        A pair of shoes counts as one piece. Cosmetics are separate. Extra
        pieces are accessories.
      </p>
      <div className="layer-presets" role="group" aria-label="Layer presets">
        {[
          ["Separates", 1, 1, 0, 0],
          ["With a jacket", 1, 1, 0, 1],
          ["One-piece", 0, 0, 1, 0],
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
          Layers & categories{" "}
          <span>
            {Object.entries(value.layers)
              .filter(([, n]) => n > 0)
              .map(
                ([key, n]) =>
                  `${n} ${{ top: n === 1 ? "top" : "tops", bottom: n === 1 ? "lower-half piece" : "lower-half pieces", onepiece: "one-piece", outerwear: n === 1 ? "outer layer" : "outer layers", footwear: "pair of shoes", accessory: n === 1 ? "accessory" : "accessories" }[key as keyof typeof value.layers]}`,
              )
              .join(" · ") || "No layers selected"}
          </span>
        </summary>
        <div className="two-col">
          {[
            ["top", "Shirts / tops", 3],
            ["outerwear", "Outer layers", 3],
            ["bottom", "Lower-half pieces", 2],
            ["onepiece", "Dress / one-piece", 1],
            ["footwear", "Shoes", 1],
            ["accessory", "Accessories", 5],
          ].map(([key, label, max]) => (
            <label key={key}>
              {label}
              <select
                value={value.layers[key as keyof typeof value.layers]}
                onChange={(e) => layer(String(key), Number(e.target.value))}
              >
                {Array.from({ length: Number(max) + 1 }, (_, n) => (
                  <option value={n} key={n}>
                    {n === 0 ? "None" : n}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </div>
        <p className="hint">
          Outer layers means jackets, coats or blazers worn over a top. Choose 2
          for two outer layers; choose None under shirts to skip a shirt.
        </p>
        <label>
          Lower-half type
          <select
            value={value.lowerType}
            onChange={(e) => onChange({ ...value, lowerType: e.target.value })}
          >
            <option value="any">Any lower-half piece</option>
            <option value="bottoms">Trousers / jeans</option>
            <option value="shorts">Shorts</option>
            <option value="skirts">Skirt</option>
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
        Include cosmetics (not counted)
      </label>
      <label className="check-label">
        <input
          type="checkbox"
          checked={value.allowPartial}
          onChange={(e) =>
            onChange({ ...value, allowPartial: e.target.checked })
          }
        />
        Allow closest match
      </label>
      <p className="hint">
        When enabled, show a best-effort look and its shortfalls. Exclusions and
        availability are always respected.
      </p>
    </div>
  );
}
