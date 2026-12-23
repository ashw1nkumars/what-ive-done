import { useEffect, useRef } from "react";
import { Icon } from "./Icon";

const KEYS: [string, string][] = [
  ["J  or  Right", "Next step"],
  ["K  or  Left", "Previous step"],
  ["Space", "Play or pause"],
  ["/", "Search steps"],
  ["?", "This list"],
  ["Esc", "Close"],
];

export function Shortcuts({ onClose }: { onClose: () => void }) {
  const close = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const back = document.activeElement as HTMLElement | null;
    close.current?.focus();
    return () => back?.focus();
  }, []);

  return (
    <div className="overlay" onClick={onClose}>
      <div
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-label="Keyboard shortcuts"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape" || e.key === "Tab") {
            e.preventDefault();
            if (e.key === "Escape") onClose();
          }
        }}
      >
        <div className="dialog-head">
          <span>Shortcuts</span>
          <button ref={close} type="button" className="icon-btn" aria-label="Close shortcuts" onClick={onClose}>
            <Icon name="close" />
          </button>
        </div>
        <dl>
          {KEYS.map(([k, v]) => (
            <div key={k} className="krow">
              <dt>{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
        </dl>
      </div>
    </div>
  );
}
