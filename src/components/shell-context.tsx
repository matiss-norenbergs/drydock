import { createContext, useContext, useState, type ReactNode } from "react";
import { EvaShell } from "@/components/evangelion/shell";

const ShellContainer = createContext<HTMLElement | null>(null);

/** Where dialogs, tooltips and toasts must render to keep the theme. */
export const useShellContainer = () => useContext(ShellContainer);

export function AppShell({ children }: { children: ReactNode }) {
  const [container, setContainer] = useState<HTMLElement | null>(null);
  return (
    <EvaShell theme="modern" postProcessing={false}>
      <div
        className="flex h-full flex-col"
        ref={(node) => setContainer(node?.closest<HTMLElement>(".eu-shell") ?? null)}
      >
        <ShellContainer.Provider value={container}>{children}</ShellContainer.Provider>
      </div>
    </EvaShell>
  );
}
