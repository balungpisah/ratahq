// One logical write keeps one idempotency key and one timestamp until the server gives a definite
// answer. Pressing the button again after a lost answer then repeats the same write instead of
// making a second one.

import { useRef } from "react";
import { newIdempotencyKey } from "../crypto/signing";
import type { ApiResponse } from "./api";

export interface PendingWrite {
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
  /** The same write for the same action and input; a new one when the input has changed. */
  begin(action: string, input: unknown): PendingWrite;
  /** Forget the write once it was decided, so the next press is a new one. */
  settle(action: string, res: ApiResponse<unknown>): void;
}

export function createPendingWrites(): PendingWrites {
  const pending = new Map<string, PendingWrite & { input: string }>();
  return {
    begin(action, input) {
      const text = JSON.stringify(input);
      const known = pending.get(action);
      if (known?.input === text) return known;
      const write = {
        input: text,
        key: newIdempotencyKey(),
        createdAtUnixSeconds: Math.floor(Date.now() / 1000),
      };
      pending.set(action, write);
      return write;
    },
    settle(action, res) {
      if (isDefinite(res)) pending.delete(action);
    },
  };
}

export function usePendingWrites(): PendingWrites {
  const writes = useRef<PendingWrites | null>(null);
  writes.current ??= createPendingWrites();
  return writes.current;
}
