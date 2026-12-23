import { useEffect, useRef, useState } from "react";
import { Icon } from "./Icon";

interface Props {
  events: string[];
  selected: Set<string>;
  onToggle: (event: string) => void;
  onClear: () => void;
}

/** The long list of event kinds, collapsed into one dropdown of checkboxes. */
export function EventsMenu({ events, selected, onToggle, onClear }: Props) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => !root.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setOpen(false);
      root.current?.querySelector("button")?.focus();
    };
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  return (
    <div className="menu" ref={root}>
      <button
        type="button"
        className={`chip ${selected.size > 0 ? "on" : ""}`}
        aria-haspopup="true"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        Events
        {selected.size > 0 && <span className="count">{selected.size}</span>}
        <Icon name="chevron" size={12} />
      </button>
      {open && (
        <div className="menu-list" role="group" aria-label="Event kinds">
          {events.map((ev) => (
            <label key={ev} className="menu-item">
              <input type="checkbox" checked={selected.has(ev)} onChange={() => onToggle(ev)} />
              <span>{ev}</span>
            </label>
          ))}
          <button type="button" className="menu-clear" onClick={onClear} disabled={selected.size === 0}>
            Clear
          </button>
        </div>
      )}
    </div>
  );
}
