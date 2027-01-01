import { useEffect, useRef, useState } from "react";
import {
  checkUpdate,
  installUpdate,
  onUpdateProgress,
  toAppError,
  type AppError,
  type UpdateProgress,
} from "@/api";
import { ConfirmDialog } from "@/components/dialog";
import { useToast } from "@/components/toast";
import { ErrorText } from "@/features/environment/EnvironmentPanel";

interface Offer {
  version: string;
  notes: string | null;
}

function describe({ downloaded, total }: UpdateProgress) {
  return total
    ? `Downloading: ${Math.min(100, Math.floor((downloaded / total) * 100))}%`
    : `Downloading: ${(downloaded / 1024 / 1024).toFixed(1)} MiB`;
}

/**
 * The manual check and the offer to install. Used once, so that every button
 * for it shares one check and one dialog.
 */
export function useUpdate() {
  const toast = useToast();
  const [checking, setChecking] = useState(false);
  const [offer, setOffer] = useState<Offer | null>(null);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<UpdateProgress | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  const inFlight = useRef(false);

  const check = async () => {
    if (inFlight.current) return;
    inFlight.current = true;
    setChecking(true);
    try {
      const found = await checkUpdate();
      if (found.status === "available") {
        setError(null);
        setOffer(found);
      } else {
        toast(
          found.status === "disabled"
            ? { tone: "amber", title: "Update checks are off in development builds" }
            : { tone: "mint", title: "Drydock is up to date" },
        );
      }
    } catch (failure) {
      const { message, hint } = toAppError(failure);
      toast({
        tone: "emergency",
        title: "Update check failed",
        message: hint ? `${message}. ${hint}` : message,
      });
    } finally {
      inFlight.current = false;
      setChecking(false);
    }
  };

  useEffect(() => {
    const listening = onUpdateProgress(setProgress);
    return () => void listening.then((stop) => stop());
  }, []);

  const install = async (version: string) => {
    setInstalling(true);
    setProgress(null);
    setError(null);
    try {
      // On success the app closes or restarts, so this does not return.
      await installUpdate(version);
    } catch (failure) {
      setError(toAppError(failure));
      setInstalling(false);
    }
  };

  const dialog = offer ? (
    <ConfirmDialog
      title={`Update to ${offer.version}?`}
      confirmLabel="Install and restart"
      cancelLabel="Later"
      disabledReason={installing ? "Installing" : null}
      cancelDisabledReason={installing ? "Installing" : null}
      onConfirm={() => void install(offer.version)}
      onCancel={() => setOffer(null)}
    >
      <p>
        Version {offer.version} is available. You have {__APP_VERSION__}.
      </p>
      {offer.notes ? <pre className="app-notes">{offer.notes}</pre> : null}
      {installing ? (
        <p role="status">{progress ? describe(progress) : "Starting the download..."}</p>
      ) : null}
      {error ? <ErrorText error={error} /> : null}
    </ConfirmDialog>
  ) : null;

  return {
    check: () => void check(),
    /** Why a check cannot be started now. */
    disabledReason: checking ? "Checking for updates" : null,
    dialog,
  };
}
