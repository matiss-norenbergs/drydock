import type { ToolStatus } from "@/api";
import { EvaStatusPlate } from "@/components/evangelion/sync/status-plate";
import { Button } from "@/components/ui";

export function StatusBar({
  engine,
  counts,
  onShowJobs,
  onCheckUpdate,
  updateDisabledReason,
}: {
  /** Unknown until the first check returns. */
  engine: ToolStatus | undefined;
  counts: { running: number; total: number } | null;
  /** Absent while there are no jobs. */
  onShowJobs: (() => void) | undefined;
  onCheckUpdate: () => void;
  updateDisabledReason: string | null;
}) {
  return (
    <footer className="app-statusbar">
      <EvaStatusPlate
        tone={engine ? (engine.ok ? "ok" : "alert") : "neutral"}
        label={
          engine ? (engine.ok ? `ENGINE ${engine.version ?? ""}` : "ENGINE OFFLINE") : "CHECKING"
        }
      />
      {counts ? (
        <span className="app-mono">
          running {counts.running} / total {counts.total}
        </span>
      ) : null}
      <span className="mr-auto" />
      {onShowJobs ? <Button onClick={onShowJobs}>Job output</Button> : null}
      <span className="app-mono app-muted">v{__APP_VERSION__}</span>
      <Button onClick={onCheckUpdate} disabledReason={updateDisabledReason}>
        Check for updates
      </Button>
    </footer>
  );
}
