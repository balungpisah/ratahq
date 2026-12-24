// One logical write keeps one idempotency key and one timestamp until the server gives a definite
// answer. Pressing the button again after a lost answer then repeats the same write instead of
// making a second one.

import { useState } from "react";
import { newIdempotencyKey } from "../crypto/signing";
import type { ApiResponse } from "./api";

export interface PendingWrite {
  action: string;
  input: string;
  key: string;
  createdAtUnixSeconds: number;
}

/**
 * Whether the server decided this very write. A sign-in or rate refusal says nothing about an
 * earlier attempt whose answer was lost, and neither does a success whose body never arrived.
 */
function isDefinite(res: ApiResponse<unknown>): boolean {
  if (res.ok) return res.data !== null;
  return res.status >= 400 && res.status < 500 && ![401, 403, 408, 429].includes(res.status);
}

export interface PendingWrites {
  /**
   * The unanswered write for the same action and input, or a new one. It changes nothing, because
   * a page also prepares requests only to describe them.
   */
  prepare(action: string, input: unknown): PendingWrite;
  /** Remember the write from the moment it is sent. */
  sent(write: PendingWrite): void;
  /** Forget the write once it was decided, so the next press is a new one. */
  settle(write: PendingWrite, res: ApiResponse<unknown>): void;
}

export function createPendingWrites(): PendingWrites {
  const pending = new Map<string, PendingWrite>();
  return {
    prepare(action, input) {
      const text = JSON.stringify(input);
      const known = pending.get(action);
      if (known?.input === text) return known;
      return {
        action,
        input: text,
        key: newIdempotencyKey(),
        createdAtUnixSeconds: Math.floor(Date.now() / 1000),
      };
    },
    sent(write) {
      pending.set(write.action, write);
    },
    settle(write, res) {
      if (isDefinite(res)) pending.delete(write.action);
    },
  };
}

export function usePendingWrites(): PendingWrites {
  const [writes] = useState(createPendingWrites);
  return writes;
}
