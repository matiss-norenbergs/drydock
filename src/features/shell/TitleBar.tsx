import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/react/menu";
import type { ReactNode } from "react";
import icon from "../../../src-tauri/icons/icon.svg";
import { ActionItem, type MenuAction } from "@/components/menu";
import { useShellContainer } from "@/components/shell-context";
import { WindowControls } from "./WindowControls";

function BarMenu({ label, children }: { label: string; children: ReactNode }) {
  const shell = useShellContainer() ?? undefined;
  return (
    <Menu container={shell}>
      <MenuTrigger className="app-menubar-trigger">{label}</MenuTrigger>
      <MenuContent className="eu-popover app-menu" align="start" sideOffset={2}>
        {children}
      </MenuContent>
    </Menu>
  );
}

/**
 * Stands in for the native title bar. A drag region only reacts to a press on
 * itself, so the empty containers carry the attribute and the controls do not.
 */
export function TitleBar({
  viewItems,
  helpItems,
  query,
  onQueryChange,
  filterDisabledReason,
  dialogOpen,
}: {
  viewItems: MenuAction[];
  helpItems: MenuAction[];
  query: string;
  onQueryChange: (query: string) => void;
  filterDisabledReason: string | null;
  /** A dialog leaves the bar live for its window buttons and dragging only. */
  dialogOpen: boolean;
}) {
  const disabled = Boolean(filterDisabledReason);
  const version = `Version ${__APP_VERSION__}`;
  return (
    <header className="app-titlebar" data-tauri-drag-region>
      <div className="app-titlebar-start" data-tauri-drag-region>
        <img className="app-appicon" src={icon} alt="" draggable={false} data-tauri-drag-region />
        <div className="app-menubar" inert={dialogOpen}>
          <BarMenu label="View">
            {viewItems.map((item) => (
              <ActionItem key={item.label} {...item} />
            ))}
          </BarMenu>
          <BarMenu label="Help">
            {helpItems.map((item) => (
              <ActionItem key={item.label} {...item} />
            ))}
            <MenuItem
              value="version"
              label={version}
              className="app-menu-item app-muted"
              aria-disabled
              closeOnSelect={false}
            >
              {version}
            </MenuItem>
          </BarMenu>
        </div>
      </div>
      <div className="app-filter" inert={dialogOpen}>
        <input
          className="eu-input"
          type="search"
          aria-label="Filter containers"
          // Read-only rather than disabled, so it stays focusable and can say why.
          aria-disabled={disabled || undefined}
          readOnly={disabled}
          title={filterDisabledReason ?? undefined}
          placeholder={filterDisabledReason ?? "Filter by name, project, image, port or state"}
          value={disabled ? "" : query}
          onChange={(event) => onQueryChange(event.target.value)}
        />
      </div>
      <div className="app-titlebar-end" data-tauri-drag-region>
        <WindowControls />
      </div>
    </header>
  );
}
