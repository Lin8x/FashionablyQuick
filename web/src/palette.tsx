import { t } from "./i18n";
// The command palette (Ctrl+K or ⌘K): jump anywhere or run a command by typing.
import { useEffect, useMemo, useRef, useState } from "react";
import { Search } from "lucide-react";

export type Command = { id: string; label: string; hint?: string; run: () => void };

export function CommandPalette({ commands }: { commands: Command[] }) {
  const [open, setOpen] = useState(false),
    [query, setQuery] = useState(""),
    [index, setIndex] = useState(0);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setOpen((o) => !o);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);
  useEffect(() => {
    const d = dialog.current;
    if (!d) return;
    if (open && !d.open) {
      setQuery("");
      setIndex(0);
      d.showModal();
    } else if (!open && d.open) d.close();
  }, [open]);
  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    return commands.filter((c) => !q || c.label.toLowerCase().includes(q) || c.hint?.toLowerCase().includes(q)).slice(0, 12);
  }, [query, commands]);
  const run = (c?: Command) => {
    if (!c) return;
    setOpen(false);
    setTimeout(c.run, 0);
  };
  return (
    <dialog ref={dialog} className="command-palette" aria-label={t("palette-command-palette")} onClose={() => setOpen(false)}>
      <div className="command-input">
        <Search size={16} aria-hidden="true" />
        <input
          autoFocus
          aria-label={t("palette-type-a-command")}
          role="combobox"
          aria-expanded="true"
          aria-controls="command-list"
          aria-activedescendant={matches[index] ? "command-" + matches[index].id : undefined}
          placeholder={t("palette-type-a-command-or-page")}
          value={query}
          onChange={(e) => (setQuery(e.target.value), setIndex(0))}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") (e.preventDefault(), setIndex((i) => Math.min(i + 1, matches.length - 1)));
            if (e.key === "ArrowUp") (e.preventDefault(), setIndex((i) => Math.max(i - 1, 0)));
            if (e.key === "Enter") (e.preventDefault(), run(matches[index]));
          }}
        />
      </div>
      <ul id="command-list" role="listbox">
        {matches.map((c, i) => (
          <li key={c.id} id={"command-" + c.id} role="option" aria-selected={i === index} className={i === index ? "active" : ""} onMouseEnter={() => setIndex(i)} onClick={() => run(c)}>
            <span>{c.label}</span>
            {c.hint && <kbd>{c.hint}</kbd>}
          </li>
        ))}
        {matches.length === 0 && <li className="muted">{t("palette-no-matching-command")}</li>}
      </ul>
    </dialog>
  );
}
