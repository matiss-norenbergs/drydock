import { useMemo, useRef, useState, type ReactNode } from "react";
import type { ContainerInfo, ContainerStats } from "@/api";
import { EvaStatusPlate, type EvaStatusTone } from "@/components/evangelion/sync/status-plate";
import { bytes, groupByProject, matches, percent, uptime, type Group } from "./format";
import { useStats } from "./useStats";

const STATE_TONE: Record<string, EvaStatusTone> = {
  running: "ok",
  paused: "warn",
  restarting: "warn",
  dead: "alert",
};

const HEALTH_TONE: Record<string, EvaStatusTone> = {
  healthy: "ok",
  starting: "warn",
  unhealthy: "alert",
};

const PORTS_SHOWN = 3;

function Ports({ ports }: { ports: string[] }) {
  const [all, setAll] = useState(false);
  const hidden = ports.length - PORTS_SHOWN;
  return (
    <>
      {(all ? ports : ports.slice(0, PORTS_SHOWN)).map((port) => (
        <div key={port}>{port}</div>
      ))}
      {hidden > 0 ? (
        <button type="button" className="app-link" onClick={() => setAll(!all)}>
          {all ? "show fewer" : `+${hidden} more`}
        </button>
      ) : null}
    </>
  );
}

function Row({
  container,
  stats,
  actions,
}: {
  container: ContainerInfo;
  stats: ContainerStats | undefined;
  actions: ReactNode;
}) {
  const running = container.state === "running";
  const service = container.compose?.service;
  return (
    <tr data-stats-id={running ? container.id : undefined}>
      <td className="break-all">
        {container.name}
        {service ? <div className="app-muted text-[11px]">{service}</div> : null}
      </td>
      <td>
        <EvaStatusPlate
          live={false}
          tone={STATE_TONE[container.state] ?? "neutral"}
          label={container.state.toUpperCase()}
        />
        <div className="app-muted mt-1 text-[11px]">{uptime(container.status)}</div>
      </td>
      <td>
        {container.health ? (
          <EvaStatusPlate
            live={false}
            tone={HEALTH_TONE[container.health] ?? "neutral"}
            label={container.health.toUpperCase()}
          />
        ) : (
          <span className="app-muted">none</span>
        )}
      </td>
      <td className="break-all">{container.image}</td>
      <td>
        <Ports ports={container.ports} />
      </td>
      <td className="eu-td-mono text-right">{running ? percent(stats?.cpu_percent) : "-"}</td>
      <td className="eu-td-mono text-right whitespace-nowrap">
        {running ? bytes(stats?.memory_bytes) : "-"}
      </td>
      <td>{actions}</td>
    </tr>
  );
}

function ProjectTable({
  group,
  stats,
  renderActions,
}: {
  group: Group;
  stats: Record<string, ContainerStats>;
  renderActions: (container: ContainerInfo) => ReactNode;
}) {
  const title = group.project === null ? "STANDALONE" : `PROJECT ${group.project}`;
  const directory = group.containers[0]?.compose?.working_dir;
  return (
    <section className="mb-6" aria-label={title}>
      <h2 className="m-0 mb-2 flex items-baseline gap-3 text-xs font-semibold tracking-[0.18em]">
        {title}
        {directory ? (
          <span className="app-mono app-muted text-[11px] font-normal tracking-normal break-all">
            {directory}
          </span>
        ) : null}
      </h2>
      <div className="eu-table-wrap">
        <table className="eu-table min-w-[1000px] table-fixed">
          <colgroup>
            <col className="w-[15%]" />
            <col className="w-[12%]" />
            <col className="w-[10%]" />
            <col className="w-[13%]" />
            <col className="w-[13%]" />
            <col className="w-[6%]" />
            <col className="w-[8%]" />
            <col className="w-[23%]" />
          </colgroup>
          <thead>
            <tr>
              <th>Name</th>
              <th>State</th>
              <th>Health</th>
              <th>Image</th>
              <th>Ports</th>
              <th className="!text-right">CPU</th>
              <th className="!text-right">Mem</th>
              <th>Actions</th>
            </tr>
          </thead>
          <tbody>
            {group.containers.map((container) => (
              <Row
                key={container.id}
                container={container}
                stats={stats[container.id]}
                actions={renderActions(container)}
              />
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

export function ContainerList({
  containers,
  renderActions,
}: {
  containers: ContainerInfo[];
  renderActions: (container: ContainerInfo) => ReactNode;
}) {
  const [query, setQuery] = useState("");
  const root = useRef<HTMLDivElement>(null);
  const groups = useMemo(
    () => groupByProject(containers.filter((c) => matches(c, query))),
    [containers, query],
  );
  const rowsKey = groups
    .flatMap((g) => g.containers)
    .map((c) => `${c.id}:${c.state}`)
    .join();
  const stats = useStats(root, rowsKey);

  return (
    <div ref={root}>
      <input
        className="eu-input mb-4"
        type="search"
        aria-label="Filter containers"
        placeholder="Filter by name, project, image, port or state"
        value={query}
        onChange={(event) => setQuery(event.target.value)}
      />
      {groups.map((group) => (
        <ProjectTable
          key={group.project ?? ""}
          group={group}
          stats={stats}
          renderActions={renderActions}
        />
      ))}
      {groups.length === 0 ? (
        <p className="app-muted">
          {containers.length === 0 ? "There are no containers yet." : "Nothing matches the filter."}
        </p>
      ) : null}
    </div>
  );
}
