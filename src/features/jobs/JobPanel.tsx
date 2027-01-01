import { CircleStop } from "lucide-react";
import { useState } from "react";
import { cancelJob } from "@/api";
import { EvaStatusPlate, type EvaStatusTone } from "@/components/evangelion/sync/status-plate";
import { Button } from "@/components/ui";
import { ErrorText } from "@/features/environment/EnvironmentPanel";
import { OutputView } from "@/features/logs/OutputView";
import { JOB_LABEL } from "./kinds";
import type { Job } from "./useJobs";

const TONE: Record<string, EvaStatusTone> = {
  running: "warn",
  succeeded: "ok",
  failed: "alert",
  cancelled: "neutral",
};

export function JobPanel({
  jobs,
  selected,
  onSelect,
}: {
  jobs: Job[];
  selected: number | null;
  onSelect: (id: number) => void;
}) {
  const [follow, setFollow] = useState(true);
  const job = jobs.find((j) => j.id === selected) ?? jobs.at(-1);
  if (!job) return <p className="app-muted px-3">No job has run yet.</p>;

  const name = (j: Job) =>
    j.request
      ? `${JOB_LABEL[j.request.kind]}: ${j.request.project} / ${j.request.service}`
      : `Job ${j.id}`;
  const state = job.outcome ?? "running";

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-3 px-3 py-2">
        <select
          className="app-select"
          aria-label="Job"
          value={job.id}
          onChange={(event) => onSelect(Number(event.target.value))}
        >
          {jobs.map((j) => (
            <option key={j.id} value={j.id}>
              {name(j)}
              {j.outcome ? ` (${j.outcome})` : " (running)"}
            </option>
          ))}
        </select>
        <EvaStatusPlate tone={TONE[state]} label={state.toUpperCase()} />
        <span className="mr-auto" />
        <label className="flex items-center gap-1 text-xs">
          <input type="checkbox" checked={follow} onChange={(e) => setFollow(e.target.checked)} />
          Follow
        </label>
        <Button
          variant="emergency"
          disabledReason={job.outcome ? "The job has finished" : null}
          onClick={() => void cancelJob(job.id)}
        >
          <CircleStop className="app-icon" aria-hidden />
          Cancel job
        </Button>
      </div>
      {job.error ? (
        <div className="app-alert max-h-24 overflow-auto px-3" role="alert">
          <ErrorText error={job.error} />
        </div>
      ) : null}
      <OutputView
        lines={job.lines}
        follow={follow}
        onFollowChange={setFollow}
        label={`Output of ${name(job)}`}
      />
    </div>
  );
}
