import type { ContainerInfo } from "@/api";

export interface Group {
  /** `null` is the group of containers started outside Compose. */
  project: string | null;
  containers: ContainerInfo[];
}

export function groupByProject(containers: ContainerInfo[]): Group[] {
  const groups = new Map<string | null, ContainerInfo[]>();
  for (const container of containers) {
    const project = container.compose?.project ?? null;
    const members = groups.get(project);
    if (members) members.push(container);
    else groups.set(project, [container]);
  }
  return [...groups]
    .map(([project, members]) => ({ project, containers: members }))
    .sort((a, b) => {
      if (a.project === null) return 1;
      if (b.project === null) return -1;
      return a.project.localeCompare(b.project);
    });
}

export function matches(container: ContainerInfo, query: string) {
  const text = [
    container.name,
    container.image,
    container.state,
    container.compose?.project,
    container.compose?.service,
    ...container.ports,
  ]
    .join(" ")
    .toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .every((word) => text.includes(word));
}

/** Docker's status line without the health note, which has its own column. */
export const uptime = (status: string) =>
  status.replace(/\s*\((healthy|unhealthy|health: starting)\)/, "");

export const percent = (value: number | null | undefined) =>
  value == null ? "-" : `${value.toFixed(1)}%`;

export function bytes(value: number | null | undefined) {
  if (value == null) return "-";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let amount = value;
  let unit = 0;
  while (amount >= 1024 && unit < units.length - 1) {
    amount /= 1024;
    unit += 1;
  }
  return `${amount.toFixed(unit === 0 || amount >= 100 ? 0 : 1)} ${units[unit]}`;
}
