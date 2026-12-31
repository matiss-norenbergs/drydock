import { useCallback, useEffect, useState } from "react";
import { checkEnvironment, toAppError, type AppError, type Environment } from "@/api";

export function useEnvironment() {
  const [environment, setEnvironment] = useState<Environment | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [checking, setChecking] = useState(true);

  const check = useCallback(async () => {
    setChecking(true);
    try {
      setEnvironment(await checkEnvironment());
      setError(null);
    } catch (cause) {
      setError(toAppError(cause));
    } finally {
      setChecking(false);
    }
  }, []);

  useEffect(() => {
    void check();
  }, [check]);

  // Recover by itself when Docker comes back.
  const unavailable = environment !== null && !environment.engine.ok;
  useEffect(() => {
    if (!unavailable) return;
    const timer = setInterval(() => void check(), 3000);
    return () => clearInterval(timer);
  }, [unavailable, check]);

  return { environment, error, checking, check };
}
