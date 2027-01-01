import { CircleArrowUp, PanelBottomClose, ScrollText, SquareTerminal, X } from "lucide-react";
import { useCallback, useState } from "react";
import type { ContainerInfo, JobKind, JobRequest } from "@/api";
import { AppShell } from "@/components/shell-context";
import { ToastProvider, useToast } from "@/components/toast";
import type { MenuAction } from "@/components/menu";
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
import { StatusBar } from "@/features/shell/StatusBar";
import { TitleBar } from "@/features/shell/TitleBar";
import { useUpdate } from "@/features/update/useUpdate";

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
  const [query, setQuery] = useState("");
  const update = useUpdate();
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

  const hasJobs = jobs.jobs.length > 0;
  const viewItems: MenuAction[] = [
    {
      label: "Logs",
      icon: ScrollText,
      reason: !online
        ? "Docker is not available"
        : logged
          ? null
          : "Choose Logs on a container first",
      run: () => setTab("logs"),
    },
    {
      label: "Job output",
      icon: SquareTerminal,
      reason: hasJobs ? null : "No job has run yet",
      run: () => setTab("jobs"),
    },
    {
      label: "Close panel",
      icon: PanelBottomClose,
      reason: tab ? null : "No panel is open",
      run: () => setTab(null),
    },
  ];
  const helpItems: MenuAction[] = [
    {
      label: "Check for updates",
      icon: CircleArrowUp,
      reason: update.disabledReason,
      run: update.check,
    },
  ];
  const filterDisabledReason = !environment
    ? "Checking the environment"
    : !online
      ? "Filter unavailable: Docker is not available"
      : list.containers
        ? null
        : list.error
          ? "Filter unavailable: containers could not be listed"
          : "Loading containers";

  return (
    <>
      <TitleBar
        viewItems={viewItems}
        helpItems={helpItems}
        query={query}
        onQueryChange={setQuery}
        filterDisabledReason={filterDisabledReason}
        dialogOpen={Boolean(update.dialog || actions.dialog || asking)}
      />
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
                query={query}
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
            <div className="app-drawer-close mr-3 ml-auto">
              <Button aria-label="Close panel" tooltip="Close panel" onClick={() => setTab(null)}>
                <X className="app-icon" aria-hidden />
              </Button>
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
      <StatusBar
        engine={engine}
        counts={online && list.containers ? { running, total: containers.length } : null}
        onShowJobs={hasJobs ? () => setTab("jobs") : undefined}
        onCheckUpdate={update.check}
        updateDisabledReason={update.disabledReason}
      />
      {update.dialog}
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
