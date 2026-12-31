import { useCallback, useEffect, useState } from "react";
import {
  onJobFinished,
  onJobOutput,
  type AppError,
  type JobRequest,
  type Outcome,
} from "@/api";
import { useToast } from "@/components/toast";
import type { NumberedLine } from "@/features/logs/useLogs";
import { JOB_LABEL } from "./kinds";

const OUTPUT_LIMIT = 5000;

export interface Job {
  id: number;
  /** Unknown for a moment if output arrives before `run_job` returns. */
  request: JobRequest | null;
  lines: NumberedLine[];
  outcome: Outcome | null;
  error: AppError | null;
}

const empty = (id: number): Job => ({ id, request: null, lines: [], outcome: null, error: null });

export function useJobs() {
  const toast = useToast();
  const [jobs, setJobs] = useState<Job[]>([]);

  const change = useCallback((id: number, update: (job: Job) => Job) => {
    setJobs((all) =>
      all.some((job) => job.id === id)
        ? all.map((job) => (job.id === id ? update(job) : job))
        : [...all.slice(-9), update(empty(id))],
    );
  }, []);

  useEffect(() => {
    const output = onJobOutput(({ job_id, lines }) =>
      change(job_id, (job) => {
        const first = job.lines.at(-1)?.number ?? 0;
        const added = lines.map((text, i) => ({ text, error: false, number: first + i + 1 }));
        return { ...job, lines: [...job.lines, ...added].slice(-OUTPUT_LIMIT) };
      }),
    );
    const finished = onJobFinished(({ job_id, outcome, error }) =>
      change(job_id, (job) => ({ ...job, outcome, error })),
    );
    return () => {
      void output.then((stop) => stop());
      void finished.then((stop) => stop());
    };
  }, [change]);

  const register = useCallback(
    (id: number, request: JobRequest) => change(id, (job) => ({ ...job, request })),
    [change],
  );

  // Announce each finished job once.
  const [announced] = useState(() => new Set<number>());
  useEffect(() => {
    for (const job of jobs) {
      if (!job.outcome || !job.request || announced.has(job.id)) continue;
      announced.add(job.id);
      const { kind, project, service } = job.request;
      toast({
        tone:
          job.outcome === "succeeded" ? "mint" : job.outcome === "failed" ? "emergency" : "amber",
        title: `${JOB_LABEL[kind]} ${job.outcome}`,
        message: `${project} / ${service}. ${job.error?.hint ?? ""}`,
      });
    }
  }, [jobs, announced, toast]);

  const running = new Set(
    jobs.filter((j) => !j.outcome && j.request).map((j) => `project:${j.request!.project}`),
  );

  return { jobs, running, register };
}
