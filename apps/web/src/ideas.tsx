import { useState, useRef, useEffect } from "react";
import { Search, ExternalLink, X } from "lucide-react";
import { api } from "./api";
import { styles } from "../../../packages/contracts/domain.js";
import {
  ideaCategories,
  ideaQuery,
} from "../../../packages/contracts/ideas.js";
const categoryNames: Record<string, string> = {
  outfit: "Outfits",
  tops: "Tops",
  bottoms: "Pants, shorts & skirts",
  dresses: "Dresses & one-pieces",
  outerwear: "Jackets & coats",
  footwear: "Shoes",
  accessories: "Accessories",
  cosmetics: "Beauty",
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
      ? "Choose up to 10 tags. Remove a tag to add another."
      : selected.some((t) => t.length > 40)
        ? "Keep each tag to 40 characters or fewer."
        : query.length > 200
          ? "Shorten your search or remove a few tags (200 characters total)."
          : "";
  const providerName =
    filters.provider === "wikimedia" ? "Wikimedia Commons" : "Openverse";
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
        aria-label="Explore inspiration"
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
                Search inspiration <span className="muted">(optional)</span>
                <input
                  type="search"
                  value={filters.keywords}
                  onChange={(e) => update("keywords", e.target.value)}
                  placeholder="Linen trousers, a night-out look…"
                  maxLength={80}
                />
              </label>
              <button
                className="button primary"
                disabled={!!validation || busy}
              >
                <Search size={16} />
                {busy ? "Exploring…" : "Explore images"}
              </button>
            </div>
            <fieldset className="inspiration-group">
              <legend>Look for</legend>
              <div
                className="inspiration-choices"
                role="group"
                aria-label="Inspiration categories"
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
                Refine with tags <span className="muted">(optional)</span>
              </h2>
              <span className="hint">{tags.length}/10 selected</span>
              {(tags.length > 0 || custom) && (
                <button
                  type="button"
                  className="text-button"
                  onClick={() => {
                    setTags([]);
                    setCustom("");
                  }}
                >
                  Clear tags
                </button>
              )}
            </div>
            <p className="hint">
              Pick any of the tags below, or explore without them. Click a
              selected tag again to remove it.
            </p>
            <fieldset className="inspiration-group">
              <legend>Style</legend>
              <div
                className="inspiration-choices"
                role="group"
                aria-label="Style tags"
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
              <legend>Fabric, fit & season</legend>
              <div
                className="inspiration-choices"
                role="group"
                aria-label="Detail tags"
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
                Add your own tag
                <input
                  value={custom}
                  onChange={(e) => setCustom(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault();
                      addCustom();
                    }
                  }}
                  maxLength={409}
                  placeholder="e.g. workwear"
                  aria-describedby="custom-tag-help"
                />
              </label>
              <button
                type="button"
                className="button secondary"
                disabled={!parseTags(custom).length || !!validation}
                onClick={addCustom}
              >
                Add tag
              </button>
            </div>
            <p id="custom-tag-help" className="hint">
              Up to 10 tags, 40 characters each. Explore also includes any tag
              you’ve typed here.
            </p>
            {tags.length > 0 && (
              <div
                className="inspiration-selected"
                role="group"
                aria-label="Selected tags"
              >
                {tags.map((tag) => (
                  <button
                    type="button"
                    className="inspiration-chip selected"
                    key={tag}
                    aria-label={`Remove ${tag} tag`}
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
                All 10 tag slots are used. Remove one to choose another.
              </p>
            )}
            <details className="inspiration-filters">
              <summary>
                More filters{" "}
                <span className="muted">occasion, color & image source</span>
              </summary>
              <div className="inspiration-filter-fields">
                <label>
                  Occasion
                  <input
                    value={filters.occasion}
                    onChange={(e) => update("occasion", e.target.value)}
                    maxLength={40}
                    placeholder="Work, wedding…"
                  />
                </label>
                <label>
                  Color
                  <input
                    value={filters.color}
                    onChange={(e) => update("color", e.target.value)}
                    maxLength={30}
                    placeholder="Navy, warm neutrals…"
                  />
                </label>
                <label>
                  Image source
                  <select
                    value={filters.provider}
                    onChange={(e) => update("provider", e.target.value)}
                  >
                    <option value="wikimedia">Wikimedia Commons</option>
                    <option value="openverse">Openverse</option>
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
                Searches and images use {providerName}. Only your search and
                chosen filters are sent. Your closet stays private. Use Today
                for outfits you own.
              </p>
              <button type="button" className="text-button" onClick={reset}>
                Reset search
              </button>
            </div>
          </fieldset>
        </form>
        {!validation && (
          <div className="external-searches">
            <span className="hint">Open this search in</span>
            <a
              className="button secondary"
              href={`https://www.pinterest.com/search/pins/?q=${encodeURIComponent(query)}`}
              target="_blank"
              rel="noopener noreferrer"
            >
              Pinterest <ExternalLink size={14} />
            </a>
            <a
              className="button secondary"
              href={`https://openverse.org/search/image?q=${encodeURIComponent(query)}`}
              target="_blank"
              rel="noopener noreferrer"
            >
              Openverse <ExternalLink size={14} />
            </a>
          </div>
        )}
      </section>
      <section
        ref={resultsRef}
        className="ideas-results"
        aria-label="Inspiration results"
        aria-busy={busy}
      >
        {busy && (
          <p role="status">
            Searching{" "}
            {submitted?.provider === "openverse"
              ? "Openverse"
              : "Wikimedia Commons"}{" "}
            for inspiration…
          </p>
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
              Retry search
            </button>
          </div>
        )}
        {!data && !busy && !error && (
          <div className="ideas-empty">
            <Search size={28} />
            <h2>Explore a look</h2>
            <p className="muted">
              Choose a category and explore, type a search, or pick a few tags.
              Tags are optional. Images load only when you choose Explore
              images.
            </p>
          </div>
        )}
        {data && (
          <>
            <div className="ideas-result-heading">
              <div>
                <h2>
                  {data.results.length ? "Inspiration" : "No images found"}
                </h2>
                <p role="status" className="hint">
                  {data.results.length} images · {data.provider}
                </p>
                <p className="hint">Search: {data.query}</p>
                {(query !== data.query || providerName !== data.provider) && (
                  <p className="hint">
                    Filters changed. Choose Explore images to refresh these
                    results.
                  </p>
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
                Clear results
              </button>
            </div>
            {!data.results.length && (
              <p className="hint">
                Try broader or fewer tags, change the category, or use the
                external search links. No closet items were changed.
              </p>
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
                      <span>Image unavailable — open source</span>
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
                Previous images
              </button>
              <span className="hint">
                Page {data.page} · {data.provider}
              </span>
              <button
                className="button secondary"
                disabled={busy || !data.hasMore}
                onClick={() => search(submitted, data.page + 1)}
              >
                More images
              </button>
            </div>
          </>
        )}
      </section>
    </div>
  );
}
