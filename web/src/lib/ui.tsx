// RataHQ UI Kit — thin, typed wrapper over @ui-sdk/react primitives.
// Isolates all @ui-sdk imports in one module so every interactive control
// automatically registers with createAgent() and WebMCP.

import React, { useLayoutEffect, useState } from "react";
import {
  createRequestControl,
  markOf,
  pressRequestControl,
  registerRequestControl,
  type PrepareRequest,
} from "./confirmed-request";
import { Button as SdkButton } from "@ui-sdk/react/button";
import {
  Field as SdkField,
  FieldDescription as SdkFieldDescription,
  FieldError as SdkFieldError,
  FieldLabel as SdkFieldLabel,
} from "@ui-sdk/react/field";
import { Input as SdkInput } from "@ui-sdk/react/input";
import { Textarea as SdkTextarea } from "@ui-sdk/react/textarea";
import {
  Select as SdkSelect,
  SelectContent as SdkSelectContent,
  SelectItem as SdkSelectItem,
  SelectItemText as SdkSelectItemText,
  SelectList as SdkSelectList,
  SelectTrigger as SdkSelectTrigger,
  SelectValue as SdkSelectValue,
} from "@ui-sdk/react/select";
import {
  Tabs as SdkTabs,
  TabsList as SdkTabsList,
  TabsPanel as SdkTabsPanel,
  TabsTab as SdkTabsTab,
} from "@ui-sdk/react/tabs";
import {
  Dialog as SdkDialog,
  DialogBackdrop as SdkDialogBackdrop,
  DialogClose as SdkDialogClose,
  DialogContent as SdkDialogContent,
  DialogDescription as SdkDialogDescription,
  DialogTitle as SdkDialogTitle,
  DialogTrigger as SdkDialogTrigger,
} from "@ui-sdk/react/dialog";
import {
  AlertDialog as SdkAlertDialog,
  AlertDialogBackdrop as SdkAlertDialogBackdrop,
  AlertDialogContent as SdkAlertDialogContent,
  AlertDialogDescription as SdkAlertDialogDescription,
  AlertDialogTitle as SdkAlertDialogTitle,
} from "@ui-sdk/react/alert-dialog";
import {
  SegmentedControl as SdkSegmentedControl,
  SegmentedControlItem as SdkSegmentedControlItem,
} from "@ui-sdk/react/segmented-control";

export {
  SdkField as Field,
  SdkFieldLabel as FieldLabel,
  SdkFieldDescription as FieldDescription,
  SdkFieldError as FieldError,
  SdkInput as Input,
  SdkTextarea as Textarea,
  SdkSelect as Select,
  SdkTabs as Tabs,
  SdkTabsList as TabsList,
  SdkTabsTab as TabsTab,
  SdkTabsPanel as TabsPanel,
  SdkDialog as Dialog,
  SdkDialogTrigger as DialogTrigger,
  SdkDialogBackdrop as DialogBackdrop,
  SdkDialogContent as DialogContent,
  SdkDialogTitle as DialogTitle,
  SdkDialogDescription as DialogDescription,
  SdkDialogClose as DialogClose,
  SdkAlertDialog as AlertDialog,
  SdkAlertDialogBackdrop as AlertDialogBackdrop,
  SdkAlertDialogContent as AlertDialogContent,
  SdkAlertDialogTitle as AlertDialogTitle,
  SdkAlertDialogDescription as AlertDialogDescription,
  SdkSegmentedControl as SegmentedControl,
  SdkSegmentedControlItem as SegmentedControlItem,
};

export type ButtonVariant = "default" | "primary" | "danger" | "ghost";
export type ButtonSize = "md" | "sm";

export interface ButtonProps extends React.ComponentProps<typeof SdkButton> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  onPress?: () => unknown;
  /**
   * Builds the request this button sends, in place of `onPress`. An agent's press then needs a
   * person, who is shown that request.
   */
  request?: PrepareRequest;
}

export function Button({
  variant = "default",
  size = "md",
  className,
  onPress,
  onClick,
  request,
  ...rest
}: ButtonProps) {
  const [control] = useState(createRequestControl);
  const mark = request && markOf(request());
  useLayoutEffect(() => {
    control.mark = mark ?? "";
    control.prepare = request ?? null;
  });
  useLayoutEffect(() => registerRequestControl(control), [control]);
  const press: ButtonProps["onClick"] = request
    ? (_event, { source }) => pressRequestControl(control, source === "agent")
    : onPress && (() => onPress());
  const classes = [
    "btn",
    variant === "primary" ? "btn-primary" : "",
    variant === "danger" ? "btn-danger" : "",
    variant === "ghost" ? "btn-ghost" : "",
    size === "sm" ? "btn-sm" : "",
    className ?? "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <SdkButton
      className={classes}
      onClick={onClick ?? press}
      data-agent-confirm={mark}
      {...rest}
    />
  );
}

export interface SimpleSelectOption {
  value: string;
  label: string;
}

export interface SimpleSelectProps {
  label: string;
  description?: string;
  value: string;
  options: ReadonlyArray<SimpleSelectOption>;
  onValueChange: (value: string, details?: { source?: string }) => void;
  disabled?: boolean;
  placeholder?: string;
}

/**
 * Convenience wrapper around @ui-sdk/react/select for single-value string selects
 * with accessible label binding so createAgent().snapshot() sees every option.
 */
export function SimpleSelect({
  label,
  description,
  value,
  options,
  onValueChange,
  disabled,
  placeholder = "Choose…",
}: SimpleSelectProps) {
  return (
    <SdkField>
      <SdkFieldLabel>{label}</SdkFieldLabel>
      <SdkSelect
        value={value}
        disabled={disabled}
        onValueChange={(next, details) => {
          if (typeof next === "string") {
            onValueChange(next, details as { source?: string } | undefined);
          }
        }}
      >
        <SdkSelectTrigger aria-label={label}>
          <SdkSelectValue placeholder={placeholder} />
          <span aria-hidden="true">▾</span>
        </SdkSelectTrigger>
        <SdkSelectContent>
          <SdkSelectList>
            {options.map((opt) => (
              <SdkSelectItem key={opt.value} value={opt.value}>
                <SdkSelectItemText>{opt.label}</SdkSelectItemText>
              </SdkSelectItem>
            ))}
          </SdkSelectList>
        </SdkSelectContent>
      </SdkSelect>
      {description ? <SdkFieldDescription>{description}</SdkFieldDescription> : null}
    </SdkField>
  );
}

export function Badge({
  tone = "neutral",
  children,
}: {
  tone?: "neutral" | "ok" | "warn" | "danger" | "info" | "accent";
  children: React.ReactNode;
}) {
  return <span className={`badge badge-${tone}`}>{children}</span>;
}

export function Notice({
  tone = "info",
  children,
  role = "status",
}: {
  tone?: "ok" | "warn" | "danger" | "info";
  children: React.ReactNode;
  role?: "status" | "alert";
}) {
  return (
    <div className={`notice notice-${tone}`} role={role}>
      {children}
    </div>
  );
}
