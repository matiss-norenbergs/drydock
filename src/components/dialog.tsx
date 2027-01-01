import { Dialog, DialogBackdrop, DialogContent, DialogTitle } from "@ui-sdk/react/dialog";
import type { ReactNode } from "react";
import { useShellContainer } from "./shell-context";
import { Button } from "./ui";

export function ConfirmDialog({
  title,
  children,
  confirmLabel,
  cancelLabel = "Cancel",
  disabledReason,
  cancelDisabledReason,
  onConfirm,
  onCancel,
}: {
  title: string;
  children: ReactNode;
  confirmLabel: string;
  cancelLabel?: string;
  disabledReason?: string | null;
  cancelDisabledReason?: string | null;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const container = useShellContainer() ?? undefined;
  return (
    <Dialog
      open
      container={container}
      // The title bar stays usable: its window buttons and dragging must work.
      persistentElements={[".app-titlebar"]}
      onOpenChange={(open) => !open && !cancelDisabledReason && onCancel()}
    >
      <DialogBackdrop className="eu-dialog-backdrop" />
      <DialogContent className="eu-dialog app-dialog" container={container}>
        <div className="eu-dialog-inner">
          <DialogTitle className="eu-dialog-title">{title}</DialogTitle>
          <div className="app-dialog-body">{children}</div>
          <div className="eu-dialog-actions">
            <Button onClick={onCancel} disabledReason={cancelDisabledReason}>
              {cancelLabel}
            </Button>
            <Button variant="primary" onClick={onConfirm} disabledReason={disabledReason}>
              {confirmLabel}
            </Button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  );
}
