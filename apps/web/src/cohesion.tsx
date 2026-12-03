import type { CSSProperties } from "react";
import {
  cohesionLevels,
  colorHarmonies,
} from "../../../packages/contracts/cohesion.js";
export const cohesionDefaults = {
  cohesion: 50,
  colorHarmony: "automatic",
  anchorColor: "",
};
export function CohesionControls({
  value,
  onChange,
}: {
  value: typeof cohesionDefaults;
  onChange: (next: typeof cohesionDefaults) => void;
}) {
  const level =
    cohesionLevels.find((l) => l.value === value.cohesion) || cohesionLevels[2];
  return (
    <section className="cohesion-controls" aria-label="Outfit coordination">
      <div className="cohesion-heading">
        <label htmlFor="outfit-cohesion">Outfit cohesion</label>
        <output htmlFor="outfit-cohesion">
          {value.cohesion}% · {level.label}
        </output>
      </div>
      <input
        id="outfit-cohesion"
        className="cohesion-range"
        type="range"
        min={0}
        max={100}
        step={25}
        value={value.cohesion}
        aria-valuetext={`${value.cohesion} percent, ${level.label}`}
        aria-describedby="cohesion-help"
        style={{ "--cohesion": `${value.cohesion}%` } as CSSProperties}
        onChange={(e) =>
          onChange({ ...value, cohesion: Number(e.target.value) })
        }
      />
      <div
        className="cohesion-stops"
        role="group"
        aria-label="Cohesion presets"
      >
        {cohesionLevels.map((l) => (
          <button
            type="button"
            key={l.value}
            aria-pressed={value.cohesion === l.value}
            className={value.cohesion === l.value ? "selected" : ""}
            title={l.label}
            aria-label={`${l.value} percent, ${l.label}`}
            onClick={() => onChange({ ...value, cohesion: l.value })}
          >
            {l.value}%
          </button>
        ))}
      </div>
      <div className="cohesion-endpoints" aria-hidden="true">
        <span>Free mix</span>
        <span>Closely matched</span>
      </div>
      <p id="cohesion-help" className="hint">
        {level.description} Based on saved tags and swatches.
      </p>
      <details className="advanced-options">
        <summary>
          Color palette{" "}
          <span>
            {colorHarmonies.find(([id]) => id === value.colorHarmony)?.[1]}
            {value.anchorColor ? ` · ${value.anchorColor.toUpperCase()}` : ""}
          </span>
        </summary>
        <label>
          Color palette
          <select
            value={value.colorHarmony}
            onChange={(e) =>
              onChange({ ...value, colorHarmony: e.target.value })
            }
          >
            {colorHarmonies.map(([id, label]) => (
              <option key={id} value={id}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={!!value.anchorColor}
            onChange={(e) =>
              onChange({
                ...value,
                anchorColor: e.target.checked ? "#345caa" : "",
              })
            }
          />
          Build around a color
        </label>
        {value.anchorColor && (
          <label className="anchor-color">
            Anchor color
            <input
              type="color"
              aria-label="Anchor color"
              value={value.anchorColor}
              onInput={(e) =>
                onChange({ ...value, anchorColor: e.currentTarget.value })
              }
            />
            <span>{value.anchorColor.toUpperCase()}</span>
          </label>
        )}
        <p className="hint">
          Neutrals support the palette. An anchor color should appear in at
          least one piece. Lower cohesion allows more freedom; required layers
          and exclusions still apply.
        </p>
      </details>
    </section>
  );
}
