import { useLayoutEffect, useRef } from "react";
import type { NumberedLine } from "./useLogs";

/** Plain text only: React escapes it, and nothing is ever parsed as HTML. */
export function OutputView({
  lines,
  follow,
  onFollowChange,
  label,
}: {
  lines: NumberedLine[];
  follow: boolean;
  onFollowChange: (follow: boolean) => void;
  label: string;
}) {
  const box = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (follow && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [lines, follow]);

  return (
    <div
      ref={box}
      className="app-output app-mono"
      role="log"
      aria-label={label}
      aria-live="off"
      tabIndex={0}
      onWheel={(event) => event.deltaY < 0 && follow && onFollowChange(false)}
      onScroll={(event) => {
        const el = event.currentTarget;
        const atEnd = el.scrollHeight - el.scrollTop - el.clientHeight < 4;
        if (atEnd && !follow) onFollowChange(true);
      }}
    >
      {lines.map((line) => (
        <div key={line.number} className={line.error ? "app-stderr" : undefined}>
          {line.text || " "}
        </div>
      ))}
    </div>
  );
}
