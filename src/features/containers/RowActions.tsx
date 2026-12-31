import type { Action, ContainerInfo, JobKind, ServiceCapability } from "@/api";
import { Button } from "@/components/ui";

const BUSY = "Another operation is running in this project";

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
  const startReason = busy
    ? BUSY
    : state === "exited" || state === "created"
      ? null
      : `Cannot start a ${state} container`;
  const stopReason = busy ? BUSY : active ? null : "The container is not running";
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

  return (
    <div className="app-actions">
      <Button
        aria-label={`Start ${name}`}
        disabledReason={startReason}
        onClick={() => onAction("start", container)}
      >
        Start
      </Button>
      <Button
        aria-label={`Stop ${name}`}
        disabledReason={stopReason}
        onClick={() => onAction("stop", container)}
      >
        Stop
      </Button>
      <Button
        aria-label={`Restart ${name}`}
        disabledReason={restartReason}
        onClick={() => onAction("restart", container)}
      >
        Restart
      </Button>
      <Button aria-label={`Logs of ${name}`} onClick={() => onLogs(container)}>
        Logs
      </Button>
      <Button
        aria-label={`Rebuild ${name}`}
        disabledReason={rebuildReason}
        onClick={() => onJob(container, "rebuild")}
      >
        Rebuild
      </Button>
      <Button
        aria-label={`Rebuild ${name} from scratch`}
        tooltip="Rebuild without the build cache"
        disabledReason={rebuildReason}
        onClick={() => onJob(container, "rebuild_clean")}
      >
        From scratch
      </Button>
      <Button
        aria-label={`Update ${name}`}
        disabledReason={updateReason}
        onClick={() => onJob(container, "update")}
      >
        Update
      </Button>
    </div>
  );
}
