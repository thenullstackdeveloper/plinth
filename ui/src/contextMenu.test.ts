import { expect, test } from "vitest";

import { blockContextMenu } from "./contextMenu";

function rightClickOn(target: Element): MouseEvent {
  const event = new MouseEvent("contextmenu", { cancelable: true, bubbles: true });
  target.dispatchEvent(event);
  return event;
}

test("blockContextMenu cancels every context menu", () => {
  const button = document.createElement("button");
  document.body.append(button);

  // Without it, the browser would open its menu.
  expect(rightClickOn(button).defaultPrevented).toBe(false);

  blockContextMenu(document);
  expect(rightClickOn(button).defaultPrevented).toBe(true);

  button.remove();
});
