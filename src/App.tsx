import { useCallback, useState } from "react";
import type { ContainerInfo, JobKind, JobRequest } from "@/api";
import { EvaStatusPlate } from "@/components/evangelion/sync/status-plate";
import { AppShell } from "@/components/shell-context";
import { ToastProvider, useToast } from "@/components/toast";
import { Button } from "@/components/ui";
import { ContainerList } from "@/features/containers/ContainerList";
import { useFavorites } from "@/features/containers/favorites";
import { RowActions } from "@/features/containers/RowActions";
import { lockKey, useActions } from "@/features/containers/useActions";
import { useContainers } from "@/features/containers/useContainers";
import { EnvironmentPanel, ErrorText } from "@/features/environment/EnvironmentPanel";
import { useEnvironment } from "@/features/environment/useEnvironment";
import { JobDialog } from "@/features/jobs/JobDialog";
import { JobPanel } from "@/features/jobs/JobPanel";
import { useJobs } from "@/features/jobs/useJobs";
import { LogPanel } from "@/features/logs/LogPanel";
import { UpdateControl } from "@/features/update/UpdateControl";

export function App() {
  return (
    <AppShell>
      <ToastProvider>
        <Dashboard />
      </ToastProvider>
    </AppShell>
  );
}

function Dashboard() {
  const { environment, error, checking, check } = useEnvironment();
  const engine = environment?.engine;
  const online = engine?.ok ?? false;
  const list = useContainers(online, check);
  const containers = list.containers ?? [];
  const actions = useActions();
  const toast = useToast();
  const favoritesNotSaved = useCallback(
    () =>
      toast({
        tone: "emergency",
        title: "Could not save favorites",
        message: "The change lasts until you close the app.",
      }),
    [toast],
  );
  // Held here so it outlasts the list, which goes away while the engine is offline.
  const favorites = useFavorites(favoritesNotSaved);
  const [logsOf, setLogsOf] = useState<ContainerInfo | null>(null);
  const jobs = useJobs();
  const [asking, setAsking] = useState<JobRequest | null>(null);
  const [selectedJob, setSelectedJob] = useState<number | null>(null);
  const [tab, setTab] = useState<"logs" | "jobs" | null>(null);
  const showLogs = (container: ContainerInfo) => {
    setLogsOf(container);
    setTab("logs");
  };
  const askJob = (container: ContainerInfo, kind: JobKind) => {
    const { project, service } = container.compose!;
    setAsking({ project, service, kind });
  };
  // The latest listing of that container, so its state stays current.
  const logged = logsOf && (containers.find((c) => c.id === logsOf.id) ?? logsOf);
  const running = containers.filter((c) => c.state === "running").length;
  const missing = environment
    ? [
        ["Docker CLI", environment.cli],
        ["Compose v2", environment.compose],
        ["Git", environment.git],
      ].filter(([, status]) => typeof status !== "string" && !status.ok)
    : [];

  return (
    <>
      <header className="app-header flex items-center gap-4 px-4 py-3">
        <h1 className="m-0 mr-auto text-base font-semibold tracking-[0.2em]">DRYDOCK</h1>
        <EvaStatusPlate
          tone={engine ? (engine.ok ? "ok" : "alert") : "neutral"}
          label={
            engine
              ? engine.ok
                ? `ENGINE ${engine.version ?? ""}`
                : "ENGINE OFFLINE"
              : "CHECKING"
          }
        />
        {jobs.jobs.length > 0 ? <Button onClick={() => setTab("jobs")}>Job output</Button> : null}
        {online && list.containers ? (
          <span className="app-mono text-sm">
            running {running} / total {containers.length}
          </span>
        ) : null}
        <UpdateControl />
      </header>
      <main className="min-h-0 flex-1 overflow-auto p-4">
        {error ? <ErrorText error={error} /> : null}
        {!environment ? (
          <p className="app-muted">Checking the environment...</p>
        ) : !online ? (
          <EnvironmentPanel environment={environment} checking={checking} onRetry={check} />
        ) : (
          <>
            {missing.length > 0 ? (
              <p role="alert" className="app-alert">
                Not available: {missing.map(([name]) => name as string).join(", ")}. Some actions
                will not work.
              </p>
            ) : null}
            {list.error ? <ErrorText error={list.error} /> : null}
            {list.containers ? (
              <ContainerList
                containers={list.containers}
                favorites={favorites.favorites}
                onToggleFavorite={favorites.toggle}
                renderActions={(container) => (
                  <RowActions
                    container={container}
                    busy={
                      actions.busy.has(lockKey(container)) || jobs.running.has(lockKey(container))
                    }
                    capability={list.capabilities.find(
                      (c) =>
                        c.project === container.compose?.project &&
                        c.service === container.compose?.service,
                    )}
                    onAction={actions.request}
                    onLogs={showLogs}
                    onJob={askJob}
                  />
                )}
              />
            ) : (
              <p className="app-muted">Loading containers...</p>
            )}
          </>
        )}
      </main>
      {tab ? (
        <aside className="app-drawer">
          <div className="flex items-center" role="tablist">
            {(["logs", "jobs"] as const).map((name) => (
              <button
                key={name}
                type="button"
                role="tab"
                aria-selected={tab === name}
                className="app-tab"
                onClick={() => setTab(name)}
              >
                {name === "logs" ? "Logs" : "Job output"}
              </button>
            ))}
            <div className="mr-3 ml-auto">
              <Button onClick={() => setTab(null)}>Close</Button>
            </div>
          </div>
          {tab === "jobs" ? (
            <JobPanel jobs={jobs.jobs} selected={selectedJob} onSelect={setSelectedJob} />
          ) : online && logged ? (
            <LogPanel key={logged.id} container={logged} />
          ) : (
            <p className="app-muted px-3">Choose Logs on a container.</p>
          )}
        </aside>
      ) : null}
      {actions.dialog}
      {asking ? (
        <JobDialog
          request={asking}
          onClose={() => setAsking(null)}
          onStarted={(id) => {
            jobs.register(id, asking);
            setSelectedJob(id);
            setTab("jobs");
            setAsking(null);
          }}
        />
      ) : null}
    </>
  );
}
