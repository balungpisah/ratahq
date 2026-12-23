import { useEffect, useState } from "react";
import {
  agentTools,
  createAgent,
  registerTools,
  type AgentAction,
  type AgentComponent,
} from "@ui-sdk/react/agent";
import {
  AlertDialog,
  AlertDialogBackdrop,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
  Badge,
  Button,
  Dialog,
  DialogBackdrop,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from "./ui";
import { controlMarked, type PreparedRequest } from "./confirmed-request";

interface PendingConfirmation {
  message: string;
  action: AgentAction;
  request?: PreparedRequest;
  resolve: (approved: boolean) => void;
}

type ConfirmListener = (pending: PendingConfirmation | null) => void;

const confirmListeners = new Set<ConfirmListener>();
let activeConfirm: PendingConfirmation | null = null;

function notifyConfirmListeners() {
  for (const listener of confirmListeners) {
    listener(activeConfirm);
  }
}

/**
 * Prompts the human operator/user whenever an AI agent attempts an action on a
 * control marked with `data-agent-confirm`. Respects abort signals so timed-out
 * or cancelled agent steps close the dialog automatically.
 */
export function requestHumanConfirmation(
  message: string,
  action: AgentAction,
  options?: { signal?: AbortSignal; request?: PreparedRequest },
): Promise<boolean> {
  if (options?.signal?.aborted) {
    return Promise.resolve(false);
  }
  return new Promise<boolean>((resolve) => {
    const onAbort = () => settle(false);
    const settle = (approved: boolean) => {
      options?.signal?.removeEventListener("abort", onAbort);
      if (activeConfirm === pending) {
        activeConfirm = null;
        notifyConfirmListeners();
      }
      resolve(approved);
    };
    const pending: PendingConfirmation = {
      message,
      action,
      request: options?.request,
      resolve: settle,
    };

    options?.signal?.addEventListener("abort", onAbort, { once: true });
    activeConfirm = pending;
    notifyConfirmListeners();
  });
}

/**
 * Shows the person the request behind a marked control and keeps it for the press that follows.
 * A mark that no single request stands behind is refused: there is nothing true to show.
 */
async function confirmRequest(step: AgentAction, mark: string, signal: AbortSignal) {
  const control = controlMarked(mark);
  const request = control?.prepare?.();
  if (!control || !request || "problem" in request) return false;
  const approved = await requestHumanConfirmation(request.summary, step, { signal, request });
  control.approved = approved ? request : null;
  return approved;
}

// Created at module load time (before React mounts) so @ui-sdk/core observes
// every component registration from the first render.
export const pageAgent = createAgent({
  allow: (step, { signal }) =>
    step.confirm ? confirmRequest(step, step.confirm, signal) : true,
});

declare global {
  interface Window {
    __ratahqAgent?: typeof pageAgent;
  }
}

if (typeof window !== "undefined") {
  window.__ratahqAgent = pageAgent;
}

/**
 * Registers the three @ui-sdk agent tools (`snapshot`, `query`, `act`) with
 * WebMCP (`navigator.modelContext` / `document.modelContext`) when available.
 */
export function mountWebMcpBridge(): () => void {
  if (typeof window !== "undefined") {
    window.__ratahqAgent = pageAgent;
  }
  try {
    const teardown = registerTools(pageAgent, { allow: () => true });
    return typeof teardown === "function" ? teardown : () => {};
  } catch {
    return () => {};
  }
}

/**
 * Global human-in-the-loop confirmation dialog for `data-agent-confirm` controls.
 * Mount once near the root of every surface.
 */
export function AgentConfirmDialog() {
  const [pending, setPending] = useState<PendingConfirmation | null>(activeConfirm);

  useEffect(() => {
    confirmListeners.add(setPending);
    return () => {
      confirmListeners.delete(setPending);
    };
  }, []);

  if (!pending) return null;

  return (
    <AlertDialog
      open={true}
      onOpenChange={(open) => {
        if (!open) pending.resolve(false);
      }}
    >
      <AlertDialogBackdrop />
      <AlertDialogContent>
        <AlertDialogTitle>Confirm agent action</AlertDialogTitle>
        <AlertDialogDescription>{pending.message}</AlertDialogDescription>
        <div className="card-subtle stack-xs">
          <div className="row-between">
            <span className="field-label">Control</span>
            <code>{pending.action.label || pending.action.ref}</code>
          </div>
          <div className="row-between">
            <span className="field-label">Action</span>
            <code>{pending.action.action}</code>
          </div>
        </div>
        {pending.request ? (
          <div data-agent-hidden="" className="stack-xs">
            <span className="field-label">Request that will be sent</span>
            <pre className="inspector-snapshot">
              {`POST ${pending.request.path}`}
              {pending.request.body === undefined
                ? null
                : `\n${JSON.stringify(pending.request.body, null, 2)}`}
            </pre>
          </div>
        ) : null}
        <div className="dialog-actions">
          <Button onPress={() => pending.resolve(false)}>Cancel</Button>
          <Button variant="primary" onPress={() => pending.resolve(true)}>
            Approve action
          </Button>
        </div>
      </AlertDialogContent>
    </AlertDialog>
  );
}

/**
 * Compact header status pill showing WebMCP readiness and an interactive
 * live snapshot inspector so developers and operators can see exactly what
 * browser AI agents see on the page.
 */
export function AgentStatusPill() {
  const [open, setOpen] = useState(false);
  const [snapshot, setSnapshot] = useState<AgentComponent[]>([]);

  const refreshSnapshot = () => {
    try {
      setSnapshot(pageAgent.snapshot());
    } catch {
      setSnapshot([]);
    }
  };

  useEffect(() => {
    const cleanup = mountWebMcpBridge();
    return cleanup;
  }, []);

  useEffect(() => {
    if (open) refreshSnapshot();
  }, [open]);

  return (
    <>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogTrigger className="agent-pill" aria-label="Agent Ready WebMCP inspector">
          <span className="status-dot" aria-hidden="true" />
          <span>Agent Ready · WebMCP</span>
        </DialogTrigger>
        <DialogBackdrop />
        <DialogContent>
          <div className="row-between">
            <DialogTitle>Browser Agent Inspector</DialogTitle>
            <Badge tone="accent">{snapshot.length} controls visible</Badge>
          </div>
          <DialogDescription>
            Live output of <code>window.__ratahqAgent.snapshot()</code> and registered WebMCP tools.
            Controls marked <code>data-agent-confirm</code> require human approval;{" "}
            <code>data-agent-secret</code> values are redacted and <code>data-agent-hidden</code>{" "}
            regions are omitted.
          </DialogDescription>
          <div className="stack-sm">
            <div className="row-between">
              <span className="field-label">
                Registered tools: {agentTools.map((t) => t.name).join(", ")}
              </span>
              <Button size="sm" onPress={refreshSnapshot}>
                Refresh snapshot
              </Button>
            </div>
            <pre className="inspector-snapshot" data-agent-hidden="">
              {JSON.stringify(snapshot, null, 2)}
            </pre>
            <div className="row-between">
              <span className="field-description">
                Global handle: <code>window.__ratahqAgent</code>
              </span>
              <DialogClose className="btn btn-sm">Close inspector</DialogClose>
            </div>
          </div>
        </DialogContent>
      </Dialog>
      <AgentConfirmDialog />
    </>
  );
}
