import { expect, type Locator, type Page, test } from "@playwright/test";

import { calls, type FakeOptions, game, installFakeBackend, spanning } from "./fakeBackend";
import { box } from "./gestures";

// A touch screen, as the panel's on Windows; the mouse works on it too.
test.use({ hasTouch: true });

/** How far each move of the drag goes, in px, and how many there are: past the quarter of the page that changes page. */
const STEP = -30;
const STEPS = 10;

/** How much of the drag the page follows: `dragElastic` in PageView.tsx. */
const FOLLOWS = 0.2;

/** An image of 10 × 10, red on its left half and blue on its right. */
const IMAGE = `data:image/svg+xml;base64,${btoa(
  '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="5" height="10" fill="#c0392b"/><rect x="5" width="5" height="10" fill="#2850c8"/></svg>',
)}`;

/** What drags the button: it goes down at a point, moves to others and lifts at the last. */
type Pointer = { down(x: number, y: number): Promise<void>; move(x: number, y: number): Promise<void>; up(): Promise<void> };

const POINTERS: Record<string, (page: Page, button: Locator) => Promise<Pointer>> = {
  "the mouse": async (page) => ({
    down: async (x, y) => {
      await page.mouse.move(x, y);
      await page.mouse.down();
    },
    move: (x, y) => page.mouse.move(x, y),
    up: () => page.mouse.up(),
  }),
  "a finger": async (page, button) => {
    const cdp = await page.context().newCDPSession(page);
    // The touches of the protocol reach the page, but never make the button `:active`, as a real
    // finger does: it is forced, so the button is drawn pressed under this one too.
    await cdp.send("DOM.enable");
    await cdp.send("CSS.enable");
    await button.evaluate((el) => el.setAttribute("data-dragged", ""));
    const { root } = await cdp.send("DOM.getDocument");
    const { nodeId } = await cdp.send("DOM.querySelector", { nodeId: root.nodeId, selector: "[data-dragged]" });
    return {
      down: async (x, y) => {
        await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
        await cdp.send("CSS.forcePseudoState", { nodeId, forcedPseudoClasses: ["active"] });
      },
      move: async (x, y) => void (await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x, y }] })),
      up: async () => void (await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] })),
    };
  },
};

/** The middle of the button, across: where it is painted, whatever its size is while it is pressed. */
async function middleOf(page: Page): Promise<number> {
  const b = await box(page.getByRole("button", { name: "Fireball" }));
  return b.x + b.width / 2;
}

const PRESSES: NonNullable<FakeOptions["effects"]>["press"][] = ["lighten", "sink", "none"];

for (const [who, pointer] of Object.entries(POINTERS)) {
  for (const press of PRESSES) {
    for (const cells of [1, 2]) {
      for (const image of [false, true]) {
        const what = `${cells} × ${cells} button ${image ? "with" : "without"} an image`;
        test(`the page follows ${who} from a ${what}, press ${press}`, async ({ page }) => {
          const fireball = spanning(game("fireball", "Fireball", 0, 1), cells, cells);
          await installFakeBackend(page, {
            pages: [
              // The last button gives the page its three rows and columns, whatever Fireball covers.
              [image ? { ...fireball, imageId: "t1i0" } : fireball, game("bags", "Bags", 1, 0), game("map", "Map", 2, 2)],
              [game("browser", "Browser", 0, 0)],
            ],
            images: { t1i0: IMAGE },
            effects: { press, pageTransition: "slide" },
          });
          await page.goto("/");
          const button = page.getByRole("button", { name: "Fireball" });
          await expect(button).toBeVisible();
          if (image) {
            await expect
              .poll(() => button.locator("img").evaluate((img: HTMLImageElement) => img.naturalWidth))
              .toBeGreaterThan(0);
          }

          const { down, move, up } = await pointer(page, button);
          const b = await box(button);
          const from = { x: b.x + b.width / 2, y: b.y + b.height / 2 };
          await down(from.x, from.y);
          // It is drawn pressed while it drags: only `sink` shrinks it.
          await expect.poll(async () => (await box(button)).width < b.width - 1).toBe(press === "sink");
          // Every step is waited for with the pointer still down: a page that only moved on release fails the first.
          for (let step = 1; step <= STEPS; step++) {
            await move(from.x + step * STEP, from.y);
            await expect.poll(async () => (await middleOf(page)) - from.x).toBeCloseTo(step * STEP * FOLLOWS, 0);
          }
          await up();

          await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
          expect((await calls(page)).filter((c) => c.cmd === "press")).toEqual([]);
        });
      }
    }
  }
}
