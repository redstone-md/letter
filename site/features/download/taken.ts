import { useSyncExternalStore } from "react";

import type { FileId } from "@/features/release/release";

const listeners = new Set<() => void>();
let taken: FileId | null = null;

/** Every download button calls this, so that the ticket of the file opens its steps and is torn. */
export function takeFile(file: FileId): void {
  taken = file;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The file that was taken on this page last, or null. */
export function useTakenFile(): FileId | null {
  return useSyncExternalStore(
    subscribe,
    () => taken,
    () => null,
  );
}
