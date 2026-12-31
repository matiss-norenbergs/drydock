import { useEffect, useState, type RefObject } from "react";
import { onStats, watchStats, type ContainerStats } from "@/api";

/** Asks for CPU and memory of the running rows currently on screen only. */
export function useStats(root: RefObject<HTMLElement | null>, rowsKey: string) {
  const [stats, setStats] = useState<Record<string, ContainerStats>>({});

  useEffect(() => {
    const unlisten = onStats((batch) =>
      setStats((old) => {
        const next = { ...old };
        for (const item of batch) next[item.id] = item;
        return next;
      }),
    );
    return () => void unlisten.then((stop) => stop());
  }, []);

  useEffect(() => {
    const visible = new Set<string>();
    const send = () => void watchStats(document.hidden ? [] : [...visible]).catch(() => {});
    const observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        const id = (entry.target as HTMLElement).dataset.statsId!;
        if (entry.isIntersecting) visible.add(id);
        else visible.delete(id);
      }
      send();
    });
    const rows = root.current?.querySelectorAll("[data-stats-id]") ?? [];
    rows.forEach((row) => observer.observe(row));
    if (rows.length === 0) send();
    document.addEventListener("visibilitychange", send);
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", send);
    };
  }, [root, rowsKey]);

  return stats;
}
