import { Star } from "lucide-react";
import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { ContainerInfo, ContainerStats } from "@/api";
import { EvaStatusPlate, type EvaStatusTone } from "@/components/evangelion/sync/status-plate";
import { Button } from "@/components/ui";
import { favoriteKey } from "./favorites";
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

interface RowContext {
  favorites: ReadonlySet<string>;
  onToggleFavorite: (container: ContainerInfo) => void;
  renderActions: (container: ContainerInfo) => ReactNode;
}

function Row({
  container,
  stats,
  favorite,
  showProject,
  onToggleFavorite,
  actions,
}: {
  container: ContainerInfo;
  stats: ContainerStats | undefined;
  favorite: boolean;
  /** For rows outside their project's table. */
  showProject: boolean;
  onToggleFavorite: (container: ContainerInfo) => void;
  actions: ReactNode;
}) {
  const running = container.state === "running";
  const service = container.compose?.service;
  return (
    <tr data-stats-id={running ? container.id : undefined}>
      <td className="break-all">
        <div className="flex items-start gap-2">
          <span className="app-star" data-favorite-toggle={container.id}>
            <Button
              aria-label={
                favorite
                  ? `Remove ${container.name} from favorites`
                  : `Add ${container.name} to favorites`
              }
              tooltip={favorite ? "Remove from favorites" : "Add to favorites"}
              onClick={() => onToggleFavorite(container)}
            >
              <Star className="app-icon" fill={favorite ? "currentColor" : "none"} aria-hidden />
            </Button>
          </span>
          <div className="min-w-0">
            {container.name}
            {showProject && container.compose ? (
              <div className="app-muted text-[11px]">Project {container.compose.project}</div>
            ) : null}
            {service ? <div className="app-muted text-[11px]">{service}</div> : null}
          </div>
        </div>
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

interface Section extends Group {
  /** The favorites, drawn from any project. */
  favorite?: boolean;
}

const sectionKey = (section: Section) =>
  section.favorite ? ":favorites" : (section.project ?? "");

function ProjectTable({
  group,
  stats,
  favorites,
  onToggleFavorite,
  renderActions,
}: RowContext & {
  group: Section;
  stats: Record<string, ContainerStats>;
}) {
  const title = group.favorite
    ? "FAVORITES"
    : group.project === null
      ? "STANDALONE"
      : `PROJECT ${group.project}`;
  const directory = group.favorite ? undefined : group.containers[0]?.compose?.working_dir;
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
            <col className="w-[18%]" />
            <col className="w-[13%]" />
            <col className="w-[11%]" />
            <col className="w-[19%]" />
            <col className="w-[15%]" />
            <col className="w-[6%]" />
            <col className="w-[8%]" />
            <col className="w-[10%]" />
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
                favorite={favorites.has(favoriteKey(container))}
                showProject={group.favorite === true}
                onToggleFavorite={onToggleFavorite}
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
  favorites,
  onToggleFavorite,
  renderActions,
}: RowContext & { containers: ContainerInfo[] }) {
  const [query, setQuery] = useState("");
  const root = useRef<HTMLDivElement>(null);
  const sections = useMemo(() => {
    const found = containers.filter((c) => matches(c, query));
    const isFavorite = (c: ContainerInfo) => favorites.has(favoriteKey(c));
    const starred: Section = {
      project: null,
      favorite: true,
      // In the same order as their projects appear below.
      containers: groupByProject(found.filter(isFavorite)).flatMap((g) => g.containers),
    };
    const rest: Section[] = groupByProject(found.filter((c) => !isFavorite(c)));
    return starred.containers.length > 0 ? [starred, ...rest] : rest;
  }, [containers, favorites, query]);
  // Names the section too: a row that moves is a new element to observe, even
  // when the overall order of rows stays the same.
  const rowsKey = sections
    .flatMap((s) => s.containers.map((c) => `${sectionKey(s)}:${c.id}:${c.state}`))
    .join();
  const stats = useStats(root, rowsKey);

  // A row that changes section is rebuilt, which drops keyboard focus.
  const refocus = useRef<string | null>(null);
  const toggle = (container: ContainerInfo) => {
    if (document.activeElement?.matches(":focus-visible")) refocus.current = container.id;
    onToggleFavorite(container);
  };
  useLayoutEffect(() => {
    if (refocus.current === null) return;
    const id = CSS.escape(refocus.current);
    refocus.current = null;
    root.current?.querySelector<HTMLElement>(`[data-favorite-toggle="${id}"] button`)?.focus();
  }, [favorites]);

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
      {sections.map((section) => (
        <ProjectTable
          key={sectionKey(section)}
          group={section}
          stats={stats}
          favorites={favorites}
          onToggleFavorite={toggle}
          renderActions={renderActions}
        />
      ))}
      {sections.length === 0 ? (
        <p className="app-muted">
          {containers.length === 0 ? "There are no containers yet." : "Nothing matches the filter."}
        </p>
      ) : null}
    </div>
  );
}
