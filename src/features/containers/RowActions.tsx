import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/react/menu";
import { Tooltip, TooltipContent, TooltipTrigger } from "@ui-sdk/react/tooltip";
import {
  CircleArrowUp,
  Ellipsis,
  Hammer,
  Play,
  RefreshCcw,
  RotateCw,
  ScrollText,
  Square,
  type LucideIcon,
} from "lucide-react";
import { useId } from "react";
import type { Action, ContainerInfo, JobKind, ServiceCapability } from "@/api";
import { useShellContainer } from "@/components/shell-context";
import { Button } from "@/components/ui";

const BUSY = "Another operation is running in this project";

interface Item {
  label: string;
  /** Accessible name, which also says which container. */
  name: string;
  icon: LucideIcon;
  /** Why the item is unavailable, shown under its label. */
  reason: string | null;
  run: () => void;
}

/** Unavailable items stay focusable, so the reason can be read from the keyboard. */
function ActionItem({ label, name, icon: Icon, reason, run }: Item) {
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

function MoreMenu({ containerName, items }: { containerName: string; items: Item[] }) {
  const shell = useShellContainer() ?? undefined;
  return (
    <Menu container={shell}>
      <Tooltip container={shell}>
        <MenuTrigger
          className="eu-btn"
          data-variant="secondary"
          aria-label={`More actions for ${containerName}`}
          render={<TooltipTrigger />}
        >
          <Ellipsis className="app-icon" aria-hidden />
        </MenuTrigger>
        <TooltipContent className="eu-tooltip" sideOffset={8}>
          More actions
        </TooltipContent>
      </Tooltip>
      <MenuContent className="eu-popover app-menu" align="end" sideOffset={6}>
        {items.map((item) => (
          <ActionItem key={item.label} {...item} />
        ))}
      </MenuContent>
    </Menu>
  );
}

export function RowActions({
  container,
  busy,
  capability,
  onAction,
  onLogs,
  onJob,
}: {
  container: ContainerInfo;
  busy: boolean;
  capability: ServiceCapability | undefined;
  onAction: (action: Action, container: ContainerInfo) => void;
  onLogs: (container: ContainerInfo) => void;
  onJob: (container: ContainerInfo, kind: JobKind) => void;
}) {
  const { state, name } = container;
  const active = state === "running" || state === "paused" || state === "restarting";
  const toggle: Action = active ? "stop" : "start";
  const toggleLabel = active ? "Stop" : "Start";
  const toggleReason = busy
    ? BUSY
    : active || state === "exited" || state === "created"
      ? null
      : `Cannot start a ${state} container`;
  const restartReason = busy ? BUSY : state === "removing" ? "Being removed" : null;

  const updateReason = !container.compose
    ? "Not part of a Compose project"
    : container.compose.oneoff
      ? "Created by docker compose run"
      : busy
        ? BUSY
        : !capability
          ? "Reading the project"
          : capability.disabled_reason;
  const rebuildReason =
    updateReason ?? (capability?.has_build ? null : "This service has no build section");

  const items: Item[] = [
    {
      label: "Restart",
      name: `Restart ${name}`,
      icon: RotateCw,
      reason: restartReason,
      run: () => onAction("restart", container),
    },
    {
      label: "Rebuild",
      name: `Rebuild ${name}`,
      icon: Hammer,
      reason: rebuildReason,
      run: () => onJob(container, "rebuild"),
    },
    {
      label: "Rebuild from scratch",
      name: `Rebuild ${name} from scratch`,
      icon: RefreshCcw,
      reason: rebuildReason,
      run: () => onJob(container, "rebuild_clean"),
    },
    {
      label: "Update",
      name: `Update ${name}`,
      icon: CircleArrowUp,
      reason: updateReason,
      run: () => onJob(container, "update"),
    },
  ];
  const ToggleIcon = active ? Square : Play;

  return (
    <div className="app-actions">
      <Button
        aria-label={`${toggleLabel} ${name}`}
        tooltip={toggleLabel}
        disabledReason={toggleReason}
        onClick={() => onAction(toggle, container)}
      >
        <ToggleIcon className="app-icon" aria-hidden />
      </Button>
      <Button aria-label={`Logs of ${name}`} tooltip="Logs" onClick={() => onLogs(container)}>
        <ScrollText className="app-icon" aria-hidden />
      </Button>
      <MoreMenu containerName={name} items={items} />
    </div>
  );
}
