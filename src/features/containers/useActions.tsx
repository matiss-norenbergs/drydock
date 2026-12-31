import { useCallback, useState } from "react";
import { containerAction, toAppError, type Action, type ContainerInfo } from "@/api";
import { ConfirmDialog } from "@/components/dialog";
import { useToast } from "@/components/toast";

/** Matches `lock_key` in jobs.rs: one operation per project at a time. */
export const lockKey = (container: ContainerInfo) =>
  container.compose ? `project:${container.compose.project}` : `container:${container.id}`;

const DONE: Record<Action, string> = { start: "Started", stop: "Stopped", restart: "Restarted" };

export function useActions() {
  const toast = useToast();
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  const [asking, setAsking] = useState<{ action: Action; container: ContainerInfo } | null>(null);

  const run = useCallback(
    async (action: Action, container: ContainerInfo) => {
      const key = lockKey(container);
      setBusy((old) => new Set(old).add(key));
      try {
        await containerAction(container.id, action);
        toast({ tone: "mint", title: DONE[action], message: container.name });
      } catch (cause) {
        const error = toAppError(cause);
        toast({
          tone: "emergency",
          title: `Could not ${action} ${container.name}`,
          message: error.hint ? `${error.hint} (${error.message})` : error.message,
        });
      } finally {
        setBusy((old) => {
          const next = new Set(old);
          next.delete(key);
          return next;
        });
      }
    },
    [toast],
  );

  /** Stop and Restart interrupt the container, so they ask first. */
  const request = useCallback(
    (action: Action, container: ContainerInfo) => {
      if (action === "start") void run(action, container);
      else setAsking({ action, container });
    },
    [run],
  );

  const verb = asking?.action === "stop" ? "Stop" : "Restart";
  const dialog = asking ? (
    <ConfirmDialog
      title={`${verb} ${asking.container.name}?`}
      confirmLabel={verb}
      onCancel={() => setAsking(null)}
      onConfirm={() => {
        setAsking(null);
        void run(asking.action, asking.container);
      }}
    >
      <p>
        {asking.action === "stop"
          ? "The container stops and stays stopped until it is started again."
          : "The container is stopped and started again. It is unavailable in between."}
      </p>
    </ConfirmDialog>
  ) : null;

  return { busy, request, dialog };
}
