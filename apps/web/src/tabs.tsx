export function SectionTabs({
  id,
  label,
  options,
  value,
  onChange,
}: {
  id: string;
  label: string;
  options: string[][];
  value: string;
  onChange: (next: string) => void;
}) {
  return (
    <div className="settings-tabs" role="tablist" aria-label={label}>
      {options.map(([key, name], index) => (
        <button
          type="button"
          role="tab"
          key={key}
          id={`${id}-tab-${key}`}
          aria-controls={`${id}-panel`}
          aria-selected={value === key}
          tabIndex={value === key ? 0 : -1}
          className={value === key ? "selected" : ""}
          onClick={() => onChange(key)}
          onKeyDown={(e) => {
            const next =
              e.key === "ArrowRight"
                ? (index + 1) % options.length
                : e.key === "ArrowLeft"
                  ? (index + options.length - 1) % options.length
                  : e.key === "Home"
                    ? 0
                    : e.key === "End"
                      ? options.length - 1
                      : -1;
            if (next < 0) return;
            e.preventDefault();
            onChange(options[next][0]);
            e.currentTarget.parentElement
              ?.querySelectorAll<HTMLButtonElement>('[role="tab"]')
              [next]?.focus();
          }}
        >
          {name}
        </button>
      ))}
    </div>
  );
}
