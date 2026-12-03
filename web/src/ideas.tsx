import { t } from "./i18n";
import { useState, useRef, useEffect } from "react";
import { Search, ExternalLink, X } from "lucide-react";
import { api } from "./api";
import { styles } from "./taxonomy";
import { ideaCategories, ideaQuery } from "./ideas-search";
const categoryNames: Record<string, string> = {
  outfit: t("ideas-category-outfit"),
  tops: t("ideas-category-tops"),
  bottoms: t("ideas-category-bottoms"),
  dresses: t("ideas-category-dresses"),
  outerwear: t("ideas-category-outerwear"),
  footwear: t("ideas-category-footwear"),
  accessories: t("ideas-category-accessories"),
  cosmetics: t("ideas-category-cosmetics"),
};
const detailTags = [
  "Linen",
  "Denim",
  "Knitwear",
  "Oversized",
  "Tailored",
  "Layered",
  "Summer",
  "Winter",
];
const defaults = {
  keywords: "",
  style: "",
  occasion: "",
  color: "",
  category: "outfit",
  provider: "wikimedia",
};
const parseTags = (text: string) =>
  text
    .split(",")
    .map((t) => t.trim().toLowerCase())
    .filter(Boolean);
export function Inspiration() {
  const resultsRef = useRef<HTMLElement>(null);
  const [tags, setTags] = useState<string[]>([]),
    [custom, setCustom] = useState("");
  const [filters, setFilters] = useState({ ...defaults });
  const [data, setData] = useState<any>(null),
    [submitted, setSubmitted] = useState<any>(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const [failed, setFailed] = useState<string[]>([]);
  useEffect(() => {
    if (data || error) resultsRef.current?.scrollIntoView({ block: "start" });
  }, [data, error]);
  const selected = [...new Set([...tags, ...parseTags(custom)])];
  const params = {
    ...filters,
    keywords: filters.keywords.trim(),
    occasion: filters.occasion.trim(),
    color: filters.color.trim(),
    tags: selected,
  };
  const query = ideaQuery(params);
  const validation =
    selected.length > 10
      ? t("ideas-too-many-tags")
      : selected.some((t) => t.length > 40)
        ? t("ideas-tag-too-long")
        : query.length > 200
          ? t("ideas-search-too-long")
          : "";
  const providerName =
    filters.provider === "wikimedia" ? "Wikimedia Commons" : "Openverse"; // i18n-ignore (names)
  const update = (key: string, value: string) =>
    setFilters((old) => ({ ...old, [key]: value }));
  const addCustom = () => {
    if (!validation && custom.trim()) {
      setTags(selected);
      setCustom("");
    }
  };
  const toggleTag = (name: string) => {
    const tag = name.toLowerCase();
    setTags((old) =>
      old.includes(tag)
        ? old.filter((t) => t !== tag)
        : old.length < 10
          ? [...old, tag]
          : old,
    );
  };
  const reset = () => {
    setTags([]);
    setCustom("");
    setFilters({ ...defaults });
    setData(null);
    setSubmitted(null);
    setError("");
    setFailed([]);
  };
  async function search(input: any, page = 1) {
    setBusy(true);
    setError("");
    setData(null);
    setFailed([]);
    setSubmitted(input);
    try {
      setData(
        (
          await api("/ideas/search", {
            method: "POST",
            body: JSON.stringify({ ...input, page, onlineConsent: true }),
          })
        ).data,
      );
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="inspiration-workspace">
      <section
        className="settings-card inspiration-controls"
        aria-label={t("ideas-explore-inspiration")}
      >
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (!validation && !busy) {
              setTags(selected);
              setCustom("");
              search(params);
            }
          }}
        >
          <fieldset disabled={busy} className="inspiration-fields">
            <div className="inspiration-search-row">
              <label>
                {t("ideas-search-inspiration")}{" "}<span className="muted">{t("main-optional-3")}</span>
                <input
                  type="search"
                  value={filters.keywords}
                  onChange={(e) => update("keywords", e.target.value)}
                  placeholder={t("ideas-linen-trousers-a-night-out")}
                  maxLength={80}
                />
              </label>
              <button
                className="button primary"
                disabled={!!validation || busy}
              >
                <Search size={16} />
                {busy ? t("ideas-exploring") : t("ideas-explore-images")}
              </button>
            </div>
            <fieldset className="inspiration-group">
              <legend>{t("ideas-look-for")}</legend>
              <div
                className="inspiration-choices"
                role="group"
                aria-label={t("ideas-inspiration-categories")}
              >
                {ideaCategories.map((c) => (
                  <button
                    type="button"
                    key={c}
                    aria-pressed={filters.category === c}
                    className={
                      filters.category === c
                        ? "inspiration-chip selected"
                        : "inspiration-chip"
                    }
                    onClick={() => update("category", c)}
                  >
                    {categoryNames[c]}
                  </button>
                ))}
              </div>
            </fieldset>
            <div className="inspiration-tags-heading">
              <h2>
                {t("ideas-refine-with-tags")}{" "}<span className="muted">{t("main-optional-3")}</span>
              </h2>
              <span className="hint">{t("ideas-x-10-selected", { length: tags.length })}</span>
              {(tags.length > 0 || custom) && (
                <button
                  type="button"
                  className="text-button"
                  onClick={() => {
                    setTags([]);
                    setCustom("");
                  }}
                >
                  {t("ideas-clear-tags")}</button>
              )}
            </div>
            <p className="hint">
              {t("ideas-pick-any-of-the-tags")}</p>
            <fieldset className="inspiration-group">
              <legend>{t("main-style")}</legend>
              <div
                className="inspiration-choices"
                role="group"
                aria-label={t("main-style-tags")}
              >
                {styles.map((name) => (
                  <button
                    type="button"
                    key={name}
                    aria-pressed={tags.includes(name.toLowerCase())}
                    disabled={
                      !tags.includes(name.toLowerCase()) &&
                      selected.length >= 10
                    }
                    className={
                      tags.includes(name.toLowerCase())
                        ? "inspiration-chip selected"
                        : "inspiration-chip"
                    }
                    onClick={() => toggleTag(name)}
                  >
                    {name}
                  </button>
                ))}
              </div>
            </fieldset>
            <fieldset className="inspiration-group">
              <legend>{t("ideas-fabric-fit-season")}</legend>
              <div
                className="inspiration-choices"
                role="group"
                aria-label={t("ideas-detail-tags")}
              >
                {detailTags.map((name) => (
                  <button
                    type="button"
                    key={name}
                    aria-pressed={tags.includes(name.toLowerCase())}
                    disabled={
                      !tags.includes(name.toLowerCase()) &&
                      selected.length >= 10
                    }
                    className={
                      tags.includes(name.toLowerCase())
                        ? "inspiration-chip selected"
                        : "inspiration-chip"
                    }
                    onClick={() => toggleTag(name)}
                  >
                    {name}
                  </button>
                ))}
              </div>
            </fieldset>
            <div className="inspiration-custom">
              <label>
                {t("ideas-add-your-own-tag")}<input
                  value={custom}
                  onChange={(e) => setCustom(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      addCustom();
                    }
                  }}
                  maxLength={409}
                  placeholder={t("ideas-e-g-workwear")}
                  aria-describedby="custom-tag-help"
                />
              </label>
              <button
                type="button"
                className="button secondary"
                disabled={!parseTags(custom).length || !!validation}
                onClick={addCustom}
              >
                {t("ideas-add-tag")}</button>
            </div>
            <p id="custom-tag-help" className="hint">
              {t("ideas-up-to-10-tags-40")}</p>
            {tags.length > 0 && (
              <div
                className="inspiration-selected"
                role="group"
                aria-label={t("ideas-selected-tags")}
              >
                {tags.map((tag) => (
                  <button
                    type="button"
                    className="inspiration-chip selected"
                    key={tag}
                    aria-label={t("ideas-remove-x-tag", { tag })}
                    onClick={() =>
                      setTags((old) => old.filter((t) => t !== tag))
                    }
                  >
                    {tag}
                    <X size={13} />
                  </button>
                ))}
              </div>
            )}
            {selected.length >= 10 && !validation && (
              <p className="hint" role="status">
                {t("ideas-all-10-tag-slots-are")}</p>
            )}
            <details className="inspiration-filters">
              <summary>
                {t("ideas-more-filters")}<span className="muted">{t("ideas-occasion-color-image-source")}</span>
              </summary>
              <div className="inspiration-filter-fields">
                <label>
                  {t("main-occasion")}<input
                    value={filters.occasion}
                    onChange={(e) => update("occasion", e.target.value)}
                    maxLength={40}
                    placeholder={t("ideas-work-wedding")}
                  />
                </label>
                <label>
                  {t("ideas-color")}<input
                    value={filters.color}
                    onChange={(e) => update("color", e.target.value)}
                    maxLength={30}
                    placeholder={t("ideas-navy-warm-neutrals")}
                  />
                </label>
                <label>
                  {t("ideas-image-source")}<select
                    value={filters.provider}
                    onChange={(e) => update("provider", e.target.value)}
                  >
                    <option value="wikimedia">{t("ideas-wikimedia-commons")}</option>
                    <option value="openverse">{t("ideas-openverse")}</option>
                  </select>
                </label>
              </div>
            </details>
            {validation && (
              <p className="error" role="status">
                {validation}
              </p>
            )}
            <div className="inspiration-footer">
              <p className="hint">
                {t("ideas-searches-and-images-use-x", { providerName })}</p>
              <button type="button" className="text-button" onClick={reset}>
                {t("ideas-reset-search")}</button>
            </div>
          </fieldset>
        </form>
        {!validation && (
          <div className="external-searches">
            <span className="hint">{t("ideas-open-this-search-in")}</span>
            <a
              className="button secondary"
              href={`https://www.pinterest.com/search/pins/?q=${encodeURIComponent(query)}`}
              target="_blank"
              rel="noopener noreferrer"
            >
              {t("ideas-pinterest")}{" "}<ExternalLink size={14} />
            </a>
            <a
              className="button secondary"
              href={`https://openverse.org/search/image?q=${encodeURIComponent(query)}`}
              target="_blank"
              rel="noopener noreferrer"
            >
              {t("ideas-openverse")}{" "}<ExternalLink size={14} />
            </a>
          </div>
        )}
      </section>
      <section
        ref={resultsRef}
        className="ideas-results"
        aria-label={t("ideas-inspiration-results")}
        aria-busy={busy}
      >
        {busy && (
          <p role="status">
            {t("ideas-searching")}{submitted?.provider === "openverse"
              ? t("ideas-openverse")
              : t("ideas-wikimedia-commons")}{" "}{t("ideas-for-inspiration")}</p>
        )}
        {error && (
          <div className="settings-card">
            <p role="alert" className="error">
              {error}
            </p>
            <button
              className="button secondary"
              onClick={() => search(submitted)}
            >
              {t("ideas-retry-search")}</button>
          </div>
        )}
        {!data && !busy && !error && (
          <div className="ideas-empty">
            <Search size={28} />
            <h2>{t("ideas-explore-a-look")}</h2>
            <p className="muted">
              {t("ideas-choose-a-category-and-explore")}</p>
          </div>
        )}
        {data && (
          <>
            <div className="ideas-result-heading">
              <div>
                <h2>
                  {data.results.length ? t("ideas-inspiration") : t("ideas-no-images-found")}
                </h2>
                <p role="status" className="hint">
                  {t("ideas-x-images-x", { length: data.results.length, provider: data.provider })}</p>
                <p className="hint">{t("ideas-search-x", { query: data.query })}</p>
                {(query !== data.query || providerName !== data.provider) && (
                  <p className="hint">
                    {t("ideas-filters-changed-choose-explore-images")}</p>
                )}
              </div>
              <button
                className="button secondary"
                onClick={() => {
                  setData(null);
                  setError("");
                  setSubmitted(null);
                }}
              >
                {t("ideas-clear-results")}</button>
            </div>
            {!data.results.length && (
              <p className="hint">
                {t("ideas-try-broader-or-fewer-tags")}</p>
            )}
            <div className="ideas-grid">
              {data.results.map((r: any) => (
                <article className="idea-card" key={r.id}>
                  <a
                    href={r.sourceURL}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="idea-image"
                  >
                    {failed.includes(r.id) ? (
                      <span>{t("ideas-image-unavailable-open-source")}</span>
                    ) : (
                      <img
                        src={r.thumbnail}
                        alt={r.title}
                        loading="lazy"
                        referrerPolicy="no-referrer"
                        onError={() => setFailed((old) => [...old, r.id])}
                      />
                    )}
                  </a>
                  <div className="idea-caption">
                    <a
                      href={r.sourceURL}
                      target="_blank"
                      rel="noopener noreferrer"
                    >
                      {r.title} <ExternalLink size={12} />
                    </a>
                    <p>
                      {r.creatorURL ? (
                        <a
                          href={r.creatorURL}
                          target="_blank"
                          rel="noopener noreferrer"
                        >
                          {r.creator}
                        </a>
                      ) : (
                        r.creator
                      )}{" "}
                      ·{" "}
                      <a
                        href={r.licenseURL}
                        target="_blank"
                        rel="noopener noreferrer"
                      >
                        {r.license}
                      </a>
                    </p>
                  </div>
                </article>
              ))}
            </div>
            <div className="button-row pagination">
              <button
                className="button secondary"
                disabled={busy || data.page <= 1}
                onClick={() => search(submitted, data.page - 1)}
              >
                {t("ideas-previous-images")}</button>
              <span className="hint">
                {t("ideas-page-x-x", { page: data.page, provider: data.provider })}</span>
              <button
                className="button secondary"
                disabled={busy || !data.hasMore}
                onClick={() => search(submitted, data.page + 1)}
              >
                {t("ideas-more-images")}</button>
            </div>
          </>
        )}
      </section>
    </div>
  );
}
