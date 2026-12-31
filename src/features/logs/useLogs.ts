import { useCallback, useEffect, useRef, useState } from "react";
import { onLogLine, startLogs, stopLogs, toAppError, type AppError, type LogLine } from "@/api";

export const LOG_LIMIT = 5000;

export interface NumberedLine extends LogLine {
  number: number;
}

let nextStream = 0;

/** Follows one container's log, keeping at most `LOG_LIMIT` lines. */
export function useLogs(containerId: string, running: boolean) {
  const [lines, setLines] = useState<NumberedLine[]>([]);
  const [ended, setEnded] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [attempt, setAttempt] = useState(0);
  const count = useRef(0);

  useEffect(() => {
    // The page may reload while Rust keeps running, so ids must not repeat.
    const streamId = (Date.now() % 1_000_000) * 100 + (++nextStream % 100);
    let closed = false;
    setLines([]);
    setEnded(false);
    setError(null);

    const listening = onLogLine((batch) => {
      if (closed || batch.stream_id !== streamId) return;
      const added = batch.lines.map((line) => ({ ...line, number: ++count.current }));
      if (added.length) setLines((old) => [...old, ...added].slice(-LOG_LIMIT));
      if (batch.error) setError(batch.error);
      if (batch.ended) setEnded(true);
    });
    void listening
      .then(() => (closed ? undefined : startLogs(containerId, streamId)))
      .catch((cause) => setError(toAppError(cause)));

    return () => {
      closed = true;
      void stopLogs(streamId).catch(() => {});
      void listening.then((stop) => stop());
    };
  }, [containerId, attempt]);

  // A restart ends the stream; pick the container up again once it runs.
  useEffect(() => {
    if (!ended || !running) return;
    const timer = setTimeout(() => setAttempt((n) => n + 1), 1500);
    return () => clearTimeout(timer);
  }, [ended, running]);

  const clear = useCallback(() => setLines([]), []);
  return { lines, ended, error, clear };
}
