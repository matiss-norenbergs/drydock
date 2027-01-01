import { useCallback, useRef, useState } from "react";
import type { ContainerInfo } from "@/api";

const STORAGE_KEY = "drydock.favorites";

/** Survives a rebuild, unlike the container ID. Replicas of a service share one. */
export const favoriteKey = (container: ContainerInfo) =>
  JSON.stringify(
    container.compose
      ? ["service", container.compose.project, container.compose.service]
      : ["container", container.name],
  );

/** Nothing is saved, or it cannot be read: no favorites. */
export function loadFavorites(): ReadonlySet<string> {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "[]");
    if (!Array.isArray(saved)) return new Set();
    return new Set(saved.filter((key): key is string => typeof key === "string"));
  } catch {
    return new Set();
  }
}

/** `false` when storage is unavailable or full. */
export function saveFavorites(favorites: ReadonlySet<string>) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify([...favorites]));
    return true;
  } catch {
    return false;
  }
}

/** Keys stay saved while their container is absent; only `toggle` removes one. */
export function useFavorites(onSaveFailure: () => void) {
  const [favorites, setFavorites] = useState(loadFavorites);
  const latest = useRef(favorites);

  const toggle = useCallback(
    (container: ContainerInfo) => {
      const key = favoriteKey(container);
      const next = new Set(latest.current);
      if (!next.delete(key)) next.add(key);
      latest.current = next;
      setFavorites(next);
      if (!saveFavorites(next)) onSaveFailure();
    },
    [onSaveFailure],
  );

  return { favorites, toggle };
}
