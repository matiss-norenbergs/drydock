import { useEffect, useState } from "react";
import { previewJob, runJob, toAppError, type AppError, type JobPreview, type JobRequest } from "@/api";
import { ConfirmDialog } from "@/components/dialog";
import { ErrorText } from "@/features/environment/EnvironmentPanel";
import { JOB_LABEL } from "./kinds";

/** Shows where the job runs, the exact commands and the warnings, then starts it. */
export function JobDialog({
  request,
  onStarted,
  onClose,
}: {
  request: JobRequest;
  onStarted: (id: number) => void;
  onClose: () => void;
}) {
  const [gitPull, setGitPull] = useState(false);
  const [preview, setPreview] = useState<JobPreview | null>(null);
  const [git, setGit] = useState<JobPreview["git"]>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [starting, setStarting] = useState(false);

  useEffect(() => {
    let stale = false;
    setPreview(null);
    setError(null);
    previewJob(request, gitPull).then(
      (result) => {
        if (stale) return;
        setPreview(result);
        setGit(result.git);
      },
      (cause) => !stale && setError(toAppError(cause)),
    );
    return () => {
      stale = true;
    };
  }, [request, gitPull]);

  const start = async () => {
    if (!preview) return;
    setStarting(true);
    try {
      onStarted(await runJob(request, gitPull, preview.commands));
    } catch (cause) {
      setError(toAppError(cause));
      setStarting(false);
    }
  };

  return (
    <ConfirmDialog
      title={`${JOB_LABEL[request.kind]}: ${request.project} / ${request.service}`}
      confirmLabel={starting ? "Starting..." : JOB_LABEL[request.kind]}
      disabledReason={
        starting ? "Starting" : !preview ? "The commands are not ready" : error ? "See the error" : null
      }
      onConfirm={() => void start()}
      onCancel={onClose}
    >
      {error ? (
        <div role="alert" className="app-alert">
          <ErrorText error={error} />
        </div>
      ) : null}
      {git ? (
        <label className="mb-3 flex items-start gap-2">
          <input
            type="checkbox"
            className="mt-1"
            checked={gitPull}
            disabled={!git.available || starting}
            onChange={(event) => setGitPull(event.target.checked)}
          />
          <span>
            Run <code className="app-mono">git pull --ff-only</code> first
            {git.reason ? <span className="app-muted"> (unavailable: {git.reason})</span> : null}
          </span>
        </label>
      ) : null}
      {preview ? (
        <>
          <h3 className="app-label">Project folder</h3>
          <p className="app-mono app-path">{preview.project_dir}</p>
          <h3 className="app-label">Compose files</h3>
          {preview.config_files.map((file) => (
            <p key={file} className="app-mono app-path">
              {file}
            </p>
          ))}
          <h3 className="app-label">Commands</h3>
          <ol className="app-commands app-mono">
            {preview.commands.map((command) => (
              <li key={command}>{command}</li>
            ))}
          </ol>
          <h3 className="app-label">Before you continue</h3>
          <ul className="list-disc pl-5">
            {preview.warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </>
      ) : error ? null : (
        <p className="app-muted">Reading the project...</p>
      )}
    </ConfirmDialog>
  );
}
