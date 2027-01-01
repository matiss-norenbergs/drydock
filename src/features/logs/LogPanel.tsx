import { Eraser, Pause, Play } from "lucide-react";
import { useState } from "react";
import type { ContainerInfo } from "@/api";
import { Button } from "@/components/ui";
import { ErrorText } from "@/features/environment/EnvironmentPanel";
import { OutputView } from "./OutputView";
import { useLogs, type NumberedLine } from "./useLogs";

export function LogPanel({ container }: { container: ContainerInfo }) {
  const { lines, ended, error, clear } = useLogs(container.id, container.state === "running");
  const [follow, setFollow] = useState(true);
  const [frozen, setFrozen] = useState<NumberedLine[] | null>(null);
  const shown = frozen ?? lines;

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-3 px-3 py-2">
        <strong className="text-xs">{container.name}</strong>
        <span className="app-muted mr-auto text-xs">
          {shown.length} lines{ended ? " · stream ended" : ""}
          {frozen ? " · paused" : ""}
        </span>
        <label className="flex items-center gap-1 text-xs">
          <input type="checkbox" checked={follow} onChange={(e) => setFollow(e.target.checked)} />
          Follow
        </label>
        <Button onClick={() => setFrozen(frozen ? null : lines)}>
          {frozen ? (
            <Play className="app-icon" aria-hidden />
          ) : (
            <Pause className="app-icon" aria-hidden />
          )}
          {frozen ? "Resume" : "Pause"}
        </Button>
        <Button
          onClick={() => {
            clear();
            setFrozen(frozen ? [] : null);
          }}
        >
          <Eraser className="app-icon" aria-hidden />
          Clear view
        </Button>
      </div>
      {error ? (
        <div className="px-3">
          <ErrorText error={error} />
        </div>
      ) : null}
      <OutputView
        lines={shown}
        follow={follow}
        onFollowChange={setFollow}
        label={`Log of ${container.name}`}
      />
    </div>
  );
}
