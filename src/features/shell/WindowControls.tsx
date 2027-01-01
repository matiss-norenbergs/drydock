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
  onClick,
  close,
}: {
  label: string;
  icon: LucideIcon;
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
        <Icon className="app-icon" aria-hidden />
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
      <WindowButton label="Minimize" icon={Minus} onClick={() => void minimizeWindow()} />
      <WindowButton
        label={maximized ? "Restore" : "Maximize"}
        icon={maximized ? Copy : Square}
        onClick={() => void toggleMaximizeWindow()}
      />
      <WindowButton label="Close" icon={X} onClick={() => void closeWindow()} close />
    </>
  );
}
