import type { JobKind } from "@/api";

export const JOB_LABEL: Record<JobKind, string> = {
  rebuild: "Rebuild",
  rebuild_clean: "Rebuild from scratch",
  update: "Update",
};
