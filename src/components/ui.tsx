// The registry ships only CSS for these EVA-UI components; this is their markup.
import { Tooltip, TooltipContent, TooltipTrigger } from "@ui-sdk/react/tooltip";
import type { ReactNode } from "react";
import { useShellContainer } from "./shell-context";

interface ButtonProps {
  children: ReactNode;
  onClick?: () => void;
  variant?: "primary" | "secondary" | "emergency";
  /** Set to disable the button; shown as its tooltip. */
  disabledReason?: string | null;
  tooltip?: string;
  "aria-label"?: string;
}

export function Button({
  children,
  onClick,
  variant = "secondary",
  disabledReason,
  tooltip,
  ...rest
}: ButtonProps) {
  const container = useShellContainer();
  const disabled = Boolean(disabledReason);
  const text = disabledReason || tooltip;
  const props = {
    ...rest,
    type: "button" as const,
    className: "eu-btn",
    "data-variant": variant,
    "aria-disabled": disabled || undefined,
    onClick: disabled ? undefined : onClick,
  };

  if (!text) return <button {...props}>{children}</button>;
  return (
    <Tooltip container={container ?? undefined}>
      <TooltipTrigger {...props}>{children}</TooltipTrigger>
      <TooltipContent className="eu-tooltip" sideOffset={8}>
        {text}
      </TooltipContent>
    </Tooltip>
  );
}
