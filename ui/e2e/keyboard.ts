import { expect, type Locator, type Page } from "@playwright/test";

/** What is said of the focus when nothing has it. */
const NOTHING = "nothing";

/** Where the focus is and what is wrong with it: it has to be on something, in sight and with a mark. */
const focusNow = (page: Page): Promise<{ on: string; wrong: string | null }> =>
  page.evaluate((nothing) => {
    const element = document.activeElement;
    if (element === null || element === document.body) return { on: nothing, wrong: "the focus is lost" };
    const label = element.getAttribute("aria-label") ?? (element as HTMLInputElement).labels?.[0]?.textContent;
    const on = `«${(label ?? element.textContent ?? "").trim().slice(0, 60)}»`;
    if (!element.matches(":focus-visible")) return { on, wrong: "it is not :focus-visible" };
    const { outlineStyle, outlineWidth } = getComputedStyle(element);
    if (outlineStyle === "none" || parseFloat(outlineWidth) === 0) return { on, wrong: "it has no outline" };
    const box = element.getBoundingClientRect();
    const middle = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    if (middle === null || !(element.contains(middle) || middle.contains(element))) return { on, wrong: "it is not in sight" };
    return { on, wrong: null };
  }, NOTHING);

/** Checks where the focus is after `what`, and goes on. */
export async function expectFocus(page: Page, what: string): Promise<void> {
  // One that is on a button that is off now goes as it is painted; and it may go somewhere a moment after.
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  await expect.soft.poll(async () => (await focusNow(page)).wrong, { message: `the focus after ${what}`, timeout: 1_000 }).toBeNull();
}

/** Goes with Tab, or back with Shift+Tab, until `target` has the focus. */
export async function tabTo(page: Page, target: Locator, what: string): Promise<void> {
  await expect(target, what).toBeVisible();
  const isThere = () => target.evaluate((element) => element === document.activeElement);
  const isBefore = await target.evaluate((element) => {
    const now = document.activeElement;
    return now !== null && now !== document.body && (now.compareDocumentPosition(element) & Node.DOCUMENT_POSITION_PRECEDING) !== 0;
  });
  const press = isBefore ? "Shift+Tab" : "Tab";
  for (let turn = 0; turn < 150 && !(await isThere()); turn += 1) {
    const from = (await focusNow(page)).on;
    await page.keyboard.press(press);
    const { on, wrong } = await focusNow(page);
    // Past the last thing of the window it is out of the page, and comes back with the next one.
    if (wrong !== null && on !== NOTHING) await expectFocus(page, `${press} from ${from} to ${on}, on the way to ${what}`);
  }
  await expect(target, `${what} is reached with ${press}`).toBeFocused();
}

/** Goes to `target` and presses Enter on it. */
export async function enterOn(page: Page, target: Locator, what: string): Promise<void> {
  await tabTo(page, target, what);
  await page.keyboard.press("Enter");
  await expectFocus(page, `Enter on ${what}`);
}
