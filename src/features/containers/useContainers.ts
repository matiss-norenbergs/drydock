import { useCallback, useEffect, useRef, useState } from "react";
import {
  listContainers,
  onContainersChanged,
  serviceCapabilities,
  toAppError,
  type AppError,
  type ContainerInfo,
  type ServiceCapability,
} from "@/api";

/** Docker events drive refreshes; this covers anything they miss. */
const FALLBACK_POLL_MS = 10_000;

export function useContainers(enabled: boolean, onFailure: () => void) {
  const [containers, setContainers] = useState<ContainerInfo[] | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [capabilities, setCapabilities] = useState<ServiceCapability[]>([]);
  const busy = useRef(false);
  const again = useRef(false);

  const refresh = useCallback(async () => {
    // One listing at a time; a request made meanwhile runs right after.
    if (busy.current) {
      again.current = true;
      return;
    }
    busy.current = true;
    try {
      do {
        again.current = false;
        setContainers(await listContainers());
        setError(null);
      } while (again.current);
    } catch (cause) {
      setError(toAppError(cause));
      onFailure();
    } finally {
      busy.current = false;
    }
  }, [onFailure]);

  useEffect(() => {
    if (!enabled) {
      setContainers(null);
      setError(null);
      return;
    }
    void refresh();
    const unlisten = onContainersChanged(() => void refresh());
    const timer = setInterval(() => void refresh(), FALLBACK_POLL_MS);
    return () => {
      clearInterval(timer);
      void unlisten.then((stop) => stop());
    };
  }, [enabled, refresh]);

  // Cached by the backend, so asking after every listing is cheap.
  useEffect(() => {
    if (!containers) return;
    let stale = false;
    serviceCapabilities().then(
      (result) => !stale && setCapabilities(result),
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [containers]);

  return { containers, capabilities, error, refresh };
}
