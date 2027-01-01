import { expect, type Page, test } from "@playwright/test";

import { NO_LOOK } from "../src/look";
import { CATALOGUES } from "../src/texts";
import { LANGUAGES } from "../src/texts/languages";
import { addWidget, buttonOf, chosenTab, drawing, look, meter, METERED, metered, openMetered, param, PARTS, savedDraft, small, tabs, toWidget, widgetPanel } from "./editorWidgets";
import { enterOn, expectFocus } from "./keyboard";
import { windowsLetters } from "./windowsLetters";

// The page of the settings window as it opens, as in settings.e2e.ts.
test.use({ viewport: { width: 1040, height: 660 } });

const GLASS = "widgets/performance-meter/glass.svg";
const OWN = "img/fire.svg";
/** The picture painted behind a key of the small panel; null without one. */
const behind = async (page: Page, id: string) => {
  const image = small(page, id).locator(".editor-panel__image");
  return (await image.count()) === 0 ? null : image.getAttribute("src");
};

test("the picture the template puts behind a drawing is seen in the small panel, over that of the button", async ({ page }) => {
  const options = metered({ radar: { look: { ...NO_LOOK, image: { kind: "file", path: OWN } } } });
  const images = options.editor?.images ?? {};
  const glass = { uri: `data:image/svg+xml;base64,${btoa('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="#004400" d="M0 0h8v8H0z"/></svg>')}`, mask: false };
  const widgetParts = { ...PARTS, radar: { ...PARTS.radar, glass: GLASS } };
  await openMetered(page, { editor: { ...options.editor, images: { ...images, [GLASS]: glass }, widgetParts } });
  await expect.poll(() => behind(page, "radar")).toBe(glass.uri);
  expect((await drawing(page, "radar"))?.colour, "with the colours of the template").toBe(PARTS.radar.signal);
  // Under the drawing, which is seen.
  const isOver = await small(page, "radar").evaluate((key) => {
    const [image, widget] = [".editor-panel__image", ".plinth-widget"].map((one) => key.querySelector(one)!);
    return (image.compareDocumentPosition(widget) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
  });
  expect(isOver).toBe(true);
  // Another look has none, and there that of the button is back.
  await small(page, "radar").click();
  await look(page, "bar").click();
  await expect.poll(() => behind(page, "radar")).toBe(images[OWN]?.uri);
  // And a text that is made a radar has it at once.
  await small(page, "cpu").click();
  await toWidget(page).getByRole("button").click();
  await expect.poll(() => behind(page, "cpu")).toBe(glass.uri);
});

const limit = { value: "above 80", label: null, labelLanguage: null, tap: null, look: NO_LOOK };
const KEYS = { kind: "keys" as const, keys: ["h"] };
for (const { tag } of LANGUAGES) {
  const say = CATALOGUES[tag].editor;
  test(`what a text said or sent past a limit is said before it goes, and only that, in ${tag}`, async ({ context }) => {
    for (const [its, says, not] of [
      [{ ...limit, label: "HOT" }, say.saysAtLimit, [say.sendsAtLimit, say.saysAndSendsAtLimit]],
      [{ ...limit, tap: KEYS }, say.sendsAtLimit, [say.saysAtLimit, say.saysAndSendsAtLimit]],
      [{ ...limit, label: "HOT", tap: KEYS }, say.saysAndSendsAtLimit, [say.saysAtLimit, say.sendsAtLimit]],
      [{ ...limit, look: { ...NO_LOOK, tone: "danger" as const } }, say.losesAsWidget([say.lostAsWidget.limits]), [say.saysAtLimit, say.sendsAtLimit]],
    ] as const) {
      const page = await context.newPage();
      await openMetered(page, metered({ cpu: { look: NO_LOOK, faces: [its] } }), tag);
      await small(page, "cpu").click();
      await expect(toWidget(page)).toContainText(says);
      for (const one of not) await expect(toWidget(page)).not.toContainText(one);
      await page.close();
    }
  });

  test(`the five tabs of a widget are in one line in ${tag}`, async ({ page }) => {
    await openMetered(page, metered(), tag);
    await small(page, "gauge").click();
    await expect(tabs(page)).toHaveCount(5);
    const tops = await tabs(page).evaluateAll((all) => all.map((one) => Math.round(one.getBoundingClientRect().top)));
    expect(new Set(tops).size).toBe(1);
  });
}

test("the focus is on the tab of the widget once a text is one", async ({ page }) => {
  await openMetered(page);
  await enterOn(page, small(page, "cpu"), "a text in the small panel");
  await enterOn(page, toWidget(page).locator("button"), "the one that makes it a widget");
  await expect(chosenTab(page)).toHaveText(/^Widget/);
  await expect(chosenTab(page)).toBeFocused();
  // Undone and done again from there, it is never lost.
  await page.keyboard.press("Control+z");
  await expect(toWidget(page)).toHaveCount(1);
  await expectFocus(page, "undoing it");
  await page.keyboard.press("Control+y");
  await expect(widgetPanel(page)).toBeVisible();
  await expectFocus(page, "doing it again");
});

/** `METERED` with a page of `rows` and `cols`, and nothing in it but a widget of each look, in percent and in gigabytes. */
function gridOf(rows: number, cols: number) {
  const options = metered();
  const template = options.editor?.template ?? METERED;
  const pages = template.pages.map((page) => ({ ...page, rows, cols }));
  const buttons = ["radar", "gauge", "bar"].flatMap((name, at) => [
    { ...buttonOf("radar"), id: `${name}-percent`, row: 0, col: at, widget: meter(name) },
    { ...buttonOf("radar"), id: `${name}-gb`, row: 1, col: at, label: "RAM", widget: meter(name, { measure: "memory", unit: "gb" }) },
  ]);
  return { editor: { ...options.editor, template: { ...template, pages, buttons: [...buttons, buttonOf("lock")] } } };
}

for (const [rows, cols, isWindows] of [[2, 3], [2, 5], [3, 5], [3, 7], [4, 8], [5, 12]].flatMap(([rows, cols]) => [[rows, cols, false], [rows, cols, true]] as [number, number, boolean][])) {
  test(`in a page of ${rows} by ${cols}${isWindows ? ", with the letters of Windows," : ""} the drawings are whole in the small panel, and no text of them is cut`, async ({ page }) => {
    await openMetered(page, gridOf(rows, cols));
    if (isWindows) {
      const { family, css } = windowsLetters();
      await page.addStyleTag({ content: `${css}\n.editor-panel * { font-family: ${family} !important; }` });
      await page.evaluate(() => document.fonts.ready);
    }
    await expect(page.locator(".editor-panel .plinth-widget")).toHaveCount(6);
    for (const id of ["radar", "gauge", "bar"].flatMap((name) => [`${name}-percent`, `${name}-gb`])) {
      await expect.poll(async () => (await drawing(page, id))?.isInside, id).toBe(true);
      const wrong = await small(page, id).evaluate((key) => {
        const its = key.getBoundingClientRect();
        const size = [...key.querySelectorAll("*")].find((one) => one.shadowRoot !== null)!.getBoundingClientRect();
        const texts = [...key.querySelectorAll<HTMLElement>(".plinth-button__value, .plinth-button__label")].filter((one) => one.getClientRects().length > 0);
        const out = texts.filter((one) => {
          const range = document.createRange();
          range.selectNodeContents(one);
          const { left, right, top, bottom } = range.getBoundingClientRect();
          return left < its.left || right > its.right || top < its.top - 1 || bottom > its.bottom + 1;
        });
        return [
          ...out.map((one) => `«${one.textContent}» goes out`),
          ...texts.filter((one) => parseFloat(getComputedStyle(one).fontSize) < 10).map((one) => `«${one.textContent}» is too small to be read`),
          ...(Math.min(size.width, size.height) < 6 ? [`its drawing is ${size.width} × ${size.height}`] : []),
        ];
      });
      expect(wrong, id).toEqual([]);
    }
  });
}

test("a new widget without a name is called a new button until it has one", async ({ page }) => {
  await openMetered(page);
  await addWidget(page).click();
  await page.locator(".editor-card .editor__name").fill("");
  await expect(page.locator(".editor-card")).toHaveAttribute("aria-label", "New button");
});

test("a widget without a name has none whatever it measures, and the one that is written stays", async ({ page }) => {
  await openMetered(page, metered({ radar: { label: "" } }));
  await small(page, "radar").click();
  const name = page.locator(".editor-card .editor__name");
  for (const change of [() => param(page, "measure").selectOption("memory"), () => param(page, "unit").selectOption("gb"), () => look(page, "bar").click()]) {
    await change();
    await expect(name).toHaveValue("");
  }
  await expect(page.locator(".editor-card"), "it is called by its id").toHaveAttribute("aria-label", "radar");
  expect(buttonOf("radar", await savedDraft(page))).toEqual({ ...buttonOf("radar"), label: "", widget: meter("bar", { measure: "memory", unit: "gb" }) });
  await name.fill("Load");
  await param(page, "measure").selectOption("cpu");
  await expect(name).toHaveValue("Load");
});
