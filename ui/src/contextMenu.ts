/**
 * Cancels the browser's context menu everywhere in the window. A long press,
 * a tap with two or three fingers and a right click all open it otherwise,
 * and its entries (reload, inspect) have no place in the panel or in the
 * settings window.
 */
export function blockContextMenu(target: Document): void {
  target.addEventListener("contextmenu", (e) => e.preventDefault());
}
