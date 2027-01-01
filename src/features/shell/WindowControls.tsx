import { Tooltip, TooltipContent, TooltipTrigger } from "@ui-sdk/react/tooltip";
import { Copy, Minus, Square, X, type LucideIcon } from "lucide-react";
import { useEffect, useState } from "react";
import {
  closeWindow,
  isWindowMaximized,
  minimizeWindow,
  onWindowResized,
  toggleMaximizeWindow,
} from "@/api";
import { useShellContainer } from "@/components/shell-context";

/** Read from the window itself, which can be maximized without these buttons. */
function useMaximized() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    let stale = false;
    const read = () =>
      void isWindowMaximized().then((value) => {
        if (!stale) setMaximized(value);
      });
    read();
    const listening = onWindowResized(read);
    return () => {
      stale = true;
      void listening.then((stop) => stop());
    };
  }, []);
  return maximized;
}

function WindowButton({
  label,
  icon: Icon,
  size,
  strokeWidth,
  mirrored,
  onClick,
  close,
}: {
  label: string;
  icon: LucideIcon;
  /** Per icon, so that they look the same size. */
  size: number;
  strokeWidth: number;
  mirrored?: boolean;
  onClick: () => void;
  close?: boolean;
}) {
  const shell = useShellContainer() ?? undefined;
  return (
    <Tooltip container={shell}>
      <TooltipTrigger
        type="button"
        className="app-winbtn"
        aria-label={label}
        data-close={close || undefined}
        onClick={onClick}
      >
        <Icon
          size={size}
          strokeWidth={strokeWidth}
          className={mirrored ? "-scale-x-100" : undefined}
          aria-hidden
        />
      </TooltipTrigger>
      <TooltipContent className="eu-tooltip" sideOffset={4}>
        {label}
      </TooltipContent>
    </Tooltip>
  );
}

export function WindowControls() {
  const maximized = useMaximized();
  return (
    <>
      <WindowButton
        label="Minimize"
        icon={Minus}
        size={14}
        strokeWidth={2}
        onClick={() => void minimizeWindow()}
      />
      <WindowButton
        label={maximized ? "Restore" : "Maximize"}
        icon={maximized ? Copy : Square}
        size={12}
        strokeWidth={2.3}
        // As on Windows, with the back square at the top right.
        mirrored={maximized}
        onClick={() => void toggleMaximizeWindow()}
      />
      <WindowButton
        label="Close"
        icon={X}
        size={18}
        strokeWidth={1.6}
        onClick={() => void closeWindow()}
        close
      />
    </>
  );
}
