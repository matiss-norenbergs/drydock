import { MenuItem } from "@ui-sdk/react/menu";
import type { LucideIcon } from "lucide-react";
import { useId } from "react";

export interface MenuAction {
  label: string;
  /** Accessible name, if the label alone does not say enough. */
  name?: string;
  icon: LucideIcon;
  /** Why the item is unavailable, shown under its label. */
  reason: string | null;
  run: () => void;
}

/** Unavailable items stay focusable, so the reason can be read from the keyboard. */
export function ActionItem({ label, name, icon: Icon, reason, run }: MenuAction) {
  const reasonId = useId();
  return (
    <MenuItem
      value={label}
      label={label}
      className="app-menu-item"
      aria-label={name}
      aria-disabled={reason ? true : undefined}
      aria-describedby={reason ? reasonId : undefined}
      closeOnSelect={!reason}
      onSelect={reason ? undefined : run}
    >
      <Icon className="app-icon" aria-hidden />
      <span>
        <span className="app-menu-label">{label}</span>
        {reason ? (
          <span id={reasonId} className="app-menu-reason">
            {reason}
          </span>
        ) : null}
      </span>
    </MenuItem>
  );
}
