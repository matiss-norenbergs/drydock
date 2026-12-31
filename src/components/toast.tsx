import { createContext, useCallback, useContext, useRef, useState, type ReactNode } from "react";

export interface Toast {
  tone: "mint" | "emergency" | "amber";
  title: string;
  message?: string;
}

const ToastContext = createContext<(toast: Toast) => void>(() => {});
export const useToast = () => useContext(ToastContext);

/** Rendered inside the shell, so toasts keep the theme. Errors stay until closed. */
export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<(Toast & { id: number })[]>([]);
  const next = useRef(0);
  const dismiss = useCallback(
    (id: number) => setToasts((all) => all.filter((t) => t.id !== id)),
    [],
  );
  const show = useCallback(
    (toast: Toast) => {
      const id = ++next.current;
      setToasts((all) => [...all.slice(-3), { ...toast, id }]);
      if (toast.tone !== "emergency") setTimeout(() => dismiss(id), 4000);
    },
    [dismiss],
  );

  return (
    <ToastContext.Provider value={show}>
      {children}
      <div className="eu-toast-stack app-toasts">
        {toasts.map((toast) => (
          <div
            key={toast.id}
            className="eu-toast"
            data-variant={toast.tone}
            role={toast.tone === "emergency" ? "alert" : "status"}
          >
            <span className="text-xs font-semibold">{toast.title}</span>
            <span className="eu-toast-msg break-words">{toast.message}</span>
            <button
              type="button"
              className="eu-toast-x"
              aria-label="Dismiss"
              onClick={() => dismiss(toast.id)}
            >
              ×
            </button>
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}
