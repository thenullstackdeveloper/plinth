/**
 * Keeps a subscription until the effect is cleaned up. `listen` resolves
 * later, so a cleanup before that unsubscribes as soon as it does.
 */
export function subscription(subscribe: Promise<() => void>): () => void {
  let cancelled = false;
  let unlisten: (() => void) | null = null;
  void subscribe.then((stop) => {
    if (cancelled) stop();
    else unlisten = stop;
  });
  return () => {
    cancelled = true;
    unlisten?.();
  };
}
