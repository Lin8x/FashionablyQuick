import { useState } from "react";

export function AccountPicker({
  users,
  value,
  onChange,
  label = "Account",
  optional = false,
}: {
  users: any[];
  value: string;
  onChange: (id: string) => void;
  label?: string;
  optional?: boolean;
}) {
  const [query, setQuery] = useState("");
  const [page, setPage] = useState(0);
  const matches = users.filter((u) =>
    `${u.name || ""} ${u.username} ${u.role}`
      .toLowerCase()
      .includes(query.trim().toLowerCase()),
  );
  const pages = Math.max(1, Math.ceil(matches.length / 12));
  const current = Math.min(page, pages - 1);
  const selected = users.find((u) => u.id === value);
  return (
    <fieldset className="account-picker">
      <legend>{label}</legend>
      <label>
        Search {label.toLowerCase()}
        <input
          type="search"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setPage(0);
          }}
          placeholder="Name, username or role"
        />
      </label>
      <p className="hint">
        Selected:{" "}
        {selected
          ? `${selected.name || selected.username} (@${selected.username})`
          : "none"}
        {optional && value && (
          <>
            {" "}
            ·{" "}
            <button
              type="button"
              className="text-button"
              onClick={() => onChange("")}
            >
              Clear
            </button>
          </>
        )}
      </p>
      <div
        className="account-options"
        role="group"
        aria-label={`${label} choices`}
      >
        {matches.slice(current * 12, current * 12 + 12).map((u) => (
          <button
            type="button"
            key={u.id}
            aria-pressed={value === u.id}
            className={
              value === u.id ? "account-option selected" : "account-option"
            }
            onClick={() => onChange(u.id)}
          >
            <strong>{u.name || u.username}</strong>
            <span>
              @{u.username} · {u.role}
            </span>
          </button>
        ))}
        {!matches.length && <p className="hint">No matching accounts.</p>}
      </div>
      <div className="button-row pagination">
        <button
          type="button"
          className="button secondary"
          disabled={!current}
          onClick={() => setPage(current - 1)}
        >
          Previous
        </button>
        <span className="hint">
          {matches.length} accounts · {current + 1} / {pages}
        </span>
        <button
          type="button"
          className="button secondary"
          disabled={current + 1 >= pages}
          onClick={() => setPage(current + 1)}
        >
          Next
        </button>
      </div>
    </fieldset>
  );
}
