import { t } from "./i18n";
import type { CSSProperties } from "react";
import { cohesionLevels, colorHarmonies } from "./cohesion-levels";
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
    <section className="cohesion-controls" aria-label={t("cohesion-outfit-coordination")}>
      <div className="cohesion-heading">
        <label htmlFor="outfit-cohesion">{t("cohesion-outfit-cohesion")}</label>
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
        aria-label={t("cohesion-cohesion-presets")}
      >
        {cohesionLevels.map((l) => (
          <button
            type="button"
            key={l.value}
            aria-pressed={value.cohesion === l.value}
            className={value.cohesion === l.value ? "selected" : ""}
            title={l.label}
            aria-label={t("cohesion-x-percent-x", { value: l.value, label: l.label })}
            onClick={() => onChange({ ...value, cohesion: l.value })}
          >
            {l.value}%
          </button>
        ))}
      </div>
      <div className="cohesion-endpoints" aria-hidden="true">
        <span>{t("cohesion-free-mix")}</span>
        <span>{t("cohesion-closely-matched")}</span>
      </div>
      <p id="cohesion-help" className="hint">
        {t("cohesion-x-based-on-saved-tags", { description: level.description })}</p>
      <details className="advanced-options">
        <summary>
          {t("cohesion-color-palette")}<span>
            {colorHarmonies.find(([id]) => id === value.colorHarmony)?.[1]}
            {value.anchorColor ? ` · ${value.anchorColor.toUpperCase()}` : ""}
          </span>
        </summary>
        <label>
          {t("cohesion-color-palette")}<select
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
          {t("cohesion-build-around-a-color")}</label>
        {value.anchorColor && (
          <label className="anchor-color">
            {t("cohesion-anchor-color")}<input
              type="color"
              aria-label={t("cohesion-anchor-color")}
              value={value.anchorColor}
              onInput={(e) =>
                onChange({ ...value, anchorColor: e.currentTarget.value })
              }
            />
            <span>{value.anchorColor.toUpperCase()}</span>
          </label>
        )}
        <p className="hint">
          {t("cohesion-neutrals-support-the-palette-an")}</p>
      </details>
    </section>
  );
}
