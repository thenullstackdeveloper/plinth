import { invoke } from "@tauri-apps/api/core";

/** How many of the answers a page is drawn with are still to come. */
let coming = 0;
const waiting = new Set<() => void>();

/** Asks Rust as `invoke` does, for something that is drawn once it comes: until then `areReadsPending`. */
export function read<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const answer = args === undefined ? invoke<T>(command) : invoke<T>(command, args);
  coming += 1;
  const ended = () => {
    coming -= 1;
    if (coming === 0) for (const told of [...waiting]) told();
  };
  Promise.resolve(answer).then(ended, ended);
  return answer;
}

/** Whether something of what is drawn is still to come, so it may change by itself in a moment. */
export const areReadsPending = (): boolean => coming > 0;

/** Calls `handler` each time nothing is left to come. Returns the function that stops it. */
export function onReadsEnded(handler: () => void): () => void {
  waiting.add(handler);
  return () => void waiting.delete(handler);
}
