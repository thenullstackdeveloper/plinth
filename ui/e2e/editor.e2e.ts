import { expect, type Locator, type Page, test } from "@playwright/test";

import type { Look as ButtonLook, ContrastFailure, EditAction, EditButton, Editor, EditTemplate, LooksDto } from "../src/adapters/panelApi";
import { NO_LOOK } from "../src/look";
import { CATALOGUES } from "../src/texts";
import type { UiLanguage } from "../src/texts/languages";
import statesFixture from "../src/testing/fixtures/editor-states.json" with { type: "json" };
import themeFixture from "../src/testing/fixtures/editor-theme.json" with { type: "json" };
import rustSays from "../src/testing/fixtures/editor-says.json" with { type: "json" };
import allKeys from "../src/testing/fixtures/key-names.json" with { type: "json" };
import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };
import arte from "../src/testing/fixtures/themes/arte.json" with { type: "json" };
import neon from "../src/testing/fixtures/themes/neon.json" with { type: "json" };
import { saidBadly } from "../src/testing/readsBadly";
import { asRead } from "../src/testing/saying";
import { drawnWrong } from "./drawnWrong";
import { endWriting, expectFits, giveWindow, leaveSection, settled, type Size, sizeOf as windowSizeOf, sizesAsked, widenLetters, widenNow } from "./windowSize";
import {
  calls,
  DEFAULT_EDITOR,
  emitCloseAsked,
  emitLanguageChanged,
  emitPanelChanged,
  emitSettingsChanged,
  emitTemplatePicked,
  FAKE_ICONS,
  type FakeEditor,
  type FakeOptions,
  type FakePick,
  heldAnswers,
  holdAnswers,
  ICON_BATCH,
  installFakeBackend,
  letAnswerGo,
  TEN_LANGUAGES,
} from "./fakeBackend";
import { enterOn, expectFocus, tabTo } from "./keyboard";

// The page of the settings window as it opens, as in settings.e2e.ts.
test.use({ viewport: { width: 1040, height: 660 } });

/** What the key says while it waits for the new one. */
const WAITING = "Press the key…";

/** What is sent with `save_edit`, as far as these tests read it. */
type SentButton = { label: string; tap: unknown; longPress: unknown };
type SentEdit = { revision: number; base: number; draft: { buttons: SentButton[] } };

const menu = (page: Page): Locator => page.getByRole("navigation", { name: "Sections", exact: true });
const tabs = (page: Page): Locator => page.getByRole("tablist", { name: "Pages", exact: true }).getByRole("tab");
const tab = (page: Page, name: string): Locator => page.getByRole("tab", { name, exact: true });

/** The small panel, and the button `label` in it. */
const panel = (page: Page): Locator => page.getByRole("group", { name: "Panel", exact: true });
const onPanel = (page: Page, label: string): Locator => panel(page).getByRole("button", { name: label, exact: true });

/** The rows of the list, and the one of the button `label`. */
const rows = (page: Page): Locator =>
  page.getByRole("list", { name: "Buttons of the page", exact: true }).getByRole("button");
const row = (page: Page, label: string): Locator => rows(page).filter({ hasText: new RegExp(`^\\s*${label}`) });

const search = (page: Page): Locator => page.getByRole("searchbox", { name: "Search for a button or a key", exact: true });
const card = (page: Page, label: string): Locator => page.getByRole("region", { name: label, exact: true });

/** The key in the card of `label`, whether it waits or not. */
const keyOf = (page: Page, label: string): Locator =>
  card(page, label).getByRole("button", { name: /^Press (a new key|the key…)/ });

const save = (page: Page): Locator => page.getByRole("button", { name: "Save", exact: true });

/** What was sent to be saved, in order. */
const saved = async (page: Page): Promise<SentEdit[]> =>
  (await calls(page)).filter(({ cmd }) => cmd === "save_edit").map(({ args }) => args as SentEdit);

/** Opens Plinth settings on the backend of `options`, and goes to the buttons. */
async function openButtons(page: Page, options: FakeOptions = {}): Promise<void> {
  await installFakeBackend(page, options);
  await page.goto("/#settings");
  await menu(page).getByRole("button", { name: "Buttons", exact: true }).click();
  await expect(onPanel(page, "Map")).toBeVisible();
}

/** Chooses `label` in the small panel and presses on its key, which waits. */
async function startCapture(page: Page, label: string): Promise<Locator> {
  await onPanel(page, label).click();
  const key = keyOf(page, label);
  await key.click();
  await expect(key).toHaveText(WAITING);
  return key;
}

for (const { name, options, entries } of [
  // The templates have their section between the panel and the buttons now.
  { name: "between the templates and the applications", options: {}, entries: ["Panel", "Templates", "Buttons", "Applications", "Plugins"] },
  {
    name: "after the templates where the applications are not followed",
    options: { applications: { supported: false } },
    entries: ["Panel", "Templates", "Buttons", "Plugins"],
  },
] satisfies { name: string; options: FakeOptions; entries: string[] }[]) {
  test(`the menu has the buttons ${name}`, async ({ page }) => {
    await openButtons(page, options);
    await expect(menu(page).getByRole("button")).toHaveText(entries);
    const entry = (of: string) => menu(page).getByRole("button", { name: of, exact: true });
    await expect(entry("Buttons")).toHaveAttribute("aria-current", "page");
    await entry("Panel").click();
    await expect(entry("Panel")).toHaveAttribute("aria-current", "page");
    await expect(search(page)).toHaveCount(0);
    await expect(page.getByRole("group", { name: "Where the panel goes" })).toBeVisible();
  });
}

test("each page has its tab, those of a folder with their path, and shows its own buttons", async ({ page }) => {
  await openButtons(page);
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks"]);

  const pages = [
    { name: "Menus", has: ["Map", "Build", "Heal"], lacks: ["Attack", "Wolf"] },
    { name: "Combat", has: ["Attack"], lacks: ["Map", "Wolf"] },
    { name: "Raid › Marks", has: ["Wolf", "Back"], lacks: ["Map", "Attack"] },
  ];
  for (const [index, { name, has, lacks }] of pages.entries()) {
    // The first one is shown without being asked for.
    if (index > 0) await tab(page, name).click();
    for (const other of pages) {
      await expect(tab(page, other.name)).toHaveAttribute("aria-selected", String(other.name === name));
    }
    for (const label of has) {
      await expect(onPanel(page, label)).toBeVisible();
      await expect(row(page, label)).toHaveCount(1);
    }
    for (const label of lacks) {
      await expect(onPanel(page, label)).toHaveCount(0);
      await expect(row(page, label)).toHaveCount(0);
    }
    // The sidebar goes with every page.
    await expect(onPanel(page, "Lock")).toBeVisible();
  }
});

test("a page without a name has its number, and the tabs scroll when they do not fit", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const [first] = template.pages;
  // Fourteen pages, each with a button: the first has its name.
  const numbered = Array.from({ length: 14 }, (_, at) => ({ kind: "page" as const, folder: null, page: `p${at}` }));
  await openButtons(page, {
    editor: {
      template: {
        ...template,
        pages: numbered.map((place, at) => ({ ...first, place, name: at === 0 ? "Menus" : null })),
        folders: [],
        buttons: numbered.map((place, at) => ({ ...template.buttons[0], id: `b${at}`, label: at === 0 ? "Map" : `Key ${at}`, place })),
      },
    },
  });
  await expect(tabs(page)).toHaveText(["Menus", ...Array.from({ length: 13 }, (_, at) => String(at + 2))]);

  const row = page.getByRole("tablist", { name: "Pages", exact: true });
  expect(await row.evaluate((list) => list.scrollWidth > list.clientWidth)).toBe(true);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(1040);
  // A button of the last page brings its tab.
  await search(page).fill("key 13");
  await rows(page).click();
  await expect(tab(page, "14")).toHaveAttribute("aria-selected", "true");
  // But for a part of a pixel.
  await expect(tab(page, "14")).toBeInViewport({ ratio: 0.98 });
});

test("the list says what each button does", async ({ page }) => {
  await openButtons(page);
  await expect(row(page, "Map")).toHaveText(/^Map\s*M$/);
  await expect(row(page, "Build")).toHaveText(/^Build\s*B$/);
  await expect(row(page, "Heal")).toContainText("Shift + 7");
});

test("only a button with more gestures has a dot", async ({ page }) => {
  await openButtons(page);
  await expect(onPanel(page, "Heal")).toHaveAttribute("data-more");
  await expect(panel(page).locator("button[data-more]")).toHaveCount(1);
});

test("a button with only a double tap has its dot too, and the list says it", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const doubleTap = { kind: "keys" as const, keys: ["n"] };
  const buttons = template.buttons.map((button) => (button.id === "build" ? { ...button, doubleTap } : button));
  await openButtons(page, { editor: { template: { ...template, buttons } } });
  await expect(onPanel(page, "Build")).toHaveAttribute("data-more");
  await expect(onPanel(page, "Map")).not.toHaveAttribute("data-more");
  await expect(row(page, "Build")).toContainText("Double tap: N");
});

test("choosing_a_button_presses_nothing", async ({ page }) => {
  await openButtons(page);
  const before = (await calls(page)).length;

  await onPanel(page, "Map").click();
  await expect(onPanel(page, "Map")).toHaveAttribute("aria-pressed", "true");
  await expect(row(page, "Map")).toHaveAttribute("aria-pressed", "true");
  await expect(keyOf(page, "Map")).toHaveText("M");

  // From the list it is the same.
  await row(page, "Build").click();
  await expect(onPanel(page, "Build")).toHaveAttribute("aria-pressed", "true");
  await expect(onPanel(page, "Map")).not.toHaveAttribute("aria-pressed", "true");
  await expect(card(page, "Map")).toHaveCount(0);
  await expect(keyOf(page, "Build")).toHaveText("B");

  // Nor does one that moves the panel or locks it.
  await onPanel(page, "Lock").click();
  await expect(card(page, "Lock")).toBeVisible();
  await tab(page, "Raid › Marks").click();
  await onPanel(page, "Back").click();
  await expect(card(page, "Back")).toBeVisible();
  await expect(tab(page, "Raid › Marks")).toHaveAttribute("aria-selected", "true");

  const sent = (await calls(page)).slice(before).map(({ cmd }) => cmd);
  // Reading and checking the template is all the window may ask for.
  // How the buttons look is asked now too, which only reads.
  expect(sent.filter((cmd) => !["open_editor", "check_edit", "look_edit", "template_images"].includes(cmd))).toEqual([]);
});

test("the_search_finds_by_name_and_by_key", async ({ page }) => {
  await openButtons(page);
  await search(page).fill("wolf");
  await expect(rows(page)).toHaveCount(1);
  await expect(row(page, "Wolf")).toContainText("Shift + 1");

  // By its key, on a page that is not the one shown.
  await search(page).fill("q");
  await expect(rows(page)).toHaveCount(1);
  await expect(row(page, "Attack")).toHaveText(/^Attack\s*Q$/);

  await search(page).fill("Shift + 1");
  await expect(rows(page)).toHaveCount(1);
  await row(page, "Wolf").click();
  await expect(keyOf(page, "Wolf")).toHaveText("Shift + 1");

  await search(page).fill("nothing like this");
  await expect(rows(page)).toHaveCount(0);
});

test("an empty search gives the buttons of the page back", async ({ page }) => {
  await openButtons(page);
  await search(page).fill("attack");
  await expect(row(page, "Attack")).toHaveCount(1);
  await expect(row(page, "Map")).toHaveCount(0);
  await search(page).fill("");
  await expect(row(page, "Map")).toHaveCount(1);
  await expect(row(page, "Attack")).toHaveCount(0);
});

test("a_key_is_changed_by_pressing_it", async ({ page }) => {
  await openButtons(page);
  await expect(save(page)).toBeDisabled();
  const key = await startCapture(page, "Map");
  await page.keyboard.press("h");
  await expect(key).toHaveText("H");
  await expect(row(page, "Map")).toHaveText(/^Map\s*H$/);
  await expect(save(page)).toBeEnabled();

  // Only the one pressed counts: the next one is not taken.
  await page.keyboard.press("j");
  await expect(key).toHaveText("H");

  // A modifier waits for its key.
  await key.click();
  await page.keyboard.down("Control");
  await page.keyboard.down("Shift");
  await expect(key).toHaveText(WAITING);
  await page.keyboard.press("KeyK");
  await expect(key).toHaveText("Ctrl + Shift + K");
  await page.keyboard.up("Shift");
  await page.keyboard.up("Control");
  await expect(key).toHaveText("Ctrl + Shift + K");

  // With the key it had there is nothing to save.
  await key.click();
  await page.keyboard.press("m");
  await expect(key).toHaveText("M");
  await expect(save(page)).toBeDisabled();
  expect(await saved(page)).toEqual([]);
});

for (const { press, shows } of [
  { press: "Escape", shows: "Esc" },
  { press: "Tab", shows: "Tab" },
  { press: "F5", shows: "F5" },
  { press: "Control+KeyR", shows: "Ctrl + R" },
  // These two would press the button that waits.
  { press: "Enter", shows: "Enter" },
  { press: "Space", shows: "Space" },
]) {
  test(`${press} is taken as the new key, and does nothing else`, async ({ page }) => {
    // Kept as they come, before the window sees them, to ask later whether the browser was let act.
    await page.addInitScript(() => {
      const seen: KeyboardEvent[] = [];
      Object.assign(window, { seenKeys: seen });
      window.addEventListener("keydown", (event) => seen.push(event), { capture: true });
    });
    await openButtons(page);
    const key = await startCapture(page, "Map");
    await page.evaluate(() => void Object.assign(window, { sameWindow: true }));
    await page.keyboard.press(press);

    await expect(key).toHaveText(shows);
    await expect(key).toBeFocused();
    const { same, prevented } = await page.evaluate(() => {
      const own = window as unknown as { sameWindow?: boolean; seenKeys: KeyboardEvent[] };
      return { same: own.sameWindow, prevented: own.seenKeys.at(-1)?.defaultPrevented };
    });
    expect(same, "the window was not loaded again").toBe(true);
    expect(prevented, "the browser does nothing with it").toBe(true);
    await expect(onPanel(page, "Map")).toHaveAttribute("aria-pressed", "true");
  });
}

for (const { press, code } of [
  { press: "F5", code: "F5" },
  { press: "Enter", code: "Enter" },
  { press: "Tab", code: "Tab" },
]) {
  test(`${press} held down is taken once, and goes on doing nothing else`, async ({ page }) => {
    await page.addInitScript(() => {
      const seen: KeyboardEvent[] = [];
      Object.assign(window, { seenKeys: seen });
      window.addEventListener("keydown", (event) => seen.push(event), { capture: true });
    });
    await openButtons(page);
    const key = await startCapture(page, "Map");
    // The second and the third come as a key that is still down.
    for (let time = 0; time < 3; time += 1) await page.keyboard.down(press);
    const seen = await page.evaluate(() =>
      (window as unknown as { seenKeys: KeyboardEvent[] }).seenKeys.slice(-3).map((event) => [event.code, event.repeat, event.defaultPrevented]),
    );
    expect(seen).toEqual([
      [code, false, true],
      [code, true, true],
      [code, true, true],
    ]);
    await page.keyboard.up(press);
    await expect(key).toHaveText(press);
    await expect(key).toBeFocused();

    // Let go, it is what it was: Tab goes on to the next thing.
    await page.keyboard.press("Tab");
    await expect(key).not.toBeFocused();
  });
}

test("leaving_the_field_keeps_the_old_key", async ({ page }) => {
  await openButtons(page);
  const key = await startCapture(page, "Map");
  await search(page).click();
  await expect(key).toHaveText("M");
  // What is typed from then on goes where the focus is.
  await page.keyboard.press("h");
  await expect(search(page)).toHaveValue("h");
  await search(page).fill("");

  // Choosing another button leaves it too.
  await startCapture(page, "Map");
  await onPanel(page, "Build").click();
  await expect(keyOf(page, "Build")).toHaveText("B");
  await page.keyboard.press("h");
  await expect(keyOf(page, "Build")).toHaveText("B");
  await expect(row(page, "Map")).toHaveText(/^Map\s*M$/);
  await expect(save(page)).toBeDisabled();
});

test("a window that loses the focus keeps the key there was", async ({ page }) => {
  await openButtons(page);
  const key = await startCapture(page, "Map");
  await page.evaluate(() => void window.dispatchEvent(new Event("blur")));
  await expect(key).toHaveText("M");
  await page.keyboard.press("h");
  await expect(key).toHaveText("M");
  await expect(save(page)).toBeDisabled();
});

test("saving sends the new key and nothing else changed, and there is nothing left to save", async ({ page }) => {
  await openButtons(page);
  const key = await startCapture(page, "Map");
  await page.keyboard.press("h");
  await expect(key).toHaveText("H");
  expect(await saved(page), "nothing is saved before it is asked for").toEqual([]);

  await save(page).click();
  await expect.poll(async () => (await saved(page)).length).toBe(1);
  const [{ draft }] = await saved(page);
  const sent = (label: string) => draft.buttons.find((button) => button.label === label);
  expect(sent("Map")?.tap).toEqual({ kind: "keys", keys: ["h"] });
  expect(sent("Build")?.tap).toEqual({ kind: "keys", keys: ["b"] });
  expect(sent("Heal")?.tap).toEqual({ kind: "keys", keys: ["shift+7"] });
  expect(sent("Heal")?.longPress).toEqual({ kind: "keys", keys: ["shift+8"] });
  // The whole template goes, not only the page shown.
  expect(sent("Wolf")?.tap).toEqual({ kind: "keys", keys: ["shift+1"] });

  await expect(save(page)).toBeDisabled();
  await expect(key).toHaveText("H");
  await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
  expect(await saved(page)).toHaveLength(1);
});

test("a modifier alone is saved as the key it is, the right one too", async ({ page }) => {
  await openButtons(page);
  for (const [index, { press, keys }] of [
    { press: "ShiftLeft", keys: "shift" },
    { press: "ControlRight", keys: "rctrl" },
  ].entries()) {
    const key = await startCapture(page, "Map");
    await page.keyboard.press(press);
    await expect(key).not.toHaveText(WAITING);
    await save(page).click();
    await expect.poll(async () => (await saved(page)).length).toBe(index + 1);
    const sent = (await saved(page))[index].draft.buttons.find(({ label }) => label === "Map");
    expect(sent?.tap).toEqual({ kind: "keys", keys: [keys] });
    await expect(save(page)).toBeDisabled();
  }
});

test("a template that is only to be read is seen and not changed, and it says why", async ({ page }) => {
  await openButtons(page, { editor: { readOnly: true } });
  // The signs of the YAML shortcuts, which are why.
  await expect(page.getByText(/&.*\*/)).toBeVisible();
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks"]);
  await onPanel(page, "Map").click();
  await expect(card(page, "Map")).toBeVisible();
  await expect(row(page, "Map")).toHaveText(/^Map\s*M$/);

  await expect(keyOf(page, "Map")).toHaveText("M");
  await expect(keyOf(page, "Map")).toBeDisabled();
  await keyOf(page, "Map").click({ force: true });
  await page.keyboard.press("h");
  await expect(keyOf(page, "Map")).toHaveText("M");
  await expect(save(page)).toBeDisabled();
});

/** What `save_edit` is sent, with where it goes. */
type SentCopy = SentEdit & { asCopy: boolean };
const sentCopies = async (page: Page): Promise<SentCopy[]> => (await saved(page)) as SentCopy[];
const tapOf = ({ draft }: SentEdit, name: string): unknown => draft.buttons.find(({ label }) => label === name)?.tap;

const status = (page: Page): Locator => page.locator(".editor__foot").getByRole("status");
const alert = (page: Page): Locator => page.locator(".editor").getByRole("alert");
const readAgain = (page: Page): Locator => page.getByRole("button", { name: "Read it again, without my changes", exact: true });
const mineInACopy = (page: Page): Locator => page.getByRole("button", { name: "Save mine in a copy", exact: true });

/** Changes the key of Map to H. */
async function changeMap(page: Page): Promise<void> {
  const key = await startCapture(page, "Map");
  await page.keyboard.press("h");
  await expect(key).toHaveText("H");
}

/** The user's template, with a change that could not be saved: its file is another one now. */
async function refusedForItsFile(page: Page): Promise<void> {
  await openButtons(page, { editor: { changed: true } });
  await changeMap(page);
  await save(page).click();
  await expect(alert(page)).toContainText("changed since you opened it");
  await expect(readAgain(page)).toBeVisible();
  await expect(mineInACopy(page)).toBeVisible();
  // What was changed is still there.
  await expect(keyOf(page, "Map")).toHaveText("H");
  expect((await sentCopies(page)).map(({ asCopy }) => asCopy)).toEqual([false]);
}

test("saving_a_builtin_says_where_it_goes", async ({ page }) => {
  await openButtons(page, { editor: { own: false } });
  await expect(status(page)).toHaveText("It comes with Plinth: your changes go to a copy in My templates.");
  await expect(save(page)).toBeDisabled();

  await changeMap(page);
  await expect(status(page)).toHaveText("Saving makes editor 2 in My templates, and the panel changes to it.");
  await expect(save(page)).toBeEnabled();
  expect(await saved(page), "nothing is saved before it is asked for").toEqual([]);

  await save(page).click();
  await expect(status(page)).toHaveText("Saved in editor 2. The panel has it now.");
  await expect(save(page)).toBeDisabled();
  await expect(keyOf(page, "Map")).toHaveText("H");
  await expect(alert(page)).toHaveCount(0);
  const sent = await sentCopies(page);
  expect(sent).toHaveLength(1);
  expect(tapOf(sent[0], "Map")).toEqual({ kind: "keys", keys: ["h"] });
});

test("one of the user's says nothing of a copy", async ({ page }) => {
  await openButtons(page);
  await expect(status(page)).toHaveText("Everything is saved.");
  await changeMap(page);
  await expect(status(page)).toHaveText("There are unsaved changes.");
  await expect(readAgain(page)).toHaveCount(0);
  await expect(mineInACopy(page)).toHaveCount(0);
  await save(page).click();
  await expect(status(page)).toHaveText("Saved. The panel has it now.");
  expect((await sentCopies(page)).map(({ asCopy }) => asCopy)).toEqual([false]);
});

test("reading_again_drops_the_draft", async ({ page }) => {
  await refusedForItsFile(page);
  const opened = async () => (await calls(page)).filter(({ cmd }) => cmd === "open_editor").length;
  const before = await opened();

  await readAgain(page).click();
  await expect(row(page, "Map")).toHaveText(/^Map\s*M$/);
  await expect(alert(page)).toHaveCount(0);
  await expect(readAgain(page)).toHaveCount(0);
  await expect(mineInACopy(page)).toHaveCount(0);
  await expect(save(page)).toBeDisabled();
  expect(await opened(), "the file is read again").toBeGreaterThan(before);
  expect(await saved(page), "nothing more is saved").toHaveLength(1);

  // From the file as it is now, it is saved where it is.
  await changeMap(page);
  await save(page).click();
  await expect(status(page)).toHaveText("Saved. The panel has it now.");
  expect((await sentCopies(page)).map(({ asCopy }) => asCopy)).toEqual([false, false]);
});

test("what could not be saved goes to a copy when it is asked for", async ({ page }) => {
  await refusedForItsFile(page);

  await mineInACopy(page).click();
  await expect(status(page)).toHaveText(/^Saved in .+\. The panel has it now\.$/);
  await expect(alert(page)).toHaveCount(0);
  await expect(readAgain(page)).toHaveCount(0);
  await expect(keyOf(page, "Map")).toHaveText("H");
  await expect(save(page)).toBeDisabled();
  const sent = await sentCopies(page);
  expect(sent.map(({ asCopy }) => asCopy)).toEqual([false, true]);
  expect(tapOf(sent[1], "Map")).toEqual({ kind: "keys", keys: ["h"] });
});

test("the applications that still have the original are named, with why", async ({ page }) => {
  const reason = { message: "applications.json could not be written: the disk is full", original: null };
  await openButtons(page, { editor: { own: false, still: { applications: ["Notes"], reason } } });
  await changeMap(page);
  await save(page).click();
  await expect(page.locator(".editor")).toContainText(
    `These applications still have the original: Notes. ${reason.message}`,
  );
  // The copy is saved all the same.
  await expect(save(page)).toBeDisabled();
  await expect(keyOf(page, "Map")).toHaveText("H");
});

/** Two templates of the user's: `editor`, on the panel, and `other`, whose first button is another. */
const OTHER_TEMPLATE = {
  ...DEFAULT_EDITOR.template,
  buttons: DEFAULT_EDITOR.template.buttons.map((button) => (button.id === "map" ? { ...button, label: "Chart" } : button)),
};
const TWO: FakeOptions = {
  templates: {
    active: { key: "editor.yaml", label: "editor" },
    user: [
      { key: "editor.yaml", label: "editor" },
      { key: "other.yaml", label: "other", editor: { template: OTHER_TEMPLATE } },
    ],
  },
};

const undoButton = (page: Page): Locator => page.getByRole("button", { name: "Undo", exact: true });
const redoButton = (page: Page): Locator => page.getByRole("button", { name: "Redo", exact: true });
/** The one at the foot, not the one of the question. */
const discardButton = (page: Page): Locator =>
  page.locator(".editor__foot").getByRole("button", { name: "Discard", exact: true });
const foot = (page: Page): Locator => page.locator(".editor__status");
const otherLine = (page: Page): Locator => page.locator(".editor__other");
/** What says that a picture was not put anywhere, or why, once what it was for is not in sight. */
const notPut = (page: Page): Locator => page.locator(".editor__not-put");
const templatePicker = (page: Page): Locator => page.getByRole("combobox", { name: "Template", exact: true });

const question = (page: Page): Locator =>
  page.getByRole("dialog", { name: "There are unsaved changes in `editor`", exact: true });
const answer = (page: Page, name: "Save" | "Discard" | "Stay here"): Locator =>
  question(page).getByRole("button", { name, exact: true });

/** What `cmd` was sent, in order. */
const argsOf = async (page: Page, cmd: string): Promise<unknown[]> =>
  (await calls(page)).filter((call) => call.cmd === cmd).map(({ args }) => args);

/** The commands of `cmds` that were sent, in order. */
const orderOf = async (page: Page, cmds: string[]): Promise<string[]> =>
  (await calls(page)).map(({ cmd }) => cmd).filter((cmd) => cmds.includes(cmd));

const goTo = (page: Page, section: string): Promise<void> =>
  menu(page).getByRole("button", { name: section, exact: true }).click();

test("a change is undone and redone with the buttons, also once it is saved", async ({ page }) => {
  await openButtons(page, TWO);
  await expect(undoButton(page)).toBeDisabled();
  await expect(redoButton(page)).toBeDisabled();
  await expect(discardButton(page)).toHaveCount(0);

  await changeMap(page);
  await expect(redoButton(page)).toBeDisabled();
  await undoButton(page).click();
  await expect(keyOf(page, "Map")).toHaveText("M");
  await expect(row(page, "Map")).toHaveText(/^Map\s*M$/);
  await expect(undoButton(page)).toBeDisabled();
  await expect(save(page)).toBeDisabled();
  await redoButton(page).click();
  await expect(keyOf(page, "Map")).toHaveText("H");
  await expect(redoButton(page)).toBeDisabled();

  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await undoButton(page).click();
  await expect(keyOf(page, "Map")).toHaveText("M");
  await expect(foot(page)).toHaveText("There are unsaved changes.");
  await save(page).click();
  await expect.poll(async () => (await saved(page)).map((one) => tapOf(one, "Map"))).toEqual([
    { kind: "keys", keys: ["h"] },
    { kind: "keys", keys: ["m"] },
  ]);
});

test("undoing shows the button it changes, whatever page is shown", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  await tab(page, "Combat").click();
  await onPanel(page, "Attack").click();
  await expect(card(page, "Attack")).toBeVisible();

  await undoButton(page).click();
  await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
  await expect(keyOf(page, "Map")).toHaveText("M");
});

test("ctrl_z_and_ctrl_y_undo_and_redo", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  const key = keyOf(page, "Map");
  await expect(key).toBeFocused();
  for (const redo of ["Control+KeyY", "Control+Shift+KeyZ"]) {
    await page.keyboard.press("Control+KeyZ");
    await expect(key, "undone").toHaveText("M");
    await page.keyboard.press(redo);
    await expect(key, redo).toHaveText("H");
  }
});

test("in a text field Ctrl+Z is the one of the field", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  await search(page).click();
  await page.keyboard.type("wolf");
  await expect(search(page)).toHaveValue("wolf");
  await page.evaluate(() => {
    const seen: KeyboardEvent[] = [];
    Object.assign(window, { seenKeys: seen });
    window.addEventListener("keydown", (event) => seen.push(event), { capture: true });
  });

  for (const press of ["Control+KeyZ", "Control+KeyY", "Control+Shift+KeyZ"]) {
    await page.keyboard.press(press);
    const prevented = await page.evaluate(
      () => (window as unknown as { seenKeys: KeyboardEvent[] }).seenKeys.at(-1)?.defaultPrevented,
    );
    expect(prevented, `${press} is left to the field`).toBe(false);
    await expect(keyOf(page, "Map"), press).toHaveText("H");
  }

  // The one of the system the test runs on, which is Cmd on a Mac.
  await search(page).fill("");
  await page.keyboard.type("wolf");
  await page.keyboard.press("ControlOrMeta+KeyZ");
  await expect(search(page)).not.toHaveValue("wolf");
  await expect(keyOf(page, "Map")).toHaveText("H");
});

test("while a key is awaited Ctrl+Z and Ctrl+Y are keys", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  const key = await startCapture(page, "Map");
  await page.keyboard.press("Control+KeyZ");
  await expect(key).toHaveText("Ctrl + Z");
  await key.click();
  await expect(key).toHaveText(WAITING);
  await page.keyboard.press("Control+KeyY");
  await expect(key).toHaveText("Ctrl + Y");

  // Once taken, it undoes again.
  await page.keyboard.press("Control+KeyZ");
  await expect(key).toHaveText("Ctrl + Z");
  await page.keyboard.press("Control+KeyZ");
  await expect(key).toHaveText("H");
});

test("discarding goes back to what is saved, and is undone too", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  await startCapture(page, "Build");
  await page.keyboard.press("j");
  await expect(row(page, "Build")).toHaveText(/^Build\s*J$/);

  await discardButton(page).click();
  await expect(row(page, "Map")).toHaveText(/^Map\s*M$/);
  await expect(row(page, "Build")).toHaveText(/^Build\s*B$/);
  await expect(foot(page)).toHaveText("Everything is saved.");
  await expect(save(page)).toBeDisabled();
  await expect(discardButton(page)).toHaveCount(0);

  await undoButton(page).click();
  await expect(row(page, "Map")).toHaveText(/^Map\s*H$/);
  await expect(row(page, "Build")).toHaveText(/^Build\s*J$/);
  await expect(save(page)).toBeEnabled();
  expect(await saved(page)).toEqual([]);
});

/** What `check_edit` says of the key of Map. */
const BAD_KEY = {
  message: "That key is not one Plinth sends.",
  original: null,
  reason: "bad-keys",
  button: "map",
  face: null,
  gesture: "tap" as const,
  step: null,
  place: null,
  folder: null,
};
const marked = (page: Page): Locator =>
  page.getByRole("list", { name: "Buttons of the page", exact: true }).locator("[data-problem]");

test("a_problem_is_said_by_its_button", async ({ page }) => {
  await openButtons(page, { ...TWO, editor: { problem: BAD_KEY } });
  await expect(marked(page)).toHaveCount(0);
  await expect(foot(page)).toHaveText("Everything is saved.");

  // Nothing is pressed: it is said as soon as it is changed.
  await changeMap(page);
  await expect(foot(page)).toHaveText(`Map: ${BAD_KEY.message}`);
  await expect(foot(page)).toHaveAttribute("role", "alert");
  await expect(marked(page)).toHaveCount(1);
  await expect(marked(page)).toContainText("Map");
  await expect(card(page, "Map")).toContainText(BAD_KEY.message);

  // From another button, the foot still says whose it is.
  await onPanel(page, "Build").click();
  await expect(card(page, "Build")).toBeVisible();
  await expect(card(page, "Build")).not.toContainText(BAD_KEY.message);
  await expect(foot(page)).toHaveText(`Map: ${BAD_KEY.message}`);

  await undoButton(page).click();
  await expect(marked(page)).toHaveCount(0);
  await expect(foot(page)).toHaveText("Everything is saved.");
  await expect(foot(page)).toHaveAttribute("role", "status");
  await expect(card(page, "Map")).not.toContainText(BAD_KEY.message);
});

test("a problem of no button is said alone, and marks none", async ({ page }) => {
  const problem = { ...BAD_KEY, message: "The template is too large.", reason: "too-large", button: null, gesture: null };
  await openButtons(page, { ...TWO, editor: { problem } });
  await changeMap(page);
  await expect(foot(page)).toHaveText("The template is too large.");
  await expect(foot(page)).toHaveAttribute("role", "alert");
  await expect(marked(page)).toHaveCount(0);
  await expect(card(page, "Map")).not.toContainText(problem.message);
});

test("a problem of another button than the one changed is said by that one", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const buttons = template.buttons.map((button) => (button.id === "build" ? { ...button, label: "" } : button));
  await openButtons(page, { ...TWO, editor: { template: { ...template, buttons } } });
  await changeMap(page);
  // Without a label it is called by its id.
  await expect(foot(page)).toHaveText("build: The button needs a name.");
  await expect(marked(page)).toHaveCount(1);
  await expect(marked(page)).toContainText("build");
  await expect(card(page, "Map")).not.toContainText("The button needs a name.");
  await onPanel(page, "build").click();
  await expect(card(page, "build")).toContainText("The button needs a name.");
});

test("it_cannot_be_saved_with_a_problem", async ({ page }) => {
  await openButtons(page, { ...TWO, editor: { problem: BAD_KEY } });
  await changeMap(page);
  await expect(foot(page)).toHaveText(`Map: ${BAD_KEY.message}`);
  await expect(save(page)).toBeDisabled();

  // Nor from the question: it can only be discarded.
  await templatePicker(page).selectOption("other.yaml");
  await expect(question(page)).toBeVisible();
  await expect(answer(page, "Save")).toBeDisabled();
  await expect(answer(page, "Stay here")).toBeEnabled();
  await answer(page, "Discard").click();
  await expect(onPanel(page, "Chart")).toBeVisible();
  expect(await saved(page)).toEqual([]);
});

test("another_template_asks_first", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  const picked = () => argsOf(page, "set_template");

  for (const stay of [() => answer(page, "Stay here").click(), () => page.keyboard.press("Escape")]) {
    await templatePicker(page).selectOption("other.yaml");
    await expect(question(page)).toBeVisible();
    await expect(answer(page, "Save")).toBeFocused();
    await stay();
    await expect(question(page)).toHaveCount(0);
    await expect(templatePicker(page)).toHaveValue("editor.yaml");
    await expect(keyOf(page, "Map")).toHaveText("H");
    expect(await picked()).toEqual([]);
  }

  await templatePicker(page).selectOption("other.yaml");
  await answer(page, "Discard").click();
  await expect(onPanel(page, "Chart")).toBeVisible();
  await expect(templatePicker(page)).toHaveValue("other.yaml");
  await expect(question(page)).toHaveCount(0);
  expect(await picked()).toEqual([{ key: "other.yaml" }]);
  expect(await saved(page)).toEqual([]);
  // What was done to the other one is not undone here.
  await expect(undoButton(page)).toBeDisabled();
});

test("another template goes on the panel once the changes are saved", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  await templatePicker(page).selectOption("other.yaml");
  await answer(page, "Save").click();
  await expect(onPanel(page, "Chart")).toBeVisible();
  expect(await orderOf(page, ["save_edit", "set_template"])).toEqual(["save_edit", "set_template"]);
  expect(await argsOf(page, "save_edit")).toMatchObject([{ key: "editor.yaml" }]);
  expect(tapOf((await saved(page))[0], "Map")).toEqual({ kind: "keys", keys: ["h"] });
});

test("another template asks nothing without changes", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  await undoButton(page).click();
  await templatePicker(page).selectOption("other.yaml");
  await expect(onPanel(page, "Chart")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await argsOf(page, "set_template")).toEqual([{ key: "other.yaml" }]);
});

test("the focus stays inside the question", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  await templatePicker(page).selectOption("other.yaml");
  await expect(answer(page, "Save")).toBeFocused();
  for (const press of ["Shift+Tab", "Tab", "Tab", "Tab", "Tab"]) {
    await page.keyboard.press(press);
    await expect(question(page).locator("button:focus"), press).toHaveCount(1);
  }
  // Nor does Ctrl+Z reach what is behind.
  await page.keyboard.press("Control+KeyZ");
  await page.keyboard.press("Escape");
  await expect(question(page)).toHaveCount(0);
  await expect(keyOf(page, "Map")).toHaveText("H");
});

test("closing_asks_first", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  await expect.poll(() => argsOf(page, "editor_unsaved").then((all) => all.at(-1))).toEqual({ unsaved: true });

  await emitCloseAsked(page, { kind: "close" });
  await expect(question(page)).toBeVisible();
  await expect(answer(page, "Save")).toBeFocused();
  await answer(page, "Stay here").click();
  await expect(question(page)).toHaveCount(0);
  await expect(keyOf(page, "Map")).toHaveText("H");
  expect(await argsOf(page, "close_settings")).toEqual([]);

  await emitCloseAsked(page, { kind: "close" });
  await answer(page, "Discard").click();
  await expect.poll(() => argsOf(page, "close_settings")).toEqual([{ then: { kind: "close" } }]);
  expect(await saved(page)).toEqual([]);
});

for (const { name, then } of [
  { name: "closing", then: { kind: "close" } },
  { name: "quitting", then: { kind: "quit" } },
  { name: "picking a template in the tray", then: { kind: "template", key: "other.yaml" } },
] as const) {
  test(`${name} goes on once the changes are saved`, async ({ page }) => {
    await openButtons(page, TWO);
    await changeMap(page);
    await emitCloseAsked(page, then);
    await answer(page, "Save").click();
    await expect.poll(() => argsOf(page, "close_settings")).toEqual([{ then }]);
    expect(await orderOf(page, ["save_edit", "close_settings"])).toEqual(["save_edit", "close_settings"]);
    expect(tapOf((await saved(page))[0], "Map")).toEqual({ kind: "keys", keys: ["h"] });
  });
}

test("closing asks from another section too", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  await goTo(page, "Panel");
  await expect(search(page)).toHaveCount(0);
  await emitCloseAsked(page, { kind: "quit" });
  await expect(question(page)).toBeVisible();
  await answer(page, "Discard").click();
  await expect.poll(() => argsOf(page, "close_settings")).toEqual([{ then: { kind: "quit" } }]);
});

test("what could not be saved does not close the window", async ({ page }) => {
  const refuse = { message: "The disk is full.", original: null };
  await openButtons(page, { ...TWO, editor: { refuse } });
  await changeMap(page);
  await emitCloseAsked(page, { kind: "close" });
  await answer(page, "Save").click();
  await expect(foot(page)).toHaveText(refuse.message);
  await expect(page.locator(".key-field__key")).toHaveText("H");
  expect(await argsOf(page, "close_settings")).toEqual([]);
});

test("the_panel_changing_alone_keeps_the_draft", async ({ page }) => {
  await openButtons(page, TWO);
  await expect(otherLine(page)).toHaveCount(0);
  await changeMap(page);
  await emitTemplatePicked(page, "other.yaml");
  await expect(otherLine(page)).toHaveText("You are changing editor. The panel shows other.");
  await expect(templatePicker(page)).toHaveValue("other.yaml");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(keyOf(page, "Map")).toHaveText("H");
  await expect(undoButton(page)).toBeEnabled();

  // Back on the panel, there is nothing to say.
  await emitTemplatePicked(page, "editor.yaml");
  await expect(otherLine(page)).toHaveCount(0);
  await expect(keyOf(page, "Map")).toHaveText("H");

  await emitTemplatePicked(page, "other.yaml");
  await expect(otherLine(page)).toBeVisible();
  await save(page).click();
  await expect(onPanel(page, "Chart")).toBeVisible();
  await expect(foot(page)).toHaveText("Saved editor. The panel shows it when its turn comes.");
  await expect(otherLine(page)).toHaveCount(0);
  await expect(undoButton(page)).toBeDisabled();
  expect(await argsOf(page, "save_edit")).toMatchObject([{ key: "editor.yaml", asCopy: false }]);
  expect(tapOf((await saved(page))[0], "Map")).toEqual({ kind: "keys", keys: ["h"] });
});

test("one saved while it is not on the panel says if it does not fit there", async ({ page }) => {
  await openButtons(page, TWO);
  await page.evaluate(() => {
    type Internals = { invoke: (cmd: string, args: unknown) => Promise<object> };
    const internals = (window as unknown as { __TAURI_INTERNALS__: Internals }).__TAURI_INTERNALS__;
    const { invoke } = internals;
    internals.invoke = async (cmd, args) => {
      const said = await invoke(cmd, args);
      return cmd === "save_edit" ? { ...said, notShown: { message: "It needs 9 columns.", original: null } } : said;
    };
  });
  await changeMap(page);
  await emitTemplatePicked(page, "other.yaml");
  await expect(otherLine(page)).toBeVisible();
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved editor. The panel cannot show it now: It needs 9 columns.");
  await expect(onPanel(page, "Chart")).toBeVisible();
});

test("without changes the section follows the panel", async ({ page }) => {
  await openButtons(page, TWO);
  await emitTemplatePicked(page, "other.yaml");
  await expect(onPanel(page, "Chart")).toBeVisible();
  await expect(onPanel(page, "Map")).toHaveCount(0);
  await expect(otherLine(page)).toHaveCount(0);

  // Also when the changes are dropped with another one there.
  await emitTemplatePicked(page, "editor.yaml");
  await changeMap(page);
  await emitTemplatePicked(page, "other.yaml");
  await expect(otherLine(page)).toBeVisible();
  await discardButton(page).click();
  await expect(onPanel(page, "Chart")).toBeVisible();
  await expect(otherLine(page)).toHaveCount(0);
});

test("another_section_keeps_the_draft", async ({ page }) => {
  await openButtons(page, TWO);
  await changeMap(page);
  // Another button asks nothing either.
  await onPanel(page, "Build").click();
  await expect(keyOf(page, "Build")).toHaveText("B");

  for (const section of ["Panel", "Applications"]) {
    await goTo(page, section);
    await expect(search(page)).toHaveCount(0);
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await goTo(page, "Buttons");
    await expect(row(page, "Map")).toHaveText(/^Map\s*H$/);
    await expect(card(page, "Build")).toBeVisible();
    await expect(undoButton(page)).toBeEnabled();
  }
  await save(page).click();
  await expect.poll(async () => (await saved(page)).map((one) => tapOf(one, "Map"))).toEqual([{ kind: "keys", keys: ["h"] }]);
});

test("another_language_keeps_the_draft", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const buttons = template.buttons.map((button) => (button.id === "map" ? { ...button, labelLanguage: "en" } : button));
  await openButtons(page, {
    ...TWO,
    language: { offered: TEN_LANGUAGES },
    editor: { template: { ...template, buttons } },
  });
  await changeMap(page);
  await emitLanguageChanged(page, "es");
  const inSpanish = page.getByRole("button", { name: "Guardar", exact: true });
  await expect(inSpanish).toBeEnabled();
  await expect(foot(page)).toHaveText("Hay cambios sin guardar.");
  await expect(page.locator(".editor-list__button").filter({ hasText: /^\s*Map/ })).toHaveText(/^Map\s*H$/);
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await inSpanish.click();
  await expect.poll(async () => (await saved(page)).length).toBe(1);
  const [{ draft }] = await saved(page);
  // The label is still the one of the language it was opened in.
  expect(draft.buttons.find(({ label }) => label === "Map")).toMatchObject({
    labelLanguage: "en",
    tap: { kind: "keys", keys: ["h"] },
  });
});

/** What a Spanish keyboard has written on its keys. */
const SPANISH = { ";": "ñ", "`": "º", "\\": "ç", iso: "<" };
const GROUPS = ["Letters", "Numbers", "Function", "Moving around", "Typing", "Number pad", "Media", "Others"];

const NO_ALTGR = "Plinth does not combine AltGr with another key.";
const NO_KEY = "That key cannot be used.";

const picker = (page: Page): Locator => page.getByRole("dialog", { name: "Choose a key", exact: true });
const keysIn = (page: Page, group: string): Locator =>
  picker(page).getByRole("group", { name: group, exact: true }).getByRole("button");
const keyIn = (page: Page, group: string, name: string): Locator =>
  picker(page).getByRole("group", { name: group, exact: true }).getByRole("button", { name, exact: true });
const searchKey = (page: Page): Locator => picker(page).getByRole("searchbox", { name: "Search for a key", exact: true });
/** The key in the card, also while the list is over it. */
const keyBehind = (page: Page): Locator => page.locator(".key-field__key");
const offer = (page: Page, label: string): Locator => card(page, label).getByRole("button", { name: /^Use Ctrl/ });

/** Chooses `label` in the small panel and opens the list of keys beside its key. */
async function openPicker(page: Page, label: string): Promise<void> {
  await onPanel(page, label).click();
  await card(page, label).getByRole("button", { name: "Choose from the list of keys", exact: true }).click();
  await expect(picker(page)).toBeVisible();
}

/** Which modifiers are pressed in the list. */
async function expectTogether(page: Page, pressed: string[]): Promise<void> {
  await expect(keysIn(page, "Together with")).toHaveText(["Ctrl", "Shift", "Alt", "Win"]);
  for (const name of ["Ctrl", "Shift", "Alt", "Win"]) {
    await expect(keyIn(page, "Together with", name), name).toHaveAttribute(
      "aria-pressed",
      String(pressed.includes(name)),
    );
  }
}

/** Saves, and gives what was sent for the button `label`. */
async function savedTap(page: Page, label: string): Promise<unknown> {
  const before = (await saved(page)).length;
  await save(page).click();
  await expect.poll(async () => (await saved(page)).length).toBe(before + 1);
  return tapOf((await saved(page))[before], label);
}

/** What an event says of its key; the window it has cannot be sent to the page. */
type KeyInit = Omit<KeyboardEventInit, "view">;

/** Events of the keyboard on what has the focus: for the keys Playwright does not have, and for AltGr. */
async function send(page: Page, events: [type: "keydown" | "keyup", init: KeyInit][]): Promise<void> {
  await page.evaluate((all) => {
    for (const [type, init] of all) {
      document.activeElement?.dispatchEvent(new KeyboardEvent(type, { bubbles: true, cancelable: true, ...init }));
    }
  }, events);
}

/** A key that Playwright does not have, down and up. */
const pressCode = (page: Page, code: string, init: KeyInit = {}): Promise<void> =>
  send(page, [
    ["keydown", { code, ...init }],
    ["keyup", { code, ...init }],
  ]);

// Windows sends AltGr as the left Ctrl and then the right Alt.
const HELD: KeyInit = { ctrlKey: true, altKey: true, modifierAltGraph: true };
const ALTGR_DOWN: [type: "keydown" | "keyup", init: KeyInit][] = [
  ["keydown", { code: "ControlLeft", key: "Control", ctrlKey: true }],
  ["keydown", { code: "AltRight", key: "AltGraph", ...HELD }],
];
const ALTGR_UP: [type: "keydown" | "keyup", init: KeyInit][] = [
  ["keyup", { code: "ControlLeft", key: "Control", altKey: true }],
  ["keyup", { code: "AltRight", key: "AltGraph" }],
];

/** AltGr with the key `code`, which types `key`, and with what `more` says. */
const altGrWith = (page: Page, code: string, key: string, more: KeyInit = {}): Promise<void> =>
  send(page, [
    ...ALTGR_DOWN,
    ["keydown", { code, key, ...HELD, ...more }],
    ["keyup", { code, key, ...HELD, ...more }],
    ...ALTGR_UP,
  ]);

test("with the keyboard the focus is not lost when a button of the foot has nothing more to do", async ({ page }) => {
  await openButtons(page);
  await changeMap(page);
  await save(page).focus();
  await page.keyboard.press("Enter");
  await expect(save(page)).toBeDisabled();
  await expect(undoButton(page), "saved, it can still be undone").toBeFocused();

  await page.keyboard.press("Enter");
  await expect(undoButton(page)).toBeDisabled();
  await expect(redoButton(page)).toBeFocused();
});

test("the list of keys gives the focus back to what opened it", async ({ page }) => {
  await openButtons(page);
  const opens = card(page, "Map").getByRole("button", { name: "Choose from the list of keys", exact: true });
  await openPicker(page, "Map");
  await keyIn(page, "Function", "F13").click();
  await expect(opens).toBeFocused();
  await opens.click();
  await page.keyboard.press("Escape");
  await expect(picker(page)).toHaveCount(0);
  await expect(opens).toBeFocused();
});

for (const { name, z, y } of [
  { name: "Russian, which writes no Latin letters", z: { key: "я", code: "KeyZ" }, y: { key: "н", code: "KeyY" } },
  { name: "German, with the Z in the place of the Y", z: { key: "z", code: "KeyY" }, y: { key: "y", code: "KeyZ" } },
]) {
  test(`Ctrl+Z and Ctrl+Y undo and redo on a keyboard in ${name}`, async ({ page }) => {
    await openButtons(page);
    await changeMap(page);
    await expect(keyOf(page, "Map")).toHaveText("H");
    await send(page, [["keydown", { ...z, ctrlKey: true }]]);
    await expect(keyOf(page, "Map")).toHaveText("M");
    await send(page, [["keydown", { ...y, ctrlKey: true }]]);
    await expect(keyOf(page, "Map")).toHaveText("H");
  });
}

test("the list has every key, by groups", async ({ page }) => {
  await openButtons(page);
  await openPicker(page, "Map");
  let total = 0;
  for (const group of GROUPS) total += await keysIn(page, group).count();
  expect(total).toBe(allKeys.length);

  await expect(keysIn(page, "Letters")).toHaveCount(26);
  await expect(keysIn(page, "Numbers")).toHaveCount(10);
  await expect(keysIn(page, "Function")).toHaveText(Array.from({ length: 24 }, (_, n) => `F${n + 1}`));
  await expect(keysIn(page, "Media")).toHaveCount(7);
  for (const [group, name] of [
    ["Letters", "M"],
    ["Moving around", "Page Up"],
    ["Moving around", "↑"],
    ["Typing", "<"],
    ["Number pad", "Num 1"],
    ["Media", "Play or pause"],
    ["Others", "Right Alt"],
  ]) {
    await expect(keyIn(page, group, name), name).toHaveCount(1);
  }
});

for (const { group, name, key } of [
  { group: "Function", name: "F13", key: "f13" },
  { group: "Function", name: "F24", key: "f24" },
  { group: "Media", name: "Volume up", key: "volumeup" },
  { group: "Others", name: "Print Screen", key: "printscreen" },
  { group: "Typing", name: "<", key: "iso" },
]) {
  test(`${name} is put from the list`, async ({ page }) => {
    await openButtons(page);
    await openPicker(page, "Map");
    await keyIn(page, group, name).click();
    await expect(picker(page)).toHaveCount(0);
    await expect(keyOf(page, "Map")).toHaveText(name);
    expect(await savedTap(page, "Map")).toEqual({ kind: "keys", keys: [key] });
  });
}

test("the modifiers of the list start as those of the key, and change it at once", async ({ page }) => {
  await openButtons(page);
  await openPicker(page, "Heal");
  await expectTogether(page, ["Shift"]);

  await keyIn(page, "Together with", "Win").click();
  await keyIn(page, "Together with", "Ctrl").click();
  await expectTogether(page, ["Ctrl", "Shift", "Win"]);
  await expect(keyBehind(page), "in their order, not in the one they were pressed").toHaveText("Ctrl + Shift + Win + 7");

  await keyIn(page, "Together with", "Shift").click();
  await keyIn(page, "Together with", "Win").click();
  await expectTogether(page, ["Ctrl"]);
  await expect(keyBehind(page)).toHaveText("Ctrl + 7");
  await expect(picker(page)).toBeVisible();

  await keyIn(page, "Function", "F13").click();
  await expect(picker(page)).toHaveCount(0);
  await expect(keyOf(page, "Heal")).toHaveText("Ctrl + F13");
  expect(await savedTap(page, "Heal")).toEqual({ kind: "keys", keys: ["ctrl+f13"] });

  // The list of another button has its own.
  await openPicker(page, "Map");
  await expectTogether(page, []);
});

test("with the list of keys open Ctrl+Z does not change the key behind it", async ({ page }) => {
  await openButtons(page);
  await openPicker(page, "Heal");
  await keyIn(page, "Together with", "Win").click();
  await expect(keyBehind(page)).toHaveText("Shift + Win + 7");
  await page.keyboard.press("Control+z");
  await expect(keyBehind(page)).toHaveText("Shift + Win + 7");
  await expectTogether(page, ["Shift", "Win"]);

  await page.keyboard.press("Escape");
  await expect(picker(page)).toHaveCount(0);
  await page.keyboard.press("Control+z");
  await expect(keyOf(page, "Heal")).toHaveText("Shift + 7");
});

test("a modifier picked as the key is not held with itself", async ({ page }) => {
  await openButtons(page);
  await openPicker(page, "Heal");
  await keyIn(page, "Others", "Shift").click();
  await expect(keyOf(page, "Heal")).toHaveText("Shift");
  expect(await savedTap(page, "Heal")).toEqual({ kind: "keys", keys: ["shift"] });
});

test("a key is searched by the name shown and by the one of the format", async ({ page }) => {
  await openButtons(page, { keyLabels: SPANISH });
  await openPicker(page, "Map");
  const found = async (written: string, group: string, names: string[]) => {
    await searchKey(page).fill(written);
    await expect(keysIn(page, group), written).toHaveText(names);
    for (const other of GROUPS.filter((one) => one !== group)) {
      await expect(picker(page).getByRole("group", { name: other, exact: true }), `${written}: ${other}`).toHaveCount(0);
    }
  };
  await found("volumeup", "Media", ["Volume up"]);
  await found("Volume up", "Media", ["Volume up"]);
  await found("f13", "Function", ["F13"]);
  await found("ñ", "Typing", ["Ñ"]);
  await found(";", "Typing", ["Ñ"]);

  await searchKey(page).fill("nothing like this");
  await expect(picker(page).getByText("No key matches.", { exact: true })).toBeVisible();
  for (const group of GROUPS) {
    await expect(picker(page).getByRole("group", { name: group, exact: true }), group).toHaveCount(0);
  }

  await searchKey(page).fill("");
  await expect(picker(page).getByText("No key matches.", { exact: true })).toHaveCount(0);
  await expect(keysIn(page, "Letters")).toHaveCount(26);

  // The one found is put as any other.
  await searchKey(page).fill("volumeup");
  await keyIn(page, "Media", "Volume up").click();
  await expect(keyOf(page, "Map")).toHaveText("Volume up");
});

for (const { how, close } of [
  { how: "Close", close: (page: Page) => picker(page).getByRole("button", { name: "Close", exact: true }).click() },
  { how: "Esc", close: (page: Page) => page.keyboard.press("Escape") },
]) {
  test(`${how} leaves the list and the key there was`, async ({ page }) => {
    await openButtons(page);
    await openPicker(page, "Map");
    await close(page);
    await expect(picker(page)).toHaveCount(0);
    await expect(keyOf(page, "Map")).toHaveText("M");
    await expect(save(page)).toBeDisabled();
  });
}

test("the keys are read as the keyboard has them, and saved by their place", async ({ page }) => {
  await openButtons(page, { keyLabels: SPANISH });
  for (const { code, shows, key } of [
    { code: "Semicolon", shows: "Ñ", key: ";" },
    { code: "Backquote", shows: "º", key: "`" },
    { code: "Backslash", shows: "Ç", key: "\\" },
    { code: "IntlBackslash", shows: "<", key: "iso" },
  ]) {
    const field = await startCapture(page, "Map");
    await pressCode(page, code);
    await expect(field, code).toHaveText(shows);
    await expect(row(page, "Map"), code).toHaveText(new RegExp(`^Map\\s*${shows}$`));
    expect(await savedTap(page, "Map"), code).toEqual({ kind: "keys", keys: [key] });
  }

  await openPicker(page, "Map");
  await expect(keyIn(page, "Typing", "Ñ")).toHaveCount(1);
  await expect(keyIn(page, "Typing", ";")).toHaveCount(0);
});

test("without the names of a keyboard the keys have the sign of the format", async ({ page }) => {
  await openButtons(page);
  for (const { code, shows } of [
    { code: "Semicolon", shows: ";" },
    { code: "IntlBackslash", shows: "<" },
  ]) {
    const field = await startCapture(page, "Map");
    await pressCode(page, code);
    await expect(field, code).toHaveText(shows);
  }
});

test("another layout changes how a key is read and not which one it is", async ({ page }) => {
  // A French keyboard has the A where the format has the Q.
  await openButtons(page, { keyLabels: { q: "a", a: "q" } });
  await search(page).fill("attack");
  await expect(row(page, "Attack")).toHaveText(/^Attack\s*A$/);
  await search(page).fill("");

  const field = await startCapture(page, "Map");
  await pressCode(page, "KeyA", { key: "q" });
  await expect(field).toHaveText("Q");
  expect(await savedTap(page, "Map")).toEqual({ kind: "keys", keys: ["a"] });
  expect(tapOf((await saved(page))[0], "Attack"), "the one nobody touched").toEqual({ kind: "keys", keys: ["q"] });
});

test("the names of the keys are asked for again when the window gets the focus back", async ({ page }) => {
  await openButtons(page, { keyLabels: SPANISH });
  const asked = async () => (await argsOf(page, "key_labels")).length;
  await expect.poll(asked).toBeGreaterThan(0);
  const before = await asked();
  await page.evaluate(() => {
    window.dispatchEvent(new Event("blur"));
    window.dispatchEvent(new Event("focus"));
  });
  await expect.poll(asked).toBeGreaterThan(before);
});

test("AltGr with a key is not combined, and Ctrl + Alt is offered", async ({ page }) => {
  await openButtons(page);
  const field = await startCapture(page, "Map");
  await altGrWith(page, "KeyE", "€");
  await expect(card(page, "Map").getByText(`${NO_ALTGR} Ctrl + Alt + E types “€” too.`, { exact: true })).toBeVisible();
  await expect(field, "the key there was").toHaveText("M");
  await expect(save(page)).toBeDisabled();
  await expect(offer(page, "Map")).toHaveText("Use Ctrl + Alt + E");

  await offer(page, "Map").click();
  await expect(field).toHaveText("Ctrl + Alt + E");
  await expect(card(page, "Map").getByText(`${NO_ALTGR} Ctrl + Alt + E types “€” too.`, { exact: true })).toHaveCount(0);
  await expect(offer(page, "Map")).toHaveCount(0);
  expect(await savedTap(page, "Map")).toEqual({ kind: "keys", keys: ["ctrl+alt+e"] });
});

test("what is offered for AltGr is read as the keyboard has it", async ({ page }) => {
  await openButtons(page, { keyLabels: SPANISH });
  await startCapture(page, "Map");
  await altGrWith(page, "Semicolon", "ñ");
  await expect(offer(page, "Map")).toHaveText("Use Ctrl + Alt + Ñ");
  await offer(page, "Map").click();
  expect(await savedTap(page, "Map")).toEqual({ kind: "keys", keys: ["ctrl+alt+;"] });
});

test("what AltGr and a key type is said, with the keys that type it too", async ({ page }) => {
  await openButtons(page);
  const field = await startCapture(page, "Map");
  // It is there before it says anything, or it would not be read aloud.
  const said = card(page, "Map").locator(".key-field [role=status]");
  await expect(said).toHaveCount(1);
  await expect(said).toBeEmpty();
  await altGrWith(page, "KeyN", "ñ");
  await expect(said).toHaveText(`${NO_ALTGR} Ctrl + Alt + N types “ñ” too.`);
  await expect(offer(page, "Map")).toHaveText("Use Ctrl + Alt + N");

  // The capital one needs the shift too.
  await field.click();
  await altGrWith(page, "KeyN", "Ñ", { shiftKey: true });
  await expect(said).toHaveText(`${NO_ALTGR} Ctrl + Shift + Alt + N types “Ñ” too.`);
  await offer(page, "Map").click();
  await expect(field).toHaveText("Ctrl + Shift + Alt + N");

  // A dead key types nothing by itself.
  await field.click();
  await expect(said).toBeEmpty();
  await altGrWith(page, "Quote", "Dead");
  await expect(said).toHaveText(NO_ALTGR);
});

test("a button that shows something says what {value} is in its name", async ({ page }) => {
  const hint = "Where it says {value} goes what the button shows.";
  await openButtons(page, withButton("build", { label: "{value} %", shows: true, tap: null }));
  await onPanel(page, "{value} %").click();
  await expect(line(page, "{value} %", hint)).toBeVisible();
  await expect(nameField(page, "{value} %")).toHaveAccessibleDescription(hint);
  await nameField(page, "{value} %").fill("CPU");
  await expect(line(page, "CPU", hint)).toHaveCount(0);
  // In one that shows nothing it is a text like any other.
  await onPanel(page, "Map").click();
  await nameField(page, "Map").fill("{value}");
  await expect(line(page, "{value}", hint)).toHaveCount(0);
});

test("what scrolls has the dark bars of a dark window", async ({ page }) => {
  await openButtons(page, withSteps([tapOne("i")]));
  await onPanel(page, "Map").click();
  const schemeOf = (one: Locator) => one.evaluate((element) => getComputedStyle(element).colorScheme);
  for (const list of [".editor__tabs", ".editor-list", ".step-list", ".editor__main >> nth=0"]) {
    expect(await schemeOf(page.locator(list)), list).toBe("dark");
  }
  await macroRow(page, "Map", 1).getByRole("button", { name: "Choose from the list of keys", exact: true }).click();
  expect(await schemeOf(page.locator(".key-picker__groups"))).toBe("dark");
});

test("another key can be pressed instead of what is offered for AltGr", async ({ page }) => {
  await openButtons(page);
  const field = await startCapture(page, "Map");
  await altGrWith(page, "KeyE", "€");
  await expect(offer(page, "Map")).toBeVisible();
  await field.click();
  await expect(field).toHaveText(WAITING);
  await page.keyboard.press("h");
  await expect(field).toHaveText("H");
  await expect(offer(page, "Map")).toHaveCount(0);
});

test("AltGr alone is the right Alt", async ({ page }) => {
  await openButtons(page);
  const field = await startCapture(page, "Map");
  await send(page, ALTGR_DOWN);
  await expect(field, "it waits for a key").toHaveText(WAITING);
  await send(page, ALTGR_UP);
  await expect(field).toHaveText("Right Alt");
  await expect(card(page, "Map").getByText(NO_ALTGR, { exact: true })).toHaveCount(0);
  expect(await savedTap(page, "Map")).toEqual({ kind: "keys", keys: ["ralt"] });
});

test("Ctrl and Alt pressed by hand are taken with their key", async ({ page }) => {
  await openButtons(page);
  const field = await startCapture(page, "Map");
  await page.keyboard.press("ControlLeft+AltLeft+KeyE");
  await expect(field).toHaveText("Ctrl + Alt + E");
  await expect(offer(page, "Map")).toHaveCount(0);
});

test("a key that cannot be used says so and changes nothing", async ({ page }) => {
  await openButtons(page);
  const field = await startCapture(page, "Map");
  await pressCode(page, "BrowserBack", { key: "BrowserBack" });
  await expect(card(page, "Map").getByText(NO_KEY, { exact: true })).toBeVisible();
  await expect(field).toHaveText("M");
  await expect(row(page, "Map")).toHaveText(/^Map\s*M$/);
  await expect(offer(page, "Map")).toHaveCount(0);
  await expect(save(page)).toBeDisabled();

  // One that can be used takes the note away.
  await field.click();
  await page.keyboard.press("h");
  await expect(field).toHaveText("H");
  await expect(card(page, "Map").getByText(NO_KEY, { exact: true })).toHaveCount(0);
});

type GestureName = "Tap" | "Long press" | "Double tap";
type Sent = Pick<EditButton, "tap" | "longPress" | "doubleTap" | "faces">;

/** The launchers of these tests: one of the user's, and one of Plinth, the first, that is not here. */
const LAUNCHERS: Editor["launchers"] = [
  { name: "steam", shown: false },
  { name: "discord", shown: true },
  { name: "notes", shown: true },
];

/** The backend with `its` in the button `id` of the template. */
function withButton(id: string, its: Partial<EditButton>): FakeOptions {
  const { template } = DEFAULT_EDITOR;
  const buttons = template.buttons.map((button) => (button.id === id ? { ...button, ...its } : button));
  return { editor: { template: { ...template, buttons }, launchers: LAUNCHERS } };
}

/** The tabs of the card: they were only the gestures, and were called so; now the look of the button is one more. */
const gestureTabs = (page: Page, label: string): Locator =>
  card(page, label).getByRole("tablist", { name: "Parts of the button", exact: true }).getByRole("tab");
const gestureTab = (page: Page, label: string, gesture: GestureName): Locator =>
  card(page, label).getByRole("tab", { name: new RegExp(`^${gesture}`) });
const whatItDoes = (page: Page, label: string): Locator =>
  card(page, label).getByRole("tabpanel").getByRole("group", { name: "What it does", exact: true });
const kindOf = (page: Page, label: string, name: string): Locator =>
  whatItDoes(page, label).getByRole("button", { name, exact: true });
const howPressed = (page: Page, label: string): Locator =>
  card(page, label).getByRole("group", { name: "How it is pressed", exact: true });
const mode = (page: Page, label: string, name: string): Locator =>
  howPressed(page, label).getByRole("button", { name, exact: true });
const everyMs = (page: Page, label: string): Locator =>
  card(page, label).getByRole("spinbutton", { name: "Every how many milliseconds", exact: true });
const choice = (page: Page, label: string, name: "Application" | "Where to" | "Action"): Locator =>
  card(page, label).getByRole("combobox", { name, exact: true });
const line = (page: Page, label: string, text: string): Locator =>
  card(page, label).getByText(text, { exact: true });

/** Checks which of the toggle buttons of `group` is pressed, and that only that one is. */
async function expectPressed(group: Locator, name: string | null): Promise<void> {
  await expect(group.locator('[aria-pressed="true"]')).toHaveText(name === null ? [] : [name]);
}

/** Checks that `button` cannot be used, and that pressing on it leaves it as it was. */
async function expectOff(button: Locator): Promise<void> {
  await expect(button).toHaveAttribute("aria-disabled", "true");
  await button.click({ force: true });
  await expect(button).toHaveAttribute("aria-pressed", "false");
}

const goToGesture = async (page: Page, label: string, gesture: GestureName): Promise<void> => {
  // One that cannot be used is chosen too, to read why.
  await gestureTab(page, label, gesture).click({ force: true });
  await expect(gestureTab(page, label, gesture)).toHaveAttribute("aria-selected", "true");
};

/** Saves, and gives what was sent for the button `label`. */
async function savedButton(page: Page, label: string): Promise<Sent> {
  const before = (await saved(page)).length;
  await save(page).click();
  await expect.poll(async () => (await saved(page)).length).toBe(before + 1);
  const { draft } = (await saved(page))[before] as unknown as { draft: { buttons: EditButton[] } };
  const sent = draft.buttons.find((button) => button.label === label);
  if (sent === undefined) throw new Error(`${label} was not sent`);
  return sent;
}

const ONCE = "It is pressed and let go.";
const REPEATS = "It repeats until you lift the finger.";
const HOLDS = "The key stays down until you tap again.";
const LOOPS = "It repeats by itself until you tap again.";

const REASONS = {
  tapFirst: "First choose what the tap does.",
  onlyTap: "This button only takes a tap.",
  inTheTap: "That can only go in the tap.",
  noGestures: "That does not go with a long press or a double tap.",
  showsPanel: "A button that shows something cannot do that with its tap.",
  showsRuns: "A button that shows something cannot leave a key held or repeating with its tap.",
  repeatAlone: "“While you touch” does not go with a long press or a double tap.",
  oneRuns: "Another gesture of this button already holds or repeats a key.",
};

test("the time written for a key is undone at once", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await mode(page, "Map", "While you touch").click();
  await everyMs(page, "Map").fill("");
  await everyMs(page, "Map").pressSequentially("250");
  await expect(everyMs(page, "Map")).toHaveValue("250");
  await undoButton(page).click();
  await expect(everyMs(page, "Map")).toHaveValue("500");
  await expectPressed(howPressed(page, "Map"), "While you touch");
});

test("each_gesture_gets_its_action", async ({ page }) => {
  await openButtons(page, withButton("build", {}));
  await onPanel(page, "Build").click();
  await expect(gestureTabs(page, "Build")).toHaveText([/^Tap\s*B$/, /^Long press\s*Nothing$/, /^Double tap\s*Nothing$/, /^Look/]);
  await expect(gestureTab(page, "Build", "Tap")).toHaveAttribute("aria-selected", "true");
  await expectPressed(whatItDoes(page, "Build"), "Key");
  await expect(whatItDoes(page, "Build").getByRole("button"), "the tap always does something").toHaveText([
    "Key",
    "Macro",
    "Open an app",
    "Go to…",
    "From Plinth",
  ]);

  await goToGesture(page, "Build", "Long press");
  await expect(gestureTab(page, "Build", "Tap")).toHaveAttribute("aria-selected", "false");
  await expect(whatItDoes(page, "Build").getByRole("button")).toHaveText([
    "Nothing",
    "Key",
    "Macro",
    "Open an app",
    "Go to…",
    "From Plinth",
  ]);
  await expectPressed(whatItDoes(page, "Build"), "Nothing");
  await kindOf(page, "Build", "Key").click();
  await expect(keyOf(page, "Build")).toHaveText("Press to choose");
  await expect(save(page), "there is no key yet").toBeDisabled();
  await keyOf(page, "Build").click();
  await page.keyboard.press("n");
  await expect(gestureTab(page, "Build", "Long press")).toHaveText(/^Long press\s*N$/);
  await expect(line(page, "Build", "It goes off when the finger is held for 400 ms.")).toBeVisible();

  await goToGesture(page, "Build", "Double tap");
  await expectPressed(whatItDoes(page, "Build"), "Nothing");
  await expect(card(page, "Build").getByText("With a double tap", { exact: false })).toHaveCount(0);
  await kindOf(page, "Build", "Open an app").click();
  await choice(page, "Build", "Application").selectOption({ label: "notes" });
  await expect(gestureTab(page, "Build", "Double tap")).toHaveText(/^Double tap\s*Open notes$/);
  await expect(
    line(page, "Build", "With a double tap, the tap of this button waits 300 ms to see whether the second one comes."),
  ).toBeVisible();

  // The list says the three.
  await expect(row(page, "Build")).toContainText("Long press: N");
  await expect(row(page, "Build")).toContainText("Double tap: Open notes");
  expect(await savedButton(page, "Build")).toMatchObject({
    tap: { kind: "keys", keys: ["b"] },
    longPress: { kind: "keys", keys: ["n"] },
    doubleTap: { kind: "app", action: "app.launch:notes" },
  });
});

test("the times of the gestures are those of the template", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const buttons = template.buttons.map((button) =>
    button.id === "heal" ? { ...button, doubleTap: { kind: "keys" as const, keys: ["n"] } } : button,
  );
  await openButtons(page, { editor: { template: { ...template, buttons, longPressMs: 700, doubleTapMs: 250 } } });
  await onPanel(page, "Heal").click();
  await goToGesture(page, "Heal", "Long press");
  await expect(line(page, "Heal", "It goes off when the finger is held for 700 ms.")).toBeVisible();
  await goToGesture(page, "Heal", "Double tap");
  await expect(card(page, "Heal").getByText(/ waits 250 ms /)).toBeVisible();
});

test("a gesture is taken away with Nothing", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Heal").click();
  await goToGesture(page, "Heal", "Long press");
  await expect(keyOf(page, "Heal")).toHaveText("Shift + 8");
  await kindOf(page, "Heal", "Nothing").click();
  await expect(gestureTab(page, "Heal", "Long press")).toHaveText(/^Long press\s*Nothing$/);
  await expect(keyOf(page, "Heal")).toHaveCount(0);
  expect(await savedButton(page, "Heal")).toMatchObject({ tap: { kind: "keys", keys: ["shift+7"] }, longPress: null });
});

test("a key is pressed in four ways, and keeps being the same key", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  const modes = howPressed(page, "Map");
  const tapSent = async (): Promise<EditAction | null> => (await savedButton(page, "Map")).tap;
  await expect(modes.getByRole("button")).toHaveText(["Once", "While you touch", "Until another tap", "On a loop"]);
  await expectPressed(modes, "Once");
  await expect(line(page, "Map", ONCE)).toBeVisible();
  await expect(everyMs(page, "Map")).toHaveCount(0);

  await mode(page, "Map", "While you touch").click();
  await expectPressed(modes, "While you touch");
  await expect(line(page, "Map", REPEATS)).toBeVisible();
  await expect(line(page, "Map", ONCE), "only the one chosen is explained").toHaveCount(0);
  await expect(everyMs(page, "Map")).toHaveValue("500");
  await expect(everyMs(page, "Map")).toHaveAttribute("min", "10");
  await expect(keyOf(page, "Map")).toHaveText("M");
  expect(await tapSent()).toEqual({ kind: "repeat", keys: ["m"], everyMs: 500 });

  // The number goes with it to the other one that has it.
  await everyMs(page, "Map").fill("120");
  await everyMs(page, "Map").press("Tab");
  await mode(page, "Map", "On a loop").click();
  await expectPressed(modes, "On a loop");
  await expect(line(page, "Map", LOOPS)).toBeVisible();
  await expect(everyMs(page, "Map")).toHaveValue("120");
  const looped = (key: string, every: number) => ({
    kind: "loop",
    steps: [{ kind: "keys", keys: [key], holdMs: null }],
    asKeys: true,
    everyMs: every,
  });
  expect(await tapSent()).toEqual(looped("m", 120));

  // Another key is pressed in the same way.
  await startCapture(page, "Map");
  await page.keyboard.press("k");
  await expect(keyOf(page, "Map")).toHaveText("K");
  await expectPressed(modes, "On a loop");
  expect(await tapSent()).toEqual(looped("k", 120));

  await mode(page, "Map", "Until another tap").click();
  await expect(line(page, "Map", HOLDS)).toBeVisible();
  await expect(everyMs(page, "Map")).toHaveCount(0);
  expect(await tapSent()).toEqual({ kind: "hold", key: "k" });

  await mode(page, "Map", "Once").click();
  await expect(line(page, "Map", ONCE)).toBeVisible();
  expect(await tapSent()).toEqual({ kind: "keys", keys: ["k"] });
});

test("a time that cannot be is not put", async ({ page }) => {
  await openButtons(page, withButton("map", { tap: { kind: "repeat", keys: ["m"], everyMs: 120 } }));
  await onPanel(page, "Map").click();
  const field = everyMs(page, "Map");
  await expect(field).toHaveValue("120");
  for (const wrong of ["9", "0", ""]) {
    await field.fill(wrong);
    await field.press("Tab");
    await expect(field, `after "${wrong}"`).toHaveValue("120");
    await expect(save(page), `after "${wrong}"`).toBeDisabled();
  }
  // The least there can be.
  await field.fill("10");
  await field.press("Tab");
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "repeat", keys: ["m"], everyMs: 10 });
});

test("an application is chosen among those Plinth knows", async ({ page }) => {
  const ours = {
    browser: "Browser",
    explorer: "File Explorer",
    calculator: "Calculator",
    discord: "Discord",
    spotify: "Spotify",
    steam: "Steam",
    battlenet: "Battle.net",
    slack: "Slack",
    telegram: "Telegram",
    whatsapp: "WhatsApp",
    onepassword: "1Password",
    razer: "Razer Synapse",
    gemini: "Gemini",
  };
  const away = ["browser", "steam", "my_tool"];
  // Backwards, to see that the order is the one given.
  const names = ["my_tool", "notes", ...Object.keys(ours)].reverse();
  const launchers = names.map((name) => ({ name, shown: !away.includes(name) }));
  await openButtons(page, { editor: { launchers } });
  await onPanel(page, "Map").click();
  await kindOf(page, "Map", "Open an app").click();
  await expect(choice(page, "Map", "Application").locator("option")).toHaveText(
    launchers.map(({ name, shown }) => {
      const called = (ours as Record<string, string>)[name] ?? name;
      return shown ? called : `${called} (not available)`;
    }),
  );
});

test("the first application that is here is put, and any can be chosen", async ({ page }) => {
  await openButtons(page, withButton("map", {}));
  await onPanel(page, "Map").click();
  await kindOf(page, "Map", "Open an app").click();
  const application = choice(page, "Map", "Application");
  await expect(application.locator("option:checked")).toHaveText("Discord");
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "app", action: "app.launch:discord" });
  await application.selectOption({ label: "Steam (not available)" });
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "app", action: "app.launch:steam" });
});

test("a button of an application that is not here is in the list, and says why the panel does not show it", async ({
  page,
}) => {
  await openButtons(
    page,
    withButton("build", {
      tap: { kind: "app", action: "app.launch:steam" },
      onPanel: { kind: "noLauncher", name: "steam" },
    }),
  );
  await expect(row(page, "Build")).toHaveAttribute("data-absent");
  await expect(row(page, "Build")).toContainText("The panel does not show it: steam is not on this computer, or is hidden.");
  await expect(row(page, "Map")).not.toHaveAttribute("data-absent");
  await expect(row(page, "Map")).not.toContainText("The panel does not show it");
  await row(page, "Build").click();
  await expect(card(page, "Build").getByText("The panel does not show it: steam is not on this computer, or is hidden.")).toBeVisible();
  await expect(choice(page, "Build", "Application").locator("option:checked")).toHaveText("Steam (not available)");
  await row(page, "Map").click();
  await expect(card(page, "Map").getByText(/The panel does not show it/)).toHaveCount(0);
});

test("a button that led nowhere is not said to once its tap does something else", async ({ page }) => {
  const why = "The panel does not show it: where it goes is not on the panel either.";
  await openButtons(page, withButton("open_raid", { onPanel: { kind: "leadsNowhere" } }));
  await expect(row(page, "Raid")).toContainText(why);
  await row(page, "Raid").click();
  await expect(card(page, "Raid")).toContainText(why);
  await choice(page, "Raid", "Where to").selectOption({ label: "Back" });
  await expect(row(page, "Raid")).not.toHaveAttribute("data-absent");
  await expect(row(page, "Raid")).not.toContainText(why);
  await expect(card(page, "Raid")).not.toContainText(why);
  await expect(onPanel(page, "Raid")).not.toHaveAttribute("data-absent");
  await undoButton(page).click();
  await expect(row(page, "Raid")).toContainText(why);
  await expect(onPanel(page, "Raid")).toHaveAttribute("data-absent");
});

test("a button goes to the pages and the folders there are, back and home", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Raid").click();
  await expectPressed(whatItDoes(page, "Raid"), "Go to…");
  await expect(choice(page, "Raid", "Where to").locator("option:checked")).toHaveText("Folder Raid");

  await onPanel(page, "Map").click();
  await kindOf(page, "Map", "Go to…").click();
  const where = choice(page, "Map", "Where to");
  await expect(where.locator("option")).toHaveText([
    "Next page",
    "Previous page",
    "Back",
    "Home",
    "Page Menus",
    "Page Combat",
    "Folder Raid",
  ]);
  const sent = async () => (await savedButton(page, "Map")).tap;
  expect(await sent(), "the first one is put").toEqual({ kind: "app", action: "app.next_page" });
  for (const [label, action] of [
    ["Previous page", "app.prev_page"],
    ["Back", "app.back"],
    ["Home", "app.home"],
    ["Page Combat", "app.go_to_page:combat"],
    ["Folder Raid", "app.open_folder:raid"],
  ]) {
    await where.selectOption({ label });
    expect(await sent(), label).toEqual({ kind: "app", action });
  }
});

test("a folder inside another is said with its path", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const folders = [...template.folders, { id: "bosses", name: "Bosses", nameLanguage: null, afterPress: "close" as const, parent: "raid" }];
  await openButtons(page, { editor: { template: { ...template, folders } } });
  await onPanel(page, "Map").click();
  await kindOf(page, "Map", "Go to…").click();
  await choice(page, "Map", "Where to").selectOption({ label: "Folder Raid › Bosses" });
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "app", action: "app.open_folder:bosses" });
});

/** The template, with another button that opens Raid: what opened it alone can do something else, and be saved. */
const raidOpensFromBuildToo = () =>
  withButtons({ build: { longPress: { kind: "app", action: "app.open_folder:raid" } satisfies EditAction } });

test("what Plinth does is chosen by its name", async ({ page }) => {
  await openButtons(page, raidOpensFromBuildToo());
  await onPanel(page, "Raid").click();
  await kindOf(page, "Raid", "From Plinth").click();
  const action = choice(page, "Raid", "Action");
  await expect(action.locator("option")).toHaveText([
    "Lock the panel",
    "Keep the mouse off",
    "Move the sidebar to the other side",
    "Quit Plinth",
  ]);
  const sent = async () => (await savedButton(page, "Raid")).tap;
  expect(await sent(), "the first one is put").toEqual({ kind: "app", action: "app.toggle_lock" });
  for (const [label, name] of [
    ["Keep the mouse off", "app.toggle_mouse_guard"],
    ["Move the sidebar to the other side", "app.switch_sidebar"],
    ["Quit Plinth", "app.quit"],
  ]) {
    await action.selectOption({ label });
    expect(await sent(), label).toEqual({ kind: "app", action: name });
  }
});

test("what_cannot_be_says_why", async ({ page }) => {
  await openButtons(page);
  // “While you touch” and a long press, from both sides.
  await onPanel(page, "Heal").click();
  await expect(line(page, "Heal", REASONS.repeatAlone)).toBeVisible();
  await expectOff(mode(page, "Heal", "While you touch"));
  await expectPressed(howPressed(page, "Heal"), "Once");
  await expect(mode(page, "Heal", "Until another tap")).not.toHaveAttribute("aria-disabled", "true");
  await goToGesture(page, "Heal", "Long press");
  await expect(line(page, "Heal", REASONS.repeatAlone)).toBeVisible();
  await expectOff(mode(page, "Heal", "While you touch"));
  await expect(save(page), "nothing was changed").toBeDisabled();

  // One key at a time stays down.
  await mode(page, "Heal", "Until another tap").click();
  await goToGesture(page, "Heal", "Tap");
  await expect(line(page, "Heal", REASONS.oneRuns)).toBeVisible();
  await expectOff(mode(page, "Heal", "Until another tap"));
  await expectOff(mode(page, "Heal", "On a loop"));
  await expectPressed(howPressed(page, "Heal"), "Once");

  // What was let go can be again.
  await goToGesture(page, "Heal", "Long press");
  await kindOf(page, "Heal", "Nothing").click();
  await goToGesture(page, "Heal", "Tap");
  await expect(mode(page, "Heal", "While you touch")).not.toHaveAttribute("aria-disabled", "true");
  await expect(line(page, "Heal", REASONS.repeatAlone)).toHaveCount(0);
  await expect(line(page, "Heal", REASONS.oneRuns)).toHaveCount(0);
});

for (const { name, options, label, why } of [
  { name: "the lock", options: {}, label: "Lock", why: REASONS.onlyTap },
  {
    name: "one that repeats while it is touched",
    options: withButton("map", { tap: { kind: "repeat", keys: ["m"], everyMs: 120 } }),
    label: "Map",
    why: REASONS.repeatAlone,
  },
  {
    name: "one that only shows something",
    options: withButton("map", { shows: true, tap: null }),
    label: "Map",
    why: REASONS.tapFirst,
  },
]) {
  test(`${name} takes no other gesture, and says why`, async ({ page }) => {
    await openButtons(page, options);
    await onPanel(page, label).click();
    await expect(gestureTab(page, label, "Tap")).not.toHaveAttribute("aria-disabled", "true");
    await expect(whatItDoes(page, label)).toBeVisible();
    await expect(line(page, label, why)).toHaveCount(0);
    for (const gesture of ["Long press", "Double tap"] as const) {
      await expect(gestureTab(page, label, gesture)).toHaveAttribute("aria-disabled", "true");
      await goToGesture(page, label, gesture);
      await expect(line(page, label, why)).toBeVisible();
      await expect(whatItDoes(page, label)).toHaveCount(0);
      await expect(howPressed(page, label)).toHaveCount(0);
      await expect(keyOf(page, label)).toHaveCount(0);
    }
    await goToGesture(page, label, "Tap");
    await expect(whatItDoes(page, label)).toBeVisible();
    await expect(save(page)).toBeDisabled();
  });
}

test("what Plinth does goes where it can, and says why not", async ({ page }) => {
  await openButtons(page);
  const option = (label: string, name: string) =>
    choice(page, label, "Action").locator("option").filter({ hasText: name });
  const alone = ["Lock the panel", "Keep the mouse off", "Quit Plinth"];

  // With a long press, in its tap; and in the long press itself.
  for (const [gesture, why] of [
    ["Tap", REASONS.noGestures],
    ["Long press", REASONS.inTheTap],
  ] as const) {
    await onPanel(page, "Heal").click();
    await goToGesture(page, "Heal", gesture);
    await kindOf(page, "Heal", "From Plinth").click();
    for (const name of alone) await expect(option("Heal", name), `${name}, ${gesture}`).toBeDisabled();
    // The first one that can be is put.
    await expect(choice(page, "Heal", "Action").locator("option:checked")).toHaveText("Move the sidebar to the other side");
    await expect(line(page, "Heal", why)).toBeVisible();
  }
  expect(await savedButton(page, "Heal")).toMatchObject({
    tap: { kind: "app", action: "app.switch_sidebar" },
    longPress: { kind: "app", action: "app.switch_sidebar" },
  });

  // Quitting minded the look of the button, and now none of them does.
  await onPanel(page, "Map").click();
  await kindOf(page, "Map", "From Plinth").click();
  for (const name of alone) await expect(option("Map", name), name).toBeEnabled();
  await choice(page, "Map", "Action").selectOption({ label: "Quit Plinth" });
  expect(await savedButton(page, "Map")).toMatchObject({
    tap: { kind: "app", action: "app.quit" },
    look: find(DEFAULT_EDITOR.template, "map")!.look,
  });
});

test("a button that shows something only sends keys with its tap", async ({ page }) => {
  await openButtons(page, withButton("build", { shows: true }));
  await onPanel(page, "Build").click();
  await expect(line(page, "Build", REASONS.showsPanel)).toBeVisible();
  for (const name of ["Open an app", "Go to…", "From Plinth"]) await expectOff(kindOf(page, "Build", name));
  await expect(line(page, "Build", REASONS.showsRuns)).toBeVisible();
  for (const name of ["While you touch", "Until another tap", "On a loop"]) await expectOff(mode(page, "Build", name));
  await expectPressed(whatItDoes(page, "Build"), "Key");
  await expect(keyOf(page, "Build")).toHaveText("B");
  await expect(save(page)).toBeDisabled();

  // Its other gestures are not of what it shows.
  await goToGesture(page, "Build", "Long press");
  await kindOf(page, "Build", "Go to…").click();
  expect(await savedButton(page, "Build")).toMatchObject({
    tap: { kind: "keys", keys: ["b"] },
    longPress: { kind: "app", action: "app.next_page" },
  });
});

/** A state of a button, with `its` as what it has of its own. */
const face = (value: string, its: Partial<EditButton["faces"][number]> = {}): EditButton["faces"][number] => ({
  value,
  label: null,
  labelLanguage: null,
  tap: null,
  look: NO_LOOK,
  ...its,
});
const oneKey = (key: string): EditAction => ({ kind: "keys", keys: [key] });

/** The states of the button in the card, over its tabs, and the one called `name`. */
const states = (page: Page): Locator => anyCard(page).getByRole("group", { name: "State", exact: true }).getByRole("button");
const stateCalled = (page: Page, name: string): Locator => states(page).filter({ hasText: new RegExp(`^${name}$`, "i") });
async function chooseState(page: Page, name: string): Promise<void> {
  await expect(stateCalled(page, name)).toBeVisible();
  await stateCalled(page, name).click();
  await expect(stateCalled(page, name)).toHaveAttribute("aria-pressed", "true");
}
/** The key in the card, whatever the button is called in the state chosen. */
const keyInCard = (page: Page): Locator => anyCard(page).getByRole("button", { name: /^Press (a new key|the key…)/ });
const partCalled = (page: Page, name: RegExp): Locator => anyCard(page).getByRole("tab", { name });

// What each state sends was in a list under the card, only to be read. The list is gone: a state is chosen, and the
// card has its key.
test("a_button_of_two_states_shows_what_it_sends", async ({ page }) => {
  const faces = [face("on", { label: "Mute", tap: oneKey("f13") }), face("off")];
  await openButtons(page, withButton("build", { shows: true, faces, tap: oneKey("f14") }));
  await small(page, "build").click();
  await expect(page.getByRole("list", { name: "What it sends in each state", exact: true })).toHaveCount(0);
  await chooseState(page, "On");
  await expect(keyInCard(page)).toHaveText("F13");
  await expect(anyCard(page).getByRole("textbox", { name: "Name", exact: true })).toHaveValue("Mute");
  // The second says nothing of its own: it sends what the tap does.
  await chooseState(page, "Off");
  await expect(keyInCard(page)).toHaveText("F14");

  await chooseState(page, "In both");
  await partCalled(page, /^Long press/).click();
  await kindOf(page, "Build", "Key").click();
  await keyInCard(page).click();
  await page.keyboard.press("n");
  await partCalled(page, /^Double tap/).click();
  await kindOf(page, "Build", "Go to…").click();
  expect(await savedButton(page, "Build")).toMatchObject({
    tap: { kind: "keys", keys: ["f14"] },
    longPress: { kind: "keys", keys: ["n"] },
    doubleTap: { kind: "app", action: "app.next_page" },
    faces,
  });

  await small(page, "map").click();
  await expect(states(page)).toHaveCount(0);
});

test("an action Plinth does not know is read and stays, until another takes its place", async ({ page }) => {
  const tap: EditAction = { kind: "other", action: "demo.open_map" };
  await openButtons(page, withButton("map", { tap }));
  await onPanel(page, "Map").click();
  await expect(card(page, "Map").getByRole("tabpanel")).toContainText("demo.open_map");
  await expectPressed(whatItDoes(page, "Map"), null);

  await goToGesture(page, "Map", "Double tap");
  await kindOf(page, "Map", "Go to…").click();
  expect(await savedButton(page, "Map")).toMatchObject({ tap, doubleTap: { kind: "app", action: "app.next_page" } });

  await goToGesture(page, "Map", "Tap");
  await kindOf(page, "Map", "Key").click();
  await expect(save(page), "without a key it is still the one there was").toBeDisabled();
  await keyOf(page, "Map").click();
  await page.keyboard.press("k");
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "keys", keys: ["k"] });
});

test("a macro stays when another gesture is changed", async ({ page }) => {
  const tap: EditAction = {
    kind: "steps",
    steps: [
      { kind: "keys", keys: ["i"], holdMs: null },
      { kind: "wait", ms: 200 },
    ],
  };
  await openButtons(page, withButton("map", { tap }));
  await onPanel(page, "Map").click();
  await expectPressed(whatItDoes(page, "Map"), "Macro");

  await goToGesture(page, "Map", "Long press");
  await kindOf(page, "Map", "Go to…").click();
  expect(await savedButton(page, "Map")).toMatchObject({ tap, longPress: { kind: "app", action: "app.next_page" } });
});

type Steps = Extract<EditAction, { kind: "steps" }>["steps"];

/** What a row of a macro shows: a key, held for `held` or not; a wait; where it goes; or a summary to be read. */
type Shown = { key: string; held?: number } | { wait: number } | { to: string } | { says: string };

const tapOne = (key: string): Steps[number] => ({ kind: "keys", keys: [key], holdMs: null });
const holdOne = (key: string, holdMs: number): Steps[number] => ({ kind: "keys", keys: [key], holdMs });
const waitFor = (ms: number): Steps[number] => ({ kind: "wait", ms });

/** The backend with `steps` in the tap of Map. */
const withSteps = (steps: Steps): FakeOptions => withButton("map", { tap: { kind: "steps", steps } });

const macroRows = (page: Page, label: string): Locator =>
  card(page, label).getByRole("list", { name: "Steps of the macro", exact: true }).getByRole("listitem");
/** The step `n`, counted from 1 as the window does. */
const macroRow = (page: Page, label: string, n: number): Locator => macroRows(page, label).nth(n - 1);
const stepKey = (one: Locator): Locator => one.getByRole("button", { name: /^Press (a new key|the key…)/ });
const doing = (one: Locator, name: "Hold" | "Move up" | "Move down" | "Duplicate" | "Remove"): Locator =>
  one.getByRole("button", { name, exact: true });
const heldMs = (one: Locator): Locator => one.getByRole("spinbutton", { name: "Milliseconds held", exact: true });
const waitMs = (one: Locator): Locator => one.getByRole("spinbutton", { name: "Milliseconds to wait", exact: true });
const goesTo = (one: Locator): Locator => one.getByRole("combobox", { name: "Where to", exact: true });

const adders = (page: Page, label: string): Locator =>
  card(page, label).getByRole("group", { name: "Add a step", exact: true }).getByRole("button");
const adder = (page: Page, label: string, name: string): Locator =>
  card(page, label)
    .getByRole("group", { name: "Add a step", exact: true })
    .getByRole("button", { name, exact: true });
const meter = (page: Page, label: string): Locator => card(page, label).locator(".macro-meter");

const NO_STEPS = "No steps. Add the first one or record the keys.";
const LOOP_GOES = "On a loop a macro only presses keys.";

/** Checks every step of the macro, in order, each with its number. */
async function expectSteps(page: Page, label: string, all: Shown[]): Promise<void> {
  await expect(macroRows(page, label)).toHaveCount(all.length);
  for (const [at, shown] of all.entries()) {
    const one = macroRow(page, label, at + 1);
    const which = `step ${at + 1}`;
    await expect(one, which).toContainText(String(at + 1));
    if ("key" in shown) {
      await expect(stepKey(one), which).toHaveText(shown.key);
      await expect(doing(one, "Hold"), which).toHaveAttribute("aria-pressed", String(shown.held !== undefined));
      if (shown.held === undefined) await expect(heldMs(one), which).toHaveCount(0);
      else await expect(heldMs(one), which).toHaveValue(String(shown.held));
      continue;
    }
    await expect(stepKey(one), which).toHaveCount(0);
    await expect(doing(one, "Hold"), which).toHaveCount(0);
    if ("wait" in shown) await expect(waitMs(one), which).toHaveValue(String(shown.wait));
    else if ("to" in shown) await expect(goesTo(one).locator("option:checked"), which).toHaveText(shown.to);
    else {
      await expect(one, which).toContainText(shown.says);
      await expect(one.locator("input, select"), which).toHaveCount(0);
    }
  }
}

/** Checks the two lines of the meter, and whether it says that it is too much. */
async function expectMeter(page: Page, label: string, steps: number, ms: number, isOver = false): Promise<void> {
  await expect(meter(page, label).getByText(`${steps} of 16 steps`, { exact: true })).toBeVisible();
  await expect(meter(page, label).getByText(`${ms} of 3000 ms`, { exact: true })).toBeVisible();
  if (isOver) await expect(meter(page, label)).toHaveAttribute("data-over");
  else await expect(meter(page, label)).not.toHaveAttribute("data-over");
}

/** Adds a key to the end of the macro of `label`: the row that comes is already listening. */
async function addKey(page: Page, label: string, press: string): Promise<void> {
  await adder(page, label, "Key").click();
  await expect(stepKey(macroRows(page, label).last())).toHaveText(WAITING);
  await page.keyboard.press(press);
  await expect(stepKey(macroRows(page, label).last())).not.toHaveText(WAITING);
}

const startRecording = async (page: Page, label: string): Promise<void> => {
  await adder(page, label, "Record keys").click();
  await expect(adder(page, label, "Stop recording")).toHaveAttribute("aria-pressed", "true");
  await expect(adder(page, label, "Record keys")).toHaveCount(0);
};
const stopRecording = async (page: Page, label: string): Promise<void> => {
  await adder(page, label, "Stop recording").click();
  await expect(adder(page, label, "Record keys")).toBeVisible();
};

test("a_macro_is_built_and_saved", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await expect(whatItDoes(page, "Map").getByRole("button")).toHaveText([
    "Key",
    "Macro",
    "Open an app",
    "Go to…",
    "From Plinth",
  ]);
  await kindOf(page, "Map", "Macro").click();
  await expectPressed(whatItDoes(page, "Map"), "Macro");
  await expect(adders(page, "Map")).toHaveText(["Key", "Wait", "Go to…", "Record keys"]);
  // It goes on with the key there was.
  await expectSteps(page, "Map", [{ key: "M" }]);
  await expectMeter(page, "Map", 1, 0);

  await doing(macroRow(page, "Map", 1), "Hold").click();
  await expectSteps(page, "Map", [{ key: "M", held: 500 }]);
  await heldMs(macroRow(page, "Map", 1)).fill("800");
  await adder(page, "Map", "Wait").click();
  await expectSteps(page, "Map", [{ key: "M", held: 800 }, { wait: 200 }]);
  await waitMs(macroRow(page, "Map", 2)).fill("160");
  await addKey(page, "Map", "Shift+KeyC");
  await expectMeter(page, "Map", 3, 1080);

  await adder(page, "Map", "Go to…").click();
  const where = goesTo(macroRow(page, "Map", 4));
  await expect(where.locator("option:checked")).toHaveText("Next page");
  await expect(where.locator("option")).toHaveText([
    "Next page",
    "Previous page",
    "Back",
    "Home",
    "Page Menus",
    "Page Combat",
    "Folder Raid",
  ]);
  await where.selectOption({ label: "Folder Raid" });
  await expectSteps(page, "Map", [{ key: "M", held: 800 }, { wait: 160 }, { key: "Shift + C" }, { to: "Folder Raid" }]);
  await expectMeter(page, "Map", 4, 1080);
  await expect(row(page, "Map")).toContainText("4 steps");

  expect((await savedButton(page, "Map")).tap).toEqual({
    kind: "steps",
    steps: [holdOne("m", 800), waitFor(160), tapOne("shift+c"), { kind: "app", action: "app.open_folder:raid" }],
  });
  await expect(save(page)).toBeDisabled();
  await expectSteps(page, "Map", [{ key: "M", held: 800 }, { wait: 160 }, { key: "Shift + C" }, { to: "Folder Raid" }]);
});

test("a macro with no key to go on with starts empty, and what there was stays until it has a step", async ({
  page,
}) => {
  await openButtons(page, raidOpensFromBuildToo());
  await onPanel(page, "Raid").click();
  await kindOf(page, "Raid", "Macro").click();
  await expectPressed(whatItDoes(page, "Raid"), "Macro");
  await expect(line(page, "Raid", NO_STEPS)).toBeVisible();
  await expect(macroRows(page, "Raid")).toHaveCount(0);
  await expect(save(page), "there is no step yet").toBeDisabled();

  // A key that is asked for and not given is no step.
  await adder(page, "Raid", "Key").click();
  await expect(stepKey(macroRow(page, "Raid", 1))).toHaveText(WAITING);
  await search(page).click();
  await expect(macroRows(page, "Raid")).toHaveCount(0);
  await expect(line(page, "Raid", NO_STEPS)).toBeVisible();
  await expect(save(page)).toBeDisabled();
  await expect(undoButton(page)).toBeDisabled();

  await addKey(page, "Raid", "k");
  await expectSteps(page, "Raid", [{ key: "K" }]);
  await expect(line(page, "Raid", NO_STEPS)).toHaveCount(0);
  expect((await savedButton(page, "Raid")).tap).toEqual({ kind: "steps", steps: [tapOne("k")] });
});

test("a macro of a long press starts with what is recorded", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await goToGesture(page, "Map", "Long press");
  await kindOf(page, "Map", "Macro").click();
  await expect(line(page, "Map", NO_STEPS)).toBeVisible();
  await startRecording(page, "Map");
  await page.keyboard.press("h");
  await page.keyboard.press("j");
  await stopRecording(page, "Map");
  await expectSteps(page, "Map", [{ key: "H" }, { key: "J" }]);
  expect(await savedButton(page, "Map")).toMatchObject({
    tap: { kind: "keys", keys: ["m"] },
    longPress: { kind: "steps", steps: [tapOne("h"), tapOne("j")] },
  });
});

test("a key that is asked for and not given leaves the macro as it was", async ({ page }) => {
  await openButtons(page, withSteps([tapOne("i"), tapOne("k")]));
  await onPanel(page, "Map").click();
  await adder(page, "Map", "Key").click();
  await expect(stepKey(macroRow(page, "Map", 3))).toHaveText(WAITING);
  await expectMeter(page, "Map", 2, 30);
  await search(page).click();
  await expectSteps(page, "Map", [{ key: "I" }, { key: "K" }]);
  await page.keyboard.press("h");
  await expect(macroRows(page, "Map")).toHaveCount(2);
  await expect(save(page)).toBeDisabled();
});

test("the steps are duplicated, moved and removed, and each is undone alone", async ({ page }) => {
  await openButtons(page, withSteps([tapOne("i"), waitFor(200), holdOne("shift+m", 800)]));
  await onPanel(page, "Map").click();
  const [i, wait, held]: Shown[] = [{ key: "I" }, { wait: 200 }, { key: "Shift + M", held: 800 }];
  await expectSteps(page, "Map", [i, wait, held]);
  await expectMeter(page, "Map", 3, 1080);

  const changes: { at: number; name: "Duplicate" | "Move up" | "Move down" | "Remove"; after: Shown[] }[] = [
    { at: 1, name: "Duplicate", after: [i, i, wait, held] },
    { at: 4, name: "Move up", after: [i, i, held, wait] },
    { at: 1, name: "Remove", after: [i, held, wait] },
    { at: 1, name: "Move down", after: [held, i, wait] },
    { at: 3, name: "Move up", after: [held, wait, i] },
  ];
  for (const { at, name, after } of changes) {
    await doing(macroRow(page, "Map", at), name).click();
    await expectSteps(page, "Map", after);
  }
  expect((await savedButton(page, "Map")).tap).toEqual({
    kind: "steps",
    steps: [holdOne("shift+m", 800), waitFor(200), tapOne("i")],
  });

  for (const { after } of changes.slice(0, -1).reverse()) {
    await undoButton(page).click();
    await expectSteps(page, "Map", after);
  }
  await undoButton(page).click();
  await expectSteps(page, "Map", [i, wait, held]);
  await expect(undoButton(page)).toBeDisabled();
  await redoButton(page).click();
  await expectSteps(page, "Map", changes[0].after);
});

test("the first step does not go up, the last one does not go down, and the only one stays", async ({ page }) => {
  await openButtons(page, withSteps([tapOne("i"), tapOne("k"), tapOne("l")]));
  await onPanel(page, "Map").click();
  for (const [n, up, down] of [
    [1, false, true],
    [2, true, true],
    [3, true, false],
  ] as const) {
    const one = macroRow(page, "Map", n);
    await expect(doing(one, "Move up"), `up, ${n}`).toBeEnabled({ enabled: up });
    await expect(doing(one, "Move down"), `down, ${n}`).toBeEnabled({ enabled: down });
    await expect(doing(one, "Remove"), `remove, ${n}`).toBeEnabled();
  }
  await doing(macroRow(page, "Map", 3), "Remove").click();
  await doing(macroRow(page, "Map", 1), "Remove").click();
  await expectSteps(page, "Map", [{ key: "K" }]);
  for (const name of ["Move up", "Move down", "Remove"] as const) {
    await expect(doing(macroRow(page, "Map", 1), name), name).toBeDisabled();
  }
  await expect(doing(macroRow(page, "Map", 1), "Duplicate")).toBeEnabled();
});

test("each addition and each number is undone alone, a number at once", async ({ page }) => {
  await openButtons(page, withSteps([holdOne("i", 500), waitFor(200), tapOne("k")]));
  await onPanel(page, "Map").click();
  /** Writes it figure by figure, as a person does. */
  const write = async (field: Locator, figures: string) => {
    await field.fill("");
    await field.pressSequentially(figures);
    await field.press("Tab");
    await expect(field).toHaveValue(figures);
  };
  await write(heldMs(macroRow(page, "Map", 1)), "850");
  await write(waitMs(macroRow(page, "Map", 2)), "125");
  await adder(page, "Map", "Wait").click();
  await addKey(page, "Map", "l");
  const all: Shown[] = [{ key: "I", held: 850 }, { wait: 125 }, { key: "K" }, { wait: 200 }, { key: "L" }];
  await expectSteps(page, "Map", all);

  await undoButton(page).click();
  await expectSteps(page, "Map", all.slice(0, 4));
  await undoButton(page).click();
  await expectSteps(page, "Map", all.slice(0, 3));
  await undoButton(page).click();
  await expectSteps(page, "Map", [{ key: "I", held: 850 }, { wait: 200 }, { key: "K" }]);
  await undoButton(page).click();
  await expectSteps(page, "Map", [{ key: "I", held: 500 }, { wait: 200 }, { key: "K" }]);
  await expect(undoButton(page)).toBeDisabled();
});

test("the key of a step is changed, held and let go, and the others stay", async ({ page }) => {
  await openButtons(page, withSteps([tapOne("i"), holdOne("k", 700)]));
  await onPanel(page, "Map").click();
  await stepKey(macroRow(page, "Map", 2)).click();
  await expect(stepKey(macroRow(page, "Map", 2))).toHaveText(WAITING);
  await page.keyboard.press("Control+KeyJ");
  await expectSteps(page, "Map", [{ key: "I" }, { key: "Ctrl + J", held: 700 }]);

  // From the list too, for what a keyboard does not have.
  await macroRow(page, "Map", 1).getByRole("button", { name: "Choose from the list of keys", exact: true }).click();
  await keyIn(page, "Function", "F13").click();
  await expect(picker(page)).toHaveCount(0);
  await expectSteps(page, "Map", [{ key: "F13" }, { key: "Ctrl + J", held: 700 }]);

  await doing(macroRow(page, "Map", 2), "Hold").click();
  await expectSteps(page, "Map", [{ key: "F13" }, { key: "Ctrl + J" }]);
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "steps", steps: [tapOne("f13"), tapOne("ctrl+j")] });
});

test("a time of a step that cannot be is not put", async ({ page }) => {
  await openButtons(page, withSteps([holdOne("i", 500), waitFor(200), tapOne("k")]));
  await onPanel(page, "Map").click();
  const fields = [
    { field: heldMs(macroRow(page, "Map", 1)), was: "500" },
    { field: waitMs(macroRow(page, "Map", 2)), was: "200" },
  ];
  for (const { field, was } of fields) {
    for (const wrong of ["0", "3001", ""]) {
      await field.fill(wrong);
      await field.press("Tab");
      await expect(field, `after "${wrong}"`).toHaveValue(was);
      await expect(save(page), `after "${wrong}"`).toBeDisabled();
    }
  }
  // The least and the most there can be.
  await fields[0].field.fill("3000");
  await fields[1].field.fill("1");
  expect((await savedButton(page, "Map")).tap).toEqual({
    kind: "steps",
    steps: [holdOne("i", 3000), waitFor(1), tapOne("k")],
  });
});

test("a macro has sixteen steps at most", async ({ page }) => {
  await openButtons(page, withSteps([..."abcdefghijklmno"].map(tapOne)));
  await onPanel(page, "Map").click();
  await expectMeter(page, "Map", 15, 420);
  for (const name of ["Key", "Wait", "Go to…", "Record keys"]) await expect(adder(page, "Map", name)).toBeEnabled();
  await doing(macroRow(page, "Map", 15), "Duplicate").click();

  await expect(macroRows(page, "Map")).toHaveCount(16);
  await expectMeter(page, "Map", 16, 450);
  await expect(adders(page, "Map")).toHaveCount(4);
  for (const name of ["Key", "Wait", "Go to…", "Record keys"]) {
    await expect(adder(page, "Map", name), name).toBeDisabled();
  }
  for (const n of [1, 16]) await expect(doing(macroRow(page, "Map", n), "Duplicate"), `${n}`).toBeDisabled();

  await doing(macroRow(page, "Map", 3), "Remove").click();
  await expectMeter(page, "Map", 15, 420);
  await expect(adder(page, "Map", "Key")).toBeEnabled();
  await expect(doing(macroRow(page, "Map", 1), "Duplicate")).toBeEnabled();
});

test("more than sixteen steps are too many", async ({ page }) => {
  await openButtons(page, withSteps([..."abcdefghijklmnopq"].map(tapOne)));
  await onPanel(page, "Map").click();
  await expectMeter(page, "Map", 17, 480, true);
});

test("sixteen steps scroll inside, and the window stays as it is", async ({ page }) => {
  await openButtons(page, withSteps([..."abcdefghijklmnop"].map((key) => holdOne(key, 100))));
  await onPanel(page, "Map").click();
  await expect(macroRows(page, "Map")).toHaveCount(16);
  const size = await page.evaluate(() => {
    const { scrollWidth, scrollHeight } = document.documentElement;
    return [scrollWidth, scrollHeight];
  });
  expect(size).toEqual([1040, 660]);
  await expect(save(page)).toBeInViewport();
  const last = doing(macroRow(page, "Map", 16), "Remove");
  await last.scrollIntoViewIfNeeded();
  await expect(last).toBeInViewport();
  await expect(save(page)).toBeInViewport();
});

for (const { name, steps, change, count, ms, isOver, message } of [
  {
    name: "takes too long",
    steps: [holdOne("i", 2970), tapOne("k")],
    change: (page: Page) => heldMs(macroRow(page, "Map", 1)).fill("2971"),
    count: 2,
    ms: 3001,
    isOver: true,
    message: "The macro takes 3001 ms, more than the 3000 ms it may take.",
  },
  {
    name: "ends in a wait",
    steps: [tapOne("i"), tapOne("k")],
    change: (page: Page) => adder(page, "Map", "Wait").click(),
    count: 3,
    ms: 230,
    isOver: false,
    message: "The macro ends in a wait, which does nothing.",
  },
]) {
  test(`a macro that ${name} says so and is not saved`, async ({ page }) => {
    const options = withSteps(steps);
    const problem = { ...BAD_KEY, reason: "bad-steps", message };
    await openButtons(page, { ...options, editor: { ...options.editor, problem } });
    await onPanel(page, "Map").click();
    await expect(meter(page, "Map")).not.toHaveAttribute("data-over");
    await expect(foot(page)).toHaveText("Everything is saved.");

    await change(page);
    await expectMeter(page, "Map", count, ms, isOver);
    await expect(foot(page)).toHaveText(`Map: ${message}`);
    await expect(foot(page)).toHaveAttribute("role", "alert");
    await expect(card(page, "Map")).toContainText(message);
    await expect(save(page)).toBeDisabled();

    await undoButton(page).click();
    await expect(meter(page, "Map")).not.toHaveAttribute("data-over");
    await expect(foot(page)).toHaveText("Everything is saved.");
    expect(await saved(page)).toEqual([]);
  });
}

for (const press of ["F5", "Control+KeyR"]) {
  test(`${press} held down as the key of a new step does nothing else`, async ({ page }) => {
    await page.addInitScript(() => {
      const seen: KeyboardEvent[] = [];
      Object.assign(window, { seenKeys: seen });
      window.addEventListener("keydown", (event) => seen.push(event), { capture: true });
    });
    await openButtons(page, withSteps([tapOne("i")]));
    await onPanel(page, "Map").click();
    await adder(page, "Map", "Key").click();
    const keys = press.split("+");
    const last = keys[keys.length - 1];
    for (const key of keys) await page.keyboard.down(key);
    // Its row is a step already, and the field that took it is not there.
    await expect(macroRows(page, "Map")).toHaveCount(2);
    for (let time = 0; time < 2; time += 1) await page.keyboard.down(last);
    const seen = await page.evaluate(() =>
      (window as unknown as { seenKeys: KeyboardEvent[] }).seenKeys
        .slice(-3)
        .map((event) => [event.code, event.repeat, event.defaultPrevented]),
    );
    expect(seen).toEqual([
      [last, false, true],
      [last, true, true],
      [last, true, true],
    ]);
    for (const key of [...keys].reverse()) await page.keyboard.up(key);
    await expectSteps(page, "Map", [{ key: "I" }, { key: press === "F5" ? "F5" : "Ctrl + R" }]);
  });
}

test("the key of a new step is chosen from the list, which stays with another window in front", async ({ page }) => {
  await openButtons(page, withSteps([tapOne("i")]));
  await onPanel(page, "Map").click();
  await adder(page, "Map", "Key").click();
  await macroRow(page, "Map", 2).getByRole("button", { name: "Choose from the list of keys", exact: true }).click();
  await picker(page).getByText("Function", { exact: true }).click();
  await expect(picker(page)).toBeVisible();
  // As when another window comes to the front: the focus goes, and to nothing of the page.
  await searchKey(page).evaluate((field) => void field.dispatchEvent(new FocusEvent("focusout", { bubbles: true })));
  await expect(picker(page)).toBeVisible();
  await keyIn(page, "Function", "F13").click();
  await expect(picker(page)).toHaveCount(0);
  await expectSteps(page, "Map", [{ key: "I" }, { key: "F13" }]);

  // Closed with none, its row is still there until it is left.
  await adder(page, "Map", "Key").click();
  await macroRow(page, "Map", 3).getByRole("button", { name: "Choose from the list of keys", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(picker(page)).toHaveCount(0);
  await expect(macroRows(page, "Map")).toHaveCount(3);
  await search(page).click();
  await expect(macroRows(page, "Map")).toHaveCount(2);
});

test("recording says which keys it cannot take, and goes on", async ({ page }) => {
  await openButtons(page, withSteps([tapOne("i")]));
  await onPanel(page, "Map").click();
  await startRecording(page, "Map");
  await altGrWith(page, "KeyE", "€");
  await expect(line(page, "Map", "Plinth does not combine AltGr with another key.")).toBeVisible();
  await send(page, [["keydown", { code: "BrowserSearch", key: "BrowserSearch" }]]);
  await expect(line(page, "Map", "That key cannot be used.")).toBeVisible();
  await expect(line(page, "Map", "Plinth does not combine AltGr with another key.")).toHaveCount(0);
  await expect(macroRows(page, "Map")).toHaveCount(1);
  await page.keyboard.press("h");
  await expect(line(page, "Map", "That key cannot be used.")).toHaveCount(0);
  await expectSteps(page, "Map", [{ key: "I" }, { key: "H" }]);
});

test("recording_adds_each_key", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").click();
  await kindOf(page, "Build", "Macro").click();
  await startRecording(page, "Build");
  const recorded: Shown[] = [{ key: "B" }];
  // Enter and the space would press the button, Tab would leave it, and Ctrl+Z would undo.
  for (const [press, shows] of [
    ["h", "H"],
    ["Shift+KeyJ", "Shift + J"],
    ["Enter", "Enter"],
    ["Space", "Space"],
    ["Tab", "Tab"],
    ["Control+KeyZ", "Ctrl + Z"],
    ["h", "H"],
  ]) {
    await page.keyboard.press(press);
    recorded.push({ key: shows });
    await expect(macroRows(page, "Build"), press).toHaveCount(recorded.length);
  }
  // A modifier waits for its key, and is one when it is let go alone.
  await page.keyboard.down("ControlRight");
  await expect(macroRows(page, "Build")).toHaveCount(recorded.length);
  await page.keyboard.up("ControlRight");
  recorded.push({ key: "Right Ctrl" });
  await expect(macroRows(page, "Build")).toHaveCount(recorded.length);
  // Held down it goes on coming, and is one.
  for (let time = 0; time < 3; time += 1) await page.keyboard.down("k");
  await page.keyboard.up("k");
  recorded.push({ key: "K" });
  await expect(adder(page, "Build", "Stop recording")).toBeFocused();
  await expectSteps(page, "Build", recorded);

  await stopRecording(page, "Build");
  await page.keyboard.press("q");
  await expectSteps(page, "Build", recorded);
  // Nine gaps, and two keys with a modifier.
  await expectMeter(page, "Build", 10, 9 * 30 + 2 * 120);
  expect((await savedButton(page, "Build")).tap).toEqual({
    kind: "steps",
    steps: ["b", "h", "shift+j", "enter", "space", "tab", "ctrl+z", "h", "rctrl", "k"].map(tapOne),
  });
});

test("a recording is undone at once, and another one apart", async ({ page }) => {
  await openButtons(page, withSteps([tapOne("i")]));
  await onPanel(page, "Map").click();
  for (const keys of ["hj", "kl"]) {
    await startRecording(page, "Map");
    for (const key of keys) await page.keyboard.press(key);
    await stopRecording(page, "Map");
  }
  await expectSteps(page, "Map", [{ key: "I" }, { key: "H" }, { key: "J" }, { key: "K" }, { key: "L" }]);
  await undoButton(page).click();
  await expectSteps(page, "Map", [{ key: "I" }, { key: "H" }, { key: "J" }]);
  await undoButton(page).click();
  await expectSteps(page, "Map", [{ key: "I" }]);
  await expect(undoButton(page)).toBeDisabled();
  await redoButton(page).click();
  await expectSteps(page, "Map", [{ key: "I" }, { key: "H" }, { key: "J" }]);
});

for (const { name, leave } of [
  { name: "the button loses the focus", leave: (page: Page) => search(page).click() },
  {
    name: "the window goes behind",
    leave: (page: Page) => page.evaluate(() => void window.dispatchEvent(new Event("blur"))),
  },
]) {
  test(`recording ends when ${name}`, async ({ page }) => {
    await openButtons(page, withSteps([tapOne("i")]));
    await onPanel(page, "Map").click();
    await startRecording(page, "Map");
    await page.keyboard.press("h");
    await leave(page);
    await expect(adder(page, "Map", "Record keys")).toBeVisible();
    await expect(adder(page, "Map", "Stop recording")).toHaveCount(0);
    await page.keyboard.press("j");
    await expectSteps(page, "Map", [{ key: "I" }, { key: "H" }]);
  });
}

test("recording_stops_at_sixteen", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").click();
  await kindOf(page, "Build", "Macro").click();
  await startRecording(page, "Build");
  const keys = [..."acdefghijklmnopqrs"];
  for (const [at, key] of keys.entries()) {
    await page.keyboard.press(key);
    // With the one there was: fifteen more fill it.
    await expect(macroRows(page, "Build"), key).toHaveCount(Math.min(at + 2, 16));
    if (at === 13) await expect(adder(page, "Build", "Stop recording")).toBeVisible();
  }
  await expect(adder(page, "Build", "Stop recording")).toHaveCount(0);
  await expect(adder(page, "Build", "Record keys")).toBeDisabled();
  await expectMeter(page, "Build", 16, 450);
  expect((await savedButton(page, "Build")).tap).toEqual({
    kind: "steps",
    steps: ["b", ...keys.slice(0, 15)].map(tapOne),
  });

  await undoButton(page).click();
  await expectSteps(page, "Build", [{ key: "B" }]);
  await expect(adder(page, "Build", "Record keys")).toBeEnabled();
});

for (const { name, tap, changed, ms } of [
  {
    name: "once",
    tap: { kind: "keys", keys: ["c", "b"] },
    changed: { kind: "steps", steps: [tapOne("b"), tapOne("c")] },
    ms: null,
  },
  {
    name: "on a loop",
    tap: { kind: "loop", steps: [{ kind: "keys", keys: ["c", "b"], holdMs: null }], asKeys: true, everyMs: 900 },
    changed: { kind: "loop", steps: [tapOne("b"), tapOne("c")], asKeys: false, everyMs: 900 },
    ms: "900",
  },
] satisfies { name: string; tap: EditAction; changed: EditAction; ms: string | null }[]) {
  test(`a list of keys ${name} is read as a macro, and is one only when it is changed`, async ({ page }) => {
    await openButtons(page, withButton("map", { tap }));
    await onPanel(page, "Map").click();
    await expectPressed(whatItDoes(page, "Map"), "Macro");
    await expectPressed(howPressed(page, "Map"), ms === null ? "Once" : "On a loop");
    if (ms !== null) await expect(everyMs(page, "Map")).toHaveValue(ms);
    await expectSteps(page, "Map", [{ key: "C" }, { key: "B" }]);
    await expectMeter(page, "Map", 2, 30);
    await expect(save(page), "it was only read").toBeDisabled();

    await goToGesture(page, "Map", "Long press");
    await kindOf(page, "Map", "Go to…").click();
    expect((await savedButton(page, "Map")).tap, "another gesture was changed").toEqual(tap);

    await goToGesture(page, "Map", "Tap");
    await doing(macroRow(page, "Map", 1), "Move down").click();
    await expectSteps(page, "Map", [{ key: "B" }, { key: "C" }]);
    expect((await savedButton(page, "Map")).tap).toEqual(changed);
  });
}

test("a step with several keys and one Plinth does not know are read, moved, duplicated and removed", async ({
  page,
}) => {
  const several: Steps[number] = { kind: "keys", keys: ["c", "b"], holdMs: null };
  const unknown: Steps[number] = { kind: "other", action: "demo.open_map" };
  await openButtons(page, withSteps([several, unknown, tapOne("i")]));
  await onPanel(page, "Map").click();
  const [cb, map, i]: Shown[] = [{ says: "C, B" }, { says: "demo.open_map" }, { key: "I" }];
  await expectSteps(page, "Map", [cb, map, i]);
  await doing(macroRow(page, "Map", 1), "Move down").click();
  await expectSteps(page, "Map", [map, cb, i]);
  await doing(macroRow(page, "Map", 2), "Duplicate").click();
  await expectSteps(page, "Map", [map, cb, cb, i]);
  await doing(macroRow(page, "Map", 4), "Remove").click();
  await doing(macroRow(page, "Map", 1), "Duplicate").click();
  await expectSteps(page, "Map", [map, map, cb, cb]);
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "steps", steps: [unknown, unknown, several, several] });
});

test("a macro is pressed once or on a loop, and on a loop it goes nowhere", async ({ page }) => {
  await openButtons(page, withSteps([tapOne("i"), waitFor(200), tapOne("k")]));
  await onPanel(page, "Map").click();
  await expect(howPressed(page, "Map").getByRole("button")).toHaveText(["Once", "On a loop"]);
  await expectPressed(howPressed(page, "Map"), "Once");
  await expect(everyMs(page, "Map")).toHaveCount(0);
  await expect(line(page, "Map", LOOP_GOES)).toHaveCount(0);

  await mode(page, "Map", "On a loop").click();
  await expectPressed(howPressed(page, "Map"), "On a loop");
  await expectPressed(whatItDoes(page, "Map"), "Macro");
  await expect(everyMs(page, "Map")).toHaveValue("1500");
  await expect(adders(page, "Map")).toHaveText(["Key", "Wait", "Record keys"]);
  await addKey(page, "Map", "l");
  await everyMs(page, "Map").fill("2000");
  const steps = [tapOne("i"), waitFor(200), tapOne("k"), tapOne("l")];
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "loop", steps, asKeys: false, everyMs: 2000 });

  await mode(page, "Map", "Once").click();
  await expect(adders(page, "Map")).toHaveText(["Key", "Wait", "Go to…", "Record keys"]);
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "steps", steps });

  await adder(page, "Map", "Go to…").click();
  await expect(line(page, "Map", LOOP_GOES)).toBeVisible();
  await expectOff(mode(page, "Map", "On a loop"));
  await expectPressed(howPressed(page, "Map"), "Once");
  await doing(macroRow(page, "Map", 5), "Remove").click();
  await expect(line(page, "Map", LOOP_GOES)).toHaveCount(0);
  await expect(mode(page, "Map", "On a loop")).not.toHaveAttribute("aria-disabled", "true");
});

test("the steps of a template that is only to be read are not changed", async ({ page }) => {
  const options = withSteps([holdOne("i", 500), waitFor(200), tapOne("k")]);
  await openButtons(page, { ...options, editor: { ...options.editor, readOnly: true } });
  await onPanel(page, "Map").click();
  await expectSteps(page, "Map", [{ key: "I", held: 500 }, { wait: 200 }, { key: "K" }]);
  const middle = macroRow(page, "Map", 2);
  for (const name of ["Move up", "Move down", "Duplicate", "Remove"] as const) {
    await expect(doing(middle, name), name).toBeDisabled();
  }
  await expect(waitMs(middle)).toBeDisabled();
  await expect(heldMs(macroRow(page, "Map", 1))).toBeDisabled();
  await expect(doing(macroRow(page, "Map", 1), "Hold")).toBeDisabled();
  await expect(stepKey(macroRow(page, "Map", 1))).toBeDisabled();
  for (const name of ["Key", "Wait", "Go to…", "Record keys"]) {
    await expect(adder(page, "Map", name), name).toBeDisabled();
  }
});

const grip = (one: Locator): Locator => one.locator(".step-row__grip");
/** The line where a step that is dragged will fall. */
const dropLine = (page: Page): Locator => page.locator(".step-list__drop");

async function boxOf(one: Locator): Promise<{ x: number; y: number; width: number; height: number }> {
  const box = await one.boundingBox();
  if (box === null) throw new Error("it is not drawn");
  return box;
}

/** Puts the mouse down on the handle of the step `n`, and gives where. */
async function grab(page: Page, label: string, n: number): Promise<{ x: number; y: number }> {
  const { x, y, width, height } = await boxOf(grip(macroRow(page, label, n)));
  const at = { x: x + width / 2, y: y + height / 2 };
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  return at;
}

test("steps_are_dragged", async ({ page }) => {
  // Tall enough for the three to be in sight.
  await page.setViewportSize({ width: 1040, height: 1200 });
  await openButtons(page, withSteps([tapOne("i"), holdOne("k", 300), tapOne("l")]));
  await onPanel(page, "Map").click();
  const [i, k, l]: Shown[] = [{ key: "I" }, { key: "K", held: 300 }, { key: "L" }];
  await expectSteps(page, "Map", [i, k, l]);
  await expect(grip(macroRow(page, "Map", 1))).toHaveAttribute("aria-hidden", "true");
  await expect(dropLine(page)).toBeHidden();

  await test.step("the first to the end", async () => {
    const last = await boxOf(macroRow(page, "Map", 3));
    const { x } = await grab(page, "Map", 1);
    await page.mouse.move(x, last.y + last.height - 2, { steps: 10 });
    await expect(dropLine(page)).toBeVisible();
    await expectSteps(page, "Map", [i, k, l]);
    await page.mouse.up();
    await expect(dropLine(page)).toBeHidden();
    await expectSteps(page, "Map", [k, l, i]);
  });

  await test.step("the last to the start", async () => {
    const first = await boxOf(macroRow(page, "Map", 1));
    const { x } = await grab(page, "Map", 3);
    await page.mouse.move(x, first.y + 2, { steps: 10 });
    await expect(dropLine(page)).toBeVisible();
    await page.mouse.up();
    await expectSteps(page, "Map", [i, k, l]);
  });

  await test.step("the first between the other two, where the line says", async () => {
    const [second, third] = [await boxOf(macroRow(page, "Map", 2)), await boxOf(macroRow(page, "Map", 3))];
    const { x } = await grab(page, "Map", 1);
    await page.mouse.move(x, second.y + second.height - 2, { steps: 10 });
    const drop = await boxOf(dropLine(page));
    expect(drop.y).toBeGreaterThan(second.y + second.height / 2);
    expect(drop.y).toBeLessThan(third.y + third.height / 2);
    await page.mouse.up();
    await expectSteps(page, "Map", [k, i, l]);
  });

  expect((await savedButton(page, "Map")).tap).toEqual({
    kind: "steps",
    steps: [holdOne("k", 300), tapOne("i"), tapOne("l")],
  });
  // Each one is undone alone.
  for (const before of [
    [i, k, l],
    [k, l, i],
    [i, k, l],
  ]) {
    await undoButton(page).click();
    await expectSteps(page, "Map", before);
  }
  await expect(undoButton(page)).toBeDisabled();
});

test("a drag that is left, or ends where it began, changes nothing", async ({ page }) => {
  await page.setViewportSize({ width: 1040, height: 1200 });
  await openButtons(page, withSteps([tapOne("i"), tapOne("k"), tapOne("l")]));
  await onPanel(page, "Map").click();
  const asItWas = async () => {
    await expect(dropLine(page)).toBeHidden();
    await expectSteps(page, "Map", [{ key: "I" }, { key: "K" }, { key: "L" }]);
    await expect(undoButton(page)).toBeDisabled();
    await expect(save(page)).toBeDisabled();
  };
  const last = await boxOf(macroRow(page, "Map", 3));
  const end = last.y + last.height - 2;

  await test.step("Esc", async () => {
    const { x } = await grab(page, "Map", 1);
    await page.mouse.move(x, end, { steps: 10 });
    await expect(dropLine(page)).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(dropLine(page)).toBeHidden();
    // It is over, though the mouse is still down.
    await page.mouse.move(x, end - 10, { steps: 3 });
    await expect(dropLine(page)).toBeHidden();
    await page.mouse.up();
    await asItWas();
  });

  await test.step("less than what makes a drag", async () => {
    const { x, y } = await grab(page, "Map", 1);
    await page.mouse.move(x, y + 5);
    await expect(dropLine(page)).toBeHidden();
    await page.mouse.up();
    await asItWas();
  });

  await test.step("there and back", async () => {
    const { x, y } = await grab(page, "Map", 1);
    await page.mouse.move(x, end, { steps: 10 });
    await expect(dropLine(page)).toBeVisible();
    await page.mouse.move(x, y, { steps: 10 });
    await page.mouse.up();
    await asItWas();
  });

  // The one left does not spoil the next.
  const { x } = await grab(page, "Map", 1);
  await page.mouse.move(x, end, { steps: 10 });
  await page.mouse.up();
  await expectSteps(page, "Map", [{ key: "K" }, { key: "L" }, { key: "I" }]);
});

type Limits = Partial<Pick<Editor, "maxRows" | "maxCols" | "windowRows" | "windowCols" | "maxSidebar">>;

/** The backend with `buttons` and `pages` in place of those of the template. */
const withTemplate = (its: Partial<Editor["template"]>, limits: Limits = {}): FakeOptions => ({
  editor: { template: { ...DEFAULT_EDITOR.template, ...its }, limits },
});

const anyCard = (page: Page): Locator => page.locator(".editor-card");
const nameField = (page: Page, label: string): Locator =>
  card(page, label).getByRole("textbox", { name: "Name", exact: true });

const GAP = { name: "Add a button here", exact: true };
const gaps = (page: Page): Locator => panel(page).getByRole("button", GAP);
const pageGaps = (page: Page): Locator => page.locator(".editor-panel__page").getByRole("button", GAP);
const sidebarGaps = (page: Page): Locator => page.locator(".editor-panel__sidebar").getByRole("button", GAP);
const addButton = (page: Page): Locator => page.getByRole("button", { name: "Add a button", exact: true });
const removeButton = (page: Page, label: string): Locator =>
  card(page, label).getByRole("button", { name: "Remove the button", exact: true });

/** The free cell of the page in the column of the button `column` and the row of the button `line`. */
async function gapAt(page: Page, column: string, beside: string): Promise<Locator> {
  const [across, down] = [await boxOf(onPanel(page, column)), await boxOf(onPanel(page, beside))];
  for (const gap of await pageGaps(page).all()) {
    const { x, y } = await boxOf(gap);
    if (Math.abs(x - across.x) < 3 && Math.abs(y - down.y) < 3) return gap;
  }
  throw new Error(`there is no gap in the column of ${column} beside ${beside}`);
}

/** Gives the button `label`, which does nothing yet, the key `press`. */
async function giveKey(page: Page, label: string, press: string): Promise<void> {
  await kindOf(page, label, "Key").click();
  const key = keyOf(page, label);
  // It may be waiting already: pressed again, it would stop.
  if ((await key.textContent()) !== WAITING) await key.click();
  await expect(key).toHaveText(WAITING);
  await page.keyboard.press(press);
  await expect(key).not.toHaveText(WAITING);
}

/** Saves, and gives the whole template that was sent. */
async function savedTemplate(page: Page): Promise<Editor["template"]> {
  const before = (await saved(page)).length;
  await save(page).click();
  await expect.poll(async () => (await saved(page)).length).toBe(before + 1);
  return ((await saved(page))[before] as unknown as { draft: Editor["template"] }).draft;
}

const find = (template: Editor["template"], id: string): EditButton | undefined =>
  template.buttons.find((button) => button.id === id);

const problemOf = (reason: string, message: string) => ({
  reason,
  message,
  original: null,
  button: null,
  face: null,
  gesture: null,
  step: null,
  place: null,
  folder: null,
});

// --- The name ---

test("a name is changed as it is written, and is undone at once", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await expect(nameField(page, "Map")).toHaveValue("Map");
  // On the right of what it says, so that the caret goes at the end.
  const { width, height } = await boxOf(nameField(page, "Map"));
  await nameField(page, "Map").click({ position: { x: width - 8, y: height / 2 } });
  // The card changes its name with each letter, and the field keeps the focus.
  await page.keyboard.type(" of Azeroth");
  await expect(nameField(page, "Map of Azeroth")).toHaveValue("Map of Azeroth");
  await expect(nameField(page, "Map of Azeroth")).toBeFocused();
  await expect(onPanel(page, "Map of Azeroth")).toBeVisible();
  await expect(row(page, "Map of Azeroth")).toHaveCount(1);

  // The name of another button is another step.
  await onPanel(page, "Build").click();
  await nameField(page, "Build").fill("Works");
  await undoButton(page).click();
  await expect(nameField(page, "Build")).toHaveValue("Build");
  await expect(onPanel(page, "Map of Azeroth")).toBeVisible();
  await undoButton(page).click();
  await expect(nameField(page, "Map")).toHaveValue("Map");
  await expect(undoButton(page)).toBeDisabled();

  await redoButton(page).click();
  const sent = await savedTemplate(page);
  expect(find(sent, "map")).toMatchObject({ label: "Map of Azeroth", labelLanguage: null, tap: { kind: "keys", keys: ["m"] } });
  expect(find(sent, "build")?.label).toBe("Build");
});

test("the name is the first thing of the card", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  const name = await boxOf(nameField(page, "Map"));
  const gestures = await boxOf(card(page, "Map").getByRole("tablist", { name: "Parts of the button", exact: true }));
  const remove = await boxOf(removeButton(page, "Map"));
  expect(name.y).toBeLessThan(gestures.y);
  expect(remove.x, "and taking it away is after it, in its line").toBeGreaterThan(name.x + name.width);
  // It was alone there: now it can be duplicated too.
  const another = await boxOf(duplicateButton(page, "Map"));
  expect(another.x, "and so is duplicating it").toBeGreaterThan(name.x + name.width);
  expect(Math.abs(another.y - remove.y), "in the same line").toBeLessThan(1);
});

const NOT_IN_ENGLISH = "This button has no name in English. You are changing the Spanish one.";

test("a name in another language says which one is changed", async ({ page }) => {
  await openButtons(page, withButton("build", { label: "Obra", labelLanguage: "es" }));
  await onPanel(page, "Obra").click();
  await expect(line(page, "Obra", NOT_IN_ENGLISH)).toBeVisible();
  await nameField(page, "Obra").fill("Casa");
  await expect(line(page, "Casa", NOT_IN_ENGLISH)).toBeVisible();
  expect(find(await savedTemplate(page), "build")).toMatchObject({ label: "Casa", labelLanguage: "es" });
});

for (const { name, labelLanguage } of [
  { name: "in the language of Plinth", labelLanguage: "en" },
  { name: "that is the same in every language", labelLanguage: null },
]) {
  test(`a name ${name} says nothing of languages`, async ({ page }) => {
    await openButtons(page, withButton("map", { labelLanguage }));
    await onPanel(page, "Map").click();
    await expect(nameField(page, "Map")).toBeVisible();
    await expect(card(page, "Map").getByText(/has no name in/)).toHaveCount(0);
  });
}

test("changing the language of Plinth halfway loses no name, and each stays in its own", async ({ page }) => {
  await openButtons(page, {
    ...withButton("map", { labelLanguage: "en" }),
    language: { offered: TEN_LANGUAGES },
  });
  await onPanel(page, "Map").click();
  await nameField(page, "Map").fill("Chart");
  await emitLanguageChanged(page, "es");
  const inSpanish = page.getByRole("button", { name: "Guardar", exact: true });
  await expect(inSpanish).toBeEnabled();

  // Now it says whose name it is, with the languages as they are called in Spanish.
  const field = anyCard(page).getByRole("textbox");
  await expect(field).toHaveValue("Chart");
  await expect(anyCard(page)).toContainText(/español/);
  await expect(anyCard(page)).toContainText(/inglés/);
  await field.fill("Charts");
  await inSpanish.click();
  await expect.poll(async () => (await saved(page)).length).toBe(1);
  const { draft } = (await saved(page))[0] as unknown as { draft: Editor["template"] };
  expect(find(draft, "map")).toMatchObject({ label: "Charts", labelLanguage: "en" });
});

const BY_LANGUAGE =
  "Its keys change with the language of Windows. Another key changes only yours; another kind of action changes it in every language.";

test("a button whose keys change with the language says it before what it does", async ({ page }) => {
  await openButtons(page, withButton("map", { keysLanguage: "en", changesEveryLanguage: true }));
  await onPanel(page, "Map").click();
  await expect(line(page, "Map", BY_LANGUAGE)).toBeVisible();
  const [note, does] = [await boxOf(line(page, "Map", BY_LANGUAGE)), await boxOf(whatItDoes(page, "Map"))];
  expect(note.y).toBeLessThan(does.y);
  await onPanel(page, "Build").click();
  await expect(card(page, "Build")).toBeVisible();
  await expect(line(page, "Build", BY_LANGUAGE)).toHaveCount(0);
});

// --- New buttons ---

test("a_button_is_added_in_a_gap", async ({ page }) => {
  await openButtons(page);
  await expect(pageGaps(page)).toHaveCount(2);
  await (await gapAt(page, "Build", "Heal")).click();

  await expect(card(page, "New button")).toBeVisible();
  await expect(onPanel(page, "New button")).toHaveAttribute("aria-pressed", "true");
  await expect(row(page, "New button")).toHaveCount(1);
  await expect(pageGaps(page)).toHaveCount(1);
  await expect(nameField(page, "New button")).toBeFocused();
  await expect(nameField(page, "New button")).toHaveValue("");
  await expect(gestureTab(page, "New button", "Tap")).toHaveText(/^Tap\s*Nothing$/);
  await expectPressed(whatItDoes(page, "New button"), null);

  // The focus is in the name: it is only typed.
  await page.keyboard.type("Fishing");
  await expect(card(page, "Fishing")).toBeVisible();
  await expect(onPanel(page, "New button")).toHaveCount(0);
  await giveKey(page, "Fishing", "n");
  await expect(row(page, "Fishing")).toHaveText(/^Fishing\s*N$/);

  const sent = await savedTemplate(page);
  expect(sent.buttons).toHaveLength(DEFAULT_EDITOR.template.buttons.length + 1);
  expect(find(sent, "button_1")).toMatchObject({
    place: { kind: "page", folder: null, page: "menus" },
    row: 1,
    col: 1,
    rowSpan: 1,
    colSpan: 1,
    label: "Fishing",
    tap: { kind: "keys", keys: ["n"] },
  });
  expect(sent.pages).toEqual(DEFAULT_EDITOR.template.pages);
});

test("adding, naming and giving a key are three steps", async ({ page }) => {
  await openButtons(page);
  await addButton(page).click();
  await page.keyboard.type("Fishing");
  await giveKey(page, "Fishing", "n");
  await undoButton(page).click();
  await expect(gestureTab(page, "Fishing", "Tap")).toHaveText(/^Tap\s*Nothing$/);
  await undoButton(page).click();
  await expect(nameField(page, "New button")).toHaveValue("");
  await undoButton(page).click();
  await expect(onPanel(page, "New button")).toHaveCount(0);
  await expect(undoButton(page)).toBeDisabled();
  await expect(save(page)).toBeDisabled();
});

test("Add a button fills the free cells by rows, until there is none", async ({ page }) => {
  await openButtons(page);
  for (const [label, press] of [
    ["One", "1"],
    ["Two", "2"],
  ]) {
    await addButton(page).click();
    await expect(nameField(page, "New button")).toBeFocused();
    await page.keyboard.type(label);
    await giveKey(page, label, press);
  }
  await expect(pageGaps(page)).toHaveCount(0);
  await expect(addButton(page)).toBeDisabled();
  const sent = await savedTemplate(page);
  expect(find(sent, "button_1")).toMatchObject({ label: "One", row: 0, col: 2 });
  expect(find(sent, "button_2")).toMatchObject({ label: "Two", row: 1, col: 1 });

  // It is of the page shown.
  await tab(page, "Combat").click();
  await expect(addButton(page)).toBeDisabled();
});

test("a cell a large button covers is not free", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  // Map covers the cell under it, and Build the one on its right.
  const spans: Record<string, Partial<EditButton>> = { map: { rowSpan: 2 }, build: { colSpan: 2 } };
  const buttons = template.buttons.filter(({ id }) => id !== "heal").map((button) => ({ ...button, ...spans[button.id] }));
  await openButtons(page, withTemplate({ buttons }));
  await expect(pageGaps(page)).toHaveCount(1);
  await addButton(page).click();
  await page.keyboard.type("Fishing");
  await giveKey(page, "Fishing", "n");
  expect(find(await savedTemplate(page), "button_1")).toMatchObject({ row: 1, col: 1 });
});

test("the sidebar takes buttons while another one fits", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const lock = template.buttons.find(({ id }) => id === "lock");
  if (lock === undefined) throw new Error("there is no lock");
  // The second slot is free, between two buttons.
  const buttons = [...template.buttons, { ...lock, id: "last", label: "Last", row: 2 }];
  await openButtons(page, withTemplate({ buttons }, { maxSidebar: 3 }));
  await expect(sidebarGaps(page)).toHaveCount(1);
  await sidebarGaps(page).click();
  await expect(sidebarGaps(page)).toHaveCount(0);
  await page.keyboard.type("Fishing");
  await giveKey(page, "Fishing", "n");
  await expect(sidebarGaps(page), "there is no room for a fourth").toHaveCount(0);
  expect(find(await savedTemplate(page), "button_1")).toMatchObject({ place: { kind: "sidebar" }, row: 1, col: 0 });
});

test("an empty sidebar can be added to", async ({ page }) => {
  const buttons = DEFAULT_EDITOR.template.buttons.filter(({ id }) => id !== "lock");
  await openButtons(page, withTemplate({ buttons }));
  await expect(sidebarGaps(page)).toHaveCount(1);
  await sidebarGaps(page).click();
  await page.keyboard.type("Fishing");
  await giveKey(page, "Fishing", "n");
  await expect(sidebarGaps(page), "and there is room for more").toHaveCount(1);
  expect(find(await savedTemplate(page), "button_1")).toMatchObject({ place: { kind: "sidebar" }, row: 0, col: 0 });
});

test("it_cannot_be_saved_without_a_name", async ({ page }) => {
  await openButtons(page);
  await addButton(page).click();
  await expect(foot(page)).toHaveText("New button: The button needs a name.");
  await expect(foot(page)).toHaveAttribute("role", "alert");
  await expect(save(page)).toBeDisabled();
  await expect(marked(page)).toHaveCount(1);
  await expect(marked(page)).toContainText("New button");

  // With a name, what is missing is what it does.
  await page.keyboard.type("Fishing");
  await expect(foot(page)).toHaveText("Fishing: Choose what the button does.");
  await expect(save(page)).toBeDisabled();
  await giveKey(page, "Fishing", "n");
  await expect(foot(page)).toHaveText("There are unsaved changes.");
  await expect(save(page)).toBeEnabled();

  // Spaces are no name.
  await nameField(page, "Fishing").fill("  ");
  await expect(foot(page)).toContainText("The button needs a name.");
  await expect(save(page)).toBeDisabled();
  expect(await saved(page)).toEqual([]);
});

// --- Taking buttons away ---

test("a button taken away and saved comes back made of the text that had it", async ({ page }) => {
  await openButtons(page);
  const icon = row(page, "Build").locator(".editor-icon");
  await expect(icon).toHaveCount(1);
  const drawn = await icon.getAttribute("style");
  await onPanel(page, "Build").click();
  await removeButton(page, "Build").click();
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(onPanel(page, "Build")).toHaveCount(0);

  await undoButton(page).click();
  await expect(card(page, "Build")).toBeVisible();
  expect(await icon.getAttribute("style")).toBe(drawn);
  await expect(foot(page)).toHaveText("There are unsaved changes.");
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  const [gone, back, ...more] = await saved(page);
  expect(more).toEqual([]);
  // What the page does not know of it, its colours or its states, is only there.
  expect(back.revision).toBeGreaterThan(gone.revision);
  expect(back.base).toBe(gone.base);
  expect(back.draft.buttons).toEqual(DEFAULT_EDITOR.template.buttons);
});

test("a_button_is_removed_and_comes_back", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").click();
  await removeButton(page, "Build").click();
  await expect(onPanel(page, "Build")).toHaveCount(0);
  await expect(row(page, "Build")).toHaveCount(0);
  await expect(card(page, "Build")).toHaveCount(0);
  await expect(anyCard(page), "another one is chosen").toHaveCount(1);
  await expect(pageGaps(page)).toHaveCount(3);

  await undoButton(page).click();
  await expect(card(page, "Build")).toBeVisible();
  await expect(onPanel(page, "Build")).toHaveAttribute("aria-pressed", "true");
  await expect(undoButton(page)).toBeDisabled();
  await expect(save(page)).toBeDisabled();

  await redoButton(page).click();
  await expect(onPanel(page, "Build")).toHaveCount(0);
  const { buttons } = await savedTemplate(page);
  expect(buttons).toEqual(DEFAULT_EDITOR.template.buttons.filter(({ id }) => id !== "build"));
});

for (const { name, of, id, label, problem } of [
  {
    name: "the_last_button_of_a_page_stays",
    of: "Combat",
    id: "attack",
    label: "Attack",
    problem: problemOf("empty-page", "The page `Combat` would have no buttons."),
  },
  {
    name: "the_only_way_in_stays",
    of: "Menus",
    id: "open_raid",
    label: "Raid",
    problem: problemOf("no-way-in", "Nothing would open the folder `Raid`."),
  },
  {
    name: "the_only_way_out_stays",
    of: "Raid › Marks",
    id: "back",
    label: "Back",
    problem: problemOf("no-way-out", "There would be no way back from the folder `Raid`."),
  },
]) {
  test(name, async ({ page }) => {
    await openButtons(page, { editor: { without: [{ id, problem }] } });
    // One that is not finished does not hide it.
    await addButton(page).click();
    await expect(foot(page)).toHaveText("New button: The button needs a name.");
    await tab(page, of).click();
    await onPanel(page, label).click();
    const said = card(page, label).getByRole("alert");
    await expect(said).toHaveCount(0);

    await removeButton(page, label).click();
    await expect(said).toHaveText(asRead(problem.message));
    await expect(onPanel(page, label)).toBeVisible();
    await expect(row(page, label)).toHaveCount(1);

    // It is said until something else is done.
    await onPanel(page, "Lock").click();
    await onPanel(page, label).click();
    await expect(card(page, label)).toBeVisible();
    await expect(said).toHaveCount(0);

    // Nothing was done: what there is to undo is the new button.
    await undoButton(page).click();
    await expect(undoButton(page)).toBeDisabled();
    await expect(save(page)).toBeDisabled();
  });
}

test("without the button that unlocks it, a locked panel is saved and unlocked", async ({ page }) => {
  const RAID = { key: "raid.yaml", label: "raid" };
  const MINE = { key: "editor.yaml", label: "editor" };
  await openButtons(page, { locked: true, templates: { user: [MINE, RAID], active: MINE } });
  const templates = page.getByRole("combobox", { name: "Template", exact: true });
  const says = page.getByText("Panel locked: unlock it to change template", { exact: true });
  await expect(templates).toBeDisabled();
  await expect(says).toBeVisible();

  // One saved with it stays locked.
  await changeMap(page);
  await save(page).click();
  await expect.poll(async () => (await saved(page)).length).toBe(1);
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(templates).toBeDisabled();

  await onPanel(page, "Lock").click();
  await removeButton(page, "Lock").click();
  await expect(onPanel(page, "Lock")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(templates).toBeEnabled();
  await expect(says).toHaveCount(0);

  // The button that comes back does not lock it.
  await undoButton(page).click();
  await expect(onPanel(page, "Lock")).toBeVisible();
  await save(page).click();
  await expect.poll(async () => (await saved(page)).length).toBe(3);
  await expect(templates).toBeEnabled();
});

// --- The size of the page ---

const size = (page: Page): Locator => page.getByRole("group", { name: "Size of the page", exact: true });
type SizeButton = "One row less" | "One row more" | "One column less" | "One column more";
const sizeButton = (page: Page, name: SizeButton): Locator => size(page).getByRole("button", { name, exact: true });
const TOO_LARGE = "This page does not fit in the window of 900 × 300.";
const tooLarge = (page: Page): Locator => page.getByText(TOO_LARGE, { exact: true });

/** Checks the numbers of rows and columns, as they are read. */
async function expectSize(page: Page, rowsThere: number, colsThere: number): Promise<void> {
  await expect(size(page)).toHaveText(new RegExp(`Rows\\D*${rowsThere}(?!\\d).*Columns\\D*${colsThere}(?!\\d)`, "s"));
}

/** Checks which of the four can be used. */
async function expectCan(page: Page, can: Record<SizeButton, boolean>): Promise<void> {
  for (const [name, isOn] of Object.entries(can) as [SizeButton, boolean][]) {
    if (isOn) await expect(sizeButton(page, name), name).toBeEnabled();
    else await expect(sizeButton(page, name), name).toBeDisabled();
  }
}

test("a_row_with_buttons_stays", async ({ page }) => {
  // The backend does not let the only way into a folder go any more, as Rust: Build is another one.
  await openButtons(page, withButtons({ build: { longPress: { kind: "app", action: "app.open_folder:raid" } } }));
  await expectSize(page, 2, 3);
  // Heal and Raid are in the last row, and Raid in the last column.
  await expectCan(page, { "One row less": false, "One row more": true, "One column less": false, "One column more": true });

  // An empty one goes as it came.
  await sizeButton(page, "One row more").click();
  await expectSize(page, 3, 3);
  await expect(pageGaps(page)).toHaveCount(5);
  await expect(sizeButton(page, "One row less")).toBeEnabled();
  await sizeButton(page, "One row less").click();
  await expectSize(page, 2, 3);
  await expect(sizeButton(page, "One row less")).toBeDisabled();
  await expect(save(page), "it is as it was").toBeDisabled();

  // Without Raid the page is as large, and its last column can go.
  await onPanel(page, "Raid").click();
  await removeButton(page, "Raid").click();
  await expect(onPanel(page, "Raid")).toHaveCount(0);
  await expectSize(page, 2, 3);
  await expectCan(page, { "One row less": false, "One row more": true, "One column less": true, "One column more": true });
  await sizeButton(page, "One column less").click();
  await expectSize(page, 2, 2);
  await expect(sizeButton(page, "One column less")).toBeDisabled();
  const { pages } = await savedTemplate(page);
  expect(pages.map(({ rows, cols }) => [rows, cols])).toEqual([[2, 2], [1, 1], [1, 2]]);
});

test("a row or a column a large button reaches stays", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const [menus, ...others] = template.pages;
  // Map, alone on its page, begins in the first cell and ends in the last.
  const buttons = template.buttons
    .filter(({ id }) => !["build", "heal", "open_raid"].includes(id))
    .map((button) => (button.id === "map" ? { ...button, rowSpan: 2, colSpan: 3 } : button));
  await openButtons(page, withTemplate({ buttons, pages: [{ ...menus, rows: 2, cols: 3 }, ...others] }));
  await expectCan(page, { "One row less": false, "One row more": true, "One column less": false, "One column more": true });
});

test("the only row and the only column stay, also when they are empty", async ({ page }) => {
  const buttons = DEFAULT_EDITOR.template.buttons.filter(({ id }) => id !== "attack");
  await openButtons(page, withTemplate({ buttons }));
  await tab(page, "Combat").click();
  await expectSize(page, 1, 1);
  await expectCan(page, { "One row less": false, "One row more": true, "One column less": false, "One column more": true });
});

test("the_size_stops_at_what_fits", async ({ page }) => {
  await openButtons(page, withTemplate({}, { maxRows: 3, maxCols: 5 }));
  await sizeButton(page, "One row more").click();
  await expectSize(page, 3, 3);
  await expectCan(page, { "One row less": true, "One row more": false, "One column less": false, "One column more": true });
  await sizeButton(page, "One column more").click();
  await sizeButton(page, "One column more").click();
  await expectSize(page, 3, 5);
  await expectCan(page, { "One row less": true, "One row more": false, "One column less": true, "One column more": false });
});

test("a_page_grows_and_warns_about_the_window", async ({ page }) => {
  await openButtons(page, withTemplate({}, { maxRows: 6, maxCols: 6, windowRows: 3, windowCols: 4 }));
  await sizeButton(page, "One row more").click();
  await sizeButton(page, "One column more").click();
  await expectSize(page, 3, 4);
  await expect(tooLarge(page), "it is as large as the window").toHaveCount(0);

  // Each of the two is enough.
  await sizeButton(page, "One column more").click();
  await expect(tooLarge(page)).toBeVisible();
  await sizeButton(page, "One column less").click();
  await expect(tooLarge(page)).toHaveCount(0);
  await sizeButton(page, "One row more").click();
  await expectSize(page, 4, 4);
  await expect(tooLarge(page)).toBeVisible();

  // It is of that page, and it is only a warning.
  await tab(page, "Combat").click();
  await expect(tooLarge(page)).toHaveCount(0);
  await expect(save(page)).toBeEnabled();
  const { pages } = await savedTemplate(page);
  expect(pages.map(({ rows, cols }) => [rows, cols])).toEqual([[4, 4], [1, 1], [1, 2]]);
});

test("each row that is added is undone alone", async ({ page }) => {
  await openButtons(page);
  await sizeButton(page, "One row more").click();
  await sizeButton(page, "One row more").click();
  await expectSize(page, 4, 3);
  await undoButton(page).click();
  await expectSize(page, 3, 3);
  await undoButton(page).click();
  await expectSize(page, 2, 3);
  await expect(undoButton(page)).toBeDisabled();
});

test("in a template that is only to be read nothing is named, added, removed or resized", async ({ page }) => {
  await openButtons(page, { editor: { readOnly: true } });
  await onPanel(page, "Build").click();
  await expect(nameField(page, "Build")).toHaveValue("Build");
  await expect(nameField(page, "Build")).not.toBeEditable();
  await expect(removeButton(page, "Build")).toBeDisabled();
  await expect(addButton(page)).toBeDisabled();
  // The gaps may be there, but do nothing.
  for (const gap of await gaps(page).all()) await expect(gap).toBeDisabled();
  await expectCan(page, { "One row less": false, "One row more": false, "One column less": false, "One column more": false });
  // Nor duplicated or made larger, which is new.
  await expect(duplicateButton(page, "Build")).toBeDisabled();
  await expect(corner(page)).toHaveCount(0);
  await onPanel(page, "Build").focus();
  await page.keyboard.press("Control+Shift+ArrowDown");
  await expectCells(page, MENUS);
  await openLook(page, "Build");
  for (const name of SIZES) await expect(sizeStep(page, "Build", name)).toBeDisabled();
});

type Point = { x: number; y: number };

/** What the small panel has in a cell with no button. */
const FREE = "·";
/** The first page as it is opened. */
const MENUS = [
  ["Map", "Build", FREE],
  ["Heal", FREE, "Raid"],
];

const tabRow = (page: Page): Locator => page.getByRole("tablist", { name: "Pages", exact: true });
/** The cell, or the button, where what is dragged would go. */
const dropCell = (page: Page): Locator => panel(page).locator("[data-drop]");
const whyNot = (page: Page, label: string): Locator => card(page, label).getByRole("alert");

const middleOf = async (one: Locator): Promise<Point> => {
  const { x, y, width, height } = await boxOf(one);
  return { x: x + width / 2, y: y + height / 2 };
};

/** The middle of a cell of the page shown, which has `rows` and `cols`. */
async function cellAt(page: Page, row: number, col: number, [rows, cols]: [number, number] = [2, 3]): Promise<Point> {
  const { x, y, width, height } = await boxOf(page.locator(".editor-panel__page"));
  return { x: x + (width * (col + 0.5)) / cols, y: y + (height * (row + 0.5)) / rows };
}

/** Checks what the page shown has in each cell, a wide button in all of its own. */
async function expectCells(page: Page, cells: string[][]): Promise<void> {
  const seen = async () => {
    const points = await Promise.all(
      cells.map((line, row) => Promise.all(line.map((_, col) => cellAt(page, row, col, [cells.length, line.length])))),
    );
    return page.evaluate(
      ({ points, gap }) =>
        points.map((line) =>
          line.map(({ x, y }) => {
            const button = document.elementFromPoint(x, y)?.closest(".editor-panel__button");
            return button?.getAttribute("aria-label") ?? gap;
          }),
        ),
      { points, gap: FREE },
    );
  };
  await expect.poll(seen).toEqual(cells);
}

/** Puts the mouse down at `from` and takes it to `to`, without letting go. */
async function dragTo(page: Page, from: Point, to: Point): Promise<void> {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 10 });
}

/** Checks that what is dragged would go to the cell at `point`, or that it does not fit there. */
async function expectDrop(page: Page, point: Point, fits: "yes" | "no"): Promise<void> {
  await expect(dropCell(page)).toHaveCount(1);
  await expect(dropCell(page)).toHaveAttribute("data-drop", fits);
  const { x, y, width, height } = await boxOf(dropCell(page));
  expect(point.x > x && point.x < x + width && point.y > y && point.y < y + height, "it is the one under the mouse").toBe(true);
}

/** Checks that there is nothing to undo or to save, and that nothing is said. */
async function expectNothingDone(page: Page): Promise<void> {
  await expect(dropCell(page)).toHaveCount(0);
  await expect(undoButton(page)).toBeDisabled();
  await expect(save(page)).toBeDisabled();
  await expect(alert(page)).toHaveCount(0);
}

/** Saves, and gives where each button was sent to be, by its label. */
async function savedPlaces(page: Page): Promise<Record<string, Pick<EditButton, "place" | "row" | "col">>> {
  const { buttons } = await savedTemplate(page);
  return Object.fromEntries(buttons.map(({ label, place, row, col }) => [label, { place, row, col }]));
}

const inPage = (name: string, folder: string | null = null): EditButton["place"] => ({ kind: "page", folder, page: name });

/** The backend with the buttons of `its` changed. */
const withButtons = (its: Record<string, Partial<EditButton>>): FakeOptions =>
  withTemplate({ buttons: DEFAULT_EDITOR.template.buttons.map((one) => ({ ...one, ...its[one.id] })) });

/** Map in two columns, with a gap by it, and the three others in a row under it. */
const WIDE = withButtons({ map: { colSpan: 2 }, build: { row: 1, col: 1 } });
const WIDE_CELLS = [
  ["Map", "Map", FREE],
  ["Heal", "Build", "Raid"],
];

test("a_button_is_dragged_to_a_gap", async ({ page }) => {
  await openButtons(page);
  await expectCells(page, MENUS);
  await onPanel(page, "Heal").click();
  const gap = await cellAt(page, 1, 1);
  await dragTo(page, await cellAt(page, 0, 0), gap);
  await expectDrop(page, gap, "yes");
  await expect(undoButton(page), "nothing is moved until it is let go").toBeDisabled();

  await page.mouse.up();
  const after = [
    [FREE, "Build", FREE],
    ["Heal", "Map", "Raid"],
  ];
  await expectCells(page, after);
  await expect(dropCell(page)).toHaveCount(0);
  await expect(onPanel(page, "Map")).toHaveAttribute("aria-pressed", "true");
  await expect(card(page, "Map")).toBeVisible();

  // It is one step.
  await undoButton(page).click();
  await expectCells(page, MENUS);
  await expect(undoButton(page)).toBeDisabled();
  await redoButton(page).click();
  await expectCells(page, after);
  expect((await savedPlaces(page)).Map).toEqual({ place: inPage("menus"), row: 1, col: 1 });
});

test("two_buttons_swap", async ({ page }) => {
  await openButtons(page);
  const raid = await cellAt(page, 1, 2);
  await dragTo(page, await cellAt(page, 0, 0), raid);
  await expectDrop(page, raid, "yes");
  await page.mouse.up();
  await expectCells(page, [
    ["Raid", "Build", FREE],
    ["Heal", FREE, "Map"],
  ]);
  await expect(onPanel(page, "Map")).toHaveAttribute("aria-pressed", "true");

  const places = await savedPlaces(page);
  expect(places.Map).toEqual({ place: inPage("menus"), row: 1, col: 2 });
  expect(places.Raid).toEqual({ place: inPage("menus"), row: 0, col: 0 });
});

test("a_button_goes_to_another_page", async ({ page }) => {
  await openButtons(page);

  await test.step("from a folder to a gap", async () => {
    await tab(page, "Raid › Marks").click();
    await expectCells(page, [["Wolf", "Back"]]);
    await dragTo(page, await cellAt(page, 0, 0, [1, 2]), await middleOf(tab(page, "Menus")));
    // Without moving the mouse any more.
    await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
    const gap = await cellAt(page, 1, 1);
    await page.mouse.move(gap.x, gap.y, { steps: 10 });
    await expectDrop(page, gap, "yes");
    await page.mouse.up();
    await expectCells(page, [
      ["Map", "Build", FREE],
      ["Heal", "Wolf", "Raid"],
    ]);
    await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
    await expect(card(page, "Wolf")).toBeVisible();
  });

  await test.step("in the place of one of another page", async () => {
    await dragTo(page, await cellAt(page, 0, 0), await middleOf(tab(page, "Combat")));
    await expect(tab(page, "Combat")).toHaveAttribute("aria-selected", "true");
    const attack = await cellAt(page, 0, 0, [1, 1]);
    await page.mouse.move(attack.x, attack.y, { steps: 10 });
    await expectDrop(page, attack, "yes");
    await page.mouse.up();
    await expectCells(page, [["Map"]]);
    await expect(tab(page, "Combat")).toHaveAttribute("aria-selected", "true");
    await tab(page, "Menus").click();
    await expectCells(page, [
      ["Attack", "Build", FREE],
      ["Heal", "Wolf", "Raid"],
    ]);
  });

  const places = await savedPlaces(page);
  expect(places.Wolf).toEqual({ place: inPage("menus"), row: 1, col: 1 });
  expect(places.Map).toEqual({ place: inPage("combat"), row: 0, col: 0 });
  expect(places.Attack).toEqual({ place: inPage("menus"), row: 0, col: 0 });
});

test("a tab that is only passed over does not open its page", async ({ page }) => {
  await openButtons(page);
  const combat = await middleOf(tab(page, "Combat"));
  const gap = await cellAt(page, 1, 1);
  await dragTo(page, await cellAt(page, 0, 0), combat);
  await page.mouse.move(gap.x, gap.y);
  // Longer than what a tab waits.
  await page.waitForTimeout(600);
  await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
  await expectDrop(page, gap, "yes");
  await page.mouse.up();
  await expectCells(page, [
    [FREE, "Build", FREE],
    ["Heal", "Map", "Raid"],
  ]);
});

test("the_only_way_in_goes_back", async ({ page }) => {
  const message = "Nothing would open the folder.";
  await openButtons(page, { editor: { problem: problemOf("no-way-in", message) } });
  await onPanel(page, "Raid").click();
  await dragTo(page, await cellAt(page, 1, 2), await cellAt(page, 1, 1));
  await page.mouse.up();
  await expect(whyNot(page, "Raid")).toHaveText(message);
  await expectCells(page, MENUS);
  await expect(undoButton(page)).toBeDisabled();
  await expect(save(page)).toBeDisabled();
});

test("escape_leaves_it_where_it_was", async ({ page }) => {
  await openButtons(page);

  await test.step("in its page", async () => {
    const gap = await cellAt(page, 1, 1);
    await dragTo(page, await cellAt(page, 0, 0), gap);
    await expectDrop(page, gap, "yes");
    await page.keyboard.press("Escape");
    await expect(dropCell(page)).toHaveCount(0);
    // It is over, though the mouse is still down.
    await page.mouse.move(gap.x + 10, gap.y, { steps: 3 });
    await expect(dropCell(page)).toHaveCount(0);
    await page.mouse.up();
    await expectCells(page, MENUS);
    await expectNothingDone(page);
  });

  await test.step("in another page, and its own is shown again", async () => {
    await tab(page, "Raid › Marks").click();
    await dragTo(page, await cellAt(page, 0, 0, [1, 2]), await middleOf(tab(page, "Menus")));
    await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
    const gap = await cellAt(page, 1, 1);
    await page.mouse.move(gap.x, gap.y, { steps: 10 });
    await expectDrop(page, gap, "yes");
    await page.keyboard.press("Escape");
    await expect(tab(page, "Raid › Marks")).toHaveAttribute("aria-selected", "true");
    await page.mouse.up();
    await expectCells(page, [["Wolf", "Back"]]);
    await expectNothingDone(page);
  });

  await test.step("while a tab waits, which does not open its page later", async () => {
    await tab(page, "Menus").click();
    await dragTo(page, await cellAt(page, 0, 0), await middleOf(tab(page, "Combat")));
    await page.keyboard.press("Escape");
    await page.waitForTimeout(600);
    await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
    await page.mouse.up();
    await expectNothingDone(page);
  });
});

test("a button dropped out of the panel stays, and nothing is said", async ({ page }) => {
  await openButtons(page);
  const gap = await cellAt(page, 1, 1);
  await dragTo(page, await cellAt(page, 0, 0), gap);
  await expectDrop(page, gap, "yes");
  const out = await middleOf(card(page, "Map"));
  await page.mouse.move(out.x, out.y, { steps: 10 });
  await expect(dropCell(page)).toHaveCount(0);
  await page.mouse.up();
  await expectCells(page, MENUS);
  await expectNothingDone(page);
});

test("less than what makes a drag is a press, and so is the one after a drag", async ({ page }) => {
  await openButtons(page);
  const build = await cellAt(page, 0, 1);
  await dragTo(page, build, { x: build.x + 5, y: build.y });
  await expect(dropCell(page)).toHaveCount(0);
  await page.mouse.up();
  await expect(onPanel(page, "Build")).toHaveAttribute("aria-pressed", "true");
  await expectCells(page, MENUS);
  await expectNothingDone(page);

  await dragTo(page, build, await cellAt(page, 0, 2));
  await page.mouse.up();
  const after = [
    ["Map", FREE, "Build"],
    ["Heal", FREE, "Raid"],
  ];
  await expectCells(page, after);
  // The gap it was let go on would have put a new one: the four of the page and the one of the sidebar.
  await expect(rows(page)).toHaveCount(5);
  await onPanel(page, "Heal").click();
  await expect(card(page, "Heal")).toBeVisible();
  await expectCells(page, after);
});

for (const { name, label, from, to, message } of [
  {
    name: "from the sidebar to a page",
    label: "Lock",
    from: null,
    to: [0, 2],
    message: "A button does not go from the sidebar to a page, nor back.",
  },
  {
    name: "over two buttons",
    label: "Map",
    from: [0, 0],
    to: [1, 0],
    message: "It does not fit here: there is more than one button under it.",
  },
  { name: "with a part out of the page", label: "Map", from: [0, 0], to: [0, 2], message: "It does not fit here." },
  {
    name: "in the place of one that does not fit in its own",
    label: "Raid",
    from: [1, 2],
    to: [0, 0],
    message: "They cannot change places: they do not fit.",
  },
] satisfies { name: string; label: string; from: [number, number] | null; to: [number, number]; message: string }[]) {
  test(`a button is not moved ${name}, and it says why`, async ({ page }) => {
    await openButtons(page, WIDE);
    await expectCells(page, WIDE_CELLS);
    await onPanel(page, label).click();
    await expect(whyNot(page, label)).toHaveCount(0);
    const target = await cellAt(page, ...to);
    await dragTo(page, from === null ? await middleOf(onPanel(page, label)) : await cellAt(page, ...from), target);
    await expectDrop(page, target, "no");
    await page.mouse.up();
    await expect(whyNot(page, label)).toHaveText(message);
    await expect(dropCell(page)).toHaveCount(0);
    await expectCells(page, WIDE_CELLS);
    await expect(undoButton(page)).toBeDisabled();
    await expect(save(page)).toBeDisabled();
  });
}

test("a button of a page does not go to the sidebar", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  const lock = await middleOf(onPanel(page, "Lock"));
  await dragTo(page, await cellAt(page, 0, 0), lock);
  await expectDrop(page, lock, "no");
  await page.mouse.up();
  await expect(whyNot(page, "Map")).toHaveText("A button does not go from the sidebar to a page, nor back.");
  await expectCells(page, MENUS);
});

/** The backend with another button in the sidebar, Home, under Lock. */
function withHome(): FakeOptions {
  const { buttons } = DEFAULT_EDITOR.template;
  const home = buttons
    .filter(({ id }) => id === "lock")
    .map((lock): EditButton => ({ ...lock, id: "home", label: "Home", row: 1, tap: { kind: "app", action: "app.home" } }));
  return withTemplate({ buttons: [...buttons, ...home] });
}

test("the buttons of the sidebar are put in order by dragging them", async ({ page }) => {
  await openButtons(page, withHome());
  const home = await middleOf(onPanel(page, "Home"));
  await dragTo(page, await middleOf(onPanel(page, "Lock")), home);
  await expectDrop(page, home, "yes");
  await page.mouse.up();
  await expect.poll(async () => (await boxOf(onPanel(page, "Lock"))).y > (await boxOf(onPanel(page, "Home"))).y).toBe(true);
  const places = await savedPlaces(page);
  expect(places.Lock).toEqual({ place: { kind: "sidebar" }, row: 1, col: 0 });
  expect(places.Home).toEqual({ place: { kind: "sidebar" }, row: 0, col: 0 });
});

test("ctrl_and_arrows_move_it", async ({ page }) => {
  await openButtons(page);
  const map = onPanel(page, "Map");
  await map.focus();
  for (const { press, cells } of [
    // In the place of Build, to the gap, and in the place of Raid.
    { press: "ArrowRight", cells: [["Build", "Map", FREE], ["Heal", FREE, "Raid"]] },
    { press: "ArrowDown", cells: [["Build", FREE, FREE], ["Heal", "Map", "Raid"]] },
    { press: "ArrowRight", cells: [["Build", FREE, FREE], ["Heal", "Raid", "Map"]] },
    // The edge: nothing.
    { press: "ArrowRight", cells: [["Build", FREE, FREE], ["Heal", "Raid", "Map"]] },
    { press: "ArrowDown", cells: [["Build", FREE, FREE], ["Heal", "Raid", "Map"]] },
    { press: "ArrowUp", cells: [["Build", FREE, "Map"], ["Heal", "Raid", FREE]] },
    { press: "ArrowLeft", cells: [["Build", "Map", FREE], ["Heal", "Raid", FREE]] },
  ]) {
    await page.keyboard.press(`Control+${press}`);
    await expectCells(page, cells);
    await expect(map, press).toBeFocused();
    await expect(alert(page), press).toHaveCount(0);
  }
  await expect(map).toHaveAttribute("aria-pressed", "true");

  // An arrow alone moves nothing.
  await page.keyboard.press("ArrowLeft");
  // The five that moved it are undone one by one, and the two at the edge are not there.
  for (let time = 0; time < 5; time += 1) await undoButton(page).click();
  await expectCells(page, MENUS);
  await expect(undoButton(page)).toBeDisabled();
});

test("Ctrl and an arrow move a wide button one cell", async ({ page }) => {
  await openButtons(page, WIDE);
  await onPanel(page, "Map").focus();
  await page.keyboard.press("Control+ArrowRight");
  await expectCells(page, [
    [FREE, "Map", "Map"],
    ["Heal", "Build", "Raid"],
  ]);
  await expect(onPanel(page, "Map")).toBeFocused();
  await page.keyboard.press("Control+ArrowLeft");
  await expectCells(page, WIDE_CELLS);
  await expect(onPanel(page, "Map")).toBeFocused();
});

test("in the sidebar Ctrl and the arrows only go up and down", async ({ page }) => {
  await openButtons(page, withHome());
  const lock = onPanel(page, "Lock");
  await lock.focus();
  for (const press of ["ArrowLeft", "ArrowRight", "ArrowUp"]) await page.keyboard.press(`Control+${press}`);
  await expectNothingDone(page);
  await page.keyboard.press("Control+ArrowDown");
  await expect.poll(async () => (await boxOf(lock)).y > (await boxOf(onPanel(page, "Home"))).y).toBe(true);
  await expect(lock).toBeFocused();
  await expect(alert(page)).toHaveCount(0);

  const places = await savedPlaces(page);
  expect(places.Lock).toEqual({ place: { kind: "sidebar" }, row: 1, col: 0 });
  expect(places.Home).toEqual({ place: { kind: "sidebar" }, row: 0, col: 0 });
  await undoButton(page).click();
  await expect(undoButton(page), "it was the only step").toBeDisabled();
});

test("the tabs scroll while a button is dragged near their ends", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const [first] = template.pages;
  const names = Array.from({ length: 14 }, (_, n) => `p${n}`);
  await openButtons(
    page,
    withTemplate({
      pages: names.map((name, n) => ({ ...first, place: inPage(name), name: n === 0 ? "Menus" : null })),
      folders: [],
      buttons: names.map((name, n) => ({
        ...template.buttons[0],
        id: `b${n}`,
        label: n === 0 ? "Map" : `Key ${n}`,
        place: inPage(name),
      })),
    }),
  );
  /** How far the tabs are from their start and from their end. */
  const left = () => tabRow(page).evaluate((list) => list.scrollLeft);
  const right = () => tabRow(page).evaluate((list) => list.scrollWidth - list.clientWidth - list.scrollLeft);
  expect(await left()).toBe(0);
  expect(await right()).toBeGreaterThan(50);

  const { x, width } = await boxOf(tabRow(page));
  const { y } = await middleOf(tab(page, "Menus"));
  await dragTo(page, await cellAt(page, 0, 0), { x: x + width - 5, y });
  await expect.poll(right, { message: "to the end", timeout: 15_000 }).toBeLessThan(2);
  await page.mouse.move(x + 5, y, { steps: 10 });
  await expect.poll(left, { message: "to the start", timeout: 15_000 }).toBeLessThan(2);

  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
  await expect(onPanel(page, "Map")).toBeVisible();
  await expectNothingDone(page);
});

test("a template that is only to be read is not dragged", async ({ page }) => {
  await openButtons(page, { editor: { readOnly: true } });
  // Over another button: a gap takes nothing here.
  await dragTo(page, await cellAt(page, 0, 0), await cellAt(page, 0, 1));
  await expect(dropCell(page)).toHaveCount(0);
  await page.mouse.up();
  await onPanel(page, "Map").focus();
  await page.keyboard.press("Control+ArrowRight");
  // It goes on being looked at.
  await onPanel(page, "Heal").click();
  await expect(card(page, "Heal")).toBeVisible();
  await expectCells(page, MENUS);
  await expect(undoButton(page)).toBeDisabled();
  await expect(dropCell(page)).toHaveCount(0);
});

test("a long list of steps goes on scrolling while one is held near its end", async ({ page }) => {
  await openButtons(page, withSteps([..."abcdefghijklmnop"].map((key) => tapOne(key))));
  await onPanel(page, "Map").click();
  const list = card(page, "Map").getByRole("list", { name: "Steps of the macro", exact: true });
  const above = () => list.evaluate((box) => box.scrollTop);
  const below = () => list.evaluate((box) => box.scrollHeight - box.clientHeight - box.scrollTop);
  expect(await above()).toBe(0);
  expect(await below()).toBeGreaterThan(200);

  const { y, height } = await boxOf(list);
  const { x } = await grab(page, "Map", 1);
  // Held still there, as a finger does.
  await page.mouse.move(x, y + height - 5, { steps: 10 });
  await expect.poll(below, { message: "to the end" }).toBeLessThan(2);
  const [line, last] = [await boxOf(dropLine(page)), await boxOf(macroRow(page, "Map", 16))];
  expect(line.y, "the line goes with the rows").toBeGreaterThan(last.y + last.height / 2 - 4);
  await page.mouse.up();
  await expect(stepKey(macroRow(page, "Map", 16))).toHaveText("A");
  await expect(stepKey(macroRow(page, "Map", 1))).toHaveText("B");

  const again = await grab(page, "Map", 16);
  await page.mouse.move(again.x, y + 5, { steps: 10 });
  await expect.poll(above, { message: "to the start" }).toBeLessThan(2);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(stepKey(macroRow(page, "Map", 16))).toHaveText("A");
});

test.describe("with a finger", () => {
  test.use({ hasTouch: true });

  /** Puts a finger on `from`, takes it to `to` little by little and lifts it. */
  async function fingerFrom(page: Page, from: Point, to: Point): Promise<void> {
    const cdp = await page.context().newCDPSession(page);
    const touch = (type: "touchStart" | "touchMove" | "touchEnd", ...touchPoints: Point[]) =>
      cdp.send("Input.dispatchTouchEvent", { type, touchPoints });
    await touch("touchStart", from);
    for (let n = 1; n <= 10; n += 1) {
      await touch("touchMove", { x: from.x + ((to.x - from.x) * n) / 10, y: from.y + ((to.y - from.y) * n) / 10 });
    }
    await touch("touchEnd");
  }

  test("a step is dragged by its handle", async ({ page }) => {
    await page.setViewportSize({ width: 1040, height: 1200 });
    await openButtons(page, withSteps([tapOne("i"), tapOne("k"), tapOne("l")]));
    await onPanel(page, "Map").click();
    const last = await boxOf(macroRow(page, "Map", 3));
    const from = await middleOf(grip(macroRow(page, "Map", 1)));
    await fingerFrom(page, from, { x: from.x, y: last.y + last.height - 2 });
    await expectSteps(page, "Map", [{ key: "K" }, { key: "L" }, { key: "I" }]);
  });

  test("a button is dragged to a gap of another page", async ({ page }) => {
    await openButtons(page);
    await tab(page, "Raid › Marks").click();
    const cdp = await page.context().newCDPSession(page);
    const touch = (type: "touchStart" | "touchMove" | "touchEnd", ...touchPoints: Point[]) =>
      cdp.send("Input.dispatchTouchEvent", { type, touchPoints });
    const [from, over] = [await cellAt(page, 0, 0, [1, 2]), await middleOf(tab(page, "Menus"))];
    await touch("touchStart", from);
    await touch("touchMove", { x: from.x, y: from.y - 20 });
    await touch("touchMove", over);
    // The button that is touched is not on the page any more.
    await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
    const gap = await cellAt(page, 1, 1);
    await touch("touchMove", { x: gap.x, y: gap.y - 10 });
    await touch("touchMove", gap);
    await expectDrop(page, gap, "yes");
    await touch("touchEnd");
    await expectCells(page, [
      ["Map", "Build", FREE],
      ["Heal", "Wolf", "Raid"],
    ]);
  });

  test("a button is dragged to a gap", async ({ page }) => {
    await openButtons(page);
    await fingerFrom(page, await cellAt(page, 0, 0), await cellAt(page, 1, 1));
    await expectCells(page, [
      [FREE, "Build", FREE],
      ["Heal", "Map", "Raid"],
    ]);
  });

  test("the_corner_is_pulled_with_a_finger", async ({ page }) => {
    await openButtons(page);
    await onPanel(page, "Build").click();
    await expect(corner(page)).toHaveCount(1);
    await fingerFrom(page, await middleOf(corner(page)), await cellAt(page, 1, 1));
    await expectCells(page, TALL_BUILD);
    await undoButton(page).click();
    await expectCells(page, MENUS);
    await expect(undoButton(page), "it was one step").toBeDisabled();
  });
});

// --- The size of a button, and a copy of it ---

const SIZES: SizeButton[] = ["One row less", "One row more", "One column less", "One column more"];
/** How large the button `label` is, in its look, and what changes it. */
const sizeOf = (page: Page, label: string): Locator =>
  card(page, label).getByRole("tabpanel").getByRole("group", { name: "Size", exact: true });
const sizeStep = (page: Page, label: string, name: SizeButton): Locator =>
  sizeOf(page, label).getByRole("button", { name, exact: true });
/** What is pulled to change the size of the button chosen. */
const corner = (page: Page): Locator => panel(page).locator("[data-corner]");
/** Beside its name: a step of a macro is duplicated too. */
const duplicateButton = (page: Page, label: string): Locator =>
  card(page, label).locator(".editor-card__top").getByRole("button", { name: "Duplicate", exact: true });

const PAGE_ENDS = "It cannot be that large: the page ends there.";
const inTheWay = (label: string): string => `It cannot be that large: ${label} is in the way.`;
const ONE_CELL = "A button takes one cell at least.";
const SIDEBAR_SIZE = "The buttons of the sidebar are all of one size.";
const NO_GAP = "There is no gap for a copy on this page.";
const SIDEBAR_FULL = "There is no room for another button in the sidebar.";
/** Why one of the sidebar has no size in its look. */
const ONLY_IN_PAGES = "In the sidebar the size cannot be changed: its buttons share the height.";

/** What makes any button one that quits, with nothing of its own. */
const QUITS: Partial<EditButton> = { tap: { kind: "app", action: "app.quit" }, look: NO_LOOK };

/** The first page with Build in its two rows. */
const TALL_BUILD = [
  ["Map", "Build", FREE],
  ["Heal", "Build", "Raid"],
];
/** And with Build in the last two columns. */
const WIDE_BUILD = [
  ["Map", "Build", "Build"],
  ["Heal", FREE, "Raid"],
];

/** Checks how many rows and columns the card says that a button takes. */
async function expectSpans(page: Page, label: string, rowSpan: number, colSpan: number): Promise<void> {
  await expect(sizeOf(page, label)).toHaveText(new RegExp(`Height\\D*${rowSpan}(?!\\d).*Width\\D*${colSpan}(?!\\d)`, "s"));
}

/** Checks that what is marked reaches the point, and whether the button can be that large. */
async function expectReach(page: Page, point: Point, fits: "yes" | "no"): Promise<void> {
  const seen = () =>
    dropCell(page).evaluateAll((all, { x, y }) => {
      const isThere = all.some((one) => {
        const box = one.getBoundingClientRect();
        return x > box.left && x < box.right && y > box.top && y < box.bottom;
      });
      return { isThere, says: [...new Set(all.map((one) => one.getAttribute("data-drop")))] };
    }, point);
  await expect.poll(seen).toEqual({ isThere: true, says: [fits] });
}

test("the_size_changes_with_its_buttons", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Build");
  await expectSpans(page, "Build", 1, 1);
  await sizeStep(page, "Build", "One row more").click();
  await expectSpans(page, "Build", 2, 1);
  await expectCells(page, TALL_BUILD);
  await sizeStep(page, "Build", "One row less").click();
  await expectCells(page, MENUS);
  await sizeStep(page, "Build", "One column more").click();
  await expectSpans(page, "Build", 1, 2);
  await expectCells(page, WIDE_BUILD);
  await expect(lookTab(page, "Build"), "it is still what is looked at").toHaveAttribute("aria-selected", "true");
  const sent = await savedTemplate(page);
  const build = find(DEFAULT_EDITOR.template, "build");
  expect(find(sent, "build")).toEqual({ ...build, colSpan: 2 });
  expect(sent.pages, "the page is as large as it was").toEqual(DEFAULT_EDITOR.template.pages);
  // Each press is a step.
  await undoButton(page).click();
  await expectCells(page, MENUS);
  await undoButton(page).click();
  await expectCells(page, TALL_BUILD);
  await sizeStep(page, "Build", "One row less").click();
  await sizeStep(page, "Build", "One column more").click();
  await sizeStep(page, "Build", "One column less").click();
  await expectSpans(page, "Build", 1, 1);
  await expectCells(page, MENUS);
});

test("the_corner_changes_the_size_and_does_not_move_it", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").click();
  await expect(corner(page), "only the one that is chosen has it").toHaveCount(1);
  await expect(onPanel(page, "Build").locator("[data-corner]")).toHaveCount(1);
  const below = await cellAt(page, 1, 1);
  await dragTo(page, await middleOf(corner(page)), below);
  await expectReach(page, below, "yes");
  await expect(undoButton(page), "nothing changes until it is let go").toBeDisabled();
  await page.mouse.up();
  await expectCells(page, TALL_BUILD);
  await expect(dropCell(page)).toHaveCount(0);
  await expect(card(page, "Build")).toBeVisible();
  await expect(rows(page), "nor is there a new button in the gap").toHaveCount(5);

  // Back to one cell, and to the other side.
  await dragTo(page, await middleOf(corner(page)), await cellAt(page, 0, 1));
  await page.mouse.up();
  await expectCells(page, MENUS);
  await dragTo(page, await middleOf(corner(page)), await cellAt(page, 0, 2));
  await page.mouse.up();
  await expectCells(page, WIDE_BUILD);
  expect(find(await savedTemplate(page), "build")).toMatchObject({ row: 0, col: 1, rowSpan: 1, colSpan: 2 });
});

test("the corner over another button changes nothing, and says which one", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").click();
  const raid = await cellAt(page, 1, 2);
  await dragTo(page, await middleOf(corner(page)), raid);
  await expectReach(page, raid, "no");
  await page.mouse.up();
  await expect(whyNot(page, "Build")).toHaveText(inTheWay("Raid"));
  await expectCells(page, MENUS);
  await expect(undoButton(page)).toBeDisabled();
});

test("the corner is pulled as it is, by a mouse that is out of it at once and little into the next cell", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").click();
  const from = await middleOf(corner(page));
  const build = await boxOf(onPanel(page, "Build"));
  // A few pixels over the edge are not another cell.
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(build.x + build.width + 12, from.y);
  await expectReach(page, await cellAt(page, 0, 1), "yes");
  await page.mouse.up();
  await expectCells(page, MENUS);
  await expect(undoButton(page)).toBeDisabled();
  // Out of the page it does not fit, and nothing makes room for what is marked.
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  const last = await cellAt(page, 0, 2);
  await page.mouse.move(last.x + build.width, from.y);
  await expectReach(page, last, "no");
  expect(await boxOf(onPanel(page, "Build"))).toEqual(build);
  await page.mouse.up();
  await expect(whyNot(page, "Build")).toHaveText(PAGE_ENDS);
  await expectCells(page, MENUS);
});

test("a press on the corner changes nothing", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").click();
  // Choosing a button takes away what was said of it, and the corner is of the one chosen already: a press on it
  // is not one on the button.
  await page.keyboard.press("Control+Shift+ArrowLeft");
  await expect(whyNot(page, "Build")).toHaveText(ONE_CELL);
  const { x, y } = await middleOf(corner(page));
  await page.mouse.click(x, y);
  await isPainted(page);
  await expect(whyNot(page, "Build")).toHaveText(ONE_CELL);
  await expect(onPanel(page, "Build")).toHaveAttribute("aria-pressed", "true");
  await expectCells(page, MENUS);
  await expect(undoButton(page)).toBeDisabled();
});

test("escape_leaves_the_size", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").click();
  const below = await cellAt(page, 1, 1);
  await dragTo(page, await middleOf(corner(page)), below);
  await expectReach(page, below, "yes");
  await page.keyboard.press("Escape");
  await expect(dropCell(page)).toHaveCount(0);
  // It is over, though the mouse is still down.
  await page.mouse.move(below.x + 10, below.y, { steps: 3 });
  await expect(dropCell(page)).toHaveCount(0);
  await page.mouse.up();
  await expectCells(page, MENUS);
  await expectNothingDone(page);
});

test("ctrl_shift_and_arrows_change_the_size", async ({ page }) => {
  await openButtons(page);
  const build = onPanel(page, "Build");
  await build.focus();
  for (const { press, cells, says } of [
    { press: "ArrowDown", cells: TALL_BUILD, says: null },
    { press: "ArrowDown", cells: TALL_BUILD, says: PAGE_ENDS },
    { press: "ArrowUp", cells: MENUS, says: null },
    { press: "ArrowUp", cells: MENUS, says: ONE_CELL },
    { press: "ArrowRight", cells: WIDE_BUILD, says: null },
    { press: "ArrowRight", cells: WIDE_BUILD, says: PAGE_ENDS },
    { press: "ArrowLeft", cells: MENUS, says: null },
    { press: "ArrowLeft", cells: MENUS, says: ONE_CELL },
  ]) {
    await page.keyboard.press(`Control+Shift+${press}`);
    await expectCells(page, cells);
    await expect(build, press).toBeFocused();
    if (says === null) await expect(whyNot(page, "Build"), press).toHaveCount(0);
    else await expect(whyNot(page, "Build"), press).toHaveText(says);
  }
  // The four that changed it are undone one by one, and those that could not are not there.
  for (let time = 0; time < 4; time += 1) await undoButton(page).click();
  await expectCells(page, MENUS);
  await expect(undoButton(page)).toBeDisabled();
});

test("ctrl_and_arrows_still_move_it", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").focus();
  await page.keyboard.press("Control+Shift+ArrowRight");
  await expectCells(page, WIDE_BUILD);
  await page.keyboard.press("Control+ArrowLeft");
  await expectCells(page, [
    ["Build", "Build", "Map"],
    ["Heal", FREE, "Raid"],
  ]);
  await expect(onPanel(page, "Build")).toBeFocused();
  expect(find(await savedTemplate(page), "build")).toMatchObject({ row: 0, col: 0, rowSpan: 1, colSpan: 2 });
});

test("what_is_in_the_way_is_named", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Map");
  await sizeStep(page, "Map", "One column more").click();
  await expect(whyNot(page, "Map")).toHaveText(inTheWay("Build"));
  await sizeStep(page, "Map", "One row more").click();
  await expect(whyNot(page, "Map")).toHaveText(inTheWay("Heal"));
  await expectSpans(page, "Map", 1, 1);
  await expectCells(page, MENUS);
  await expect(undoButton(page)).toBeDisabled();

  await openLook(page, "Raid");
  await expect(whyNot(page, "Raid"), "it was of the other one").toHaveCount(0);
  for (const name of ["One row more", "One column more"] as const) {
    await sizeStep(page, "Raid", name).click();
    await expect(whyNot(page, "Raid"), name).toHaveText(PAGE_ENDS);
  }
  await expectCells(page, MENUS);
});

test("in the sidebar a button has no size, and says why", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Lock");
  await expect(iconRow(page, "Lock")).toBeVisible();
  await expect(sizeOf(page, "Lock")).toHaveCount(0);
  await expect(corner(page)).toHaveCount(0);
  await onPanel(page, "Lock").focus();
  await page.keyboard.press("Control+Shift+ArrowDown");
  await expect(whyNot(page, "Lock")).toHaveText(SIDEBAR_SIZE);
  await expect(undoButton(page)).toBeDisabled();
});

test("the look of a button of the sidebar says that there they are all of one size", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Lock");
  // One line says all that it does not have, and the size is in it: two would say it twice.
  await expect(card(page, "Lock").getByRole("tabpanel").locator(".editor__hint")).toHaveText([/sidebar.*size/]);
  await openLook(page, "Map");
  await expect(card(page, "Map").getByRole("tabpanel").locator(".editor__hint"), "one of a page has its own").toHaveCount(0);
});

test("duplicating a button and taking it away are two signs that say what they are", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  for (const [sign, name] of [
    [duplicateButton(page, "Map"), "Duplicate"],
    [removeButton(page, "Map"), "Remove the button"],
  ] as const) {
    await expect(sign).toHaveAttribute("title", name);
    await expect(sign.locator("svg.editor__sign")).toBeVisible();
    await expect(sign, "it is not written").toHaveText("");
  }
});

test("a_copy_is_chosen_and_undone", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await duplicateButton(page, "Map").click();
  const copied = [
    ["Map", "Build", "Map"],
    ["Heal", FREE, "Raid"],
  ];
  await expectCells(page, copied);
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  await expect(small(page, "map")).toHaveAttribute("aria-pressed", "false");
  await expect(small(page, "button_1").locator(".editor-icon"), "with its icon").toHaveCount(1);
  await expect(nameField(page, "Map")).toHaveValue("Map");

  await undoButton(page).click();
  await expectCells(page, MENUS);
  await expect(small(page, "map")).toHaveAttribute("aria-pressed", "true");
  await expect(undoButton(page), "it was one step").toBeDisabled();
  await redoButton(page).click();
  await expectCells(page, copied);
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  const sent = await savedTemplate(page);
  expect(find(sent, "button_1")).toEqual({ ...find(sent, "map"), id: "button_1", row: 0, col: 2, copyOf: "map" });
  expect(find(sent, "map")).toEqual(find(DEFAULT_EDITOR.template, "map"));
});

test("a copy that does not fit is of one cell, and without a gap it is said", async ({ page }) => {
  await openButtons(page, WIDE);
  await onPanel(page, "Map").click();
  await duplicateButton(page, "Map").click();
  const full = [
    ["Map", "Map", "Map"],
    ["Heal", "Build", "Raid"],
  ];
  await expectCells(page, full);
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  await duplicateButton(page, "Map").click();
  await expect(whyNot(page, "Map")).toHaveText(NO_GAP);
  await expectCells(page, full);
  const { buttons } = await savedTemplate(page);
  expect(buttons).toHaveLength(DEFAULT_EDITOR.template.buttons.length + 1);
  expect(buttons.find(({ id }) => id === "button_1")).toMatchObject({ row: 0, col: 2, rowSpan: 1, colSpan: 1 });
});

test("changing_the_copy_leaves_the_first", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await duplicateButton(page, "Map").click();
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  await nameField(page, "Map").fill("Atlas");
  await giveKey(page, "Atlas", "n");
  await openLook(page, "Atlas");
  await removeIcon(page, "Atlas").click();
  const map = find(DEFAULT_EDITOR.template, "map");
  const both = await savedTemplate(page);
  expect(find(both, "map")).toEqual(map);
  expect(find(both, "button_1")).toMatchObject({ label: "Atlas", tap: { kind: "keys", keys: ["n"] }, look: NO_LOOK });

  // Nor does the copy need the first one.
  await onPanel(page, "Map").click();
  await removeButton(page, "Map").click();
  await expectCells(page, [
    [FREE, "Build", "Atlas"],
    ["Heal", FREE, "Raid"],
  ]);
  const alone = await savedTemplate(page);
  expect(find(alone, "map")).toBeUndefined();
  expect(find(alone, "button_1")).toMatchObject({ label: "Atlas", row: 0, col: 2 });
});

/** The rows of the look of a button, by their names. */
const lookRows = (page: Page, label: string): Promise<string[]> =>
  card(page, label)
    .getByRole("tabpanel")
    .getByRole("group")
    .evaluateAll((all) =>
      all
        .filter((group) => group.parentElement?.closest('[role="group"]') === null)
        .map((group) => document.getElementById(group.getAttribute("aria-labelledby") ?? "")?.textContent ?? group.getAttribute("aria-label") ?? ""),
    );

test("the_sidebar_offers_every_row_but_the_size", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Map");
  const all = await lookRows(page, "Map");
  expect(all).toEqual(expect.arrayContaining(["Icon", "Image", "Name", "Size", "Tone", "Colours"]));
  await expect(card(page, "Map").locator(".look-panel__why"), "one of a page has them all").toHaveCount(0);

  await openLook(page, "Lock");
  expect(await lookRows(page, "Lock")).toEqual(all.filter((name) => name !== "Size"));
  await expect(card(page, "Lock").locator(".look-panel__why")).toHaveText(ONLY_IN_PAGES);
  // And they are to be used.
  await expect(chooseIcon(page, "Lock")).toBeEnabled();
  await expect(chooseImage(page, "Lock")).toBeEnabled();
  await expect(coloursOf(page, "Lock")).toHaveCount(COLOURS.length);
  await toneOf(page, "Lock", "Danger").click();
  await openColour(page, "Lock", "Border");
  await writeIn(codeOf(page, "Border"), "#405060");
  await closeColour(page, "Border");
  await nameShown(page, "Lock").click();
  const was = find(DEFAULT_EDITOR.template, "lock")!;
  const sent = await savedTemplate(page);
  expect(find(sent, "lock")).toEqual({ ...was, look: { ...was.look, hideLabel: true, tone: "danger", style: { [BORDER]: "#405060" } } });
  expect(sent.buttons.filter(({ id }) => id !== "lock"), "and no other").toEqual(
    DEFAULT_EDITOR.template.buttons.filter(({ id }) => id !== "lock"),
  );
});

for (const [where, id, has] of [
  ["on a page", "open_raid", ["Icon", "Image", "Name", "Size", "Tone", "Colours"]],
  ["in the sidebar", "lock", ["Icon", "Image", "Name", "Tone", "Colours"]],
] as const) {
  test(`quit_offers_what_the_others_do, ${where}`, async ({ page }) => {
    // What opened Raid may be the one that quits: Build opens it then, or it could not be saved.
    const opens: EditAction = { kind: "app", action: "app.open_folder:raid" };
    const { editor } = withButtons({ build: { longPress: opens }, [id]: { ...QUITS, label: "Leave" } });
    const folder = { key: "editor/", label: "editor/" };
    await openButtons(page, { templates: { active: folder, user: [folder] }, editor: { ...editor, picks: [OWN_FIRE] } });
    await openLook(page, "Leave");
    expect((await lookRows(page, "Leave")).sort()).toEqual([...has].sort());
    await expect(card(page, "Leave").getByRole("tabpanel"), "nor is it said that it looks always the same").not.toContainText(/quit/i);
    await expect(warnings(page, "Leave")).toHaveText("");
    // It starts in its red, and what is changed goes over it.
    await expectDrawn(page, onPanel(page, "Leave"), "backgroundColor", colourIn(defaultTheme.vars, "color.quit.background"));
    await chooseIcon(page, "Leave").click();
    await iconCalled(page, "lucide:swords").click();
    await putImage(page, "Leave");
    await toneOf(page, "Leave", "Success").click();
    await expectDrawn(page, onPanel(page, "Leave"), "backgroundColor", colourIn(defaultTheme.tones.success, REST));
    await openColour(page, "Leave", "Background");
    await writeIn(codeOf(page, "Background"), "#102030");
    await closeColour(page, "Background");
    await expectDrawn(page, onPanel(page, "Leave"), "backgroundColor", "#102030");
    await nameShown(page, "Leave").click();
    await expect(onPanel(page, "Leave"), "it is still called so").toBeVisible();
    expect(find(await savedTemplate(page), id)).toMatchObject({
      ...QUITS,
      label: "Leave",
      look: {
        ...NO_LOOK,
        icon: { kind: "named", name: "lucide:swords" },
        image: { kind: "new", id: 1 },
        hideLabel: true,
        tone: "success",
        style: { [REST]: "#102030" },
      },
    });
    // Undone to the end, it is red again.
    for (let steps = 0; steps < 5; steps += 1) await undoButton(page).click();
    await expect(undoButton(page)).toBeDisabled();
    await expectDrawn(page, onPanel(page, "Leave"), "backgroundColor", colourIn(defaultTheme.vars, "color.quit.background"));
  });
}

test("a button that quits changes its size on a page", async ({ page }) => {
  // With a gap to its left and another one below. It takes the place of what opened Raid, which Build opens now.
  const opens: EditAction = { kind: "app", action: "app.open_folder:raid" };
  await openButtons(
    page,
    withButtons({ open_raid: { ...QUITS, label: "Leave", row: 0, col: 2 }, build: { row: 1, col: 1, longPress: opens } }),
  );
  await openLook(page, "Leave");
  await sizeStep(page, "Leave", "One row more").click();
  await expectSpans(page, "Leave", 2, 1);
  await expectCells(page, [
    ["Map", FREE, "Leave"],
    ["Heal", "Build", "Leave"],
  ]);
  // It is duplicated as any other: there is only room for a small one.
  await duplicateButton(page, "Leave").click();
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  expect(find(await savedTemplate(page), "button_1")).toMatchObject({ ...QUITS, row: 0, col: 1, rowSpan: 1, colSpan: 1 });
});

test("a_dressed_sidebar_button_and_quit_are_duplicated", async ({ page }) => {
  const look: ButtonLook = {
    ...NO_LOOK,
    icon: { kind: "named", name: "lucide:sword" },
    image: FIRE,
    tone: "danger",
    style: { [BORDER]: "#405060" },
    hideLabel: true,
  };
  for (const its of [{ look }, { ...QUITS, look }] satisfies Partial<EditButton>[]) {
    const one = await page.context().newPage();
    const { editor } = withButton("lock", { ...its, label: "Side" });
    await openButtons(one, { editor: { ...editor, limits: { maxSidebar: 3 }, images: { [FIRE.path]: { uri: FIRE_DRAWN, mask: false } } } });
    await onPanel(one, "Side").first().click();
    await duplicateButton(one, "Side").click();
    await expect(small(one, "button_1")).toHaveAttribute("aria-pressed", "true");
    for (const what of ["backgroundColor", "borderTopColor"] as const) {
      expect(await drawnWith(small(one, "button_1"), what), what).toBe(await drawnWith(small(one, "lock"), what));
    }
    await expect(small(one, "button_1").locator(".editor-panel__image")).toHaveAttribute("src", FIRE_DRAWN);
    const sent = await savedTemplate(one);
    expect(find(sent, "button_1")).toEqual({ ...find(sent, "lock"), id: "button_1", row: 1, copyOf: "lock" });
    expect(find(sent, "button_1")?.look).toEqual(look);
    await one.close();
  }
});

test("a_button_of_the_sidebar_is_duplicated", async ({ page }) => {
  await openButtons(page, withTemplate({}, { maxSidebar: 2 }));
  await onPanel(page, "Lock").click();
  await duplicateButton(page, "Lock").click();
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  await expect.poll(async () => (await boxOf(small(page, "button_1"))).y > (await boxOf(small(page, "lock"))).y).toBe(true);
  // There is no room for a third.
  await duplicateButton(page, "Lock").click();
  await expect(whyNot(page, "Lock")).toHaveText(SIDEBAR_FULL);
  await expectCells(page, MENUS);
  const sent = await savedTemplate(page);
  expect(sent.buttons).toHaveLength(DEFAULT_EDITOR.template.buttons.length + 1);
  expect(find(sent, "button_1")).toEqual({ ...find(sent, "lock"), id: "button_1", row: 1, copyOf: "lock" });
});

const inGesture = (page: Page, label: string): Locator => card(page, label).getByRole("tabpanel");
const copyOf = (page: Page, label: string): Locator =>
  inGesture(page, label).getByRole("button", { name: "Copy", exact: true });
const pasteOf = (page: Page, label: string): Locator =>
  inGesture(page, label).getByRole("button", { name: "Paste", exact: true });
/** Why it cannot be pasted, in its line. */
const pasteWhy = (page: Page, label: string): Locator => inGesture(page, label).locator(".editor__paste-why");
/** What says that something was copied; the panel may have other things to say. */
const copiedNote = (page: Page): Locator =>
  page.getByRole("tabpanel").getByRole("status").filter({ hasText: "Copied:" });

const NOT_COPIED = "Nothing has been copied yet.";
const notIn = (id: string): string => `This template does not have ${id}.`;

/** Copies what the gesture shown of `label` does, which is said as `says`. */
async function copy(page: Page, label: string, says: string): Promise<void> {
  await copyOf(page, label).click();
  await expect(copiedNote(page)).toHaveText(`Copied: ${says}`);
}

/** Checks that nothing can be pasted there, that `why` is said, and that pressing on it changes nothing. */
async function expectNoPaste(page: Page, label: string, why: string | RegExp): Promise<void> {
  await expect(pasteOf(page, label)).toHaveAttribute("aria-disabled", "true");
  await expect(pasteWhy(page, label)).toHaveText(why);
  const does = await gestureTabs(page, label).allTextContents();
  const couldUndo = await undoButton(page).isEnabled();
  await pasteOf(page, label).click({ force: true });
  await expect(gestureTabs(page, label)).toHaveText(does);
  expect(await undoButton(page).isEnabled(), "there is no new step to undo").toBe(couldUndo);
}

/** Checks that what was copied can be pasted there, and that no reason is said. */
async function expectPaste(page: Page, label: string): Promise<void> {
  await expect(pasteOf(page, label)).toBeEnabled();
  await expect(pasteWhy(page, label)).toHaveCount(0);
}

/** The macro of these tests, how it is said, and its rows. */
const COMBO: EditAction = { kind: "steps", steps: [holdOne("i", 500), waitFor(200), tapOne("k")] };
const COMBO_SAYS = "3 steps: I for 500 ms → wait 200 ms → K";
const COMBO_ROWS: Shown[] = [{ key: "I", held: 500 }, { wait: 200 }, { key: "K" }];

test("a_macro_goes_from_one_template_to_another", async ({ page }) => {
  await openButtons(page, { ...TWO, ...withButton("map", { tap: COMBO }) });
  await onPanel(page, "Map").click();
  await copy(page, "Map", COMBO_SAYS);

  await emitTemplatePicked(page, "other.yaml");
  await onPanel(page, "Chart").click();
  await expect(gestureTab(page, "Chart", "Tap")).toHaveText(/^Tap\s*M$/);
  await expectPaste(page, "Chart");
  await pasteOf(page, "Chart").click();
  await expectPressed(whatItDoes(page, "Chart"), "Macro");
  await expectSteps(page, "Chart", COMBO_ROWS);
  expect((await savedButton(page, "Chart")).tap).toEqual(COMBO);
  expect(await argsOf(page, "save_edit")).toMatchObject([{ key: "other.yaml" }]);

  // It is loose: changed there, the first one stays, and so does what was copied.
  await doing(macroRow(page, "Chart", 2), "Remove").click();
  await expectSteps(page, "Chart", [{ key: "I", held: 500 }, { key: "K" }]);
  expect((await savedButton(page, "Chart")).tap).toEqual({ kind: "steps", steps: [holdOne("i", 500), tapOne("k")] });
  await emitTemplatePicked(page, "editor.yaml");
  await onPanel(page, "Map").click();
  await expectSteps(page, "Map", COMBO_ROWS);
  await onPanel(page, "Build").click();
  await pasteOf(page, "Build").click();
  await expectSteps(page, "Build", COMBO_ROWS);
});

test("a copy is pasted in another button, without the name or the icon", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await copy(page, "Map", "M");
  await onPanel(page, "Build").click();
  await pasteOf(page, "Build").click();
  await expect(keyOf(page, "Build")).toHaveText("M");
  await expect(row(page, "Build")).toHaveText(/^Build\s*M$/);

  const build = DEFAULT_EDITOR.template.buttons.find(({ id }) => id === "build");
  expect(await savedButton(page, "Build")).toEqual({ ...build, tap: { kind: "keys", keys: ["m"] } });
});

test("a copy goes from one gesture to another, and leaves the rest of the button", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Heal").click();
  await goToGesture(page, "Heal", "Long press");
  await copy(page, "Heal", "Shift + 8");
  await goToGesture(page, "Heal", "Double tap");
  await pasteOf(page, "Heal").click();
  await expect(gestureTab(page, "Heal", "Double tap")).toHaveAttribute("aria-selected", "true");
  await expect(gestureTabs(page, "Heal")).toHaveText([
    /^Tap\s*Shift \+ 7$/,
    /^Long press\s*Shift \+ 8$/,
    /^Double tap\s*Shift \+ 8$/,
    /^Look/,
  ]);
  expect(await savedButton(page, "Heal")).toMatchObject({
    tap: { kind: "keys", keys: ["shift+7"] },
    longPress: { kind: "keys", keys: ["shift+8"] },
    doubleTap: { kind: "keys", keys: ["shift+8"] },
  });
});

test("how a key is pressed is copied with it", async ({ page }) => {
  const tap: EditAction = { kind: "loop", steps: [tapOne("m")], asKeys: true, everyMs: 700 };
  await openButtons(page, withButton("map", { tap }));
  await onPanel(page, "Map").click();
  await copy(page, "Map", "M · on a loop every 700 ms");
  await onPanel(page, "Build").click();
  await pasteOf(page, "Build").click();
  await expectPressed(howPressed(page, "Build"), "On a loop");
  await expect(everyMs(page, "Build")).toHaveValue("700");
  expect((await savedButton(page, "Build")).tap).toEqual(tap);
});

test("a change of the original does not change the copy, nor one of the copy the original", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await copy(page, "Map", "M");
  await changeMap(page);
  await onPanel(page, "Build").click();
  await pasteOf(page, "Build").click();
  await expect(keyOf(page, "Build")).toHaveText("M");

  await keyOf(page, "Build").click();
  await page.keyboard.press("j");
  await expect(keyOf(page, "Build")).toHaveText("J");
  await expect(row(page, "Map")).toHaveText(/^Map\s*H$/);
  await onPanel(page, "Heal").click();
  await pasteOf(page, "Heal").click();
  await expect(keyOf(page, "Heal")).toHaveText("M");
});

test("each paste is undone alone, at once", async ({ page }) => {
  await openButtons(page, withButton("map", { tap: COMBO }));
  await onPanel(page, "Map").click();
  await copy(page, "Map", COMBO_SAYS);
  await expect(undoButton(page), "copying is nothing to undo").toBeDisabled();
  await expect(save(page)).toBeDisabled();
  for (const label of ["Build", "Heal"]) {
    await onPanel(page, label).click();
    await pasteOf(page, label).click();
    await expectSteps(page, label, COMBO_ROWS);
  }

  await undoButton(page).click();
  await expect(gestureTab(page, "Heal", "Tap")).toHaveText(/^Tap\s*Shift \+ 7$/);
  await expect(keyOf(page, "Heal")).toHaveText("Shift + 7");
  await expect(row(page, "Build")).toContainText(COMBO_SAYS);
  await undoButton(page).click();
  await expect(keyOf(page, "Build")).toHaveText("B");
  await expect(undoButton(page)).toBeDisabled();
  await expect(save(page)).toBeDisabled();

  await redoButton(page).click();
  await expectSteps(page, "Build", COMBO_ROWS);
});

test("what is pasted takes the place of a kind that was asked for and has nothing yet", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await copy(page, "Map", "M");
  await onPanel(page, "Build").click();
  for (const [gesture, kind] of [
    ["Long press", "Key"],
    ["Double tap", "Macro"],
  ] as const) {
    await goToGesture(page, "Build", gesture);
    await kindOf(page, "Build", kind).click();
    await expectPressed(whatItDoes(page, "Build"), kind);
    await pasteOf(page, "Build").click();
    await expect(gestureTab(page, "Build", gesture)).toHaveText(new RegExp(`^${gesture}\\s*M$`));
    await expectPressed(whatItDoes(page, "Build"), "Key");
    await expect(keyOf(page, "Build")).toHaveText("M");
  }
});

test("while nothing has been copied it cannot be pasted, and only its title says why", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Build").click();
  const nothingYet = async () => {
    await expect(pasteOf(page, "Build")).toHaveAttribute("aria-disabled", "true");
    await expect(pasteOf(page, "Build")).toHaveAttribute("title", NOT_COPIED);
    await expect(pasteWhy(page, "Build")).toHaveCount(0);
    await expect(line(page, "Build", NOT_COPIED)).toHaveCount(0);
  };
  await nothingYet();
  await pasteOf(page, "Build").click({ force: true });
  await expect(keyOf(page, "Build")).toHaveText("B");
  await expect(undoButton(page)).toBeDisabled();

  // Nor is there anything to copy in a gesture that does nothing.
  await goToGesture(page, "Build", "Long press");
  await expect(copyOf(page, "Build")).toBeDisabled();
  await copyOf(page, "Build").click({ force: true });
  await expect(copiedNote(page)).toHaveCount(0);
  await nothingYet();

  await goToGesture(page, "Build", "Tap");
  await expect(copyOf(page, "Build")).toBeEnabled();
  await copy(page, "Build", "B");
  await expectPaste(page, "Build");
  await expect(pasteOf(page, "Build")).not.toHaveAttribute("title", NOT_COPIED);
});

/** `other` with only the first page: neither `combat` nor the folder `raid`. */
const ONE_PAGE = {
  ...OTHER_TEMPLATE,
  pages: OTHER_TEMPLATE.pages.filter(({ place }) => place.kind === "page" && place.page === "menus"),
  folders: [],
  buttons: OTHER_TEMPLATE.buttons.filter(
    ({ id, place }) => id !== "open_raid" && (place.kind === "sidebar" || place.page === "menus"),
  ),
};

for (const { name, tap, says, missing } of [
  {
    name: "a page",
    tap: { kind: "app", action: "app.go_to_page:combat" },
    says: "Go to: page Combat",
    missing: "combat",
  },
  {
    name: "a folder",
    tap: { kind: "app", action: "app.open_folder:raid" },
    says: "Go to: folder Raid",
    missing: "raid",
  },
  {
    name: "a macro that ends in a folder",
    tap: { kind: "steps", steps: [tapOne("i"), { kind: "app", action: "app.open_folder:raid" }] },
    says: "2 steps: I → Go to: folder Raid",
    missing: "raid",
  },
] satisfies { name: string; tap: EditAction; says: string; missing: string }[]) {
  test(`a_page_that_is_not_here_is_not_pasted: ${name}`, async ({ page }) => {
    await openButtons(page, {
      ...withButton("map", { tap }),
      templates: {
        ...TWO.templates,
        user: [
          { key: "editor.yaml", label: "editor" },
          { key: "other.yaml", label: "other", editor: { template: ONE_PAGE } },
        ],
      },
    });
    await onPanel(page, "Map").click();
    await copy(page, "Map", says);

    await emitTemplatePicked(page, "other.yaml");
    await onPanel(page, "Chart").click();
    await expectNoPaste(page, "Chart", notIn(missing));
    await expect(save(page)).toBeDisabled();

    // Where there is one, it is.
    await emitTemplatePicked(page, "editor.yaml");
    await onPanel(page, "Build").click();
    await expectPaste(page, "Build");
    await pasteOf(page, "Build").click();
    expect((await savedButton(page, "Build")).tap).toEqual(tap);
  });
}

/** `editor` with its page `Combat` and its folder `Raid` numbered as Plinth does, and called as is said. */
function numbered({ page: pageName, folder: folderName }: { page: string | null; folder: string | null }, first = "Map"): EditTemplate {
  const text = JSON.stringify(DEFAULT_EDITOR.template).replaceAll(/"(app\.open_folder:)?raid"/g, '"$1folder_1"').replaceAll('"page":"combat"', '"page":"page_1"');
  const template = JSON.parse(text) as EditTemplate;
  return {
    ...template,
    pages: template.pages.map((one) => (one.place.kind === "page" && one.place.page === "page_1" ? { ...one, name: pageName } : one)),
    folders: template.folders.map((one) => ({ ...one, name: folderName })),
    buttons: template.buttons.map((one) => (one.id === "map" ? { ...one, label: first } : one)),
  };
}
const TO_FOLDER: EditAction = { kind: "app", action: "app.open_folder:folder_1" };
const TO_PAGE: EditAction = { kind: "app", action: "app.go_to_page:page_1" };
/** `editor.yaml` with `tap` in `Map`, on the panel, and `other.yaml`, whose first button is `Chart`. */
const twoNumbered = (tap: EditAction, here: Parameters<typeof numbered>[0], there: EditTemplate): FakeOptions => {
  const template = numbered(here);
  return {
    editor: { template: { ...template, buttons: template.buttons.map((one) => (one.id === "map" ? { ...one, tap } : one)) } },
    templates: {
      active: { key: "editor.yaml", label: "editor" },
      builtin: [],
      user: [
        { key: "editor.yaml", label: "editor" },
        { key: "other.yaml", label: "other", editor: { template: there } },
      ],
    },
  };
};
/** The page `page_1` after another one, so that it is the third by its number. */
const third = (template: EditTemplate): EditTemplate => {
  const [first, second, ...rest] = template.pages;
  const place = { kind: "page" as const, folder: null, page: "between" };
  const [any] = template.buttons;
  return { ...template, pages: [first, { ...first, place, name: null }, second, ...rest], buttons: [...template.buttons, { ...any, id: "between", place }] };
};

// Every template numbers its own from one: that `folder_1` is there too does not make it the same one.
for (const { name, tap, here, there, pastes } of [
  { name: "a folder of another name", tap: TO_FOLDER, here: { page: "Combat", folder: "Potions" }, there: numbered({ page: "Combat", folder: "Spells" }, "Chart"), pastes: false },
  { name: "a folder of the same name", tap: TO_FOLDER, here: { page: "Combat", folder: "Potions" }, there: numbered({ page: "Fishing", folder: "Potions" }, "Chart"), pastes: true },
  { name: "a page of another name", tap: TO_PAGE, here: { page: "Combat", folder: "Raid" }, there: numbered({ page: "Fishing", folder: "Raid" }, "Chart"), pastes: false },
  { name: "a page of the same name", tap: TO_PAGE, here: { page: "Combat", folder: "Raid" }, there: numbered({ page: "Combat", folder: "Spells" }, "Chart"), pastes: true },
  { name: "a page without a name, with another number", tap: TO_PAGE, here: { page: null, folder: "Raid" }, there: third(numbered({ page: null, folder: "Raid" }, "Chart")), pastes: false },
  { name: "a page without a name, with the same number", tap: TO_PAGE, here: { page: null, folder: "Raid" }, there: numbered({ page: null, folder: "Raid" }, "Chart"), pastes: false },
  { name: "a page without a name, for one that has it", tap: TO_PAGE, here: { page: null, folder: "Raid" }, there: numbered({ page: "Fishing", folder: "Raid" }, "Chart"), pastes: false },
  { name: "a macro that opens a folder of another name", tap: { kind: "steps", steps: [tapOne("i"), TO_FOLDER] }, here: { page: "Combat", folder: "Potions" }, there: numbered({ page: "Combat", folder: "Spells" }, "Chart"), pastes: false },
  { name: "a macro that goes to two, one of another name", tap: { kind: "steps", steps: [TO_PAGE, tapOne("i"), TO_FOLDER] }, here: { page: "Combat", folder: "Potions" }, there: numbered({ page: "Combat", folder: "Spells" }, "Chart"), pastes: false },
  { name: "a macro that goes to two of the same names", tap: { kind: "steps", steps: [TO_PAGE, tapOne("i"), TO_FOLDER] }, here: { page: "Combat", folder: "Potions" }, there: numbered({ page: "Combat", folder: "Potions" }, "Chart"), pastes: true },
] satisfies { name: string; tap: EditAction; here: Parameters<typeof numbered>[0]; there: EditTemplate; pastes: boolean }[]) {
  test(`what leads somewhere is pasted in another template only if that is there too: ${name}`, async ({ page }) => {
    await openButtons(page, twoNumbered(tap, here, there));
    await onPanel(page, "Map").click();
    await copyOf(page, "Map").click();
    await expect(copiedNote(page)).toBeVisible();

    await emitTemplatePicked(page, "other.yaml");
    await onPanel(page, "Chart").click();
    if (pastes) {
      await expectPaste(page, "Chart");
      await pasteOf(page, "Chart").click();
      expect((await savedButton(page, "Chart")).tap).toEqual(tap);
      return;
    }
    await expectNoPaste(page, "Chart", /^This template does not have .+\.$/);
    await expect(save(page)).toBeDisabled();
    // In the one it comes from it is pasted as always.
    await emitTemplatePicked(page, "editor.yaml");
    await onPanel(page, "Build").click();
    await expectPaste(page, "Build");
    await pasteOf(page, "Build").click();
    expect((await savedButton(page, "Build")).tap).toEqual(tap);
  });
}

test("in its own template what was copied is pasted though the place is called in another way since", async ({ page }) => {
  await openButtons(page, twoNumbered(TO_FOLDER, { page: "Combat", folder: "Potions" }, numbered({ page: "Combat", folder: "Spells" }, "Chart")));
  await onPanel(page, "Map").click();
  await copyOf(page, "Map").click();
  await pagesButton(page).click();
  await branch(page, "Potions").click();
  await folderNameField(page).fill("Bosses");
  await tab(page, "Menus").click();
  await onPanel(page, "Build").click();
  await expectPaste(page, "Build");
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await pasteOf(page, "Build").click();
  expect((await savedButton(page, "Build")).tap).toEqual(TO_FOLDER);
});

test("a template that is a folder since it was copied from it is still the same one", async ({ page }) => {
  const { templates, editor } = twoNumbered(TO_FOLDER, { page: "Combat", folder: "Potions" }, numbered({ page: "Combat", folder: "Spells" }, "Chart"));
  await openButtons(page, { templates, editor: { ...editor, picks: [OWN_FIRE] } });
  await onPanel(page, "Map").click();
  await copyOf(page, "Map").click();
  await pagesButton(page).click();
  await branch(page, "Potions").click();
  await folderNameField(page).fill("Bosses");
  await tab(page, "Menus").click();
  await putImage(page, "Heal");
  await save(page).click();
  await folderAnswer(page, "Save").click();
  await expect(templatePicker(page)).toHaveValue("editor/");
  await onPanel(page, "Build").click();
  await expectPaste(page, "Build");
});

test("what_the_gesture_cannot_do_is_not_pasted", async ({ page }) => {
  await openButtons(page, withButton("map", { tap: { kind: "repeat", keys: ["m"], everyMs: 120 } }));
  await onPanel(page, "Lock").click();
  await copy(page, "Lock", "Lock the panel");
  await onPanel(page, "Heal").click();
  await expectNoPaste(page, "Heal", REASONS.noGestures);
  await goToGesture(page, "Heal", "Long press");
  await expectNoPaste(page, "Heal", REASONS.inTheTap);
  await expect(save(page), "nothing was changed").toBeDisabled();

  // Another copy, another reason.
  await onPanel(page, "Map").click();
  await copy(page, "Map", "M · while you touch");
  await onPanel(page, "Heal").click();
  await expectNoPaste(page, "Heal", REASONS.repeatAlone);

  // Once the button takes it, it is pasted.
  await goToGesture(page, "Heal", "Long press");
  await kindOf(page, "Heal", "Nothing").click();
  await goToGesture(page, "Heal", "Tap");
  await expectPaste(page, "Heal");
  await pasteOf(page, "Heal").click();
  expect(await savedButton(page, "Heal")).toMatchObject({
    tap: { kind: "repeat", keys: ["m"], everyMs: 120 },
    longPress: null,
  });
});

for (const { name, tap, says, build, why } of [
  {
    name: "a second key held",
    tap: { kind: "hold", key: "w" },
    says: "W · until another tap",
    build: { longPress: { kind: "hold", key: "e" } },
    why: REASONS.oneRuns,
  },
  {
    name: "a folder in the tap of one that shows something",
    tap: { kind: "app", action: "app.open_folder:raid" },
    says: "Go to: folder Raid",
    build: { shows: true },
    why: REASONS.showsPanel,
  },
  {
    name: "a key held in the tap of one that shows something",
    tap: { kind: "hold", key: "w" },
    says: "W · until another tap",
    build: { shows: true },
    why: REASONS.showsRuns,
  },
] satisfies {
  name: string;
  tap: EditAction;
  says: string;
  build: Partial<EditButton>;
  why: string;
}[]) {
  test(`${name} is not pasted, and says why`, async ({ page }) => {
    const { template } = DEFAULT_EDITOR;
    const its: Record<string, Partial<EditButton>> = { map: { tap }, build };
    const buttons = template.buttons.map((button) => ({ ...button, ...its[button.id] }));
    await openButtons(page, { editor: { template: { ...template, buttons } } });
    await onPanel(page, "Map").click();
    await copy(page, "Map", says);
    await onPanel(page, "Build").click();
    await expectNoPaste(page, "Build", why);
    await expect(save(page)).toBeDisabled();
  });
}

test("quitting is pasted in a button with a look of its own, which keeps it", async ({ page }) => {
  await openButtons(page, withButton("heal", { tap: { kind: "app", action: "app.quit" } }));
  await onPanel(page, "Heal").click();
  await copy(page, "Heal", "Quit Plinth");
  await onPanel(page, "Map").click();
  await expectPaste(page, "Map");
  await pasteOf(page, "Map").click();
  const map = find(DEFAULT_EDITOR.template, "map")!;
  expect(find(await savedTemplate(page), "map")).toEqual({ ...map, tap: { kind: "app", action: "app.quit" } });
});

test("a gesture that cannot be used has nothing to copy or paste", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await copy(page, "Map", "M");
  await onPanel(page, "Lock").click();
  await expect(copyOf(page, "Lock")).toBeVisible();
  await expect(pasteOf(page, "Lock")).toBeVisible();
  for (const gesture of ["Long press", "Double tap"] as const) {
    await goToGesture(page, "Lock", gesture);
    await expect(line(page, "Lock", REASONS.onlyTap)).toBeVisible();
    await expect(copyOf(page, "Lock")).toHaveCount(0);
    await expect(pasteOf(page, "Lock")).toHaveCount(0);
  }
});

test("an action Plinth does not know is copied, here and to another template", async ({ page }) => {
  const tap: EditAction = { kind: "other", action: "demo.open_map" };
  await openButtons(page, { ...TWO, ...withButton("map", { tap }) });
  await onPanel(page, "Map").click();
  await copy(page, "Map", "demo.open_map");
  await onPanel(page, "Build").click();
  await expectPaste(page, "Build");
  await pasteOf(page, "Build").click();
  await expect(inGesture(page, "Build")).toContainText("demo.open_map");
  expect((await savedButton(page, "Build")).tap).toEqual(tap);

  await emitTemplatePicked(page, "other.yaml");
  await onPanel(page, "Chart").click();
  await expectPaste(page, "Chart");
  await pasteOf(page, "Chart").click();
  expect((await savedButton(page, "Chart")).tap).toEqual(tap);
});

test("what was copied is said until something else is chosen or changed", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Heal").click();
  await expect(copiedNote(page)).toHaveCount(0);

  await test.step("another gesture, and back", async () => {
    await copy(page, "Heal", "Shift + 7");
    await goToGesture(page, "Heal", "Long press");
    await expect(copiedNote(page)).toHaveCount(0);
    await goToGesture(page, "Heal", "Tap");
    await expect(copiedNote(page)).toHaveCount(0);
  });

  await test.step("another button, and back", async () => {
    await copy(page, "Heal", "Shift + 7");
    await onPanel(page, "Map").click();
    await expect(card(page, "Map")).toBeVisible();
    await expect(copiedNote(page)).toHaveCount(0);
    await onPanel(page, "Heal").click();
    await expect(card(page, "Heal")).toBeVisible();
    await expect(copiedNote(page)).toHaveCount(0);
  });

  await test.step("a change, and one undone", async () => {
    await copy(page, "Heal", "Shift + 7");
    await keyOf(page, "Heal").click();
    await page.keyboard.press("h");
    await expect(keyOf(page, "Heal")).toHaveText("H");
    await expect(copiedNote(page)).toHaveCount(0);

    await copy(page, "Heal", "H");
    await undoButton(page).click();
    await expect(keyOf(page, "Heal")).toHaveText("Shift + 7");
    await expect(copiedNote(page)).toHaveCount(0);
  });
});

test("what was copied is not said in the button of another template", async ({ page }) => {
  await openButtons(page, TWO);
  await onPanel(page, "Map").click();
  await copy(page, "Map", "M");
  // Its first button has the same id.
  await emitTemplatePicked(page, "other.yaml");
  await expect(card(page, "Chart")).toBeVisible();
  await expect(copiedNote(page)).toHaveCount(0);
  await expectPaste(page, "Chart");
});

test("a template that is only to be read lets copy, and not paste", async ({ page }) => {
  await openButtons(page, { editor: { readOnly: true } });
  await onPanel(page, "Map").click();
  await expect(copyOf(page, "Map")).toBeEnabled();
  await copy(page, "Map", "M");
  await onPanel(page, "Build").click();
  await expect(pasteOf(page, "Build")).toBeDisabled();
  await pasteOf(page, "Build").click({ force: true });
  await expect(keyOf(page, "Build")).toHaveText("B");
  await expect(row(page, "Build")).toHaveText(/^Build\s*B$/);
  await expect(undoButton(page)).toBeDisabled();
});

test("what was copied lasts while the window is open, out of the clipboard", async ({ page }) => {
  await page.addInitScript(() => {
    const uses: string[] = [];
    Object.assign(window, { clipboardUses: uses });
    for (const name of ["read", "readText", "write", "writeText"]) {
      Object.defineProperty(Clipboard.prototype, name, {
        configurable: true,
        value: async () => void uses.push(name),
      });
    }
    for (const name of ["copy", "cut", "paste"]) document.addEventListener(name, () => uses.push(name), true);
  });
  await openButtons(page);
  await onPanel(page, "Map").click();
  const before = (await calls(page)).length;
  await copy(page, "Map", "M");
  expect((await calls(page)).slice(before), "nobody else is told").toEqual([]);

  // Another section and back.
  await goTo(page, "Panel");
  await expect(search(page)).toHaveCount(0);
  await goTo(page, "Buttons");
  await onPanel(page, "Build").click();
  await pasteOf(page, "Build").click();
  await expect(keyOf(page, "Build")).toHaveText("M");
  const uses = await page.evaluate(() => (window as unknown as { clipboardUses: string[] }).clipboardUses);
  expect(uses).toEqual([]);

  // Another window begins with nothing.
  await page.reload();
  await goTo(page, "Buttons");
  await onPanel(page, "Build").click();
  await expect(pasteOf(page, "Build")).toHaveAttribute("title", NOT_COPIED);
  await expect(pasteOf(page, "Build")).toHaveAttribute("aria-disabled", "true");
});

/** Sixteen steps of every kind: keys, one with every modifier and held, several at once, waits, places to go and one Plinth does not know. */
const EVERY_KIND: Steps = [
  tapOne("k"),
  holdOne("ctrl+shift+alt+pagedown", 500),
  waitFor(200),
  { kind: "app", action: "app.next_page" },
  { kind: "keys", keys: ["ctrl+c", "ctrl+v"], holdMs: null },
  { kind: "other", action: "demo.open_the_large_map" },
  holdOne("printscreen", 500),
  { kind: "app", action: "app.open_folder:raid" },
  waitFor(300),
  tapOne("volumedown"),
  holdOne("rshift", 400),
  { kind: "app", action: "app.go_to_page:combat" },
  tapOne("ctrl+shift+numenter"),
  waitFor(250),
  holdOne("f13", 100),
  { kind: "app", action: "app.back" },
];

/** The same without the places to go, which a loop cannot have. */
const ON_A_LOOP: Steps = EVERY_KIND.map((step) => (step.kind === "app" ? holdOne("volumeup", 100) : step));

const LONG_NAMES = ["Workshops and furnaces", "Weapons, armour and potions", "Travelling between the camps"];

/** The button `id` in the small panel, and the parts of the card, whatever the language. */
const small = (page: Page, id: string): Locator => page.locator(`.editor-panel [data-button="${id}"]`);
const gestureAt = (page: Page, index: number): Locator => page.locator(".editor-gestures__one").nth(index);

type Look = {
  name: string;
  /** Whether it is one of those with the most in the card, which has to have some room left. */
  isFull?: boolean;
  options: (tag: UiLanguage) => FakeOptions;
  /** From the buttons just opened to what is looked at. */
  reach: (page: Page) => Promise<void>;
};

/** A key held, with something in each of the other gestures. */
const HELD_KEY = withButton("map", {
  tap: { kind: "hold", key: "ctrl+shift+m" },
  longPress: { kind: "keys", keys: ["ctrl+alt+pageup"] },
  doubleTap: { kind: "app", action: "app.open_folder:raid" },
});

/** Changes the name of a button. */
async function fillAName(page: Page): Promise<void> {
  await small(page, "map").click();
  await page.locator(".editor__name").fill("Chart");
}

/** Changes the name of a button, so that there is something to save. */
async function writeAName(page: Page): Promise<void> {
  await fillAName(page);
  await expect(page.locator(".editor__save")).toBeEnabled();
}

/** Sixteen steps on a loop, with what the card says of a name in another language and of keys that change with it. */
const longLoop = (tag: UiLanguage): FakeEditor | undefined =>
  withButton("map", {
    tap: { kind: "loop", steps: ON_A_LOOP, asKeys: false, everyMs: 1500 },
    labelLanguage: tag === "en" ? "es" : "en",
    changesEveryLanguage: true,
  }).editor;

/** Saves a change, and is told that the file is another one now. */
async function saveOverAnother(page: Page): Promise<void> {
  await writeAName(page);
  await page.locator(".editor__save").click();
  await expect(page.locator(".editor__foot button")).toHaveCount(5);
}

/** Opens the look of the button `map`, and the icons there are for it. */
async function reachLook(page: Page): Promise<void> {
  await small(page, "map").click();
  await expect(gestureAt(page, 3)).toBeVisible();
  await gestureAt(page, 3).click();
  await expect(gestureAt(page, 3)).toHaveAttribute("aria-selected", "true");
}
async function reachIcons(page: Page): Promise<void> {
  await reachLook(page);
  await page.locator(".look-panel__icon button").first().click();
  await expect(page.locator(".icon-picker[open]")).toBeVisible();
  await expect(page.locator(".icon-picker__icons button")).toHaveCount(ICON_BATCH);
}

/** A picture behind a button. */
const FIRE = { kind: "file", path: "images/the-gates-of-the-burning-fortress.png" } as const;
const FIRE_DRAWN =
  "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCA4IDgiPjxwYXRoIGZpbGw9IiNjMjQxMGMiIGQ9Ik0wIDBoOHY4SDB6Ii8+PC9zdmc+";

/** What of a button can read badly, as Rust says it. */
const failing = (foreground: string, background: string, ratio: number, required: number): ContrastFailure => ({
  component: null,
  tone: null,
  foreground: `color.${foreground}`,
  background: `color.${background}`,
  ratio,
  required,
});
const BAD = {
  name: failing("button.text.rest", "button.background.rest", 1.23, 4.5),
  second: failing("button.secondary.text.rest", "button.background.pressed", 1.23, 4.5),
  icon: failing("button.icon.rest", "button.background.rest", 1.23, 3),
  border: failing("button.border", "panel.background", 1.23, 3),
};

/** `map` with an icon, a second text, a colour and a tone of its own, and `its` over that, with what is said that reads badly. */
function badlyDressed(its: Partial<ButtonLook>, failures: ContrastFailure[], more: Partial<EditButton> = {}): FakeOptions {
  const look: ButtonLook = {
    ...NO_LOOK,
    icon: { kind: "named", name: "game:lorc/crossed-swords" },
    tone: "danger",
    style: { "color.button.border": "#33669980" },
    sublabel: "Of the world",
    ...its,
  };
  const { editor } = withButton("map", { look, ...more });
  // Rust sends the drawing of every icon of the template.
  const images = { [FIRE.path]: { uri: FIRE_DRAWN, mask: false }, "game:lorc/crossed-swords": DEFAULT_EDITOR.images["lucide:map"] };
  return { editor: { ...editor, images, badly: [{ id: "map", failures }] } };
}

/** How `BAD` is said to read in every language, with the point or the comma of its numbers. */
const AS_BAD = /1[.,]2(?!\d)/g;
/**
 * Checks that `many` things of `BAD` are said to read badly, each with its contrast. They had an element each, and
 * now they are in one sentence.
 */
const expectBad = (page: Page, many: number): Promise<void> =>
  expect.poll(async () => (await page.locator(".look-warnings").innerText()).match(AS_BAD)?.length ?? 0).toBe(many);

/** Opens the look of the button `map`, with its tones and its colours. */
async function reachColours(page: Page): Promise<void> {
  await reachLook(page);
  await expect(page.locator(".tone-picker__one")).toHaveCount(13);
  await expect(page.locator(".colour-list__one")).toHaveCount(8);
}

/** Pictures of the user: one that fits, another one, and one that did not until it was made smaller. */
const svgOf = (colour: string): string =>
  `data:image/svg+xml;base64,${btoa(`<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="${colour}"/></svg>`)}`;
const OWN_FIRE: FakePick = { name: "fire.svg", uri: svgOf("#c03010"), width: 8, height: 8 };
const WATER: FakePick = { name: "water.svg", uri: svgOf("#1030c0"), width: 8, height: 8 };
/** As long as the name of a file of a template can be, without its extension. */
const LONG_FILE = "the-gates-of-the-burning-fortress-at-the-end-of-the-world-x";
const LARGE: FakePick = { name: "photo.jpg", uri: svgOf("#10c030"), width: 1024, height: 683, was: [3000, 2000] };

/** The page or the folder at a place in the tree, whatever the language. The template as a whole goes before all of them. */
const treeAt = (page: Page, index: number): Locator => page.locator('[role=treeitem]:not([data-key="template"])').nth(index);

/** Opens the pages, in place of the card of the button. */
async function reachPages(page: Page): Promise<void> {
  await page.locator(".editor__pages").click();
  await expect(page.locator(".pages-pane [role=tree]")).toBeVisible();
}

/**
 * Twelve pages with names as long as they can be, each with four buttons that lead to the first one, with their tap, each of
 * the other gestures and a macro. The first one has a folder inside, with a page, and the sidebar has another.
 */
const MANY_PAGES: FakeOptions & { editor: FakeEditor } = (() => {
  const { template } = DEFAULT_EDITOR;
  const [first] = template.pages;
  const [any] = template.buttons;
  const place = (page: string, folder: string | null = null) => ({ kind: "page" as const, folder, page });
  const goes = { kind: "app" as const, action: "app.go_to_page:p0" };
  const key = { kind: "keys" as const, keys: ["m"] };
  const name = (n: number) => `Weapons and armour ${String(n).padStart(2, "0")} WW`;
  const of = (n: number): EditButton[] =>
    [
      { tap: goes },
      { tap: key, longPress: goes },
      { tap: key, doubleTap: goes },
      { tap: { kind: "steps" as const, steps: [{ ...key, holdMs: null }, goes] } },
    ].map((its, col) => ({ ...any, id: `b${n}_${col}`, label: `Travelling between the camps ${col}`, place: place(`p${n}`), row: 0, col, ...its }));
  const open = (id: string, folder: string) => ({ ...any, id, label: id, tap: { kind: "app" as const, action: `app.open_folder:${folder}` } });
  return {
    editor: {
      template: {
        ...template,
        pages: [
          ...Array.from({ length: 13 }, (_, n) => ({ ...first, place: place(`p${n}`), name: name(n) })),
          { ...first, place: place("in", "inside"), name: null },
          { ...first, place: place("in", "aside"), name: null },
        ],
        folders: [
          { id: "inside", name: name(90), nameLanguage: null, afterPress: "close", parent: null },
          { id: "aside", name: name(91), nameLanguage: null, afterPress: "close", parent: null },
        ],
        buttons: [
          { ...open("p0", "inside"), place: place("p0"), row: 0, col: 0 },
          ...Array.from({ length: 12 }, (_, n) => of(n + 1)).flat(),
          { ...any, id: "i", place: place("in", "inside"), row: 0, col: 0 },
          { ...any, id: "a", place: place("in", "aside"), row: 0, col: 0 },
          { ...open("s", "aside"), place: { kind: "sidebar" as const }, row: 0, col: 0 },
        ],
      },
    },
  };
})();

/** The same on a theme with every value of its own there can be. */
const MANY_ON_ARTE: FakeOptions & { editor: FakeEditor } = {
  editor: { template: { ...MANY_PAGES.editor.template!, theme: { base: "arte", own: 41 } } },
};

/** Chooses the template as a whole, whose theme and all that is said of it is there without scrolling. */
async function expectThemeInSight(page: Page): Promise<void> {
  await page.locator('[role=treeitem][data-key="template"]').click();
  const themes = page.locator(".pages-pane [role=radiogroup] [role=radio]");
  await expect(themes).toHaveCount(6);
  for (const one of await themes.all()) await expect(one).toBeInViewport({ ratio: 1 });
  for (const one of await page.locator(".pages-pane .page-card button:not([role=radio])").all()) await expect(one).toBeInViewport({ ratio: 1 });
}
async function reachTheme(page: Page): Promise<void> {
  await reachPages(page);
  await expectThemeInSight(page);
}

/**
 * The first of those pages with all its room taken, by what opens a folder and two that open the same one, which has more
 * pages and folders inside than fit.
 */
const MANY_INSIDE: FakeOptions & { editor: FakeEditor } = (() => {
  const { template } = MANY_PAGES.editor;
  if (template === undefined) throw new Error("it has its template");
  const [first] = template.pages;
  const [any] = template.buttons;
  const inner = Array.from({ length: 12 }, (_, n) => `deep${n}`);
  const place = (page: string, folder: string) => ({ kind: "page" as const, folder, page });
  const open = (folder: string) => ({ kind: "app" as const, action: `app.open_folder:${folder}` });
  return {
    editor: {
      template: {
        ...template,
        pages: [...template.pages, ...inner.map((id) => ({ ...first, place: place("in", id), name: null }))],
        folders: [
          ...template.folders,
          ...inner.map((id, n) => ({ id, name: `Weapons and armour ${n + 30} WW`, nameLanguage: null, afterPress: "stay" as const, parent: "inside" })),
        ],
        buttons: [
          ...template.buttons,
          ...inner.map((id, n) => ({ ...any, id: `to_${id}`, label: id, tap: open(id), place: place("in", "inside"), row: 1, col: n })),
          ...inner.map((id) => ({ ...any, id: `in_${id}`, label: id, place: place("in", id), row: 0, col: 0 })),
          ...inner.map((id, n) => ({ ...any, id: `also_${id}`, label: `Travelling between the camps ${n}`, longPress: open("inside"), row: 1, col: n, place: { kind: "page" as const, folder: null, page: "p1" } })),
        ],
      },
    },
  };
})();

/** Adds a folder: the second button of those under the tree, whatever the language. Its name is what is written next. */
async function reachNewFolder(page: Page): Promise<void> {
  await page.locator(".pages-pane .settings-window__buttons button").nth(1).click();
  await expect(page.locator(".pages-pane input[type=text]")).toBeFocused();
}

/** What a state has of its own, all of it. */
const WORN: Partial<EditButton["faces"][number]> = {
  look: {
    ...NO_LOOK,
    icon: { kind: "named", name: "lucide:hammer" },
    tone: "warning",
    style: { "color.button.border": "#ff000080" },
  },
};
/** As many limits as a button can have. */
const EIGHT_LIMITS = ["above 95", "above 90", "above 85", "above 80", "below 40", "below 30", "below 20", "below 10"].map((value) =>
  face(value, WORN),
);
/** Sixteen steps that a state can have: it goes nowhere. */
const IN_A_STATE: Steps = ON_A_LOOP.map((step) => (step.kind === "other" ? tapOne("volumeup") : step));

/** What chooses a state, over the tabs, whatever the language: a button for each, or a list. */
const OVER_THE_TABS = ":not(.editor-gestures__panel *)";
const stateButtons = (page: Page): Locator => page.locator(`.editor-card button[aria-pressed]${OVER_THE_TABS}`);
const stateList = (page: Page): Locator => page.locator(`.editor-card select${OVER_THE_TABS}`);
async function chooseNth(page: Page, at: number): Promise<void> {
  await expect(stateButtons(page).or(stateList(page)).first()).toBeVisible();
  if ((await stateList(page).count()) === 1) await stateList(page).selectOption({ index: at });
  else {
    await stateButtons(page).nth(at).click();
    await expect(stateButtons(page).nth(at)).toHaveAttribute("aria-pressed", "true");
  }
}

/** All that a button can have to be said of at once, in every row of its card, with what is of `its` and `more` over that. */
const wholly = (tag: UiLanguage, more: Partial<EditButton> = {}, its: Partial<ButtonLook> = {}, bad: ContrastFailure[] = Object.values(BAD)): FakeOptions =>
  badlyDressed(its, bad, { label: "{value} %", labelLanguage: tag === "en" ? "es" : "en", shows: true, ...more });
/** The same with one of the pictures that are chosen in the card. */
const picking = (options: FakeOptions, pick: NonNullable<FakeEditor["picks"]>[number]): FakeOptions => ({
  editor: { ...options.editor, picks: [pick] },
});
/** The states a card can have, by how they are chosen: two or three beside each other, or a list. */
const EVERY_STATES: [which: string, values: string[]][] = [
  ["two states", ["on"]],
  ["two states written", ["on", "off"]],
  ["one limit", ["above 80"]],
  ["two limits", ["above 80", "below 10"]],
  ["eight limits", EIGHT_LIMITS.map(({ value }) => value)],
  ["one state written twice", ["on", "on"]],
  ["the same limit twice", ["above 80", "above 80"]],
];
const choosePicture = (page: Page): Promise<void> => page.locator(".look-panel__image button").first().click();

/** Opens the look of the button of the sidebar, with all its rows. */
async function reachSidebar(page: Page): Promise<void> {
  await small(page, "lock").click();
  await gestureAt(page, 3).click();
  await expect(page.locator(".tone-picker__one")).toHaveCount(13);
  await expect(page.locator(".colour-list__one")).toHaveCount(8);
  await expect(page.locator(".look-panel__image")).toBeVisible();
  await expect(page.locator(".look-panel__why").first()).toBeVisible();
}
/** The template of `editor`, with a picture behind the whole panel if `isPictured`. */
const behindAll = (editor: FakeEditor | undefined, isPictured: boolean): EditTemplate => ({
  ...(editor?.template ?? DEFAULT_EDITOR.template),
  panelBackground: isPictured ? FIRE : null,
});

/** The button of the sidebar with all that can be said of it: what reads badly, or the picture behind the bar. */
function inSidebar(tag: UiLanguage, quits: boolean, isPictured: boolean, more: Partial<EditButton> = {}): FakeOptions {
  const { editor } = withButton("lock", {
    ...(quits && { tap: QUITS.tap }),
    labelLanguage: tag === "en" ? "es" : "en",
    look: {
      ...NO_LOOK,
      icon: isPictured ? null : { kind: "named", name: "lucide:lock" },
      image: isPictured ? FIRE : null,
      tone: "danger",
      style: { "color.button.border": "#33669980", "color.button.background.rest": "#33669980" },
    },
    ...more,
  });
  const images = { [FIRE.path]: { uri: FIRE_DRAWN, mask: false } };
  const failures = [BAD.name, BAD.icon, { ...BAD.border, background: "color.sidebar.background" }];
  return { editor: { ...editor, template: behindAll(editor, isPictured), images, badly: [{ id: "lock", failures }] } };
}

/** What there is to look at in the section of the buttons. */
const LOOKS: Look[] = [
  {
    name: "a key",
    options: () => withButton("map", {}),
    reach: async (page) => {
      await small(page, "map").click();
      await expect(page.locator(".editor-card .key-field")).toBeVisible();
    },
  },
  ...["its tap", "its long press", "its double tap"].map((gesture, index) => ({
    name: `a key held, with more gestures: ${gesture}`,
    options: () => HELD_KEY,
    reach: async (page: Page) => {
      await small(page, "map").click();
      await gestureAt(page, index).click();
      await expect(gestureAt(page, index)).toHaveAttribute("aria-selected", "true");
    },
  })),
  {
    name: "a macro of sixteen steps with something wrong, its name in another language and its keys by language",
    options: (tag) => {
      const { editor } = withButton("map", {
        tap: { kind: "steps", steps: EVERY_KIND },
        labelLanguage: tag === "en" ? "es" : "en",
        changesEveryLanguage: true,
      });
      return { editor: { ...editor, problem: { ...BAD_KEY, reason: "template", message: rustSays[tag].tooSlow } } };
    },
    reach: async (page) => {
      await small(page, "map").click();
      await expect(page.locator(".step-row")).toHaveCount(16);
      await page.locator(".step-row input").first().fill("1500");
      await expect(page.locator(".editor-card .editor__problem")).toBeVisible();
      await expect(page.locator(".editor__foot [role=alert]")).toBeVisible();
    },
  },
  ...(["repeat", "loop"] as const).map((kind) => ({
    name: `a key on ${kind}, whose time is written`,
    options: () =>
      withButton("map", {
        tap:
          kind === "repeat"
            ? { kind, keys: ["ctrl+shift+numenter"], everyMs: 1500 }
            : { kind, steps: [tapOne("ctrl+shift+numenter")], asKeys: true, everyMs: 1500 },
      }),
    reach: async (page: Page) => {
      await small(page, "map").click();
      await expect(page.locator(".editor-card input.editor__number")).toHaveCount(1);
    },
  })),
  {
    name: "a macro of sixteen steps on a loop with something wrong, its name in another language and its keys by language",
    options: (tag) => ({
      editor: { ...longLoop(tag), problem: { ...BAD_KEY, reason: "template", message: rustSays[tag].tooSlow } },
    }),
    reach: async (page) => {
      await small(page, "map").click();
      await expect(page.locator(".step-row")).toHaveCount(16);
      await page.locator(".step-row input").first().fill("1500");
      await expect(page.locator(".editor-card .editor__problem")).toBeVisible();
      await expect(page.locator(".editor__foot [role=alert]")).toBeVisible();
    },
  },
  {
    name: "opening an application that is not here",
    options: () => withButton("map", { tap: { kind: "app", action: "app.launch:steam" } }),
    reach: async (page) => {
      await small(page, "map").click();
      await expect(page.locator(".editor-card select")).toHaveValue("steam");
    },
  },
  {
    name: "going to a folder",
    options: () => ({}),
    reach: async (page) => {
      await small(page, "open_raid").click();
      await expect(page.locator(".editor-card select")).toHaveValue("app.open_folder:raid");
    },
  },
  {
    name: "something of Plinth, with what cannot be",
    options: () =>
      withButton("map", {
        tap: { kind: "app", action: "app.switch_sidebar" },
        longPress: { kind: "keys", keys: ["n"] },
      }),
    reach: async (page) => {
      await small(page, "map").click();
      await expect(page.locator(".editor-card select")).toHaveValue("app.switch_sidebar");
      await expect(page.locator(".editor-card option:disabled")).toHaveCount(3);
    },
  },
  {
    name: "a button of two states with a name in another language",
    options: (tag) =>
      withButton("build", {
        labelLanguage: tag === "en" ? "es" : "en",
        keysLanguage: "en",
        changesEveryLanguage: true,
        shows: true,
        tap: { kind: "keys", keys: ["f11"] },
        faces: [face("on", { label: "Exit full screen", tap: oneKey("ctrl+shift+f11") }), face("off")],
      }),
    reach: async (page) => {
      await small(page, "build").click();
      // Two, and both at once.
      await expect(stateButtons(page)).toHaveCount(3);
    },
  },
  {
    name: "what one of two states sends, a macro of sixteen steps",
    options: () =>
      withButton("build", {
        shows: true,
        tap: oneKey("f11"),
        faces: [face("on", { label: "Exit full screen", tap: { kind: "steps", steps: IN_A_STATE } })],
      }),
    reach: async (page) => {
      await small(page, "build").click();
      await chooseNth(page, 1);
      await expect(page.locator(".step-row")).toHaveCount(16);
    },
  },
  {
    name: "the long press of a state, which is that of all",
    options: () => withButton("build", { shows: true, longPress: oneKey("n"), faces: [face("on")] }),
    reach: async (page) => {
      await small(page, "build").click();
      await chooseNth(page, 1);
      await gestureAt(page, 1).click({ force: true });
      await expect(gestureAt(page, 1)).toHaveAttribute("aria-selected", "true");
    },
  },
  ...(
    [
      ["two states, the button itself", [face("on", WORN)], 0],
      ["two states, the one it writes", [face("on", WORN)], 1],
      ["two states written, both at once", [face("on", WORN), face("off", WORN)], 0],
      ["eight limits, within them", EIGHT_LIMITS, 0],
      ["eight limits, past one", EIGHT_LIMITS, 1],
    ] as [string, EditButton["faces"], number][]
  ).flatMap(([which, faces, at]) =>
    [
      { what: "everything hard to read", its: {}, bad: [BAD.name, BAD.second, BAD.icon, BAD.border] },
      { what: "an image, whose border is not seen", its: { image: FIRE }, bad: [BAD.border] },
    ].flatMap(({ what, its, bad }) =>
      [false, true].map((isInAnother) => ({
        name: `how a button of ${which}, looks, with ${what}${isInAnother ? " and its name in another language" : ""}`,
        options: (tag: UiLanguage) =>
          badlyDressed(its, bad, { shows: true, faces, ...(isInAnother && { labelLanguage: tag === "en" ? "es" : "en" }) }),
        reach: async (page: Page) => {
          await reachColours(page);
          await chooseNth(page, at);
          await expect(page.locator(".look-panel__image")).toBeVisible();
          await expectBad(page, bad.length);
          // That over an image it is not known is said in every language with this name.
          if ("image" in its) await expect(page.locator(".look-warnings")).toContainText("Plinth");
        },
      })),
    ),
  ),
  {
    name: "a button that shows something, with AltGr just pressed",
    options: (tag) =>
      withButton("build", {
        label: "{value} %",
        labelLanguage: tag === "en" ? "es" : "en",
        changesEveryLanguage: true,
        shows: true,
        tap: { kind: "keys", keys: ["f11"] },
      }),
    reach: async (page) => {
      await small(page, "build").click();
      await page.locator(".key-field__key").click();
      await altGrWith(page, "KeyN", "ñ");
      await expect(page.locator(".key-field [role=status]")).toContainText("ñ");
    },
  },
  {
    name: "a new button without a name",
    options: (tag) => ({
      editor: {
        problem: { ...BAD_KEY, reason: "no-name", message: rustSays[tag].noName, button: "button_1", gesture: null },
      },
    }),
    reach: async (page) => {
      await page.locator(".editor-panel__page .editor-panel__gap").first().click();
      await expect(page.locator(".editor__name")).toHaveValue("");
      await expect(page.locator(".editor-card .editor__problem")).toBeVisible();
    },
  },
  {
    name: "fourteen pages of long names",
    options: () => {
      const { template } = DEFAULT_EDITOR;
      const places = Array.from({ length: 14 }, (_, at) => ({ kind: "page" as const, folder: null, page: `p${at}` }));
      return withTemplate({
        folders: [],
        pages: places.map((place, at) => ({ ...template.pages[0], place, name: `${LONG_NAMES[at % 3]} ${at + 1}` })),
        buttons: places.map((place, at) => ({ ...template.buttons[0], id: `b${at}`, place })),
      });
    },
    reach: async (page) => {
      await expect(page.locator(".editor__tab")).toHaveCount(14);
      expect(await page.locator(".editor__tabs").evaluate((row) => row.scrollWidth > row.clientWidth)).toBe(true);
      await page.locator(".editor__tab").nth(7).click();
      await small(page, "b7").click();
    },
  },
  {
    name: "a button that cannot be taken away",
    options: (tag) => ({
      editor: { without: [{ id: "open_raid", problem: problemOf("no-way-in", rustSays[tag].noWayIn) }] },
    }),
    reach: async (page) => {
      await small(page, "open_raid").click();
      // Taking it away was the only button there; now duplicating it goes before.
      await page.locator(".editor-card__top button").last().click();
      await expect(page.locator(".editor-card [role=alert]")).toBeVisible();
    },
  },
  {
    name: "the list of keys",
    options: () => withButton("map", { tap: { kind: "keys", keys: ["ctrl+shift+m"] } }),
    reach: async (page) => {
      await small(page, "map").click();
      await page.locator(".key-field > .settings-window__button").click();
      await expect(page.locator(".key-picker[open]")).toBeVisible();
    },
  },
  {
    name: "a change that could not be saved, as the file is another one now",
    options: (tag) => ({ editor: { changed: rustSays[tag].changed } }),
    reach: saveOverAnother,
  },
  {
    name: "the same with a macro of sixteen steps on a loop",
    options: (tag) => ({ editor: { ...longLoop(tag), changed: rustSays[tag].changed } }),
    reach: saveOverAnother,
  },
  {
    name: "the same with another template on the panel",
    options: (tag) => ({ ...TWO, editor: { ...longLoop(tag), changed: rustSays[tag].changed } }),
    reach: async (page) => {
      await writeAName(page);
      await emitTemplatePicked(page, "other.yaml");
      await page.locator(".editor__save").click();
      await expect(page.locator(".editor__foot button")).toHaveCount(5);
      await expect(page.locator(".editor__other")).toBeVisible();
    },
  },
  {
    name: "a macro on a loop that is only to be read",
    options: (tag) => ({ editor: { ...longLoop(tag), readOnly: true } }),
    reach: async (page) => {
      await small(page, "map").click();
      await expect(page.locator(".editor__name")).toBeDisabled();
    },
  },
  {
    name: "a macro on a loop that could not be saved for something else",
    options: (tag) => ({
      editor: { ...longLoop(tag), refuse: { message: rustSays[tag].notWritten, original: null, changed: false } },
    }),
    reach: async (page) => {
      await writeAName(page);
      await page.locator(".editor__save").click();
      await expect(page.locator(".editor__foot [role=alert]")).toBeVisible();
    },
  },
  {
    name: "what was undone and can no longer come back",
    options: (tag) => ({
      editor: { problem: { ...BAD_KEY, reason: "original-gone", message: rustSays[tag].originalGone, button: null, gesture: null } },
    }),
    reach: async (page) => {
      // It can be saved for a moment, until that is said: there may be nobody to see it.
      await fillAName(page);
      await expect(page.locator(".editor__foot [role=alert]")).toContainText("Plinth");
      await expect(page.locator(".editor__save")).toBeDisabled();
    },
  },
  {
    name: "a change of a template that is not on the panel",
    options: () => TWO,
    reach: async (page) => {
      await writeAName(page);
      await emitTemplatePicked(page, "other.yaml");
      await expect(page.locator(".editor__other")).toBeVisible();
    },
  },
  {
    name: "a copy saved, with applications that go on with the original",
    options: (tag) => {
      const reason = { message: rustSays[tag].notWritten, original: null };
      return { editor: { own: false, still: { applications: ["Enshrouded", "Notepad"], reason } } };
    },
    reach: async (page) => {
      await writeAName(page);
      await page.locator(".editor__save").click();
      await expect(page.locator(".editor__foot [role=alert]")).toContainText("Enshrouded");
    },
  },
  {
    name: "one saved that the panel cannot show",
    options: (tag) => ({ ...TWO, editor: { notShown: { message: rustSays[tag].doesNotFit, original: null } } }),
    reach: async (page) => {
      await writeAName(page);
      await emitTemplatePicked(page, "other.yaml");
      await page.locator(".editor__save").click();
      await expect(page.locator(".editor__foot [role=alert]")).toBeVisible();
    },
  },
  {
    name: "the question of the changes that are not saved",
    options: () => {
      // One of Plinth, whose foot says where the changes go.
      const active = { key: "builtin:editor.yaml", label: "editor" };
      return { editor: { own: false }, templates: { builtin: [active], active } };
    },
    reach: async (page) => {
      await small(page, "map").click();
      await page.locator(".editor__name").fill("Chart");
      await expect(page.locator(".editor__save")).toBeEnabled();
      await emitCloseAsked(page, { kind: "close" });
      await expect(page.locator(".unsaved-dialog[open]")).toBeVisible();
    },
  },
  {
    name: "how a button looks",
    options: () => withButton("map", { look: { ...NO_LOOK, icon: { kind: "named", name: "game:lorc/crossed-swords" } } }),
    reach: reachLook,
  },
  {
    name: "how a button without an icon looks, its name in another language",
    options: (tag) => withButton("map", { look: NO_LOOK, labelLanguage: tag === "en" ? "es" : "en", changesEveryLanguage: true }),
    reach: reachLook,
  },
  {
    name: "a button over an image, whose border is not seen",
    options: () => badlyDressed({ image: FIRE }, [BAD.border]),
    reach: async (page) => {
      await reachColours(page);
      await expectBad(page, 1);
      await expect(page.locator(".look-warnings")).toContainText("Plinth");
    },
  },
  {
    name: "a button with everything hard to read, its name in another language",
    options: (tag) =>
      badlyDressed({}, [BAD.name, BAD.second, BAD.icon, BAD.border], {
        labelLanguage: tag === "en" ? "es" : "en",
        changesEveryLanguage: true,
      }),
    reach: async (page) => {
      await reachColours(page);
      // The row of the image goes with all that, and it did not when the room was measured.
      await expect(page.locator(".look-panel__image")).toBeVisible();
      await expectBad(page, 4);
      // The one of the name, which leaves less room.
      await expect(page.locator(".editor-card > .editor__hint")).toHaveCount(1);
    },
  },
  {
    name: "a button with everything hard to read",
    options: () => badlyDressed({}, [BAD.name, BAD.second, BAD.icon, BAD.border]),
    reach: async (page) => {
      await reachColours(page);
      // The row of the image goes with all that, and it did not when the room was measured.
      await expect(page.locator(".look-panel__image")).toBeVisible();
      await expectBad(page, 4);
    },
  },
  ...EVERY_STATES.flatMap(([which, values]) =>
    ["the first", "the last"].map((one, at) => ({
      name: `everything a card can say of a button of ${which}, in ${one}`,
      options: (tag: UiLanguage) =>
        wholly(tag, { faces: values.map((value) => face(value, { ...WORN, label: "{value} °C", labelLanguage: tag === "en" ? "es" : "en" })) }),
      reach: async (page: Page) => {
        await reachColours(page);
        await chooseNth(page, at === 0 ? 0 : (await stateList(page).count()) === 1 ? values.length : (await stateButtons(page).count()) - 1);
        await expectBad(page, 4);
        // That its value goes there, and the language of its name.
        await expect(page.locator(".editor-card > .editor__hint")).toHaveCount(2);
      },
    })),
  ),
  {
    name: "a colour of a state that has its own, being changed",
    options: (tag) => wholly(tag, { faces: EIGHT_LIMITS }),
    reach: async (page) => {
      await reachColours(page);
      await chooseNth(page, 1);
      await page.locator(".colour-list__one[data-changed]").click();
      await expect(page.locator(".colour-field input")).toHaveCount(3);
      await expect(page.locator(".colour-field > button")).toBeEnabled();
    },
  },
  ...(
    [
      ["behind a button", choosePicture, [BAD.border]],
      [
        "in place of the icon of a button",
        async (page) => {
          await page.locator(".look-panel__icon button").first().click();
          await page.locator(".icon-picker .settings-window__button").first().click();
          await expect(page.locator(".icon-picker")).toHaveCount(0);
        },
        [BAD.name, BAD.second, BAD.border],
      ],
    ] as [string, (page: Page) => Promise<void>, ContrastFailure[]][]
  ).map(([where, choose, bad]) => ({
    name: `a picture that was made smaller ${where}, with everything a card can say`,
    options: (tag: UiLanguage) => picking(wholly(tag, { faces: EIGHT_LIMITS }, {}, bad), LARGE),
    reach: async (page: Page) => {
      await reachColours(page);
      await choose(page);
      await expect(page.locator(".editor-card")).toContainText("3000 × 2000");
      await expectBad(page, bad.length);
    },
  })),
  {
    name: "a picture that is not put, with everything a card can say",
    options: (tag) =>
      picking(wholly(tag, { faces: EIGHT_LIMITS }), { refuse: { message: rustSays[tag].notWritten, original: null } }),
    reach: async (page) => {
      await reachColours(page);
      await choosePicture(page);
      await expect(page.locator(".editor-card [role=alert]")).toBeVisible();
      await expectBad(page, 4);
    },
  },
  {
    name: "a button that cannot be larger, with everything a card can say",
    options: (tag) => wholly(tag, { faces: EIGHT_LIMITS }),
    reach: async (page) => {
      await reachColours(page);
      await page.locator(".editor-card .page-size__step").last().click();
      await expect(page.locator(".editor-card [role=alert]")).toBeVisible();
      await expectBad(page, 4);
    },
  },
  {
    name: "a button with something wrong, with everything a card can say",
    options: (tag) => {
      const { editor } = wholly(tag, { faces: EIGHT_LIMITS });
      return { editor: { ...editor, problem: { ...BAD_KEY, reason: "template", message: rustSays[tag].tooSlow } } };
    },
    reach: async (page) => {
      await reachColours(page);
      await page.locator(".tone-picker__one").nth(3).click();
      await expect(page.locator(".editor-card .editor__problem")).toBeVisible();
      await expectBad(page, 4);
    },
  },
  {
    name: "a blank key, with everything a card can say",
    options: (tag) => wholly(tag, { faces: [face("above 80")] }, { icon: null, hideLabel: true }, [BAD.border]),
    reach: async (page) => {
      await reachColours(page);
      await expectBad(page, 1);
    },
  },
  {
    name: "how a button of the sidebar looks, blank and with everything a card can say",
    options: (tag) =>
      withButton("lock", {
        ...{ tap: oneKey("f12"), shows: true, faces: EIGHT_LIMITS.map(({ value }) => face(value)) },
        ...{ label: "{value} %", labelLanguage: tag === "en" ? "es" : "en", look: { ...NO_LOOK, hideLabel: true } },
      }),
    reach: async (page) => {
      await small(page, "lock").click();
      await gestureAt(page, 3).click();
      await expect(page.locator(".look-panel__why")).toBeVisible();
      await expect(page.locator(".look-warnings")).not.toHaveText("");
    },
  },
  ...["the first colour", "the last colour"].map((which, index) => ({
    name: `${which}, being changed`,
    options: () => badlyDressed({}, [BAD.name, BAD.second, BAD.icon, BAD.border]),
    reach: async (page: Page) => {
      await reachColours(page);
      await page.locator(".colour-list__one").nth(index * 7).click();
      await expect(page.locator(".colour-field")).toBeVisible();
      await expect(page.locator(".colour-field input")).toHaveCount(3);
    },
  })),
  {
    name: "how a button of the sidebar looks",
    options: () => ({}),
    reach: async (page) => {
      await small(page, "lock").click();
      await gestureAt(page, 3).click();
      await expect(page.locator(".look-panel__why")).toBeVisible();
    },
  },
  { name: "the list of icons", options: () => ({}), reach: reachIcons },
  {
    name: "how a button looks that cannot be larger, by one of a long name",
    options: () => withButton("build", { label: LONG_NAMES[2] }),
    reach: async (page) => {
      await reachLook(page);
      await small(page, "map").focus();
      await page.keyboard.press("Control+Shift+ArrowRight");
      await expect(page.locator(".editor-card [role=alert]")).toBeVisible();
    },
  },
  {
    name: "how the button that quits looks",
    options: () => withButton("open_raid", QUITS),
    reach: async (page) => {
      await small(page, "open_raid").click();
      await gestureAt(page, 3).click();
      // It had only the four of its size, and why. Now it has what any other one of a page.
      await expect(page.locator(".editor-card .page-size__step")).toHaveCount(4);
      await expect(page.locator(".tone-picker__one")).toHaveCount(13);
      await expect(page.locator(".colour-list__one")).toHaveCount(8);
      await expect(page.locator(".look-panel__why")).toHaveCount(0);
    },
  },
  {
    name: "how the button that quits looks in the sidebar, its name in another language",
    options: (tag) => withButton("lock", { ...QUITS, labelLanguage: tag === "en" ? "es" : "en" }),
    reach: async (page) => {
      await reachSidebar(page);
      await expect(page.locator(".look-warnings")).toHaveText("");
    },
  },
  ...[false, true].flatMap((quits) =>
    [false, true].map((isPictured) => ({
      name: `how ${quits ? "the button that quits" : "a button"} looks in the sidebar${isPictured ? ", with a picture behind it" : ""}, with everything a card can say`,
      isFull: true,
      options: (tag: UiLanguage) => inSidebar(tag, quits, isPictured),
      reach: async (page: Page) => {
        await reachSidebar(page);
        // Its second text is none there, and what it has over the picture is not measured.
        await expectBad(page, isPictured ? 0 : 3);
        await expect(page.locator(".look-warnings")).not.toHaveText("");
        await expect(page.locator(".editor-card > .editor__hint")).not.toHaveCount(0);
      },
    })),
  ),
  {
    name: "a button of the sidebar with limits, past one, with everything a card can say",
    isFull: true,
    options: (tag) => inSidebar(tag, false, true, { tap: oneKey("f12"), shows: true, label: "{value} %", faces: EIGHT_LIMITS }),
    reach: async (page) => {
      await reachSidebar(page);
      await chooseNth(page, 1);
      await expect(page.locator(".look-warnings")).not.toHaveText("");
    },
  },
  // The lock and the mouse while they are on: a line more than any other state, and a warning more.
  ...(["lock", "mouse"] as const).flatMap((which) =>
    [
      { what: "everything hard to read", its: {}, bad: [BAD.name, BAD.icon, { ...BAD.border, background: "color.sidebar.background" }], isPictured: false },
      { what: "an image that is the same when it is off", its: { image: FIRE }, bad: [], isPictured: false },
      { what: "the same image, over that of the panel", its: { image: FIRE }, bad: [], isPictured: true },
    ].map(({ what, its, bad, isPictured }) => ({
      name: `how the ${which} looks while it is on, with ${what}, with everything a card can say`,
      isFull: true,
      options: (tag: UiLanguage): FakeOptions => {
        const image = "image" in its;
        const { editor } = withButton("lock", {
          tap: { kind: "app", action: which === "lock" ? "app.toggle_lock" : "app.toggle_mouse_guard" },
          // Without a name of its own, on is called as the button: in another language, that is said too.
          labelLanguage: tag === "en" ? "es" : "en",
          label: LONG_NAMES[0],
          look: { ...NO_LOOK, ...its, hideLabel: image, style: { "color.button.background.rest": "#33669980" } },
          shows: true,
          faces: [face("on", { look: { ...NO_LOOK, ...(image ? { style: { [TEXT]: "#ffffff" } } : { ...WORN.look }) } })],
        });
        const images = { [FIRE.path]: { uri: FIRE_DRAWN, mask: false } };
        return { editor: { ...editor, template: behindAll(editor, isPictured), images, badly: [{ id: "lock", face: 0, failures: bad }] } };
      },
      reach: async (page: Page) => {
        await small(page, "lock").click();
        await gestureAt(page, 3).click();
        await chooseNth(page, 1);
        await expect(page.locator(".look-panel__image")).toBeVisible();
        // The one of being touched is not there: nobody would see it.
        await expect(page.locator(".colour-list__one")).toHaveCount(7);
        await expectBad(page, bad.length);
        await expect(page.locator(".look-warnings")).not.toHaveText("");
      },
    })),
  ),
  // The fullest it can be: with something wrong too, said with the state it is in.
  ...(
    [
      ["its same image, whose border is not seen", { image: FIRE }, [BAD.border]],
      ["everything hard to read and an icon that was made smaller", {}, [BAD.name, BAD.second, BAD.border]],
    ] as [string, Partial<ButtonLook>, ContrastFailure[]][]
  ).map(([what, its, bad]) => ({
    name: `how a lock on a page looks while it is on, with ${what} and something wrong, with everything a card can say`,
    isFull: true,
    options: (tag: UiLanguage): FakeOptions => {
      const isPictured = "image" in its;
      const { editor } = badlyDressed({ ...its, ...(isPictured && { icon: null, hideLabel: true, tone: null }) }, [], {
        tap: { kind: "app", action: "app.toggle_lock" },
        labelLanguage: tag === "en" ? "es" : "en",
        label: LONG_NAMES[0],
        shows: true,
        // What is on is told apart by none of it: the text is not seen, with its name hidden.
        faces: [face("on", { look: { ...NO_LOOK, ...(isPictured ? { style: { [TEXT]: "#ffffff" } } : WORN.look) } })],
      });
      const problem = { ...BAD_KEY, reason: "template", message: rustSays[tag].tooSlow, gesture: null, face: 0 };
      return { editor: { ...editor, problem, picks: [LARGE], badly: [{ id: "map", face: 0, failures: bad }] } };
    },
    reach: async (page: Page) => {
      await reachLook(page);
      await chooseNth(page, 1);
      if (!("image" in its)) {
        await page.locator(".look-panel__icon button").first().click();
        await page.locator(".icon-picker .settings-window__button").first().click();
        await expect(page.locator(".editor-card")).toContainText("3000 × 2000");
      } else await page.locator(".colour-list__one[data-changed]").first().waitFor();
      // Something is changed, for what is wrong to be said.
      await page.locator(".editor__name").fill("Locked");
      await expect(page.locator(".editor-card .editor__problem")).toBeVisible();
      await expectBad(page, bad.length);
      await expect(page.locator(".colour-list__one")).toHaveCount(7);
    },
  })),
  // Before it writes anything of how it is while it is on: what each of the two says of the other.
  ...[0, 1].map((at) => ({
    name: `how a lock looks ${["off", "on"][at]} before on has anything, with everything a card can say`,
    isFull: true,
    options: (tag: UiLanguage): FakeOptions => {
      const { editor } = badlyDressed({ image: FIRE, icon: null, hideLabel: true, tone: null }, [], {
        tap: { kind: "app", action: "app.toggle_lock" },
        labelLanguage: tag === "en" ? "es" : "en",
        label: LONG_NAMES[0],
      });
      return { editor: { ...editor, badly: [{ id: "map", face: at === 0 ? null : 0, failures: [BAD.border] }] } };
    },
    reach: async (page: Page) => {
      await reachLook(page);
      await chooseNth(page, at);
      await expectBad(page, 1);
    },
  })),
  {
    name: "why the lock has no keys to change while it is on, its name in another language",
    options: (tag) => withButton("lock", { labelLanguage: tag === "en" ? "es" : "en", label: LONG_NAMES[0] }),
    reach: async (page) => {
      await small(page, "lock").click();
      await chooseNth(page, 1);
      await expect(page.locator(".editor-gestures__panel .editor__hint")).toHaveCount(1);
    },
  },
  {
    name: "the lock made another button, whose look while it was on goes",
    options: () => withButton("lock", { shows: true, faces: [face("on", WORN)] }),
    reach: async (page) => {
      await small(page, "lock").click();
      await page.locator(".editor-card select").selectOption("app.quit");
      await expect(stateButtons(page)).toHaveCount(0);
    },
  },
  {
    name: "how the buttons look could not be read",
    options: () => ({ editor: { failLooks: [2] } }),
    reach: async (page) => {
      await small(page, "map").click();
      await page.locator(".editor__name").fill("Chart");
      await expect(page.locator(".editor__save")).toBeEnabled();
    },
  },
  {
    name: "no icon found, and a picture that is not put in its place",
    options: (tag) => ({ editor: { picks: [{ refuse: { message: rustSays[tag].notWritten, original: null } }] } }),
    reach: async (page) => {
      await reachIcons(page);
      await page.locator(".icon-picker [type=search]").fill("espada");
      await expect(page.locator(".icon-picker__none")).toBeVisible();
      await page.locator(".icon-picker .settings-window__button").first().click();
      await expect(page.locator(".icon-picker [role=alert]")).toBeVisible();
    },
  },
  {
    name: "icons that could not be read",
    options: () => ({ failIcons: [1] }),
    reach: async (page) => {
      await reachLook(page);
      await page.locator(".look-panel__icon button").first().click();
      await expect(page.locator(".icon-picker__failed")).toBeVisible();
    },
  },
  {
    name: "no icon found",
    options: () => ({}),
    reach: async (page) => {
      await reachIcons(page);
      await page.locator(".icon-picker [type=search]").fill("espada");
      await expect(page.locator(".icon-picker__none")).toBeVisible();
    },
  },
  {
    name: "a picture of the user that was made smaller",
    options: () => ({ editor: { picks: [LARGE] } }),
    reach: async (page) => {
      await reachLook(page);
      await page.locator(".look-panel__image button").first().click();
      await expect(page.locator(".editor-card")).toContainText("3000 × 2000");
    },
  },
  {
    name: "a picture of the user that is not put",
    options: (tag) => ({ editor: { picks: [{ refuse: { message: rustSays[tag].notWritten, original: null } }] } }),
    reach: async (page) => {
      await reachLook(page);
      await page.locator(".look-panel__image button").first().click();
      await expect(page.locator(".editor-card [role=alert]")).toBeVisible();
    },
  },
  {
    name: "the question of the folder",
    options: () => ({ editor: { picks: [OWN_FIRE], folders: ["A name as long as the ones people write"] } }),
    reach: async (page) => {
      await reachLook(page);
      await page.locator(".look-panel__image button").first().click();
      await expect(page.locator(".editor__save")).toBeEnabled();
      await page.locator(".editor__save").click();
      await expect(page.locator(".folder-dialog[open]")).toBeVisible();
    },
  },
  {
    name: "the pages and the folders, with a page chosen",
    options: () => MANY_PAGES,
    reach: async (page) => {
      await reachPages(page);
      await treeAt(page, 0).click();
      await expect(page.locator(".page-card input")).toBeVisible();
    },
  },
  ...[
    { name: "the theme of the template, with as many values of its own as it can have", options: () => MANY_ON_ARTE },
    { name: "the theme of a template without values of its own", options: () => MANY_PAGES },
  ].map((one) => ({ ...one, reach: async (page: Page) => reachTheme(page) })),
  ...[
    { name: "the theme and the two backgrounds, with as many values of its own as it can have", at: "template", pick: null },
    { name: "a background of the template that was made smaller", at: "template", pick: { ...LARGE, name: `${LONG_FILE}.jpg` } },
    { name: "a background of the template that is not put", at: "template", pick: "refused" as const },
    { name: "a page with a background of its own that was made smaller", at: "page", pick: { ...LARGE, name: `${LONG_FILE}.jpg` } },
    { name: "a page whose background is not put", at: "page", pick: "refused" as const },
  ].map(({ name, at, pick }) => ({
    name: `${name}, with something wrong at the foot and another template on the panel`,
    options: (tag: UiLanguage): FakeOptions => {
      const { template } = MANY_ON_ARTE.editor;
      const its = { kind: "file" as const, path: `images/${LONG_FILE}.png` };
      const problem = { ...BAD_KEY, reason: "template", message: rustSays[tag].tooSlow, button: "b1_0" };
      const picks = pick === "refused" ? [{ refuse: { message: rustSays[tag].notWritten, original: null } }] : [pick];
      return {
        ...TWO,
        editor: { template: template && { ...template, background: its, panelBackground: its }, images: { [its.path]: { uri: WATER.uri, mask: false } }, problem, picks },
      };
    },
    reach: async (page: Page) => {
      await reachPages(page);
      await treeAt(page, 0).click();
      await page.locator(".page-card input").fill("Wwwwwwwwwwwwwwwwwwwwwwww");
      await emitTemplatePicked(page, "other.yaml");
      await expect(page.locator(".editor__other")).toBeVisible();
      await expect(page.locator(".editor__foot [role=alert]")).toBeVisible();
      if (at === "template") await expectThemeInSight(page);
      if (pick !== null) {
        // What opens a file ends in an ellipsis in every language.
        await page.locator(".page-card button", { hasText: /…$/ }).first().click();
        const said = page.locator(`.pages-pane [role=${pick === "refused" ? "alert" : "status"}]`);
        await expect(said).toBeInViewport({ ratio: 1 });
      }
      for (const one of await page.locator(".pages-pane .page-card button").all()) await expect(one).toBeInViewport({ ratio: 1 });
    },
  })),
  ...EVERY_STATES.map(([which, values]) => ({
    name: `the look of a button of ${which} over a background, with everything a card can say`,
    options: (tag: UiLanguage): FakeOptions => {
      const { editor } = wholly(tag, { faces: values.map((value) => face(value)) });
      const template = editor?.template && { ...editor.template, panelBackground: { kind: "file" as const, path: "images/water.svg" } };
      return { editor: { ...editor, template, images: { ...editor?.images, "images/water.svg": { uri: WATER.uri, mask: false } } } };
    },
    reach: async (page: Page) => {
      await reachColours(page);
      await expectBad(page, 4);
    },
  })),
  {
    name: "the theme of the template, with something wrong at the foot and another one on the panel",
    options: (tag) => ({
      ...TWO,
      editor: { ...MANY_ON_ARTE.editor, problem: { ...BAD_KEY, reason: "template", message: rustSays[tag].tooSlow, button: "b1_0" } },
    }),
    reach: async (page) => {
      await reachPages(page);
      await treeAt(page, 0).click();
      await page.locator(".page-card input").fill("Wwwwwwwwwwwwwwwwwwwwwwww");
      await emitTemplatePicked(page, "other.yaml");
      await expect(page.locator(".editor__other")).toBeVisible();
      await expect(page.locator(".editor__foot [role=alert]")).toBeVisible();
      await expectThemeInSight(page);
    },
  },
  {
    name: "a folder chosen among the pages",
    options: () => MANY_PAGES,
    reach: async (page) => {
      await reachPages(page);
      await treeAt(page, 1).click();
      await expect(treeAt(page, 1)).toHaveAttribute("aria-selected", "true");
      // Its name, what it does and taking it away are there with the tree, which goes on being read.
      await expect(page.locator(".pages-pane input[type=text]")).toBeInViewport({ ratio: 1 });
      await expect(page.locator(".pages-pane .editor-choices__one")).toHaveCount(3);
      for (const one of await page.locator(".pages-pane .editor-choices__one").all()) await expect(one).toBeInViewport({ ratio: 1 });
      await expect(page.locator(".pages-pane .page-card__delete")).toBeInViewport({ ratio: 1 });
    },
  },
  {
    name: "a folder without a name, which cannot be saved",
    options: () => MANY_PAGES,
    reach: async (page) => {
      await reachPages(page);
      await reachNewFolder(page);
      await expect(page.locator(".editor__foot [role=alert]")).toBeVisible();
      await expect(page.locator(".page-tree [data-problem]")).toBeInViewport({ ratio: 0.9 });
      await expect(page.locator(".pages-pane .page-card__delete")).toBeInViewport({ ratio: 1 });
    },
  },
  {
    name: "a folder that has no room for its button",
    options: () => {
      const { template } = MANY_PAGES.editor;
      const pages = template?.pages.map((one, at) => (at === 0 ? { ...one, rows: 1, cols: 1 } : one));
      return { editor: { template: template && { ...template, pages: pages ?? [] } } };
    },
    reach: async (page) => {
      await reachPages(page);
      await page.locator(".pages-pane .settings-window__buttons button").nth(1).click();
      await expect(page.locator(".pages-pane [role=alert]")).toBeInViewport({ ratio: 1 });
    },
  },
  {
    name: "a folder that cannot go, and why, with its card",
    options: (tag) => ({
      // What opens the one of the sidebar, which leaves no page empty.
      editor: { ...MANY_PAGES.editor, without: [{ id: "s", problem: problemOf("no-way-in", rustSays[tag].noWayIn) }] },
    }),
    reach: async (page) => {
      await reachPages(page);
      await treeAt(page, 15).click();
      await page.locator(".pages-pane .page-card__delete").click();
      await page.locator(".gone-dialog__yes").click();
      await expect(page.locator(".pages-pane [role=alert]")).toBeInViewport({ ratio: 1 });
    },
  },
  {
    name: "the question of what goes with a folder, as long as it can be",
    options: () => MANY_INSIDE,
    reach: async (page) => {
      await reachPages(page);
      await treeAt(page, 1).click();
      await page.locator(".pages-pane .page-card__delete").click();
      const list = page.locator(".gone-dialog[open] .gone-dialog__list");
      // Its page and those of the twelve inside it, what opened it and the long presses that did.
      await expect(list.locator("li")).toHaveCount(1 + 12 + 1 + 12);
      expect(await list.evaluate((one) => one.scrollHeight > one.clientHeight)).toBe(true);
      await expect(page.locator(".gone-dialog__yes")).toBeInViewport({ ratio: 1 });
    },
  },
  {
    name: "the only way into a folder, which offers to delete it",
    options: () => ({}),
    reach: async (page) => {
      await page.locator('[data-button="open_raid"]').first().click();
      await page.locator(".editor-card__tool").last().click();
      await expect(page.locator(".editor-card [role=alert]")).toBeInViewport({ ratio: 1 });
      await expect(page.locator(".editor-card .page-card__delete")).toBeInViewport({ ratio: 1 });
    },
  },
  ...["how it looks", "what it does"].map((where, at) => ({
    name: `the only way into a folder, with states and everything a card can say, in ${where}`,
    options: (tag: UiLanguage): FakeOptions => {
      const { editor } = wholly(tag, { faces: EIGHT_LIMITS, tap: { kind: "app", action: "app.open_folder:raid" }, keysLanguage: tag === "en" ? "es" : "en", changesEveryLanguage: true });
      const template = editor?.template;
      const buttons = template?.buttons.map((one) => (one.id === "open_raid" ? { ...one, tap: oneKey("r") } : one));
      return { editor: { ...editor, ...(template && { template: { ...template, buttons: buttons ?? [] } }), without: [{ id: "map", problem: problemOf("no-way-in", rustSays[tag].noWayIn) }] } };
    },
    reach: async (page: Page) => {
      await reachColours(page);
      await expectBad(page, 4);
      if (at === 1) await gestureAt(page, 0).click();
      await page.locator(".editor-card__tool").last().click();
      await expect(page.locator(".editor-card [role=alert]")).toBeInViewport({ ratio: 1 });
      await expect(page.locator(".editor-card .page-card__delete")).toBeInViewport({ ratio: 1 });
    },
  })),
  {
    name: "something wrong in a state, said at the foot of the pages, with another template on the panel",
    options: (tag) => {
      const { template } = MANY_PAGES.editor;
      const buttons = template?.buttons.map((one) => (one.id === "b1_0" ? { ...one, tap: oneKey("m"), shows: true, faces: EIGHT_LIMITS } : one));
      const problem = { ...BAD_KEY, reason: "template", message: rustSays[tag].tooSlow, button: "b1_0", face: 7 };
      return { ...TWO, editor: { template: template && { ...template, buttons: buttons ?? [] }, problem } };
    },
    reach: async (page) => {
      await reachPages(page);
      await treeAt(page, 0).click();
      await page.locator(".page-card input").fill("Wwwwwwwwwwwwwwwwwwwwwwww");
      await emitTemplatePicked(page, "other.yaml");
      await expect(page.locator(".editor__other")).toBeVisible();
      await expect(page.locator(".editor__foot [role=alert]")).toContainText("10");
      await expect(page.locator(".page-card__delete")).toBeInViewport({ ratio: 1 });
    },
  },
  {
    name: "a page without buttons, which cannot be saved",
    options: () => MANY_PAGES,
    reach: async (page) => {
      await reachPages(page);
      // The first button of the pane is what closes it.
      await page.locator(".pages-pane .settings-window__buttons button").first().click();
      await page.locator(".page-card input").fill("Wwwwwwwwwwwwwwwwwwwwwwww");
      await expect(page.locator(".editor__foot [role=alert]")).toContainText("Wwwwwwwwwwwwwwwwwwwwwwww");
    },
  },
  {
    name: "a page that cannot go, and why",
    options: (tag) => ({
      editor: { ...MANY_PAGES.editor, without: [{ id: "p0", problem: problemOf("no-way-in", rustSays[tag].noWayIn) }] },
    }),
    reach: async (page) => {
      await reachPages(page);
      await treeAt(page, 0).click();
      await page.locator(".page-card button").last().click();
      await page.locator(".gone-dialog__yes").click();
      await expect(page.locator(".pages-pane [role=alert]")).toBeVisible();
    },
  },
  {
    name: "the question of what goes with a page, as long as it can be",
    options: () => MANY_PAGES,
    reach: async (page) => {
      await reachPages(page);
      await treeAt(page, 0).click();
      await page.locator(".page-card button").last().click();
      const list = page.locator(".gone-dialog[open] .gone-dialog__list");
      await expect(list.locator("li")).toHaveCount(1 + 1 + 4 * 12);
      // It scrolls itself, and what answers is always in sight.
      expect(await list.evaluate((one) => one.scrollHeight > one.clientHeight)).toBe(true);
      await expect(page.locator(".gone-dialog__yes")).toBeInViewport({ ratio: 1 });
    },
  },
];

/** Opens the section of the buttons in the language `tag`. Nothing is looked for by its text. */
async function openButtonsIn(page: Page, tag: UiLanguage, options: FakeOptions): Promise<void> {
  const active = { key: "editor.yaml", label: "editor" };
  await installFakeBackend(page, {
    language: { offered: TEN_LANGUAGES, system: tag },
    templates: { user: [active], active },
    ...options,
  });
  await page.goto(`/?lang=${tag}#settings`);
  // The templates have their section between the panel and the buttons now, so this is the third.
  await leaveSection(page);
  await page.locator(".settings-window__menu button").nth(2).click();
  await expect(page.locator(".editor-card")).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", tag);
}

/** Until what was last changed is painted, with its letters. */
const isPainted = (page: Page): Promise<void> =>
  page.evaluate(async () => {
    await document.fonts.ready;
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  });

const isFull = ({ name, isFull = false }: Look): boolean => isFull || /everything (a card can say|hard to read)/.test(name);

test("the cards with the most in them are looked at with both letters", () => {
  expect(LOOKS.filter(isFull).length).toBeGreaterThan(35);
});

// The premise was a window of 1040 × 660 that all of this had to fit in, and a room to be left in it: now the window is as
// large as each one needs, and at 1040 × 660 it is reached by scrolling.
for (const tag of TEN_LANGUAGES.map((one) => one.tag as UiLanguage)) {
  test(`nothing_is_cut_and_only_the_lists_scroll in ${tag}`, async ({ context }) => {
    test.setTimeout(600_000);
    for (const one of LOOKS) {
      const { name, options, reach } = one;
      await test.step(name, async () => {
        const page = await context.newPage();
        const isWithBoth = isFull(one);
        if (!isWithBoth) await widenLetters(page, tag);
        await giveWindow(page);
        await openButtonsIn(page, tag, options(tag));
        await reach(page);
        if (isWithBoth) {
          await expectFits(page, `${tag}: Buttons, ${name}, with these letters`, false);
          await widenNow(page, tag);
        }
        await expectFits(page, `${tag}: Buttons, ${name}, with wider ones`);
        await page.close();
      });
    }
  });
}

test("the window does not change its size while something is written, and it does once after it", async ({ page }) => {
  // The card that takes the most, so whatever else is said asks for more.
  const full = LOOKS.find(({ name }) => name.startsWith("the look of a button of the same limit twice"))!;
  await widenLetters(page, "es");
  // Upright, so it has to be taller.
  await giveWindow(page, { room: { width: 1040, height: 1361 } });
  const options = full.options("es");
  // What is written is wrong, and that is said in the card and at the foot.
  const problem = { ...BAD_KEY, message: rustSays.es.tooSlow, button: "map" };
  await openButtonsIn(page, "es", { ...options, editor: { ...options.editor, problem } });
  await full.reach(page);
  await settled(page);
  const [before, size] = [(await sizesAsked(page)).length, await windowSizeOf(page)];
  expect(size.height, "it has grown for the card").toBeGreaterThan(660);

  await page.locator(".editor__name").click();
  await page.keyboard.press("ControlOrMeta+a");
  for (const letter of "Mapa") {
    await page.keyboard.type(letter);
    await settled(page);
  }
  await expect(page.locator(".editor__foot [role=alert]")).toBeVisible();
  await settled(page);
  expect(await windowSizeOf(page)).toEqual(size);
  expect((await sizesAsked(page)).length).toBe(before);

  await endWriting(page);
  expect((await sizesAsked(page)).length).toBe(before + 1);
  expect((await windowSizeOf(page)).height).toBeGreaterThan(size.height);
  expect((await page.evaluate(drawnWrong)).filter((one) => one.includes("scrolls down"))).toEqual([]);
});

// --- How it looks ---

/** The tab of the look of the button `label`, and what is in it: a row for each thing. */
const lookTab = (page: Page, label: string): Locator => card(page, label).getByRole("tab", { name: /^Look/ });
const iconRow = (page: Page, label: string): Locator =>
  card(page, label).getByRole("tabpanel").getByRole("group", { name: "Icon", exact: true });
const chooseIcon = (page: Page, label: string): Locator =>
  iconRow(page, label).getByRole("button", { name: "Choose…", exact: true });
const removeIcon = (page: Page, label: string): Locator =>
  iconRow(page, label).getByRole("button", { name: "Remove the icon", exact: true });

/** The list of icons, its search and what is in it. */
const icons = (page: Page): Locator => page.getByRole("dialog", { name: "Choose an icon", exact: true });
const searchIcon = (page: Page): Locator => icons(page).getByRole("searchbox");
const iconGrid = (page: Page): Locator => page.locator(".icon-picker__icons");
const iconsIn = (page: Page): Locator => iconGrid(page).getByRole("button");
const iconCalled = (page: Page, name: string): Locator => iconGrid(page).getByRole("button", { name, exact: true });

/** The icon a button is drawn with in the small panel. */
const smallIcon = (page: Page, label: string): Locator => onPanel(page, label).locator(".editor-icon");
/** The image behind it there. */
const smallImage = (page: Page, label: string): Locator => onPanel(page, label).locator(".editor-panel__image");
const maskOf = (one: Locator): Promise<string> => one.evaluate((icon) => getComputedStyle(icon).maskImage);

/** Opens the look of the button `label`. */
async function openLook(page: Page, label: string): Promise<void> {
  await onPanel(page, label).click();
  await lookTab(page, label).click();
  await expect(lookTab(page, label)).toHaveAttribute("aria-selected", "true");
}

/** Opens the list of icons for the button `label`, with the first ones in it. */
async function openIcons(page: Page, label: string): Promise<void> {
  await openLook(page, label);
  await chooseIcon(page, label).click();
  await expect(icons(page)).toBeVisible();
  await expect(iconsIn(page)).toHaveCount(ICON_BATCH);
}

/** The icon of the button `label` in the draft that is saved. */
async function savedIcon(page: Page, id: string): Promise<unknown> {
  return find(await savedTemplate(page), id)?.look.icon;
}

test("the look of a button is a tab of its own, after its gestures", async ({ page }) => {
  await openButtons(page, withButton("map", { keysLanguage: "en", changesEveryLanguage: true }));
  await onPanel(page, "Map").click();
  await expect(gestureTabs(page, "Map")).toHaveCount(4);
  await expect(gestureTabs(page, "Map").last()).toHaveText(/^Look/);
  await expect(line(page, "Map", BY_LANGUAGE)).toBeVisible();
  await lookTab(page, "Map").click();
  await expect(chooseIcon(page, "Map")).toBeVisible();
  await expect(whatItDoes(page, "Map"), "what it does is of the gestures").toHaveCount(0);
  await expect(line(page, "Map", BY_LANGUAGE), "and so are its keys").toHaveCount(0);
  await gestureTab(page, "Map", "Long press").click();
  await expect(line(page, "Map", BY_LANGUAGE)).toBeVisible();
  await expect(chooseIcon(page, "Map")).toHaveCount(0);
});

// The tone was said as «Its own» while it could not be chosen. Now it is, and the tab is where its name is read
// without pointing at it.
for (const [what, look, says] of [
  ["neither a tone nor a colour, though it has an icon", { icon: { kind: "named", name: "lucide:hammer" } }, "The template’s"],
  ["a tone", { tone: "danger" }, "Danger"],
  ["a tone and a colour over it", { tone: "muted", style: { "color.button.border": "#ffffff" } }, "Subtle"],
  ["a colour without a tone", { style: { "color.button.border": "#ffffff" } }, "Its own"],
] as [string, Partial<ButtonLook>, string][]) {
  test(`the tab of the look says whose colours the button has: ${what}`, async ({ page }) => {
    await openButtons(page, withButton("build", { look: { ...NO_LOOK, ...look } }));
    await onPanel(page, "Build").click();
    await expect(lookTab(page, "Build")).toHaveText(new RegExp(`^Look\\s*${says}$`));
    await expect(lookTab(page, "Build").locator(".editor-gestures__does"), "whole, if it is cut").toHaveAttribute("title", says);
  });
}

const notRead = (page: Page): Locator => icons(page).getByRole("alert");
const tryAgain = (page: Page): Locator => icons(page).getByRole("button", { name: "Try again", exact: true });

test("icons that cannot be read are said, and asked for again", async ({ page }) => {
  await openButtons(page, { failIcons: [1, 2] });
  await openLook(page, "Map");
  await chooseIcon(page, "Map").click();
  await expect(notRead(page)).toContainText("The icons could not be read.");
  await expect(page.locator(".icon-picker__none"), "it is not that there are none").toHaveCount(0);
  await tryAgain(page).click();
  await expect.poll(async () => (await argsOf(page, "find_icons")).length).toBe(2);
  await expect(notRead(page)).toBeVisible();
  await tryAgain(page).click();
  await expect(iconsIn(page)).toHaveCount(ICON_BATCH);
  await expect(notRead(page)).toHaveCount(0);
  await expect(searchIcon(page), "the focus is not lost with it").toBeFocused();
});

test("a search that fails does not leave the icons of the one before", async ({ page }) => {
  await openButtons(page, { failIcons: [2] });
  await openIcons(page, "Map");
  await searchIcon(page).fill("sword");
  await expect(notRead(page)).toBeVisible();
  await expect(iconsIn(page)).toHaveCount(0);
  await tryAgain(page).click();
  await expect(iconsIn(page)).toHaveCount(4);
  await expect(notRead(page)).toHaveCount(0);
});

test("a batch that fails leaves those there are, and the rest come after them", async ({ page }) => {
  await openButtons(page, { failIcons: [2] });
  await openIcons(page, "Map");
  await iconsIn(page).first().focus();
  await page.keyboard.press("End");
  await expect(notRead(page)).toBeVisible();
  await expect(iconsIn(page)).toHaveCount(ICON_BATCH);
  await tryAgain(page).click();
  await expect(notRead(page)).toHaveCount(0);
  await expect(iconsIn(page)).toHaveCount(2 * ICON_BATCH);
  const names = await iconsIn(page).evaluateAll((all) => all.map((one) => one.getAttribute("aria-label")));
  expect(names).toEqual(FAKE_ICONS.slice(0, 2 * ICON_BATCH));
});

test("an_icon_is_found_and_chosen", async ({ page }) => {
  await openButtons(page);
  await openIcons(page, "Map");
  await expect(searchIcon(page), "it is searched at once").toBeFocused();
  await expect(iconCalled(page, "lucide:map"), "the one there is, is marked").toHaveAttribute("aria-pressed", "true");
  await page.keyboard.type("Sword");
  // Those that start so go first.
  await expect
    .poll(() => iconsIn(page).evaluateAll((all) => all.map((one) => one.getAttribute("aria-label"))))
    .toEqual(["lucide:sword", "lucide:swords", "game:lorc/broadsword", "game:lorc/crossed-swords"]);
  await iconCalled(page, "game:lorc/crossed-swords").click();
  await expect(icons(page), "it closes").toHaveCount(0);
  await expect(iconRow(page, "Map")).toContainText("game:lorc/crossed-swords");
  await expect(foot(page)).toHaveText("There are unsaved changes.");
  expect(await savedIcon(page, "map")).toEqual({ kind: "named", name: "game:lorc/crossed-swords" });
  // It is undone at once, also after saving.
  await undoButton(page).click();
  await expect(iconRow(page, "Map")).toContainText("lucide:map");
});

test("leaving the list of icons changes nothing", async ({ page }) => {
  await openButtons(page);
  for (const leave of [
    () => page.keyboard.press("Escape"),
    () => icons(page).getByRole("button", { name: "Close", exact: true }).click(),
  ]) {
    await openIcons(page, "Map");
    await leave();
    await expect(icons(page)).toHaveCount(0);
    await expect(chooseIcon(page, "Map"), "what opened it has the focus again").toBeFocused();
  }
  await expect(iconRow(page, "Map")).toContainText("lucide:map");
  await expect(undoButton(page)).toBeDisabled();
});

test("Esc clears what is looked for first, and then closes the list of icons", async ({ page }) => {
  await openButtons(page);
  await openIcons(page, "Map");
  await searchIcon(page).fill("sword");
  await expect(iconsIn(page)).toHaveCount(4);
  await page.keyboard.press("Escape");
  await expect(searchIcon(page)).toHaveValue("");
  await expect(iconsIn(page), "all of them are there again").toHaveCount(ICON_BATCH);
  await expect(iconsIn(page).first()).toHaveAccessibleName(FAKE_ICONS[0]);
  await page.keyboard.press("Escape");
  await expect(icons(page)).toHaveCount(0);
  await expect(chooseIcon(page, "Map")).toBeFocused();
  // With nothing written, at once.
  await openIcons(page, "Map");
  await page.keyboard.press("Escape");
  await expect(icons(page)).toHaveCount(0);
  await expect(iconRow(page, "Map"), "and nothing changed").toContainText("lucide:map");
});

test("more icons come as the end of the list gets near, and each is there once", async ({ page }) => {
  await openButtons(page);
  await openIcons(page, "Map");
  const toTheEnd = () => iconGrid(page).evaluate((list) => list.scrollTo(0, list.scrollHeight));
  await expect(async () => {
    await toTheEnd();
    await expect(iconsIn(page)).toHaveCount(FAKE_ICONS.length, { timeout: 200 });
  }).toPass();
  const names = await iconsIn(page).evaluateAll((all) => all.map((one) => one.getAttribute("aria-label")));
  expect(names).toEqual(FAKE_ICONS);
  const asked = (await argsOf(page, "find_icons")) as { query: string; from: number }[];
  expect(new Set(asked.map(({ from }) => from)).size, "no batch is asked for twice").toBe(asked.length);
  // Another search starts at the top.
  await searchIcon(page).fill("shape");
  await expect(iconCalled(page, "lucide:map")).toHaveCount(0);
  await expect(iconCalled(page, "lucide:shape-1")).toBeInViewport();
});

/** The icons in sight, and those of them that are drawn. */
const inSight = (page: Page): Promise<{ all: number; drawn: number }> =>
  iconGrid(page).evaluate((list) => {
    const { top, bottom } = list.getBoundingClientRect();
    const all = [...list.querySelectorAll("button")].filter((one) => {
      const box = one.getBoundingClientRect();
      return box.bottom > top && box.top < bottom;
    });
    return { all: all.length, drawn: all.filter((one) => one.querySelector(".editor-icon") !== null).length };
  });

// Each drawing makes the next one slower: with the thousands there are, the window would stop.
test("every icon in sight is drawn, and not those far from it", async ({ page }) => {
  await openButtons(page);
  await openIcons(page, "Map");
  const drawn = async () => {
    await expect(async () => {
      const seen = await inSight(page);
      expect(seen.all).toBeGreaterThan(40);
      expect(seen.drawn).toBe(seen.all);
    }).toPass();
    return iconGrid(page).locator(".editor-icon").count();
  };
  await drawn();
  // End goes to the last one of all, however many are still to come.
  await iconsIn(page).first().focus();
  await page.keyboard.press("End");
  await expect(iconsIn(page)).toHaveCount(FAKE_ICONS.length);
  await expect(iconsIn(page).last()).toBeFocused();
  expect(await drawn(), "at the end").toBeLessThan(FAKE_ICONS.length);
  await page.keyboard.press("Home");
  expect(await drawn(), "and back at the start").toBeLessThan(FAKE_ICONS.length);
  // Another search starts at the top, from wherever the list was.
  await page.keyboard.press("End");
  await searchIcon(page).fill("thing");
  await expect(iconsIn(page)).toHaveCount(40);
  await expect(iconCalled(page, "game:delapouite/thing-1").locator(".editor-icon")).toHaveCount(1);
});

test("the answer to an older search is not shown", async ({ page }) => {
  await openButtons(page);
  await openIcons(page, "Map");
  await holdAnswers(page, "find_icons");
  await searchIcon(page).fill("hammer");
  await expect.poll(() => heldAnswers(page, "find_icons")).toBe(1);
  await searchIcon(page).fill("broadsword");
  await expect.poll(() => heldAnswers(page, "find_icons")).toBe(2);
  await letAnswerGo(page, "find_icons", 1);
  await expect(iconsIn(page)).toHaveCount(1);
  await letAnswerGo(page, "find_icons", 0);
  await isPainted(page);
  await expect(iconsIn(page)).toHaveCount(1);
  await expect(iconCalled(page, "game:lorc/broadsword")).toBeVisible();
});

/** How each language calls English and a sword. */
const IN_ENGLISH: Record<UiLanguage, { english: RegExp; sword: RegExp }> = {
  en: { english: /English/, sword: /sword/ },
  es: { english: /inglés/, sword: /espada/ },
  de: { english: /[Ee]nglisch/, sword: /Schwert/ },
  fr: { english: /anglais/, sword: /épée/ },
  "pt-BR": { english: /inglês/, sword: /espada/ },
  pl: { english: /angielsk/, sword: /miecz/ },
  ru: { english: /английск/, sword: /меч/ },
  ja: { english: /英語/, sword: /剣/ },
  ko: { english: /영어/, sword: /검|칼/ },
  "zh-Hans": { english: /英文|英语/, sword: /剑/ },
};

for (const tag of TEN_LANGUAGES.map((one) => one.tag as UiLanguage)) {
  test(`the_search_says_the_names_are_in_english in ${tag}`, async ({ page }) => {
    const { english, sword } = IN_ENGLISH[tag];
    await openButtonsIn(page, tag, {});
    await reachIcons(page);
    const help = page.locator(".icon-picker__help");
    await expect(help).toBeVisible();
    await expect(help).toHaveText(english);
    await expect(help, "with an example").toHaveText(/sword/);
    await expect(help, "and what it is").toHaveText(sword);
    const none = page.locator(".icon-picker__none");
    await expect(none).toHaveCount(0);
    // Its name in most of these languages, which finds nothing.
    await page.locator(".icon-picker [type=search]").fill("espada");
    await expect(none).toBeVisible();
    await expect(none).toHaveText(english);
    await expect(page.locator(".icon-picker__icons button")).toHaveCount(0);
    await page.locator(".icon-picker [type=search]").fill("sword");
    await expect(none).toHaveCount(0);
    await expect(page.locator(".icon-picker__icons button")).toHaveCount(4);
  });
}

test("an_icon_is_taken_away", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Map");
  await expect(smallIcon(page, "Map")).toHaveCount(1);
  await removeIcon(page, "Map").click();
  await expect(iconRow(page, "Map")).toContainText("No icon");
  await expect(removeIcon(page, "Map"), "there is nothing more to take away").toBeDisabled();
  await expect(chooseIcon(page, "Map"), "and the focus is still in the row").toBeFocused();
  await expect(smallIcon(page, "Map")).toHaveCount(0);
  await expect(onPanel(page, "Map"), "its name is in its place").toHaveText("Map");
  expect(await savedIcon(page, "map")).toBeNull();
  await undoButton(page).click();
  await expect(smallIcon(page, "Map")).toHaveCount(1);
});

test("the_small_panel_shows_the_new_icon", async ({ page }) => {
  await openButtons(page);
  await openIcons(page, "Raid");
  await expect(smallIcon(page, "Raid")).toHaveCount(0);
  await searchIcon(page).fill("sword");
  const wanted = await maskOf(iconCalled(page, "lucide:swords").locator(".editor-icon"));
  expect(wanted).toContain("data:image/svg+xml");
  await iconCalled(page, "lucide:swords").click();
  // At once, in the small panel, in the list and in the card, and nothing is written.
  await expect(smallIcon(page, "Raid")).toHaveCount(1);
  expect(await maskOf(smallIcon(page, "Raid"))).toBe(wanted);
  expect(await maskOf(row(page, "Raid").locator(".editor-icon"))).toBe(wanted);
  expect(await maskOf(card(page, "Raid").locator(".editor-card__top .editor-icon"))).toBe(wanted);
  expect(await saved(page)).toEqual([]);
  // It goes on being drawn once it is saved, and undone and redone.
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  expect(await maskOf(smallIcon(page, "Raid"))).toBe(wanted);
  await undoButton(page).click();
  await expect(smallIcon(page, "Raid")).toHaveCount(0);
  await redoButton(page).click();
  expect(await maskOf(smallIcon(page, "Raid"))).toBe(wanted);
});

test("an_icon_is_chosen_with_the_keyboard", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await enterOn(page, lookTab(page, "Map"), "Look");
  await enterOn(page, chooseIcon(page, "Map"), "Choose…");
  await expect(searchIcon(page)).toBeFocused();
  await expect(iconsIn(page)).toHaveCount(ICON_BATCH);
  const nth = (at: number) => iconsIn(page).nth(at);
  const across = await iconGrid(page).evaluate((list) => {
    const all = [...list.querySelectorAll("button")];
    return all.filter((one) => one.offsetTop === all[0].offsetTop).length;
  });
  expect(across).toBeGreaterThan(3);
  // It is one stop: from the one that is put, and with Tab again it is left.
  await tabTo(page, nth(0), "the icons");
  await page.keyboard.press("ArrowRight");
  await expect(nth(1)).toBeFocused();
  await expectFocus(page, "the arrow to the right");
  await page.keyboard.press("ArrowDown");
  await expect(nth(1 + across)).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await expect(nth(across)).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(nth(0)).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(nth(0), "past the edge it stays").toBeFocused();
  await page.keyboard.press("End");
  await expect(iconsIn(page).last()).toBeFocused();
  await expectFocus(page, "End");
  await page.keyboard.press("Home");
  await expect(nth(0)).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Tab");
  expect(await iconGrid(page).evaluate((list) => list.contains(document.activeElement)), "Tab leaves them").toBe(false);
  await page.keyboard.press("Shift+Tab");
  await expect(nth(1), "and comes back to the same one").toBeFocused();
  await page.keyboard.press("Enter");
  await expect(icons(page)).toHaveCount(0);
  await expect(chooseIcon(page, "Map")).toBeFocused();
  expect(await savedIcon(page, "map")).toEqual({ kind: "named", name: FAKE_ICONS[1] });
});

test("the look of a template that is only to be read is seen and not changed", async ({ page }) => {
  await openButtons(page, { editor: { readOnly: true } });
  await openLook(page, "Map");
  await expect(iconRow(page, "Map")).toContainText("lucide:map");
  await expect(chooseIcon(page, "Map")).toBeDisabled();
  await expect(removeIcon(page, "Map")).toBeDisabled();
});

// --- The tone, the colours and what reads badly ---

const REST = "color.button.background.rest";
const PRESSED = "color.button.background.pressed";
const TEXT = "color.button.text.rest";
const BORDER = "color.button.border";
const ICON = "color.button.icon.rest";
const HALO = "color.button.halo.rest";
const SHADOW = "color.button.shadow";
const DISC = "color.button.chip.background.rest";

/** The colour of `token` among `vars`, as Rust sends them. */
const colourIn = (vars: Record<string, string>, token: string): string => vars[`--plinth-${token.replaceAll(".", "-")}`];

/** The eight colours, in their order, and whether each can be translucent. */
const COLOURS: [name: string, token: string, takesOpacity: boolean][] = [
  ["Background", REST, true],
  ["Touched", PRESSED, true],
  ["Text", TEXT, false],
  ["Icon", ICON, false],
  ["Border", BORDER, true],
  ["Halo", HALO, true],
  ["Shadow", SHADOW, true],
  ["Disc", DISC, true],
];

const lookPart = (page: Page, label: string, name: string): Locator =>
  card(page, label).getByRole("tabpanel").getByRole("group", { name, exact: true });
const toneOf = (page: Page, label: string, name: string): Locator =>
  lookPart(page, label, "Tone").getByRole("button", { name, exact: true });
const coloursOf = (page: Page, label: string): Locator => lookPart(page, label, "Colours").locator(".colour-list__one");
const colourOf = (page: Page, label: string, name: string): Locator => coloursOf(page, label).filter({ hasText: new RegExp(`^\\s*${name}`) });
const allBack = (page: Page, label: string): Locator =>
  lookPart(page, label, "Colours").getByRole("button", { name: "Back to the tone’s", exact: true });
const nameShown = (page: Page, label: string): Locator =>
  card(page, label).getByRole("checkbox", { name: "Show it on the button", exact: true });
/** What is said of how the button looks: nothing, or what reads badly in one sentence and what else there is. */
const warnings = (page: Page, label: string): Locator => card(page, label).locator(".look-warnings");
/** Checks what is said that reads badly, and with which figures, whatever the sentence. */
const expectSaidBadly = (said: Locator, all: ReturnType<typeof saidBadly>): Promise<void> =>
  expect.poll(async () => saidBadly(await said.innerText())).toEqual(all);

/** What changes the colour `name`, once it is open. */
const colourField = (page: Page, name: string): Locator => page.getByRole("dialog", { name, exact: true });
const codeOf = (page: Page, name: string): Locator => colourField(page, name).getByRole("textbox", { name: "Code", exact: true });
const pickerOf = (page: Page, name: string): Locator => colourField(page, name).locator('input[type="color"]');
const opacityOf = (page: Page, name: string): Locator =>
  colourField(page, name).getByRole("spinbutton", { name: "Opacity", exact: true });

async function openColour(page: Page, label: string, name: string): Promise<void> {
  await colourOf(page, label, name).click();
  await expect(colourField(page, name)).toBeVisible();
}
async function closeColour(page: Page, name: string): Promise<void> {
  await colourField(page, name).getByRole("button", { name: "Close", exact: true }).click();
  await expect(colourField(page, name)).toHaveCount(0);
}
/** Writes in a field of the colour that is open, and leaves it. */
async function writeIn(field: Locator, text: string): Promise<void> {
  await field.fill(text);
  await field.blur();
}

/** `colour` as the page gives it back. */
const asDrawn = (page: Page, colour: string): Promise<string> =>
  page.evaluate((colour) => {
    const probe = document.createElement("i");
    probe.style.backgroundColor = colour;
    document.body.append(probe);
    const drawn = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return drawn;
  }, colour);

type Drawn = "backgroundColor" | "borderTopColor" | "color" | "boxShadow";
const drawnWith = (one: Locator, what: Drawn): Promise<string> => one.evaluate((element, what) => getComputedStyle(element)[what], what);
async function expectDrawn(page: Page, one: Locator, what: Drawn, colour: string, why?: string): Promise<void> {
  await expect.poll(() => drawnWith(one, what), { message: why }).toBe(await asDrawn(page, colour));
}

/** The look of the button `id` in the draft that is saved. */
const savedLook = async (page: Page, id: string) => find(await savedTemplate(page), id)?.look;

/** The look of the button `id` in the draft there is now, which is the last one Rust was asked of. */
const lookNow = async (page: Page, id: string): Promise<ButtonLook | undefined> => {
  const last = (await argsOf(page, "look_edit")).at(-1) as { draft: Editor["template"] } | undefined;
  return last && find(last.draft, id)?.look;
};

/** `editor` with its template on the theme `base`. */
const onThe = (base: string, editor: FakeEditor = {}): FakeEditor => ({
  ...editor,
  template: { ...(editor.template ?? DEFAULT_EDITOR.template), theme: { base, own: 0 } },
});

test("the_small_panel_has_the_colours_of_the_template", async ({ page }) => {
  const icon = { kind: "named", name: "lucide:hammer" } as const;
  const style = { [HALO]: "#11223344", [SHADOW]: "#55667788", [DISC]: "#99aabb" };
  const { editor } = withButton("build", { look: { ...NO_LOOK, icon, tone: "danger", style } });
  await openButtons(page, { editor: onThe("neon", editor) });
  await onPanel(page, "Map").click();

  // One without colours of its own, though it is the one that is chosen: that is said outside of it.
  const map = onPanel(page, "Map");
  await expectDrawn(page, map, "backgroundColor", colourIn(neon.vars, REST));
  await expectDrawn(page, map, "borderTopColor", colourIn(neon.vars, BORDER), "the border is the template's");
  await expectDrawn(page, map, "color", colourIn(neon.vars, TEXT));
  await expectDrawn(page, smallIcon(page, "Map"), "backgroundColor", colourIn(neon.vars, ICON));
  const outlineOf = (one: Locator) => one.evaluate((element) => getComputedStyle(element).outlineStyle);
  expect(await outlineOf(map)).not.toBe("none");
  expect(await outlineOf(onPanel(page, "Build"))).toBe("none");

  // One with a tone, and with the colours a tone does not have.
  const build = onPanel(page, "Build");
  await expectDrawn(page, build, "borderTopColor", colourIn(neon.tones.danger, BORDER));
  await expectDrawn(page, smallIcon(page, "Build"), "backgroundColor", colourIn(neon.tones.danger, ICON));
  const around = await drawnWith(build, "boxShadow");
  expect(around, "its halo").toContain(await asDrawn(page, style[HALO]));
  expect(around, "its shadow").toContain(await asDrawn(page, style[SHADOW]));
  const discs = (one: Locator) =>
    one.evaluate((element) => [...element.querySelectorAll("*")].map((inside) => getComputedStyle(inside).backgroundColor));
  expect(await discs(build), "the disc behind its icon").toContain(await asDrawn(page, style[DISC]));

  // What is under them, and the sidebar.
  await expectDrawn(page, panel(page), "backgroundColor", colourIn(neon.vars, "color.panel.background"));
  await expectDrawn(page, onPanel(page, "Lock"), "borderTopColor", colourIn(neon.vars, BORDER));
  // The window has its own.
  await expectDrawn(page, page.locator(".settings-window"), "color", colourIn(defaultTheme.vars, "color.text.default"));
});

test("the small panel has the icon and the name of a button, and only the icon in a large page", async ({ page }) => {
  await openButtons(page);
  await expect(onPanel(page, "Map")).toHaveText("Map");
  const nameBox = await onPanel(page, "Map").evaluate((button) => {
    const range = document.createRange();
    const texts = document.createTreeWalker(button, NodeFilter.SHOW_TEXT);
    range.selectNodeContents(texts.nextNode()!);
    return range.getBoundingClientRect().top;
  });
  const icon = await boxOf(smallIcon(page, "Map"));
  expect(nameBox, "the name is under it").toBeGreaterThanOrEqual(icon.y + icon.height - 1);

  const { template } = DEFAULT_EDITOR;
  // Icon and name do not fit in four rows, and there it is the icon that is seen.
  for (const [rows, hasName] of [
    [3, true],
    [5, false],
  ] as const) {
    const other = await page.context().newPage();
    const pages = template.pages.map((one, at) => (at === 0 ? { ...one, rows, minRows: rows } : one));
    await openButtons(other, { editor: { template: { ...template, pages } } });
    await expect(smallIcon(other, "Map"), `${rows} rows`).toBeVisible();
    expect(await onPanel(other, "Map").innerText(), `${rows} rows`).toBe(hasName ? "Map" : "");
    await other.close();
  }
});

test("the small panel has the image behind a button", async ({ page }) => {
  await openButtons(page, badlyDressed({ image: FIRE }, []));
  const pictures = await onPanel(page, "Map").evaluate((button) =>
    [button, ...button.querySelectorAll("*")].map((one) =>
      one instanceof HTMLImageElement ? one.src : getComputedStyle(one).backgroundImage,
    ),
  );
  expect(pictures.filter((one) => one.includes(FIRE_DRAWN))).toHaveLength(1);
  await expect(smallIcon(page, "Map").last(), "its icon is over it").toBeVisible();
});

test("the_pressed_colour_is_seen_while_it_is_chosen", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Map");
  const map = onPanel(page, "Map");
  const { vars } = defaultTheme;
  await expectDrawn(page, map, "backgroundColor", colourIn(vars, REST));
  await openColour(page, "Map", "Border");
  await expectDrawn(page, map, "backgroundColor", colourIn(vars, REST), "another colour is not it");
  await closeColour(page, "Border");

  await openColour(page, "Map", "Touched");
  await expectDrawn(page, map, "backgroundColor", colourIn(vars, PRESSED));
  await expectDrawn(page, onPanel(page, "Build"), "backgroundColor", colourIn(vars, REST), "only that button");
  await writeIn(codeOf(page, "Touched"), "#8a2be2");
  await expectDrawn(page, map, "backgroundColor", "#8a2be2");
  // What chooses it does not hide it.
  const [button, field] = [await boxOf(map), await boxOf(colourField(page, "Touched"))];
  const isApart =
    field.x >= button.x + button.width || field.x + field.width <= button.x || field.y >= button.y + button.height || field.y + field.height <= button.y;
  expect(isApart, "the button is in sight").toBe(true);
  await closeColour(page, "Touched");
  await expectDrawn(page, map, "backgroundColor", colourIn(vars, REST));
});

test("a_tone_is_chosen_among_twelve_or_none", async ({ page }) => {
  await openButtons(page, withButton("map", { look: { ...NO_LOOK, style: { [TEXT]: "#fafafa" } } }));
  await openLook(page, "Map");
  const all = lookPart(page, "Map", "Tone").getByRole("button");
  await expect(all).toHaveCount(13);
  const marked = () => all.evaluateAll((all) => all.filter((one) => one.getAttribute("aria-pressed") === "true").map((one) => one.getAttribute("title")));
  expect(await marked()).toEqual(["The template’s"]);
  await toneOf(page, "Map", "Danger").click();
  await expect.poll(marked).toEqual(["Danger"]);
  await expectDrawn(page, onPanel(page, "Map"), "backgroundColor", colourIn(defaultTheme.tones.danger, REST));
  await expectDrawn(page, onPanel(page, "Map"), "color", "#fafafa", "a colour of its own stays over the tone");
  expect(await savedLook(page, "map")).toEqual({ ...NO_LOOK, tone: "danger", style: { [TEXT]: "#fafafa" } });
  await toneOf(page, "Map", "Subtle").click();
  expect((await savedLook(page, "map"))?.tone).toBe("muted");
  await toneOf(page, "Map", "The template’s").click();
  expect((await savedLook(page, "map"))?.tone).toBeNull();
  await expectDrawn(page, onPanel(page, "Map"), "backgroundColor", colourIn(defaultTheme.vars, REST));
});

test("a_colour_is_written_by_its_code", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Map");
  for (const [name, token] of COLOURS) {
    await openColour(page, "Map", name);
    await writeIn(codeOf(page, name), "#ABCDEF");
    await closeColour(page, name);
    expect((await savedLook(page, "map"))?.style[token], name).toMatch(/^#abcdef([0-9a-f]{2})?$/);
  }

  // Half a code is none, and the colour there was stays.
  await openColour(page, "Map", "Background");
  await writeIn(codeOf(page, "Background"), "#123456");
  await expectDrawn(page, onPanel(page, "Map"), "backgroundColor", "#123456");
  for (const wrong of ["#12345", "#1234567", "#12345g", "red", ""]) {
    await writeIn(codeOf(page, "Background"), wrong);
    await expectDrawn(page, onPanel(page, "Map"), "backgroundColor", "#123456", wrong);
  }
  await pickerOf(page, "Background").fill("#654321");
  await expectDrawn(page, onPanel(page, "Map"), "backgroundColor", "#654321", "with the picker");
  await expect(codeOf(page, "Background")).toHaveValue("#654321");
});

test("the opacity of a colour goes from 0 to 100", async ({ page }) => {
  await openButtons(page, withButton("map", { look: { ...NO_LOOK, style: { [BORDER]: "#33669980" } } }));
  await openLook(page, "Map");
  await openColour(page, "Map", "Border");
  await expect(opacityOf(page, "Border")).toHaveValue("50");
  await expect(codeOf(page, "Border"), "the code is the colour alone").toHaveValue("#336699");
  for (const [many, wanted] of [
    ["0", "#33669900"],
    ["1", "#33669903"],
    ["99", "#336699fc"],
    // Opaque, it is written with six figures.
    ["100", "#336699"],
  ]) {
    await writeIn(opacityOf(page, "Border"), many);
    await expect.poll(async () => (await lookNow(page, "map"))?.style, { message: many }).toEqual({ [BORDER]: wanted });
  }
  // Past either end there is nothing: what there was stays, or it is the end.
  await writeIn(opacityOf(page, "Border"), "40");
  for (const [many, end] of [
    ["101", "#336699"],
    ["-1", "#33669900"],
  ]) {
    await writeIn(opacityOf(page, "Border"), many);
    await expectOneOf(page, onPanel(page, "Map"), ["#33669966", end]);
    await writeIn(opacityOf(page, "Border"), "40");
  }
  // Another colour keeps it.
  await writeIn(codeOf(page, "Border"), "#112233");
  await closeColour(page, "Border");
  expect((await savedLook(page, "map"))?.style).toEqual({ [BORDER]: "#11223366" });
});

/** That the border of `one` is one of `colours`. */
async function expectOneOf(page: Page, one: Locator, colours: string[]): Promise<void> {
  await isPainted(page);
  const wanted = await Promise.all(colours.map((colour) => asDrawn(page, colour)));
  expect(wanted).toContain(await drawnWith(one, "borderTopColor"));
}

test("the_text_and_the_icon_have_no_opacity", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Map");
  await expect(coloursOf(page, "Map")).toHaveText(COLOURS.map(([name]) => new RegExp(`^\\s*${name}`)));
  for (const [name, , takesOpacity] of COLOURS) {
    await openColour(page, "Map", name);
    await expect(codeOf(page, name)).toBeVisible();
    await expect(opacityOf(page, name), name).toHaveCount(takesOpacity ? 1 : 0);
    await closeColour(page, name);
  }
});

test("a_colour_changed_has_a_dot_and_goes_back_alone", async ({ page }) => {
  await openButtons(page, withButton("map", { look: { ...NO_LOOK, tone: "danger", style: { [REST]: "#101010" } } }));
  await openLook(page, "Map");
  const dotted = async () => {
    const has = await coloursOf(page, "Map").evaluateAll((all) => all.map((one) => one.hasAttribute("data-changed")));
    return COLOURS.filter((_, at) => has[at]).map(([name]) => name);
  };
  expect(await dotted()).toEqual(["Background"]);
  await openColour(page, "Map", "Border");
  const back = colourField(page, "Border").getByRole("button", { name: "Back to the tone’s", exact: true });
  await expect(back, "it is the tone's already").toBeDisabled();
  await writeIn(codeOf(page, "Border"), "#112233");
  await expect.poll(dotted).toEqual(["Background", "Border"]);
  await back.click();
  await expect.poll(dotted).toEqual(["Background"]);
  await expectDrawn(page, onPanel(page, "Map"), "borderTopColor", colourIn(defaultTheme.tones.danger, BORDER));
  await expectDrawn(page, onPanel(page, "Map"), "backgroundColor", "#101010", "the other one stays");
});

test("the dot of a colour that was changed is drawn", async ({ page }) => {
  await openButtons(page, withButton("map", { look: { ...NO_LOOK, style: { [REST]: "#101010" } } }));
  await openLook(page, "Map");
  const dot = (name: string) =>
    colourOf(page, "Map", name).evaluate((one) => {
      const { content, width, backgroundColor } = getComputedStyle(one, "::after");
      return content !== "none" && parseFloat(width) >= 4 && backgroundColor !== "rgba(0, 0, 0, 0)";
    });
  expect(await dot("Background")).toBe(true);
  expect(await dot("Border")).toBe(false);
});

test("all_the_colours_go_back_at_once", async ({ page }) => {
  const style = { [REST]: "#101010", [BORDER]: "#20202080" };
  await openButtons(page, withButton("map", { look: { ...NO_LOOK, tone: "danger", style } }));
  await openLook(page, "Map");
  await expect(coloursOf(page, "Map").and(page.locator("[data-changed]"))).toHaveCount(2);
  await allBack(page, "Map").click();
  await expect(coloursOf(page, "Map").and(page.locator("[data-changed]"))).toHaveCount(0);
  await expect(allBack(page, "Map"), "there is nothing more to go back from").toBeDisabled();
  expect(await savedLook(page, "map")).toEqual({ ...NO_LOOK, tone: "danger" });
  await undoButton(page).click();
  await expect(coloursOf(page, "Map").and(page.locator("[data-changed]")), "both at once").toHaveCount(2);
});

test("a_colour_that_reads_badly_is_told_and_saved", async ({ page }) => {
  const badly = [{ id: "map", style: { [TEXT]: "#303240" }, failures: [BAD.name] }];
  await openButtons(page, { editor: { badly } });
  await openLook(page, "Map");
  await expect(coloursOf(page, "Map")).toHaveCount(8);
  await expect(warnings(page, "Map")).toHaveText("");
  await openColour(page, "Map", "Text");
  await writeIn(codeOf(page, "Text"), "#303240");
  await expectSaidBadly(warnings(page, "Map"), [["name", 1.2, 4.5]]);
  await closeColour(page, "Text");
  await expect(alert(page), "it is no fault").toHaveCount(0);
  expect((await savedLook(page, "map"))?.style[TEXT]).toBe("#303240");
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await undoButton(page).click();
  await expect(warnings(page, "Map")).toHaveText("");
});

test("each thing that reads badly is told once, by its worst", async ({ page }) => {
  const name = (background: string, ratio: number) => failing("button.text.rest", background, ratio, 4.5);
  const failures = [
    name("button.background.rest", 3.1),
    name("button.background.pressed", 2.1),
    BAD.second,
    BAD.icon,
    { ...BAD.icon, background: "color.button.chip.background.rest", ratio: 1.1 },
    // Just short, and not as if it were enough.
    { ...BAD.border, ratio: 2.99 },
  ];
  await openButtons(page, badlyDressed({}, failures));
  await openLook(page, "Map");
  await expectSaidBadly(warnings(page, "Map"), [
    ["name", 2.1, 4.5],
    ["second text", 1.2, 4.5],
    ["icon", 1.1, 3],
    ["border", 2.9, 3],
  ]);
});

test("over_an_image_it_says_it_cannot_measure", async ({ page }) => {
  await openButtons(page, badlyDressed({ image: FIRE }, []));
  await openLook(page, "Map");
  await expect(warnings(page, "Map")).toHaveText(/image/);
  // One without an image has nothing to be said.
  await openLook(page, "Build");
  await expect(coloursOf(page, "Build")).toHaveCount(8);
  await expect(warnings(page, "Build")).toHaveText("");
});

test("the_name_is_hidden_and_stays_in_the_list", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Map");
  await expect(nameShown(page, "Map")).toBeChecked();
  await nameShown(page, "Map").click();
  await expect(nameShown(page, "Map")).not.toBeChecked();
  // It is still found by its name, which is what a reader says.
  await expect(onPanel(page, "Map")).toBeVisible();
  expect(await onPanel(page, "Map").innerText()).toBe("");
  await expect(smallIcon(page, "Map")).toBeVisible();
  await expect(row(page, "Map")).toContainText("Map");
  await expect(warnings(page, "Map"), "its icon is there").toHaveText("");
  expect((await savedLook(page, "map"))?.hideLabel).toBe(true);
  await undoButton(page).click();
  await expect(nameShown(page, "Map")).toBeChecked();
  expect(await onPanel(page, "Map").innerText()).toBe("Map");
});

test("a_blank_key_is_told", async ({ page }) => {
  await openButtons(page, withButton("map", { look: NO_LOOK }));
  await openLook(page, "Map");
  await expect(nameShown(page, "Map")).toBeChecked();
  await expect(warnings(page, "Map")).toHaveText("");
  await nameShown(page, "Map").click();
  await expect(warnings(page, "Map")).toHaveText(/blank/);
  expect((await savedLook(page, "map"))?.hideLabel, "it is saved all the same").toBe(true);
  await chooseIcon(page, "Map").click();
  await iconCalled(page, "lucide:swords").click();
  await expect(warnings(page, "Map"), "with an icon it is not").toHaveText("");
});

test("dragging_a_colour_is_undone_at_once", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Map");
  const map = onPanel(page, "Map");
  /** Goes over `colours` in the picker, as the mouse does without letting go. */
  const drag = async (name: string, colours: string[]) => {
    await openColour(page, "Map", name);
    for (const colour of colours) {
      await pickerOf(page, name).evaluate((input: HTMLInputElement, colour) => {
        // As the browser puts it, so that React sees that it is another.
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, colour);
        input.dispatchEvent(new Event("input", { bubbles: true }));
      }, colour);
    }
    await closeColour(page, name);
  };
  await drag("Background", ["#101010", "#202020", "#303030"]);
  await expectDrawn(page, map, "backgroundColor", "#303030");
  await drag("Border", ["#404040", "#505050"]);
  await expectDrawn(page, map, "borderTopColor", "#505050");

  await undoButton(page).click();
  await expectDrawn(page, map, "borderTopColor", colourIn(defaultTheme.vars, BORDER));
  await expectDrawn(page, map, "backgroundColor", "#303030", "the other colour is another change");
  await undoButton(page).click();
  await expectDrawn(page, map, "backgroundColor", colourIn(defaultTheme.vars, REST));
  await expect(undoButton(page)).toBeDisabled();
  await redoButton(page).click();
  await expectDrawn(page, map, "backgroundColor", "#303030");
});

test("the colours of a template that is only to be read are seen and not changed", async ({ page }) => {
  await openButtons(page, { editor: { readOnly: true } });
  await openLook(page, "Map");
  await expect(nameShown(page, "Map")).toBeDisabled();
  await expect(allBack(page, "Map")).toBeDisabled();
  for (const all of [coloursOf(page, "Map"), lookPart(page, "Map", "Tone").getByRole("button")]) {
    await expect(all.first()).toBeVisible();
    expect(await all.evaluateAll((all) => all.every((one) => (one as HTMLButtonElement).disabled))).toBe(true);
  }
});

test("the name of a button in the small panel gives way to its icon where both do not fit", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const tall = template.buttons.map((one) => (one.id === "build" ? { ...one, rowSpan: 2 } : one.id === "heal" ? { ...one, look: NO_LOOK } : one));
  for (const [rows, hasBoth] of [
    [3, true],
    [4, false],
  ] as const) {
    const other = await page.context().newPage();
    const pages = template.pages.map((one, at) => (at === 0 ? { ...one, rows, minRows: rows } : one));
    await openButtons(other, { editor: { template: { ...template, pages, buttons: tall } } });
    const nameIn = (label: string) => onPanel(other, label).locator(".editor-panel__name");
    await expect(smallIcon(other, "Map"), `${rows} rows`).toBeVisible();
    await expect(nameIn("Map"), `${rows} rows`).toBeVisible({ visible: hasBoth });
    // In two rows there is room, and without an icon there is nothing to give way to.
    await expect(nameIn("Build"), `two of ${rows} rows`).toBeVisible();
    await expect(nameIn("Heal"), `without an icon, ${rows} rows`).toBeVisible();
    for (const label of hasBoth ? ["Map", "Build"] : ["Build"]) {
      const [button, icon, name] = [await boxOf(onPanel(other, label)), await boxOf(smallIcon(other, label)), await boxOf(nameIn(label))];
      expect(icon.y, `${label}: its icon is whole`).toBeGreaterThanOrEqual(button.y);
      expect(name.y, `${label}: its name is under it`).toBeGreaterThanOrEqual(icon.y + icon.height - 0.5);
      expect(name.y + name.height, `${label}: and whole`).toBeLessThanOrEqual(button.y + button.height);
    }
    await expect(row(other, "Map"), "it is still in the list").toContainText("Map");
    await other.close();
  }
});

test("over an image the small panel has the icon and the name, or the name at the bottom", async ({ page }) => {
  const [map] = DEFAULT_EDITOR.template.buttons;
  const images = { [FIRE.path]: { uri: FIRE_DRAWN, mask: false } };
  /** What is on top at the middle of `one`. */
  const onTop = (one: Locator) =>
    one.evaluate((element) => {
      const { x, y, width, height } = element.getBoundingClientRect();
      const top = document.elementFromPoint(x + width / 2, y + height / 2);
      return element === top || element.contains(top);
    });
  for (const [what, icon] of [
    ["with an icon", map.look.icon],
    ["without one", null],
  ] as const) {
    const other = await page.context().newPage();
    const { editor } = withButton("map", { look: { ...map.look, icon, image: FIRE } });
    await openButtons(other, { editor: { ...editor, images } });
    await expect(onPanel(other, "Map").locator(".editor-panel__image"), what).toBeVisible();
    await expect(smallIcon(other, "Map"), what).toHaveCount(icon === null ? 0 : 1);
    if (icon !== null) expect(await onTop(smallIcon(other, "Map")), "the icon is over it").toBe(true);
    const name = onPanel(other, "Map").locator(".editor-panel__name");
    expect(await onTop(name), `${what}, the name is over it`).toBe(true);
    if (icon === null) {
      const [button, strip] = [await boxOf(onPanel(other, "Map")), await boxOf(name)];
      expect(button.y + button.height - (strip.y + strip.height), "at the bottom").toBeLessThanOrEqual(1.5);
      expect(strip.width, "from side to side").toBeGreaterThan(button.width - 3);
    }
    await other.close();
  }
});

/** A template with its panel and its buttons of `colour`, over the theme of Plinth. */
function allOf(colour: string): FakeEditor {
  const painted = ["color.panel.background", REST, BORDER].map((token) => [`--plinth-${token.replaceAll(".", "-")}`, colour]);
  return { template: { ...DEFAULT_EDITOR.template, theme: { base: null, own: painted.length } }, ownValues: Object.fromEntries(painted) };
}

for (const [what, colour] of [
  ["golden, as the mark is", "#e0b05c"],
  ["dark", "#0b0c12"],
  ["neither light nor dark", "#6f6f6f"],
]) {
  test(`the button chosen is told apart on a template that is ${what}`, async ({ page }) => {
    await openButtons(page, { editor: allOf(colour) });
    await onPanel(page, "Map").click();
    await expectDrawn(page, panel(page), "backgroundColor", colour);
    /** The lines around `one`: the colour and how wide of each. */
    const lines = (one: Locator) =>
      one.evaluate((element) => {
        const { outlineStyle, outlineColor, outlineWidth, boxShadow } = getComputedStyle(element);
        const [, edge, width] = /^(rgba?\([^)]*\)) 0px 0px 0px ([\d.]+)px/.exec(boxShadow) ?? [];
        return [
          ...(outlineStyle === "none" ? [] : [{ colour: outlineColor, width: parseFloat(outlineWidth) }]),
          ...(edge === undefined ? [] : [{ colour: edge, width: parseFloat(width) }]),
        ];
      });
    const around = await lines(onPanel(page, "Map"));
    expect(around).toHaveLength(2);
    for (const { width } of around) expect(width).toBeGreaterThanOrEqual(2);
    const light = (drawn: string) => {
      const [r, g, b] = drawn.match(/[\d.]+/g)!.map(Number);
      const linear = [r, g, b].map((one) => (one / 255 <= 0.04045 ? one / 255 / 12.92 : ((one / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
    };
    const under = light(await asDrawn(page, colour));
    const contrasts = around.map(({ colour }) => {
      const [high, low] = [light(colour), under].sort((a, b) => b - a);
      return (high + 0.05) / (low + 0.05);
    });
    expect(Math.max(...contrasts), "one of the two is seen").toBeGreaterThanOrEqual(3);
    expect(await lines(onPanel(page, "Build")), "and only on that one").toEqual([]);
  });
}

test("the disc is behind an icon that is a file too", async ({ page }) => {
  const { editor } = withButton("map", { look: { ...NO_LOOK, icon: FIRE, style: { [DISC]: "#99aabb" } } });
  await openButtons(page, { editor: { ...editor, images: { [FIRE.path]: { uri: FIRE_DRAWN, mask: false } } } });
  const isOnTop = await smallIcon(page, "Map").evaluate((icon) => {
    const { x, y, width, height } = icon.getBoundingClientRect();
    return document.elementFromPoint(x + width / 2, y + height / 2) === icon;
  });
  expect(isOnTop).toBe(true);
});

test("the button that quits has its own colours in the small panel", async ({ page }) => {
  const { editor } = withButton("lock", { tap: { kind: "app", action: "app.quit" } });
  await openButtons(page, { editor: onThe("neon", editor) });
  await expectDrawn(page, onPanel(page, "Lock"), "backgroundColor", colourIn(neon.vars, "color.quit.background"));
});

test("the_small_panel_shows_a_dressed_sidebar", async ({ page }) => {
  const look: ButtonLook = { ...NO_LOOK, icon: { kind: "named", name: "lucide:sword" }, image: FIRE, tone: "danger", style: { [HALO]: "#11223344" } };
  const { editor } = withButton("lock", { look });
  const sidebar = { kind: "sidebar" } as const;
  const { buttons } = editor!.template!;
  const more = [
    { ...buttons[0], ...QUITS, id: "leave", label: "Leave", place: sidebar, row: 1, col: 0 },
    { ...buttons[0], ...QUITS, look: { ...NO_LOOK, tone: "info", style: { [TEXT]: "#112233" } }, id: "bye", label: "Bye", place: sidebar, row: 2, col: 0 },
  ];
  await openButtons(page, {
    editor: {
      images: { [FIRE.path]: { uri: FIRE_DRAWN, mask: false } },
      template: { ...editor!.template!, theme: { base: "neon", own: 0 }, buttons: [...buttons, ...more] },
    },
  });
  // The bar has its own colour behind them.
  await expectDrawn(page, page.locator(".editor-panel__sidebar"), "backgroundColor", colourIn(neon.vars, "color.sidebar.background"));

  const lock = onPanel(page, "Lock");
  await expectDrawn(page, lock, "borderTopColor", colourIn(neon.tones.danger, BORDER));
  await expect(smallImage(page, "Lock")).toHaveAttribute("src", FIRE_DRAWN);
  await expect(smallIcon(page, "Lock")).toBeVisible();
  expect(await drawnWith(lock, "boxShadow")).toContain(await asDrawn(page, "#11223344"));

  // One that quits is red and with nothing around it, but for the border of the template.
  const leave = onPanel(page, "Leave");
  await expectDrawn(page, leave, "backgroundColor", colourIn(neon.vars, "color.quit.background"));
  await expectDrawn(page, leave, "color", colourIn(neon.vars, "color.quit.text"));
  await expectDrawn(page, leave, "borderTopColor", colourIn(neon.vars, BORDER));
  expect(await drawnWith(leave, "boxShadow")).not.toMatch(/rgba?\((?!0, 0, 0, 0\))/);
  // Its colour while it is touched is seen as that of the others.
  await openLook(page, "Leave");
  await openColour(page, "Leave", "Touched");
  await expectDrawn(page, leave, "backgroundColor", neon.quit["--plinth-color-button-background-pressed"]);
  await closeColour(page, "Touched");

  const bye = onPanel(page, "Bye");
  await expectDrawn(page, bye, "backgroundColor", colourIn(neon.tones.info, REST));
  await expectDrawn(page, bye, "color", "#112233");
});

/** What is said of a picture behind the sidebar. */
const BEHIND_THE_BAR = "There is an image behind the sidebar: Plinth cannot measure whether the button stands out on it.";

test("what_reads_badly_in_the_sidebar_is_told", async ({ page }) => {
  const border = { ...BAD.border, background: "color.sidebar.background" };
  const { editor } = withButton("lock", {});
  await openButtons(page, {
    editor: {
      ...editor,
      badly: [
        { id: "lock", style: { [BORDER]: "#202230" }, failures: [border] },
        { id: "lock", style: { [TEXT]: "#303240" }, failures: [BAD.name] },
      ],
    },
  });
  await openLook(page, "Lock");
  await expect(warnings(page, "Lock")).toHaveText("");
  await openColour(page, "Lock", "Border");
  await writeIn(codeOf(page, "Border"), "#202230");
  await closeColour(page, "Border");
  await expectSaidBadly(warnings(page, "Lock"), [["border", 1.2, 3]]);
  await openColour(page, "Lock", "Text");
  await writeIn(codeOf(page, "Text"), "#303240");
  await closeColour(page, "Text");
  await expectSaidBadly(warnings(page, "Lock"), [
    ["name", 1.2, 4.5],
    ["border", 1.2, 3],
  ]);
  await expect(warnings(page, "Lock")).not.toContainText(BEHIND_THE_BAR);
  await expect(alert(page), "it is no fault").toHaveCount(0);
  expect((await savedLook(page, "lock"))?.style).toEqual({ [BORDER]: "#202230", [TEXT]: "#303240" });
});

test("behind_the_sidebar_an_image_cannot_be_measured", async ({ page }) => {
  await openButtons(page, { editor: { template: behindAll(undefined, true), images: { [FIRE.path]: { uri: FIRE_DRAWN, mask: false } } } });
  await openLook(page, "Lock");
  await expect(warnings(page, "Lock"), "with nothing of its own there is nothing to say").toHaveText("");
  await openColour(page, "Lock", "Border");
  await writeIn(codeOf(page, "Border"), "#405060");
  await closeColour(page, "Border");
  await expect(warnings(page, "Lock")).toHaveText(BEHIND_THE_BAR);
  // It is saved all the same.
  await expect(alert(page)).toHaveCount(0);
  expect((await savedLook(page, "lock"))?.style).toEqual({ [BORDER]: "#405060" });
  // One of a page is measured on the colour of the pages.
  await openLook(page, "Map");
  await openColour(page, "Map", "Border");
  await writeIn(codeOf(page, "Border"), "#405060");
  await closeColour(page, "Border");
  await expect(warnings(page, "Map")).toHaveText("");
});

test("a code that is none goes when it is left, and Esc gives the focus back", async ({ page }) => {
  await openButtons(page);
  await openLook(page, "Map");
  await openColour(page, "Map", "Background");
  const before = await codeOf(page, "Background").inputValue();
  await codeOf(page, "Background").fill("#12345");
  await expect(codeOf(page, "Background"), "while it is written it stays").toHaveValue("#12345");
  await codeOf(page, "Background").blur();
  await expect(codeOf(page, "Background")).toHaveValue(before);
  await page.keyboard.press("Escape");
  await expect(colourField(page, "Background")).toHaveCount(0);
  await expect(colourOf(page, "Map", "Background")).toBeFocused();
  await expect(undoButton(page), "nothing was changed").toBeDisabled();
});

// --- Pictures of the user ---

/** The row of the image of a button, as the one of its icon. */
const imageRow = (page: Page, label: string): Locator =>
  card(page, label).getByRole("tabpanel").getByRole("group", { name: "Image", exact: true });
const chooseImage = (page: Page, label: string): Locator =>
  imageRow(page, label).getByRole("button", { name: "Choose…", exact: true });
const removeImage = (page: Page, label: string): Locator =>
  imageRow(page, label).getByRole("button", { name: "Remove the image", exact: true });

/** In the list of icons, what asks for a file of the user. */
const ownIcon = (page: Page): Locator => icons(page).getByRole("button", { name: "Choose a file…", exact: true });

/** The question of whether the template can be a folder, and its two answers. */
const folderQuestion = (page: Page): Locator => page.locator(".folder-dialog[open]");
const folderAnswer = (page: Page, name: "Save" | "Cancel"): Locator =>
  folderQuestion(page).getByRole("button", { name, exact: true });

/** A template that is a folder, where nothing is asked, with what is chosen each time a picture is asked for. */
function inFolder(...picks: NonNullable<FakeEditor["picks"]>): FakeOptions {
  const active = { key: "editor/", label: "editor/" };
  return { templates: { active, user: [active] }, editor: { picks } };
}

/** The name of the folder that each save took with it. */
const foldersSent = async (page: Page): Promise<(string | null)[]> =>
  (await argsOf(page, "save_edit")).map((args) => (args as { folder?: string | null }).folder ?? null);

/** Puts the next picture as the image of the button `label`. */
async function putImage(page: Page, label: string): Promise<void> {
  await openLook(page, label);
  await chooseImage(page, label).click();
  await expect(removeImage(page, label)).toBeEnabled();
}

test("a_picture_goes_on_the_button", async ({ page }) => {
  await openButtons(page, inFolder(OWN_FIRE));
  await openLook(page, "Raid");
  await expect(smallImage(page, "Raid")).toHaveCount(0);
  await expect(removeImage(page, "Raid"), "there is none to take away").toBeDisabled();
  await chooseImage(page, "Raid").click();
  await expect.poll(() => argsOf(page, "pick_picture")).toEqual([{ use: "image" }]);
  // At once, as it is and not in the colour of the text, and nothing is written.
  await expect(imageRow(page, "Raid")).toContainText("fire.svg");
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);
  await expect(chooseImage(page, "Raid"), "what asked for it has the focus").toBeFocused();
  expect(await saved(page)).toEqual([]);
  await expect(iconRow(page, "Raid"), "the icon is another thing").toContainText("No icon");

  const look = find(await savedTemplate(page), "open_raid")?.look;
  expect(look).toMatchObject({ icon: null, image: { kind: "new", id: 1 } });
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);
  await undoButton(page).click();
  await expect(smallImage(page, "Raid")).toHaveCount(0);
  await redoButton(page).click();
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);
  await expect(save(page), "it is as it was saved").toBeDisabled();

  await removeImage(page, "Raid").click();
  await expect(chooseImage(page, "Raid"), "and the focus is still in the row").toBeFocused();
  expect(find(await savedTemplate(page), "open_raid")?.look.image).toBeNull();
});

/** One that moves, with what Rust sends to draw in its place: standing still, and slowed. */
const FLAME: FakePick = { ...OWN_FIRE, name: "flame.svg", still: svgOf("#301008"), balanced: svgOf("#802010") };

for (const [chosen, options, drawn] of [
  ["Quality", { movingPictures: "quality" }, FLAME.uri],
  ["Balanced", { movingPictures: "balanced" }, FLAME.balanced],
  ["Performance", { movingPictures: "performance" }, FLAME.still],
  ["Reduce motion", { movingPictures: "quality", motion: "reduced" }, FLAME.still],
] satisfies [string, FakeOptions, string | undefined][]) {
  test(`with ${chosen} the pictures of the small panel move as those of the panel`, async ({ page }) => {
    const { editor } = withButton("map", { look: { ...NO_LOOK, image: FIRE } });
    const images = { [FIRE.path]: { uri: FLAME.uri, mask: false, still: FLAME.still, balanced: FLAME.balanced } };
    const { templates } = inFolder();
    await openButtons(page, { ...options, templates, editor: { ...editor, images, picks: [FLAME, FLAME] } });
    await expect(smallImage(page, "Map"), "one of the template").toHaveAttribute("src", drawn!);
    await expect(row(page, "Map").locator("img"), "and in the list").toHaveAttribute("src", drawn!);
    await putImage(page, "Raid");
    await expect(smallImage(page, "Raid"), "one just chosen").toHaveAttribute("src", drawn!);
    await expect(imageRow(page, "Raid").locator("img"), "and in its row").toHaveAttribute("src", drawn!);
    await savedTemplate(page);
    await expect(foot(page)).toHaveText("Saved. The panel has it now.");
    await expect(smallImage(page, "Raid"), "and once it is saved").toHaveAttribute("src", drawn!);
    await openIcons(page, "Raid");
    await ownIcon(page).click();
    await expect(smallIcon(page, "Raid"), "and one that is an icon").toHaveAttribute("src", drawn!);
  });
}

/** A button with a picture that moves, in the section of the buttons. */
function moving(): FakeOptions {
  const { editor } = withButton("map", { look: { ...NO_LOOK, image: FIRE } });
  const images = { [FIRE.path]: { uri: FLAME.uri, mask: false, still: FLAME.still, balanced: FLAME.balanced } };
  return { editor: { ...editor, images } };
}

/** Writes down each picture that is put on the page, from the first one, however short a time it is there. */
const watchPictures = (page: Page) =>
  page.addInitScript(() => {
    const seen = new Set<string>();
    (window as unknown as { seen: Set<string> }).seen = seen;
    const look = (node: Node) => {
      if (!(node instanceof Element)) return;
      for (const one of [node, ...node.querySelectorAll("*")]) {
        for (const text of [one.getAttribute("src"), one.getAttribute("style")]) {
          for (const [uri] of text?.matchAll(/data:image[^"')]+/g) ?? []) seen.add(uri);
        }
      }
    };
    new MutationObserver((changes) => {
      for (const { target, addedNodes, type } of changes) {
        if (type === "attributes") look(target);
        else addedNodes.forEach(look);
      }
    }).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ["src", "style"] });
  });
const wasSeen = (page: Page, uri: string): Promise<boolean> =>
  page.evaluate((uri) => (window as unknown as { seen: Set<string> }).seen.has(uri), uri);

/** Behind the panel and on a button, one that moves, and another one to choose. */
const OWN_MOVING: FakePick = { ...FLAME, name: "own.svg", uri: svgOf("#103080"), still: svgOf("#184890"), balanced: svgOf("#208010") };
function movingAll(more: FakeOptions): FakeOptions {
  const { templates } = inFolder();
  const { editor } = moving();
  const panelBackground = { kind: "file", path: "images/tide.svg" } as const;
  const tide = { uri: svgOf("#030405"), mask: false, still: svgOf("#0a0b0c"), balanced: svgOf("#0d0e0f") };
  return {
    ...more,
    templates,
    editor: { ...editor, template: { ...editor!.template!, panelBackground }, images: { ...editor!.images, [panelBackground.path]: tide }, picks: [OWN_MOVING] },
  };
}

for (const [chosen, options] of [
  ["Performance", { movingPictures: "performance" }],
  ["Reduce motion", { motion: "reduced" }],
  ["Follow Windows", { motion: "system" }],
] satisfies [string, FakeOptions][]) {
  test(`with ${chosen} nothing moves in the small panel, from the first thing that is painted`, async ({ page }) => {
    if (chosen === "Follow Windows") await page.emulateMedia({ reducedMotion: "reduce" });
    await watchPictures(page);
    await installFakeBackend(page, movingAll({ ...options, hold: ["display_settings", "still_pictures"] }));
    await page.goto("/#settings");
    await menu(page).getByRole("button", { name: "Buttons", exact: true }).click();
    await expect(onPanel(page, "Map")).toBeVisible();
    // Neither before it is known what is chosen, nor before the copies are there.
    await expect.poll(() => heldAnswers(page, "display_settings")).toBeGreaterThan(0);
    await isPainted(page);
    expect(await argsOf(page, "still_pictures"), "it is not known if they are wanted").toEqual([]);
    for (let at = 0; at < (await heldAnswers(page, "display_settings")); at += 1) await letAnswerGo(page, "display_settings", at);
    await expect.poll(() => heldAnswers(page, "still_pictures")).toBe(1);
    await isPainted(page);
    await expect(smallImage(page, "Map")).toHaveCount(0);
    await letAnswerGo(page, "still_pictures", 0);
    await expect(smallImage(page, "Map")).toHaveAttribute("src", FLAME.still!);
    // One just chosen, too.
    await putImage(page, "Raid");
    await expect.poll(() => heldAnswers(page, "still_pictures")).toBe(2);
    await isPainted(page);
    await letAnswerGo(page, "still_pictures", 1);
    await expect(smallImage(page, "Raid")).toHaveAttribute("src", OWN_MOVING.still!);
    for (const uri of [svgOf("#030405"), FLAME.uri, OWN_MOVING.uri]) expect(await wasSeen(page, uri), uri).toBe(false);
    for (const uri of [svgOf("#0a0b0c"), FLAME.still!, OWN_MOVING.still!]) expect(await wasSeen(page, uri), "it is looked at").toBe(true);
  });
}

test("when another choice is made with the buttons open, what moves goes at once and no copy moves", async ({ page }) => {
  await openButtons(page, movingAll({ hold: ["still_pictures"], motion: "system" }));
  await expect(smallImage(page, "Map")).toHaveAttribute("src", FLAME.uri);
  expect(await argsOf(page, "still_pictures"), "with Quality none is made").toEqual([]);
  await page.evaluate(async () => {
    const { invoke } = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__;
    await invoke("set_moving_pictures", { movingPictures: "performance" });
  });
  await emitSettingsChanged(page, {});
  await expect.poll(() => heldAnswers(page, "still_pictures")).toBe(1);
  await expect(smallImage(page, "Map")).toHaveCount(0);
  await letAnswerGo(page, "still_pictures", 0);
  await expect(smallImage(page, "Map")).toHaveAttribute("src", FLAME.still!);
});

// They stood still for good, and nobody said why.
test("when how the pictures move cannot be read, they move as they do before anything is chosen", async ({ page }) => {
  await openButtons(page, { ...moving(), failSettings: true });
  await expect(smallImage(page, "Map")).toHaveAttribute("src", FLAME.uri);
  await expect(row(page, "Map").locator("img"), "and in the list").toHaveAttribute("src", FLAME.uri);
});

test("what is chosen in Moving pictures is seen in the small panel, with changes that are not saved too", async ({ page }) => {
  await openButtons(page, inFolder(FLAME));
  await putImage(page, "Raid");
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", FLAME.uri);
  await menu(page).getByRole("button", { name: "Panel", exact: true }).click();
  await page.getByRole("combobox", { name: "Moving pictures" }).selectOption("performance");
  await expect.poll(() => argsOf(page, "set_moving_pictures")).toEqual([{ movingPictures: "performance" }]);
  await menu(page).getByRole("button", { name: "Buttons", exact: true }).click();
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", FLAME.still!);
  await expect(save(page), "the change is still there").toBeEnabled();
});

test("the copies of the pictures of the small panel are made only to be drawn", async ({ page }) => {
  const { editor } = moving();
  const { templates } = inFolder();
  await openButtons(page, { templates, editor: { ...editor, picks: [{ ...FLAME, name: "own.svg", uri: svgOf("#103080"), balanced: svgOf("#208010") }] }, hold: ["still_pictures", "slowed_pictures"] });
  await putImage(page, "Raid");
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", svgOf("#103080"));
  // They are heavy, and take a while to make.
  const copies = async () => [(await argsOf(page, "still_pictures")).length, (await argsOf(page, "slowed_pictures")).length];
  expect(await copies()).toEqual([0, 0]);
  const choose = async (name: string) => {
    await menu(page).getByRole("button", { name: "Panel", exact: true }).click();
    await page.getByRole("combobox", { name: "Moving pictures" }).selectOption(name);
    await menu(page).getByRole("button", { name: "Buttons", exact: true }).click();
  };
  await choose("performance");
  await expect.poll(copies).toEqual([1, 0]);
  await isPainted(page);
  await expect(smallImage(page, "Raid"), "a gap, and not one that moves").toHaveCount(0);
  await letAnswerGo(page, "still_pictures", 0);
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", FLAME.still!);
  await expect(smallImage(page, "Map")).toHaveAttribute("src", FLAME.still!);
  expect(await copies(), "once, and only those").toEqual([1, 0]);

  await choose("balanced");
  await expect.poll(copies).toEqual([1, 1]);
  await isPainted(page);
  await expect(smallImage(page, "Raid"), "as it is, and not a gap").toHaveAttribute("src", svgOf("#103080"));
  await expect(smallImage(page, "Map")).toHaveAttribute("src", FLAME.uri);
  await letAnswerGo(page, "slowed_pictures", 0);
  await expect(smallImage(page, "Raid"), "one that is not saved").toHaveAttribute("src", svgOf("#208010"));
  await expect(smallImage(page, "Map"), "one of the template").toHaveAttribute("src", FLAME.balanced!);
  expect(await argsOf(page, "slowed_pictures"), "once").toHaveLength(1);
});

test("without a picture chosen nothing changes", async ({ page }) => {
  await openButtons(page, inFolder(null, null));
  await openLook(page, "Raid");
  await chooseImage(page, "Raid").click();
  await expect.poll(async () => (await argsOf(page, "pick_picture")).length).toBe(1);
  await isPainted(page);
  await expect(removeImage(page, "Raid")).toBeDisabled();
  await expect(card(page, "Raid").getByRole("alert")).toHaveCount(0);
  await openIcons(page, "Raid");
  await ownIcon(page).click();
  await expect.poll(async () => (await argsOf(page, "pick_picture")).length).toBe(2);
  await isPainted(page);
  await expect(iconsIn(page), "the list is still there").toHaveCount(ICON_BATCH);
  await icons(page).getByRole("button", { name: "Close", exact: true }).click();
  await expect(iconRow(page, "Raid")).toContainText("No icon");
  await expect(undoButton(page)).toBeDisabled();
});

test("a_picture_goes_in_place_of_the_icon", async ({ page }) => {
  await openButtons(page, inFolder(WATER));
  await openIcons(page, "Map");
  await ownIcon(page).click();
  await expect.poll(() => argsOf(page, "pick_picture")).toEqual([{ use: "icon" }]);
  await expect(icons(page), "it closes, as with one of the list").toHaveCount(0);
  await expect(iconRow(page, "Map")).toContainText("water.svg");
  await expect(smallIcon(page, "Map")).toHaveAttribute("src", WATER.uri);
  const look = find(await savedTemplate(page), "map")?.look;
  expect(look).toMatchObject({ icon: { kind: "new", id: 1 }, image: null });
  // Saved, it is a file, and none of the list is marked.
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(iconRow(page, "Map")).toContainText("water.svg");
  await openIcons(page, "Map");
  await expect(iconGrid(page).locator('[aria-pressed="true"]')).toHaveCount(0);
});

test("the same picture goes on several buttons", async ({ page }) => {
  await openButtons(page, inFolder(OWN_FIRE, OWN_FIRE, WATER));
  await putImage(page, "Raid");
  await putImage(page, "Map");
  await putImage(page, "Build");
  const sent = await savedTemplate(page);
  expect(["open_raid", "map", "build"].map((id) => find(sent, id)?.look.image)).toEqual([
    { kind: "new", id: 1 },
    { kind: "new", id: 1 },
    { kind: "new", id: 2 },
  ]);
});

test("it_says_it_was_made_smaller", async ({ page }) => {
  await openButtons(page, inFolder(LARGE, OWN_FIRE, LARGE));
  await putImage(page, "Raid");
  const told = card(page, "Raid").getByRole("status").filter({ hasText: "3000 × 2000" });
  await expect(told, "from what it had to what it has").toContainText("1024 × 683");
  // One that fits says nothing, nor does what was said before stay.
  await chooseImage(page, "Raid").click();
  await expect(imageRow(page, "Raid")).toContainText("fire.svg");
  await expect(card(page, "Raid")).not.toContainText("3000 × 2000");
  await expect(card(page, "Raid")).not.toContainText("8 × 8");
  // As an icon it is said too, once the list has closed.
  await openIcons(page, "Map");
  await ownIcon(page).click();
  await expect(icons(page)).toHaveCount(0);
  await expect(card(page, "Map").getByRole("status").filter({ hasText: "3000 × 2000" })).toBeVisible();
});

test("the same picture with two names is said by the one its file has", async ({ page }) => {
  await openButtons(page, inFolder(OWN_FIRE, { ...OWN_FIRE, name: "copy.svg" }));
  await putImage(page, "Raid");
  await putImage(page, "Map");
  await expect(imageRow(page, "Map")).toContainText("fire.svg");
  await expect(imageRow(page, "Map")).not.toContainText("copy.svg");
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(imageRow(page, "Map"), "and it is the same once it is saved").toContainText("fire.svg");
});

/** A photo that is as large as it can be and only weighed too much, and how it is said: from 6 MB to 3. */
const LIGHTER: FakePick = { name: "photo.jpg", uri: svgOf("#10c0c0"), width: 1000, height: 750, weighed: [6 * 1024 * 1024, 3 * 1024 * 1024] };
const AS_LIGHTER = /(?<![\d.,])6(?:[.,]\d)?\D+(?<![\d.,])3(?:[.,]\d)?(?!\d)/;

test("it_says_what_it_weighed_when_only_that_changed", async ({ page }) => {
  await openButtons(page, inFolder(LIGHTER, OWN_FIRE, LIGHTER, LIGHTER));
  await putImage(page, "Raid");
  const told = page.getByRole("status").filter({ hasText: AS_LIGHTER });
  await expect(told).toBeVisible();
  await expect(told, "its size is as it was").not.toContainText("1000");
  await expect(told).toContainText(/\bMi?B\b/);
  // One that is not written again says nothing.
  await chooseImage(page, "Raid").click();
  await expect(imageRow(page, "Raid")).toContainText("fire.svg");
  await expect(told).toHaveCount(0);
  // It goes with the picture.
  await chooseImage(page, "Raid").click();
  await expect(told).toBeVisible();
  await undoButton(page).click();
  await expect(told).toHaveCount(0);
  // And behind the panel.
  await pagesButton(page).click();
  await wholeTemplate(page).click();
  await pickOf(backgrounds(page)).click();
  await expect(told).toBeVisible();
});

test("that it was made smaller goes with the picture", async ({ page }) => {
  await openButtons(page, inFolder(LARGE, LARGE));
  const told = card(page, "Raid").getByRole("status").filter({ hasText: "3000 × 2000" });
  await putImage(page, "Raid");
  await expect(told).toBeVisible();
  await undoButton(page).click();
  await expect(told).toHaveCount(0);
  await chooseImage(page, "Raid").click();
  await expect(told).toBeVisible();
  await removeImage(page, "Raid").click();
  await expect(told).toHaveCount(0);
});

// Making a large one smaller takes a moment, and the rest can be changed meanwhile.
test("what is changed while a picture is read stays, and it is put on no other button", async ({ page }) => {
  await openButtons(page, inFolder(OWN_FIRE, WATER));
  await openLook(page, "Raid");
  await holdAnswers(page, "pick_picture");
  await chooseImage(page, "Raid").click();
  await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(1);
  await card(page, "Raid").getByRole("checkbox").first().uncheck();
  await letAnswerGo(page, "pick_picture", 0);
  await expect(imageRow(page, "Raid")).toContainText("fire.svg");
  await expect(card(page, "Raid").getByRole("checkbox").first()).not.toBeChecked();

  await chooseImage(page, "Raid").click();
  await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(2);
  await openLook(page, "Map");
  await letAnswerGo(page, "pick_picture", 1);
  await isPainted(page);
  await expect(imageRow(page, "Map")).toContainText("No image");
  await expect(notPut(page)).toHaveText("The picture water.svg was not put: what you were going to change is no longer in sight.");
  await onPanel(page, "Build").click();
  await expect(notPut(page), "it is of what was done before").toHaveCount(0);
});

test("why a picture is not put is said though another button is chosen by then", async ({ page }) => {
  const refuse = { message: "`photo.heic` is not in a format Plinth can use: PNG, JPG, WebP, GIF or SVG.", original: null };
  await openButtons(page, inFolder({ refuse }));
  await openLook(page, "Raid");
  await holdAnswers(page, "pick_picture");
  await chooseImage(page, "Raid").click();
  await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(1);
  await onPanel(page, "Map").click();
  await letAnswerGo(page, "pick_picture", 0);
  await expect(notPut(page)).toHaveText(asRead(refuse.message));
  await expect(undoButton(page)).toBeDisabled();
});

test("nothing is said of a file that was not chosen", async ({ page }) => {
  await openButtons(page, inFolder(null));
  await openLook(page, "Raid");
  await holdAnswers(page, "pick_picture");
  await chooseImage(page, "Raid").click();
  await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(1);
  await onPanel(page, "Map").click();
  await letAnswerGo(page, "pick_picture", 0);
  await isPainted(page);
  await expect(notPut(page)).toHaveCount(0);
});

test("why_a_picture_is_not_put_is_said", async ({ page }) => {
  const refuse = { message: "`photo.heic` is not in a format Plinth can use: PNG, JPG, WebP, GIF or SVG.", original: null };
  const heavy = { message: "`film.gif` is animated and has 3 MB. The most is 1 MB.", original: null };
  await openButtons(page, inFolder({ refuse }, { refuse: heavy }, OWN_FIRE));
  await openLook(page, "Raid");
  await chooseImage(page, "Raid").click();
  // Between marks, the names are drawn as code.
  const alert = page.getByRole("alert");
  await expect(alert).toHaveText(asRead(refuse.message));
  await expect(removeImage(page, "Raid"), "nothing was put").toBeDisabled();
  await expect(undoButton(page)).toBeDisabled();

  await openIcons(page, "Raid");
  await ownIcon(page).click();
  await expect(alert.filter({ hasText: "3 MB" })).toHaveText(asRead(heavy.message));
  if (await icons(page).isVisible()) await icons(page).getByRole("button", { name: "Close", exact: true }).click();
  await expect(iconRow(page, "Raid")).toContainText("No icon");
  await expect(undoButton(page)).toBeDisabled();
  // It goes once one is put.
  await chooseImage(page, "Raid").click();
  await expect(imageRow(page, "Raid")).toContainText("fire.svg");
  await expect(alert.filter({ hasText: "photo.heic" })).toHaveCount(0);
});

test("the image of a template that is only to be read is not changed", async ({ page }) => {
  await openButtons(page, { ...withButton("map", { look: { ...NO_LOOK, image: { kind: "file", path: "img/a.png" } } }) });
  await openLook(page, "Map");
  await expect(imageRow(page, "Map")).toContainText("a.png");
  await expect(removeImage(page, "Map")).toBeEnabled();
  const readOnly = await page.context().newPage();
  const { editor } = withButton("map", { look: { ...NO_LOOK, image: { kind: "file", path: "img/a.png" } } });
  await openButtons(readOnly, { editor: { ...editor, readOnly: true } });
  await openLook(readOnly, "Map");
  await expect(chooseImage(readOnly, "Map")).toBeDisabled();
  await expect(removeImage(readOnly, "Map")).toBeDisabled();
});

// Neither took one: the format did not have it.
test("the button that quits and one of the sidebar take an image", async ({ page }) => {
  const { editor } = withButton("map", { tap: { kind: "app", action: "app.quit" } });
  await openButtons(page, { ...inFolder(), editor: { ...editor, picks: [OWN_FIRE, WATER] } });
  for (const [label, { uri }] of [
    ["Lock", OWN_FIRE],
    ["Map", WATER],
  ] as const) {
    await putImage(page, label);
    await expect(smallImage(page, label)).toHaveAttribute("src", uri);
  }
  const sent = await savedTemplate(page);
  expect(["lock", "map"].map((id) => find(sent, id)?.look.image)).toEqual([
    { kind: "new", id: 1 },
    { kind: "new", id: 2 },
  ]);
  await removeImage(page, "Map").click();
  await expect(smallImage(page, "Map")).toHaveCount(0);
});

/** A template of a single file, `editor.yaml`, with pictures to put on it. */
const alone = (editor: Partial<FakeEditor> = {}): FakeOptions => ({ ...TWO, editor: { picks: [OWN_FIRE, WATER], ...editor } });

test("it_says_it_becomes_a_folder", async ({ page }) => {
  await openButtons(page, alone({ folders: ["Nebla"] }));
  // Without a picture nothing is asked.
  await changeMap(page);
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await putImage(page, "Raid");
  await save(page).click();
  await expect(folderQuestion(page)).toBeVisible();
  await expect(folderQuestion(page), "how it will be called").toContainText("Nebla");
  await expect(folderQuestion(page).getByRole("button")).toHaveText(["Save", "Cancel"]);
  await expect(folderAnswer(page, "Save"), "the keyboard is in it").toBeFocused();
  expect(await foldersSent(page)).toEqual([null, null]);

  await folderAnswer(page, "Save").click();

  await expect(folderQuestion(page)).toHaveCount(0);
  await expect(foot(page)).toContainText("Saved");
  expect(await foldersSent(page)).toEqual([null, null, "Nebla"]);
  // It is called as it was, though its folder is not.
  await expect(templatePicker(page).locator("option:checked")).toHaveText("editor");
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);
  await expect(save(page)).toBeDisabled();
  // It is one already: the next picture asks nothing, and undoing the first one neither.
  await putImage(page, "Build");
  await save(page).click();
  await expect.poll(async () => (await foldersSent(page)).length).toBe(4);
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await undoButton(page).click();
  await undoButton(page).click();
  await expect(smallImage(page, "Raid")).toHaveCount(0);
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(folderQuestion(page)).toHaveCount(0);
});

test("a folder whose name was taken meanwhile is asked with the new one", async ({ page }) => {
  await openButtons(page, alone({ folders: ["editor", "editor 2"] }));
  await putImage(page, "Raid");
  await save(page).click();
  await expect(folderQuestion(page)).toBeVisible();
  await expect(folderQuestion(page)).not.toContainText("editor 2");
  await folderAnswer(page, "Save").click();
  await expect(folderQuestion(page)).toContainText("editor 2");
  await folderAnswer(page, "Save").click();
  await expect(folderQuestion(page)).toHaveCount(0);
  expect(await foldersSent(page)).toEqual([null, "editor", "editor 2"]);
});

test("cancelling_the_folder_keeps_the_changes", async ({ page }) => {
  await openButtons(page, alone());
  await putImage(page, "Raid");
  for (const cancel of [() => folderAnswer(page, "Cancel").click(), () => page.keyboard.press("Escape")]) {
    await save(page).click();
    await expect(folderQuestion(page)).toBeVisible();
    await cancel();
    await expect(folderQuestion(page)).toHaveCount(0);
    await expect(foot(page), "it is no failure").toHaveText("There are unsaved changes.");
    await expect(smallImage(page, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);
    await expect(save(page)).toBeEnabled();
    await expect(undoButton(page)).toBeEnabled();
  }
  expect(await foldersSent(page), "it was never accepted").toEqual([null, null]);
  await expect(templatePicker(page).locator("option:checked")).toHaveText(/^editor/);
});

test("closing_waits_for_the_folder_too", async ({ page }) => {
  await openButtons(page, alone());
  await putImage(page, "Raid");
  const askAndSave = async () => {
    await emitCloseAsked(page, { kind: "close" });
    await answer(page, "Save").click();
    await expect(folderQuestion(page)).toBeVisible();
    await expect(question(page), "one question at a time").toHaveCount(0);
    expect(await argsOf(page, "close_settings")).toEqual([]);
  };
  await askAndSave();
  await folderAnswer(page, "Cancel").click();
  await expect(folderQuestion(page)).toHaveCount(0);
  await expect(question(page)).toHaveCount(0);
  await isPainted(page);
  expect(await argsOf(page, "close_settings"), "the window stays").toEqual([]);
  await expect(foot(page)).toHaveText("There are unsaved changes.");
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);

  await askAndSave();
  await folderAnswer(page, "Save").click();
  await expect.poll(() => argsOf(page, "close_settings")).toEqual([{ then: { kind: "close" } }]);
  expect(await orderOf(page, ["save_edit", "close_settings"])).toEqual(["save_edit", "save_edit", "save_edit", "close_settings"]);
});

test("once it is a folder it says so, and nothing went wrong", async ({ page }) => {
  await openButtons(page, alone({ folders: ["Nebla"] }));
  await putImage(page, "Raid");
  await save(page).click();
  await folderAnswer(page, "Save").click();
  await expect(foot(page)).toHaveText(asRead("Saved. The template is the folder `Nebla` now."));
  await expect(page.locator(".editor__foot [role=alert]")).toHaveCount(0);
});

/** The section of the whole templates, once it is gone to. */
async function goToTemplates(page: Page): Promise<Locator> {
  await menu(page).getByRole("button", { name: "Templates", exact: true }).click();
  const library = page.getByRole("region", { name: "Templates", exact: true });
  await expect(library).toBeVisible();
  return library;
}

test("a template with a title that becomes a folder keeps its title, and the folder is called by its name", async ({ page }) => {
  await openButtons(page, alone());
  await putImage(page, "Raid");
  // The title is changed at once, and the picture waits: neither takes the other away.
  const library = await goToTemplates(page);
  await library.getByRole("button", { name: /^Rename\b.*editor/ }).click();
  await library.getByRole("textbox", { name: /^Title\b/ }).fill("Mist");
  await page.keyboard.press("Enter");
  await expect(templatePicker(page).locator("option:checked")).toHaveText("Mist");
  await menu(page).getByRole("button", { name: "Buttons", exact: true }).click();
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);
  await save(page).click();
  await folderAnswer(page, "Save").click();
  await expect(foot(page)).toHaveText(asRead("Saved. The template is the folder `editor` now."));
  await expect(templatePicker(page).locator("option:checked")).toHaveText("Mist");
  await expect(templatePicker(page)).toHaveValue("editor/");
  await goToTemplates(page);
  await expect(library.getByText("Mist", { exact: true })).toBeVisible();
});

test("a new one from the template that becomes a folder on the way is made from the folder", async ({ page }) => {
  await openButtons(page, alone());
  await putImage(page, "Raid");
  const library = await goToTemplates(page);
  await library.getByRole("button", { name: "New template", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "New template", exact: true });
  await dialog.getByRole("textbox", { name: /^Title\b/ }).fill("Fog");
  await dialog.getByRole("combobox", { name: "Start from", exact: true }).selectOption({ label: "editor" });
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  await answer(page, "Save").click();
  await expect(folderQuestion(page)).toBeVisible();
  await expect(question(page), "one question at a time").toHaveCount(0);
  await folderAnswer(page, "Save").click();
  await expect.poll(() => argsOf(page, "create_template")).toEqual([{ title: "Fog", game: "", from: "editor/" }]);
  await expect(templatePicker(page)).toHaveValue("Fog/");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("without the folder no new one is made", async ({ page }) => {
  await openButtons(page, alone());
  await putImage(page, "Raid");
  const library = await goToTemplates(page);
  await library.getByRole("button", { name: "New template", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "New template", exact: true });
  await dialog.getByRole("textbox", { name: /^Title\b/ }).fill("Fog");
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  await answer(page, "Save").click();
  await folderAnswer(page, "Cancel").click();
  await expect(folderQuestion(page)).toHaveCount(0);
  await expect(question(page)).toHaveCount(0);
  // What was written of the new one is still there, to go on with it.
  await expect(dialog.getByRole("textbox", { name: /^Title\b/ })).toHaveValue("Fog");
  expect(await argsOf(page, "create_template")).toEqual([]);
  await expect(templatePicker(page)).toHaveValue("editor.yaml");
});

test("the template picked in the tray that becomes a folder on the way is picked as the folder", async ({ page }) => {
  await openButtons(page, alone());
  await putImage(page, "Raid");
  await emitCloseAsked(page, { kind: "template", key: "editor.yaml" });
  await answer(page, "Save").click();
  await folderAnswer(page, "Save").click();
  await expect.poll(() => argsOf(page, "close_settings")).toEqual([{ then: { kind: "template", key: "editor/" } }]);
});

// There is a change more by the time it is a folder, so what to do with it is asked: the file it was picked by is gone.
for (const what of ["Save", "Discard"] as const) {
  test(`the template picked in the tray while it becomes a folder is picked as the folder, with a change more: ${what}`, async ({ page }) => {
    await openButtons(page, alone());
    await putImage(page, "Raid");
    await save(page).click();
    await expect(folderQuestion(page)).toBeVisible();
    await holdAnswers(page, "save_edit");
    await folderAnswer(page, "Save").click();
    await expect.poll(() => heldAnswers(page, "save_edit")).toBe(1);
    await emitCloseAsked(page, { kind: "template", key: "editor.yaml" });
    // Nothing else can be pressed under the question, but a key that was awaited or a field can still end.
    await page.keyboard.press("Escape");
    await page.evaluate(() => {
      const field = document.querySelector<HTMLInputElement>(".editor__name")!;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(field, "Siege");
      field.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await expect(onPanel(page, "Siege")).toHaveCount(1);
    await letAnswerGo(page, "save_edit", 0);
    await expect(folderQuestion(page)).toHaveCount(0);
    await expect(question(page)).toBeVisible();
    expect(await argsOf(page, "close_settings")).toEqual([]);

    const saving = answer(page, what).click();
    if (what === "Save") {
      await expect.poll(() => heldAnswers(page, "save_edit")).toBe(2);
      await letAnswerGo(page, "save_edit", 1);
    }
    await saving;

    await expect.poll(() => argsOf(page, "close_settings")).toEqual([{ then: { kind: "template", key: "editor/" } }]);
    await expect(question(page)).toHaveCount(0);
    await expect(page.getByRole("alert")).toHaveCount(0);
    await expect(templatePicker(page)).toHaveValue("editor/");
  });
}

for (const [where, putIt] of [
  ["at the top", (page: Page) => templatePicker(page).selectOption("editor.yaml")],
  [
    "in its row",
    async (page: Page) => {
      const library = await goToTemplates(page);
      await library.getByRole("button", { name: /^Put\b.*editor/ }).click();
    },
  ],
] as const) {
  test(`the template that becomes a folder on the way is put back on the panel, picked ${where}`, async ({ page }) => {
    await openButtons(page, alone());
    await putImage(page, "Raid");
    // The panel goes to another one, and the draft stays.
    await emitTemplatePicked(page, "other.yaml");
    await expect(templatePicker(page)).toHaveValue("other.yaml");
    await putIt(page);
    await answer(page, "Save").click();
    await folderAnswer(page, "Save").click();
    await expect.poll(() => argsOf(page, "set_template")).toEqual([{ key: "editor/" }]);
    await expect(templatePicker(page)).toHaveValue("editor/");
    await expect(page.getByRole("alert")).toHaveCount(0);
  });
}

test("a template with a picture that is not saved is deleted with it, and nothing asks for a folder", async ({ page }) => {
  await openButtons(page, alone());
  await putImage(page, "Raid");
  await goToTemplates(page);
  const library = page.getByRole("region", { name: "Templates", exact: true });
  await library.getByRole("button", { name: /^Delete\b.*editor/ }).click();
  const dialog = page.locator(".delete-template[open]");
  await expect(dialog).toContainText("changes");
  await dialog.locator(".delete-template__yes").click();
  await expect(dialog).toHaveCount(0);
  await expect(library.getByText("editor", { exact: true })).toHaveCount(0);
  await expect(folderQuestion(page)).toHaveCount(0);
  await menu(page).getByRole("button", { name: "Buttons", exact: true }).click();
  await expect(save(page)).toBeDisabled();
  await expect(undoButton(page)).toBeDisabled();
  await expect(smallImage(page, "Raid")).toHaveCount(0);
  expect(await argsOf(page, "save_edit")).toEqual([]);
});

test("the applications that stay with the file, or a file that stays, are said", async ({ page }) => {
  const reason = { message: "applications.json could not be written: the disk is full.", original: null };
  const left = { message: "Nothing was deleted: `editor.yaml` is in use.", original: null };
  for (const [its, says] of [
    [{ still: { applications: ["Notepad"], reason } }, ["Notepad", "the disk is full"]],
    [{ left }, ["editor.yaml"]],
  ] as const) {
    const page2 = await page.context().newPage();
    await openButtons(page2, alone(its as Partial<FakeEditor>));
    await putImage(page2, "Raid");
    await save(page2).click();
    await folderAnswer(page2, "Save").click();
    const alert = page2.locator(".editor__foot [role=alert]");
    await expect(alert).toContainText("Saved");
    for (const what of says) await expect(alert).toContainText(what);
    await page2.close();
  }
});

/** Why neither the preferences nor the applications could be kept, as Rust says it. */
const NO_PREFS = { message: "prefs.json could not be written: no space left.", original: null };
const NO_APPLICATIONS = { message: "applications.json could not be written: the disk is full.", original: null };

test("that the file stays for not keeping the choice is said, with why", async ({ page }) => {
  for (const [its, says] of [
    [{ unchosen: NO_PREFS }, ["no space left"]],
    [{ unchosen: NO_PREFS, still: { applications: ["Notepad"], reason: NO_APPLICATIONS } }, ["no space left", "Notepad", "the disk is full"]],
  ] as [Partial<FakeEditor>, string[]][]) {
    const one = await page.context().newPage();
    await openButtons(one, alone(its));
    await putImage(one, "Raid");
    await save(one).click();
    await folderAnswer(one, "Save").click();
    const alert = one.locator(".editor__foot [role=alert]");
    await expect(alert).toContainText("Saved");
    for (const what of says) await expect(alert).toContainText(what);
    // It is saved, and it is the folder that is open and on the panel.
    await expect(save(one)).toBeDisabled();
    await expect(templatePicker(one)).toHaveValue("editor/");
    await expect(smallImage(one, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);
    // It goes with the next thing that is done.
    await undoButton(one).click();
    await expect(one.locator(".editor__foot")).not.toContainText("no space left");
    await one.close();
  }
});

test("that the choice was not kept is said in Spanish as it was agreed", async ({ page }) => {
  await openButtonsIn(page, "es", alone({ unchosen: NO_PREFS }));
  await reachLook(page);
  await choosePicture(page);
  await page.locator(".editor__save").click();
  await page.locator(".folder-dialog[open] .editor__save").click();
  await expect(page.locator(".editor__foot [role=alert]")).toContainText(
    `No se ha podido apuntar que es tu plantilla elegida, así que el archivo de antes sigue ahí: ${asRead(NO_PREFS.message)}`,
  );
});

// A list that cannot be read says none, and the file is there all the same.
test("the file that stays is said also when nobody knows which applications have it", async ({ page }) => {
  const reason = { message: "applications.json could not be read: access is denied.", original: null };
  await openButtons(page, alone({ still: { applications: [], reason } }));
  await putImage(page, "Raid");
  await save(page).click();
  await folderAnswer(page, "Save").click();
  const alert = page.locator(".editor__foot [role=alert]");
  await expect(alert).toContainText("access is denied");
  await expect(alert).toContainText("The file it was is still there");
  await expect(alert, "it names none").not.toContainText("These applications");
});

test("closing while the folder is asked says nothing of changes once they are saved", async ({ page }) => {
  await openButtons(page, alone());
  await putImage(page, "Raid");
  await save(page).click();
  await expect(folderQuestion(page)).toBeVisible();
  await emitCloseAsked(page, { kind: "close" });
  await isPainted(page);
  await expect(question(page), "one question at a time").toHaveCount(0);
  await folderAnswer(page, "Save").click();
  await expect(folderQuestion(page)).toHaveCount(0);
  await expect(foot(page)).toContainText("Saved");
  await isPainted(page);
  await expect(question(page), "there is nothing left to save").toHaveCount(0);
  await expect(save(page)).toBeDisabled();

  // With the changes still there, nothing closes over them.
  const other = await page.context().newPage();
  await openButtons(other, alone());
  await putImage(other, "Raid");
  await save(other).click();
  await emitCloseAsked(other, { kind: "close" });
  await folderAnswer(other, "Cancel").click();
  await expect(folderQuestion(other)).toHaveCount(0);
  await isPainted(other);
  expect(await argsOf(other, "close_settings")).toEqual([]);
  await expect(smallImage(other, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);
});

// --- The states of a button ---

/** What is said, whatever its other words: what follows the button, and what is the same in every state. */
const FOLLOWS = /what you change here/i;
const SAME_IN_ALL = /the same in (both|every state|all)/i;
const ONLY_KEYS = /a state only sends keys/i;
const SENDS_NOTHING = /no tap.*states/i;
/** What takes the keys of a state away, and what is in its look. */
const backToKeys = (page: Page): Locator => anyCard(page).getByRole("tabpanel").getByRole("button", { name: /^Back to .*button/i });
const nameInCard = (page: Page): Locator => anyCard(page).getByRole("textbox", { name: "Name", exact: true });
const partOf = (page: Page, name: string): Locator => anyCard(page).getByRole("tabpanel").getByRole("group", { name, exact: true });
/** In the rows of the icon and of the image, what takes it away is the last thing. */
const takeAway = (page: Page, name: "Icon" | "Image"): Locator => partOf(page, name).getByRole("button").last();
const toneCalled = (page: Page, name: string): Locator => partOf(page, "Tone").getByRole("button", { name, exact: true });
/** The first one of the tones is none. */
const noTone = (page: Page): Locator => partOf(page, "Tone").getByRole("button").first();
const dotted = (page: Page): Locator => partOf(page, "Colours").locator("[data-changed]");
const smallName = (page: Page, id: string): Locator => small(page, id).locator(".editor-panel__name");
const faceNow = async (page: Page, id: string, at: number) => {
  const last = (await argsOf(page, "look_edit")).at(-1) as { draft: EditTemplate } | undefined;
  return last && find(last.draft, id)?.faces[at];
};
const savedFace = async (page: Page, id: string, at: number) => find(await savedTemplate(page), id)?.faces[at];
const openLookOf = async (page: Page, id: string): Promise<void> => {
  await small(page, id).click();
  await partCalled(page, /^Look/).click();
};
const icon = (name: string) => ({ kind: "named", name }) as const;

/** `build`, off as it is and on with `its` of its own. */
const lamp = (its: Partial<EditButton["faces"][number]> = {}, more: Partial<EditButton> = {}): FakeOptions =>
  withButton("build", { shows: true, faces: [face("on", its)], ...more });

test("the_states_are_over_the_tabs", async ({ page }) => {
  await openButtons(page, lamp({ tap: oneKey("f13") }));
  await small(page, "map").click();
  await expect(states(page), "a button without states has none to choose").toHaveCount(0);
  await small(page, "build").click();
  await expect(states(page)).toHaveText([/^off$/i, /^on$/i]);
  await expect(stateCalled(page, "Off"), "it opens with what it is without the other").toHaveAttribute("aria-pressed", "true");
  await expect(page.getByRole("list", { name: "What it sends in each state", exact: true })).toHaveCount(0);
  const [name, state, tabs] = [
    await boxOf(nameInCard(page)),
    await boxOf(stateCalled(page, "On")),
    await boxOf(anyCard(page).getByRole("tablist")),
  ];
  expect(state.y, "under the name").toBeGreaterThanOrEqual(name.y + name.height);
  expect(state.y + state.height, "over the tabs").toBeLessThanOrEqual(tabs.y);

  // It is of the card: it stays from a tab to another, and another button begins with its first one.
  await chooseState(page, "On");
  await partCalled(page, /^Look/).click();
  await expect(stateCalled(page, "On")).toHaveAttribute("aria-pressed", "true");
  await expect(undoButton(page), "choosing one changes nothing").toBeDisabled();
  await small(page, "map").click();
  await small(page, "build").click();
  await expect(stateCalled(page, "Off")).toHaveAttribute("aria-pressed", "true");
});

for (const [what, its, names] of [
  ["only what it is when it is off", { faces: [face("off")] }, ["off", "on"]],
  ["both", { faces: [face("on"), face("off")] }, ["in both", "off", "on"]],
  ["one limit", { faces: [face("above 80")] }, ["normal", "above 80"]],
  ["two limits", { faces: [face("above 80"), face("below 10")] }, ["normal", "above 80", "below 10"]],
] as [string, Partial<EditButton>, string[]][]) {
  test(`the states of a button that writes ${what}`, async ({ page }) => {
    await openButtons(page, withButton("build", { shows: true, ...its }));
    await small(page, "build").click();
    await expect(states(page)).toHaveText(names.map((name) => new RegExp(`^${name}$`, "i")));
    await expect(states(page).first()).toHaveAttribute("aria-pressed", "true");
  });
}

test("with more than three states they are in a list", async ({ page }) => {
  const faces = EIGHT_LIMITS.map((one, at) => ({ ...one, tap: at === 7 ? oneKey("f8") : null }));
  await openButtons(page, withButton("build", { shows: true, faces }));
  await small(page, "build").click();
  const list = anyCard(page).getByRole("combobox", { name: "State", exact: true });
  await expect(list.locator("option")).toHaveText([/^normal$/i, ...faces.map(({ value }) => new RegExp(`^${value}$`, "i"))]);
  await expect(list.locator("option:checked")).toHaveText(/^normal$/i);
  await expect(states(page)).toHaveCount(0);
  await expect(keyInCard(page)).toHaveText("B");
  await list.selectOption({ index: 8 });
  await expect(keyInCard(page)).toHaveText("F8");
});

test("the_small_panel_shows_the_state_chosen", async ({ page }) => {
  const own: Partial<ButtonLook> = { icon: icon("game:lorc/crossed-swords"), image: FIRE, tone: "danger" };
  const { editor } = lamp({ label: "Lit", look: { ...NO_LOOK, ...own } }, { label: "Lamp" });
  const images = { [FIRE.path]: { uri: FIRE_DRAWN, mask: false }, "game:lorc/crossed-swords": DEFAULT_EDITOR.images["lucide:lock"] };
  await openButtons(page, { editor: { ...editor, images } });
  const build = small(page, "build");
  const drawn = (tone: Record<string, string>) => expectDrawn(page, build, "backgroundColor", colourIn(tone, REST));
  await build.click();
  const off = await maskOf(build.locator(".editor-icon"));
  await expect(smallName(page, "build")).toHaveText("Lamp");
  await drawn(defaultTheme.vars);
  await expect(build.locator(".editor-panel__image")).toHaveCount(0);

  await chooseState(page, "On");
  await expect(smallName(page, "build")).toHaveText("Lit");
  await drawn(defaultTheme.tones.danger);
  await expect(build.locator(".editor-panel__image")).toHaveAttribute("src", FIRE_DRAWN);
  await expect.poll(() => maskOf(build.locator(".editor-icon"))).not.toBe(off);

  // Only while it is chosen, and only that button.
  await expect(smallName(page, "map")).toHaveText("Map");
  await chooseState(page, "Off");
  await expect(smallName(page, "build")).toHaveText("Lamp");
  await drawn(defaultTheme.vars);
  await chooseState(page, "On");
  await small(page, "map").click();
  await expect(smallName(page, "build")).toHaveText("Lamp");
  await expect(build.locator(".editor-panel__image")).toHaveCount(0);
});

test("what_a_state_sends_is_changed", async ({ page }) => {
  await openButtons(page, lamp({ label: "Lit", labelLanguage: "es", tap: oneKey("f13") }));
  await small(page, "build").click();
  const before = DEFAULT_EDITOR.template.buttons.find(({ id }) => id === "build");
  await chooseState(page, "On");
  await keyInCard(page).click();
  await page.keyboard.press("h");
  await expect(keyInCard(page)).toHaveText("H");
  await nameInCard(page).fill("Burning");
  let sent = find(await savedTemplate(page), "build");
  expect(sent?.faces).toEqual([face("on", { label: "Burning", labelLanguage: "es", tap: oneKey("h") })]);
  expect(sent, "the button is as it was").toMatchObject({ label: before?.label, tap: before?.tap, look: before?.look });
  await expect(stateCalled(page, "On"), "saving leaves the card as it is").toHaveAttribute("aria-pressed", "true");

  // A macro, and each thing is undone alone: the letters of a name at once, and never with those of another state.
  await kindOf(page, "Build", "Macro").click();
  await adders(page, "Build").first().waitFor();
  sent = find(await savedTemplate(page), "build");
  expect(sent?.faces[0].tap).toMatchObject({ kind: "steps", steps: [{ kind: "keys", keys: ["h"] }] });
  expect(sent?.tap).toEqual(before?.tap);
  await nameInCard(page).fill("Burning u");
  await nameInCard(page).fill("Burning up");
  await chooseState(page, "Off");
  await nameInCard(page).fill("Builde");
  await nameInCard(page).fill("Builder");
  await expect(smallName(page, "build")).toHaveText("Builder");
  await undoButton(page).click();
  await expect(smallName(page, "build")).toHaveText("Build");
  await chooseState(page, "On");
  await expect(nameInCard(page)).toHaveValue("Burning up");
  await undoButton(page).click();
  await expect(nameInCard(page)).toHaveValue("Burning");
  await undoButton(page).click();
  await expect(keyInCard(page)).toHaveText("H");
});

/** A macro whose second step is a wait. */
const WAITS: EditAction = { kind: "steps", steps: [tapOne("h"), waitFor(200), tapOne("j")] };
/** The wait of the macro in the card. */
const waitInCard = (page: Page): Locator => waitMs(anyCard(page).locator(".step-row").nth(1));

// They were one change: only the place of the step told them apart, and one press on Undo took both, the first of
// them out of sight.
test("the waits of two states are undone one by one", async ({ page }) => {
  await openButtons(page, withButton("build", { shows: true, tap: WAITS, faces: [face("on", { tap: WAITS }), face("off", { tap: WAITS })] }));
  await small(page, "build").click();
  for (const [name, all] of [["On", ["300", "350"]], ["Off", ["400", "450"]]] as const) {
    await chooseState(page, name);
    // What is written in one of them, without anything else in between, is still a single change.
    for (const ms of all) await waitInCard(page).fill(ms);
  }
  await undoButton(page).click();
  await expect(waitInCard(page)).toHaveValue("200");
  await chooseState(page, "On");
  await expect(waitInCard(page), "the one of the other state stays").toHaveValue("350");
  await undoButton(page).click();
  await expect(waitInCard(page)).toHaveValue("200");
  await expect(undoButton(page)).toBeDisabled();
  await redoButton(page).click();
  await redoButton(page).click();
  const sent = find(await savedTemplate(page), "build");
  const waits = (action: EditAction | null | undefined) => (action?.kind === "steps" ? action.steps[1] : null);
  expect([sent?.tap, ...(sent?.faces ?? []).map(({ tap }) => tap)].map(waits)).toEqual([waitFor(200), waitFor(350), waitFor(450)]);
});

test("the waits of two gestures are undone one by one", async ({ page }) => {
  await openButtons(page, withButton("map", { tap: WAITS, longPress: WAITS }));
  await small(page, "map").click();
  await waitInCard(page).fill("300");
  await goToGesture(page, "Map", "Long press");
  await waitInCard(page).fill("400");
  await undoButton(page).click();
  await expect(waitInCard(page)).toHaveValue("200");
  await goToGesture(page, "Map", "Tap");
  await expect(waitInCard(page), "the one of the other gesture stays").toHaveValue("300");
  await undoButton(page).click();
  await expect(waitInCard(page)).toHaveValue("200");
  await expect(undoButton(page)).toBeDisabled();
});

// The format takes it: a key with nothing written in that state.
test("a state whose name is empty is not one without a name", async ({ page }) => {
  await openButtons(page, withButton("build", { shows: true, faces: [face("on", { label: "" }), face("off")] }));
  await small(page, "build").click();
  await chooseState(page, "Off");
  await expect(nameInCard(page), "without one it has that of the button").toHaveAttribute("placeholder", "Build");
  await chooseState(page, "On");
  await expect(nameInCard(page)).toHaveValue("");
  await expect(nameInCard(page), "nor does it look as if it had").not.toHaveAttribute("placeholder", "Build");
  // Written and taken away again, it is as it was.
  await nameInCard(page).pressSequentially("Lit");
  await expect(nameInCard(page)).toHaveValue("Lit");
  for (let letter = 0; letter < 3; letter += 1) await page.keyboard.press("Backspace");
  await expect(nameInCard(page)).toHaveValue("");
  await expect.poll(async () => (await faceNow(page, "build", 0))?.label).toBe("");
  await expect(save(page), "there is nothing to save").toBeDisabled();
});

test("each of two limits that are the same is chosen and changed", async ({ page }) => {
  const twice = [face("above 80", { tap: oneKey("f8") }), face("below 10"), face("above 80", { tap: oneKey("f9") })];
  await openButtons(page, withButton("build", { shows: true, faces: twice }));
  await small(page, "build").click();
  const list = anyCard(page).getByRole("combobox", { name: "State", exact: true });
  const names = await list.locator("option").allTextContents();
  expect(new Set(names).size, names.join(", ")).toBe(4);
  await list.selectOption({ index: 1 });
  await expect(keyInCard(page)).toHaveText("F8");
  await list.selectOption({ index: 3 });
  await expect(keyInCard(page)).toHaveText("F9");
  await nameInCard(page).fill("Hot");
  expect(find(await savedTemplate(page), "build")?.faces).toEqual([twice[0], twice[1], { ...twice[2], label: "Hot" }]);
});

test("a state that is written twice is seen both times", async ({ page }) => {
  const twice = [face("on", { tap: oneKey("f8") }), face("on", { tap: oneKey("f9") })];
  await openButtons(page, withButton("build", { shows: true, faces: twice }));
  await small(page, "build").click();
  await expect(stateButtons(page)).toHaveCount(3);
  const names = await stateButtons(page).allTextContents();
  expect(new Set(names).size, names.join(", ")).toBe(3);
  const keys: (string | null)[] = [];
  for (let at = 0; at < 3; at += 1) {
    await chooseNth(page, at);
    keys.push(await keyInCard(page).textContent());
  }
  expect(keys.sort()).toEqual(["B", "F8", "F9"]);
});

test("what is pasted in a state is of that state", async ({ page }) => {
  await openButtons(page, lamp());
  await copy(page, "Map", "M");
  await small(page, "build").click();
  await chooseState(page, "On");
  await anyCard(page).getByRole("button", { name: "Paste", exact: true }).click();
  await expect(keyInCard(page)).toHaveText("M");
  const sent = find(await savedTemplate(page), "build");
  expect([sent?.tap, sent?.faces[0].tap]).toEqual([oneKey("b"), oneKey("m")]);
});

test("changing_off_changes_on_but_for_its_own", async ({ page }) => {
  await openButtons(page, lamp({ look: { ...NO_LOOK, icon: icon("lucide:lock") } }));
  await openLookOf(page, "build");
  const said = anyCard(page).getByText(FOLLOWS);
  await expect(said, "it says which one goes with it").toContainText(/\bon\b/i);
  await toneCalled(page, "Danger").click();
  await takeAway(page, "Icon").click();
  await chooseState(page, "On");
  await expect(said, "nothing follows this one").toHaveCount(0);
  await expect(toneCalled(page, "Danger"), "it is not its own").toHaveAttribute("aria-pressed", "false");
  await expectDrawn(page, small(page, "build"), "backgroundColor", colourIn(defaultTheme.tones.danger, REST));
  await expect(partOf(page, "Icon")).toContainText("lucide:lock");
  await partCalled(page, /^Tap/).click();
  await expect(keyInCard(page)).toHaveText("B");
  await chooseState(page, "Off");
  await keyInCard(page).click();
  await page.keyboard.press("j");
  await nameInCard(page).fill("Lamp");
  await chooseState(page, "On");
  await expect(keyInCard(page)).toHaveText("J");
  await expect(smallName(page, "build")).toHaveText("Lamp");
  // None of it is written in the state: it would not follow any more.
  const sent = find(await savedTemplate(page), "build");
  expect(sent).toMatchObject({ label: "Lamp", tap: oneKey("j"), look: { icon: null, tone: "danger" } });
  expect(sent?.faces).toEqual([face("on", { look: { ...NO_LOOK, icon: icon("lucide:lock") } })]);
});

test("changing what is normal changes what is past each limit, and it says so", async ({ page }) => {
  const faces = [face("above 80", { tap: oneKey("f8") }), face("below 10")];
  await openButtons(page, withButton("build", { shows: true, faces }));
  await small(page, "build").click();
  const said = anyCard(page).getByText(FOLLOWS);
  await expect(said).toBeVisible();
  await keyInCard(page).click();
  await page.keyboard.press("j");
  await chooseState(page, "below 10");
  await expect(said).toHaveCount(0);
  await expect(keyInCard(page)).toHaveText("J");
  await chooseState(page, "above 80");
  await expect(keyInCard(page)).toHaveText("F8");
  expect(find(await savedTemplate(page), "build")?.faces).toEqual(faces);
});

test("a_state_goes_back_to_the_button", async ({ page }) => {
  const look: ButtonLook = { ...NO_LOOK, icon: icon("lucide:lock"), image: FIRE, tone: "danger", style: { [BORDER]: "#ff0000" } };
  await openButtons(page, lamp({ label: "Lit", tap: oneKey("f13"), look }, { look: { ...NO_LOOK, icon: icon("lucide:hammer"), tone: "info" } }));
  await small(page, "build").click();
  await expect(backToKeys(page), "the button has nowhere to go back to").toHaveCount(0);
  await chooseState(page, "On");
  await nameInCard(page).fill("");
  await expect(nameInCard(page), "what it is called without one").toHaveAttribute("placeholder", "Build");
  await expect(smallName(page, "build")).toHaveText("Build");
  await expect(save(page), "it can be saved without one").toBeEnabled();
  await backToKeys(page).click();
  await expect(keyInCard(page)).toHaveText("B");
  await expect(backToKeys(page)).toHaveCount(0);

  await partCalled(page, /^Look/).click();
  await takeAway(page, "Icon").click();
  await expect(partOf(page, "Icon"), "that of the button is seen").toContainText("lucide:hammer");
  await expect(takeAway(page, "Icon")).toBeDisabled();
  await takeAway(page, "Image").click();
  await expect(partOf(page, "Image")).toContainText("No image");
  await noTone(page).click();
  await expectDrawn(page, small(page, "build"), "borderTopColor", "#ff0000");
  await expect(dotted(page)).toHaveText(["Border"]);
  await partOf(page, "Colours").getByRole("button", { name: /^Back to/ }).click();
  await expect(dotted(page)).toHaveCount(0);
  await expectDrawn(page, small(page, "build"), "borderTopColor", colourIn(defaultTheme.tones.info, BORDER));
  expect(await savedFace(page, "build", 0)).toEqual(face("on"));

  // Undone, each of the seven comes back.
  for (let turn = 0; turn < 6; turn += 1) await undoButton(page).click();
  await expect.poll(() => faceNow(page, "build", 0)).toEqual(face("on", { label: "Lit", tap: oneKey("f13"), look }));
});

test("one thing changed of the look of a state leaves the rest as the button has it", async ({ page }) => {
  const look: ButtonLook = { ...NO_LOOK, icon: icon("lucide:hammer"), tone: "info", style: { [BORDER]: "#445566" } };
  await openButtons(page, lamp({}, { look }));
  await openLookOf(page, "build");
  await chooseState(page, "On");
  await expect(dotted(page), "those of the button are not its own").toHaveCount(0);
  await colourOf(page, "Build", "Background").click();
  await writeIn(codeOf(page, "Background"), "#101010");
  await closeColour(page, "Background");
  await expect(dotted(page)).toHaveText(["Background"]);
  await expectDrawn(page, small(page, "build"), "borderTopColor", "#445566");
  const sent = find(await savedTemplate(page), "build");
  expect(sent?.look).toEqual(look);
  expect(sent?.faces[0].look).toEqual({ ...NO_LOOK, style: { [REST]: "#101010" } });
});

test("what_a_state_cannot_have_is_said", async ({ page }) => {
  await openButtons(page, lamp({}, { longPress: oneKey("n") }));
  await small(page, "build").click();
  await chooseState(page, "On");
  for (const name of ["Open an app", "Go to…", "From Plinth"]) await expectOff(kindOf(page, "Build", name));
  for (const name of ["While you touch", "Until another tap", "On a loop"]) await expectOff(mode(page, "Build", name));
  await expect(anyCard(page).getByText(ONLY_KEYS)).not.toHaveCount(0);
  await expect(anyCard(page), "it is of the state, and not of the button").not.toContainText(REASONS.showsPanel);

  // The other gestures are read, and are those of the button.
  for (const [tab, does] of [
    [/^Long press/, "N"],
    [/^Double tap/, "Nothing"],
  ] as const) {
    await partCalled(page, tab).click({ force: true });
    await expect(partCalled(page, tab)).toContainText(does);
    await expect(anyCard(page).getByRole("tabpanel")).toContainText(SAME_IN_ALL);
    await expect(anyCard(page).getByRole("tabpanel").getByRole("button"), "it is only read").toHaveCount(0);
  }
  await partCalled(page, /^Look/).click();
  await expect(anyCard(page).getByRole("tabpanel")).toContainText(SAME_IN_ALL);
  await expect(partOf(page, "Size")).toHaveCount(0);
  await expect(anyCard(page).getByRole("checkbox", { name: "Show it on the button", exact: true })).toHaveCount(0);
  await expect(undoButton(page), "nothing was changed").toBeDisabled();

  // The button itself has it all.
  await chooseState(page, "Off");
  await expect(partOf(page, "Size")).toHaveCount(1);
  await expect(anyCard(page).getByRole("checkbox", { name: "Show it on the button", exact: true })).toHaveCount(1);
  await partCalled(page, /^Double tap/).click();
  await kindOf(page, "Build", "Key").click();
  await expect(keyInCard(page)).toBeVisible();
});

test("a_state_does_not_take_the_icon_away", async ({ page }) => {
  const image = { ...NO_LOOK, icon: icon("lucide:hammer"), image: FIRE };
  await openButtons(page, lamp({}, { look: image }));
  await openLookOf(page, "build");
  await chooseState(page, "On");
  // Those of the button are seen, and there is nothing to take away.
  await expect(partOf(page, "Icon")).toContainText("lucide:hammer");
  await expect(partOf(page, "Image")).toContainText("the-gates-of-the-burning-fortress.png");
  await expect(takeAway(page, "Icon")).toBeDisabled();
  await expect(takeAway(page, "Image")).toBeDisabled();
  await expect(anyCard(page).getByRole("tabpanel"), "it says what taking away does").toContainText(/back to .*button/i);
  await partOf(page, "Icon").getByRole("button").first().click();
  await iconCalled(page, "lucide:swords").click();
  await expect(partOf(page, "Icon")).toContainText("lucide:swords");
  await takeAway(page, "Icon").click();
  await expect(partOf(page, "Icon"), "it is that of the button again").toContainText("lucide:hammer");
  await expect(small(page, "build").locator(".editor-icon")).toBeVisible();
  expect(await faceNow(page, "build", 0)).toEqual(face("on"));
});

test("a_button_that_only_shows_gives_its_states_no_keys", async ({ page }) => {
  await openButtons(page, withButton("build", { label: "{value} %", shows: true, tap: null, faces: [face("above 80")] }));
  await small(page, "build").click();
  await chooseState(page, "above 80");
  await expect(anyCard(page).getByText(SENDS_NOTHING)).not.toHaveCount(0);
  const kinds = anyCard(page).getByRole("tabpanel").getByRole("button");
  for (const kind of await kinds.all()) {
    if (await kind.isEnabled()) await kind.click({ force: true });
  }
  await expect(keyInCard(page)).toHaveCount(0);
  await expect(undoButton(page)).toBeDisabled();
  // Its name and its look are its own.
  await nameInCard(page).fill("Hot");
  await partCalled(page, /^Look/).click();
  await toneCalled(page, "Danger").click();
  expect(await savedFace(page, "build", 0)).toEqual(face("above 80", { label: "Hot", look: { ...NO_LOOK, tone: "danger" } }));
});

test("a_problem_in_a_state_opens_it", async ({ page }) => {
  const slow: EditAction = { kind: "steps", steps: [tapOne("h"), waitFor(2000), tapOne("j")] };
  const problem = { ...BAD_KEY, message: "`build` takes too long (state 2)", button: "build", face: 1, step: 2 };
  const faces = [face("on", { tap: slow }), face("off", { tap: slow })];
  const { editor } = withButton("build", { shows: true, faces, tap: slow });
  await openButtons(page, { editor: { ...editor, problem } });
  await small(page, "build").click();
  await chooseState(page, "On");
  await nameInCard(page).fill("Lit");
  await expect(marked(page)).toHaveCount(1);
  await expect(page.locator(".step-row[data-problem]"), "the step is of the other one").toHaveCount(0);

  await small(page, "map").click();
  await expect(states(page)).toHaveCount(0);
  await marked(page).click();
  await expect(stateCalled(page, "Off")).toHaveAttribute("aria-pressed", "true");
  await expect(anyCard(page)).toContainText(asRead(problem.message));
  await expect(page.locator(".step-row[data-problem]")).toHaveCount(1);
  // The others can be looked at all the same.
  await chooseState(page, "On");
  await isPainted(page);
  await expect(stateCalled(page, "On")).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator(".step-row[data-problem]")).toHaveCount(0);
});

test("what reads badly in a state is told with that state", async ({ page }) => {
  const { editor } = lamp({ look: { ...NO_LOOK, style: { [TEXT]: "#30323c" } } });
  const badly = [
    { id: "build", face: 0, failures: [BAD.name, BAD.icon] },
    { id: "build", face: null, failures: [BAD.border] },
  ];
  await openButtons(page, { editor: { ...editor, badly } });
  await openLookOf(page, "build");
  const told = anyCard(page).locator(".look-warnings");
  await expectSaidBadly(told, [["border", 1.2, 3]]);
  await chooseState(page, "On");
  await expectSaidBadly(told, [["name", 1.2, 4.5], ["icon", 1.2, 3]]);
  await chooseState(page, "Off");
  await expectSaidBadly(told, [["border", 1.2, 3]]);
});

test("over an image of its own a state says that it cannot be measured", async ({ page }) => {
  await openButtons(page, lamp({ look: { ...NO_LOOK, image: FIRE } }));
  await openLookOf(page, "build");
  const told = anyCard(page).locator(".look-warnings");
  await expect(told).toHaveText("");
  await chooseState(page, "On");
  await expect(told).toHaveText(/image/);
});

test("a_state_has_a_picture_of_its_own", async ({ page }) => {
  const { editor } = lamp();
  await openButtons(page, alone({ ...editor, folders: ["Nebla"] }));
  await openLookOf(page, "build");
  await chooseState(page, "On");
  const shown = small(page, "build").locator(".editor-panel__image");
  await partOf(page, "Image").getByRole("button").first().click();
  await expect(partOf(page, "Image")).toContainText("fire.svg");
  await expect(shown).toHaveAttribute("src", OWN_FIRE.uri);
  await chooseState(page, "Off");
  await expect(shown, "the button has none").toHaveCount(0);
  await expect(partOf(page, "Image")).toContainText("No image");
  await chooseState(page, "On");

  // It is a folder with it, as with one of the button.
  await save(page).click();
  await expect(folderQuestion(page)).toContainText("Nebla");
  await folderAnswer(page, "Save").click();
  await expect(foot(page)).toContainText("Saved");
  const draft = (at: number) => async () => {
    const all = (await argsOf(page, "save_edit")) as { draft: EditTemplate }[];
    return find(all.at(at)?.draft ?? DEFAULT_EDITOR.template, "build");
  };
  expect((await draft(-1)())?.faces[0].look.image).toEqual({ kind: "new", id: 1 });
  expect((await draft(-1)())?.look.image).toBeNull();
  await expect(shown).toHaveAttribute("src", OWN_FIRE.uri);

  // Undone and done again, by then it is a file.
  await undoButton(page).click();
  await expect(shown).toHaveCount(0);
  await redoButton(page).click();
  await expect(shown).toHaveAttribute("src", OWN_FIRE.uri);
  await expect(save(page), "it is as it was saved").toBeDisabled();
  await nameInCard(page).fill("Lit");
  expect((await savedFace(page, "build", 0))?.look.image).toEqual({ kind: "file", path: "images/fire.svg" });
});

test("the states of a template that is only to be read are seen and not changed", async ({ page }) => {
  const { editor } = lamp({ label: "Lit", tap: oneKey("f13"), look: { ...NO_LOOK, tone: "danger" } });
  await openButtons(page, { editor: { ...editor, readOnly: true } });
  await small(page, "build").click();
  await chooseState(page, "On");
  await expect(nameInCard(page)).toHaveValue("Lit");
  await expect(nameInCard(page)).toBeDisabled();
  await expect(keyInCard(page)).toHaveText("F13");
  await expect(keyInCard(page)).toBeDisabled();
  if ((await backToKeys(page).count()) > 0) await expect(backToKeys(page)).toBeDisabled();
  await partCalled(page, /^Look/).click();
  for (const one of await anyCard(page).getByRole("tabpanel").getByRole("button").all()) await expect(one).toBeDisabled();
});

/** What Rust answers to each draft with states the window makes: `what_the_page_asks_of_a_state_is_answered_as_it_reads_it`. */
const STATES_ASKED = statesFixture as unknown as { opened: EditTemplate; asked: { name: string; draft: EditTemplate; looks: LooksDto }[] };

test("the_backend_of_these_tests_answers_of_the_states_as_rust", async ({ page }) => {
  for (const { name, draft, looks } of STATES_ASKED.asked) {
    // It does not measure what reads badly: it is told.
    const badly = looks.buttons.map(({ button, face, failures }) => ({ id: button, face, failures }));
    const other = await page.context().newPage();
    await installFakeBackend(other, { editor: { template: STATES_ASKED.opened, badly } });
    await other.goto("/#settings");
    const said = await other.evaluate(
      async (draft) => {
        type Invoke = <T>(cmd: string, args: unknown) => Promise<T>;
        const { invoke } = (window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__;
        const { key, revision } = await invoke<Editor>("open_editor", {});
        return invoke<LooksDto>("look_edit", { key, revision, base: revision, draft });
      },
      draft,
    );
    expect(said.buttons, name).toEqual(looks.buttons);
    expect(said.tones, name).toEqual(looks.tones);
    expect(said.panel, name).toEqual(looks.panel);
    await other.close();
  }
});

// It asked for the ones after those of the other search, and put them behind.
test("trying again after writing another search does not mix the icons of both", async ({ page }) => {
  await openButtons(page, { failIcons: [2] });
  await openIcons(page, "Map");
  await iconsIn(page).first().focus();
  await page.keyboard.press("End");
  await expect(notRead(page)).toBeVisible();
  await expect(iconsIn(page)).toHaveCount(ICON_BATCH);
  await holdAnswers(page, "find_icons");
  await searchIcon(page).fill("shape");
  await expect.poll(() => heldAnswers(page, "find_icons")).toBe(1);
  // It may be gone by then, which is as good.
  if (await tryAgain(page).isVisible()) await tryAgain(page).click();
  await isPainted(page);
  const asked = await heldAnswers(page, "find_icons");
  for (let turn = 0; turn < asked; turn += 1) {
    await letAnswerGo(page, "find_icons", turn);
    await isPainted(page);
  }
  const names = () => iconsIn(page).evaluateAll((all) => all.map((one) => one.getAttribute("aria-label")));
  await expect.poll(names).toEqual(FAKE_ICONS.filter((name) => name.includes("shape-")).slice(0, ICON_BATCH));
  await expect(notRead(page)).toHaveCount(0);
});

test("everything_with_the_keyboard", async ({ page }) => {
  test.setTimeout(60_000);
  await installFakeBackend(page);
  await page.goto("/#settings");
  await enterOn(page, menu(page).getByRole("button", { name: "Buttons", exact: true }), "Buttons, in the menu");
  await expect(onPanel(page, "Map")).toBeVisible();

  await test.step("a button is chosen, and its key changed from the list", async () => {
    await enterOn(page, onPanel(page, "Build"), "Build");
    const fromList = card(page, "Build").getByRole("button", { name: "Choose from the list of keys", exact: true });
    await enterOn(page, fromList, "the list of keys");
    await expect(picker(page)).toBeVisible();
    await tabTo(page, searchKey(page), "the search of a key");
    await page.keyboard.type("page down");
    await enterOn(page, keyIn(page, "Moving around", "Page Down"), "Page Down");
    await expect(picker(page)).toHaveCount(0);
    await expect(keyOf(page, "Build")).toHaveText("Page Down");
    await expect.soft(fromList, "what opened the list has the focus again").toBeFocused();
  });

  await test.step("a button is added, with a name and a key", async () => {
    await enterOn(page, addButton(page), "Add a button");
    // Its name is asked for first.
    await expect(anyCard(page).getByRole("textbox", { name: "Name", exact: true })).toBeFocused();
    await page.keyboard.type("Fishing");
    await expect(card(page, "Fishing")).toBeVisible();
    await enterOn(page, kindOf(page, "Fishing", "Key"), "Key, of what it does");
    if ((await keyOf(page, "Fishing").textContent()) !== WAITING) await enterOn(page, keyOf(page, "Fishing"), "the key of Fishing");
    await expect(keyOf(page, "Fishing")).toHaveText(WAITING);
    await page.keyboard.press("x");
    await expect(keyOf(page, "Fishing")).toHaveText("X");
    await expectFocus(page, "giving Fishing its key");
  });

  await test.step("it is moved", async () => {
    await tabTo(page, onPanel(page, "Fishing"), "Fishing, on the panel");
    await expectCells(page, [["Map", "Build", "Fishing"], ["Heal", FREE, "Raid"]]);
    await page.keyboard.press("Control+ArrowLeft");
    await expectCells(page, [["Map", "Fishing", "Build"], ["Heal", FREE, "Raid"]]);
    await expect.soft(onPanel(page, "Fishing"), "the button that moves keeps the focus").toBeFocused();
    await expectFocus(page, "moving Fishing");
  });

  await test.step("what it does is copied to another, and undone", async () => {
    await enterOn(page, copyOf(page, "Fishing"), "Copy");
    await enterOn(page, onPanel(page, "Heal"), "Heal");
    await expect(keyOf(page, "Heal")).toHaveText("Shift + 7");
    await enterOn(page, pasteOf(page, "Heal"), "Paste");
    await expect(keyOf(page, "Heal")).toHaveText("X");
    await page.keyboard.press("Control+KeyZ");
    await expect(keyOf(page, "Heal")).toHaveText("Shift + 7");
    await expectFocus(page, "Ctrl+Z");
  });

  await test.step("it is saved", async () => {
    await expect(save(page)).toBeEnabled();
    await tabTo(page, save(page), "Save");
    await page.keyboard.press("Enter");
    await expect(foot(page)).toHaveText("Saved. The panel has it now.");
    await expectFocus(page, "Enter on Save");
    const sent = await saved(page);
    expect(sent).toHaveLength(1);
    const { buttons } = (sent[0] as unknown as { draft: Editor["template"] }).draft;
    const of = (label: string) => buttons.find((button) => button.label === label);
    expect(of("Build")).toMatchObject({ row: 0, col: 2, tap: { kind: "keys", keys: ["pagedown"] } });
    expect(of("Fishing")).toMatchObject({ row: 0, col: 1, tap: { kind: "keys", keys: ["x"] } });
    expect(of("Heal")).toMatchObject({ tap: { kind: "keys", keys: ["shift+7"] } });
  });
});

// --- Pages ---

const pagesButton = (page: Page): Locator => page.getByRole("button", { name: "Pages", exact: true });
const pagesPane = (page: Page): Locator => page.getByRole("region", { name: "Pages and folders", exact: true });
const pageTree = (page: Page): Locator => page.getByRole("tree", { name: "Pages and folders", exact: true });
/** The pages and the folders. The template as a whole goes before all of them, and is not one. */
const branches = (page: Page): Locator => pageTree(page).locator('[role=treeitem]:not([data-key="template"])');
const wholeTemplate = (page: Page): Locator => pageTree(page).getByRole("treeitem", { name: /^The whole template\b/ });
/** The page or the folder `name` in the tree, whatever else it says of it. */
const branch = (page: Page, name: string): Locator =>
  pageTree(page).getByRole("treeitem", { name: new RegExp(`^${name}\\b`) });
const pageUp = (page: Page, name: string): Locator => branch(page, name).getByRole("button", { name: `Move ${name} up`, exact: true });
const pageDown = (page: Page, name: string): Locator =>
  branch(page, name).getByRole("button", { name: `Move ${name} down`, exact: true });
const addPage = (page: Page): Locator => pagesPane(page).getByRole("button", { name: "Add a page", exact: true });
const addPageInside = (page: Page): Locator => pagesPane(page).getByRole("button", { name: "Add a page inside", exact: true });
const pageNameField = (page: Page): Locator => pagesPane(page).getByRole("textbox", { name: "Name of the page", exact: true });
const deletePage = (page: Page): Locator => pagesPane(page).getByRole("button", { name: "Delete the page", exact: true });
/** What is asked before a page goes. */
const goneAsked = (page: Page): Locator => page.getByRole("dialog", { name: /^Delete the page .*\?$/ });
const sayYes = (page: Page): Promise<void> => goneAsked(page).getByRole("button", { name: "Delete", exact: true }).click();
const paneAlert = (page: Page): Locator => pagesPane(page).getByRole("alert");

/** Opens the buttons, and the pages in place of the card. */
async function openPages(page: Page, options: FakeOptions = {}): Promise<void> {
  await openButtons(page, options);
  await pagesButton(page).click();
  await expect(pagesPane(page)).toBeVisible();
}

/** What is in the tree, in its order: how far in, and what it is called. */
async function expectTree(page: Page, wanted: [level: number, name: string][]): Promise<void> {
  await expect(branches(page)).toHaveCount(wanted.length);
  for (const [index, [level, name]] of wanted.entries()) {
    await expect(branches(page).nth(index)).toHaveAccessibleName(new RegExp(`^${name}\\b`));
    await expect(branches(page).nth(index)).toHaveAttribute("aria-level", String(level));
  }
}

/** The one chosen in the tree, and its page in the small panel and in the tabs. */
async function expectPageShown(page: Page, name: string, asTab = name): Promise<void> {
  await expect(branch(page, name)).toHaveAttribute("aria-selected", "true");
  await expect(pageTree(page).locator('[aria-selected="true"]')).toHaveCount(1);
  await expect(tab(page, asTab)).toHaveAttribute("aria-selected", "true");
}

const goToCombat: EditAction = { kind: "app", action: "app.go_to_page:combat" };

test("the pages take the place of the card, until a button is chosen", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await expect(pagesButton(page)).toHaveAttribute("aria-pressed", "false");
  await pagesButton(page).click();
  await expect(pagesButton(page)).toHaveAttribute("aria-pressed", "true");
  await expect(anyCard(page)).toHaveCount(0);
  await expectTree(page, [
    [1, "Menus"],
    [2, "Raid"],
    [3, "Marks"],
    [1, "Combat"],
  ]);
  await onPanel(page, "Build").click();
  await expect(card(page, "Build")).toBeVisible();
  await expect(pagesPane(page)).toHaveCount(0);
  await expect(pagesButton(page)).toHaveAttribute("aria-pressed", "false");
  // From the list too, and with what closes it.
  await pagesButton(page).click();
  await row(page, "Map").click();
  await expect(card(page, "Map")).toBeVisible();
  await pagesButton(page).click();
  await pagesPane(page).getByRole("button", { name: "Back to the button", exact: true }).click();
  await expect(card(page, "Map")).toBeVisible();
  expect(await saved(page)).toEqual([]);
});

test("the_tree_shows_the_page_chosen", async ({ page }) => {
  await openPages(page);
  await expectPageShown(page, "Menus");
  await branch(page, "Combat").click();
  await expectPageShown(page, "Combat");
  await expect(onPanel(page, "Attack")).toBeVisible();
  await expect(onPanel(page, "Map")).toHaveCount(0);
  await branch(page, "Marks").click();
  await expectPageShown(page, "Marks", "Raid › Marks");
  await expect(onPanel(page, "Wolf")).toBeVisible();
  // The other way round: a tab chooses it in the tree, which stays.
  await tab(page, "Menus").click();
  await expectPageShown(page, "Menus");
  await expect(pageNameField(page)).toHaveValue("Menus");
  await expect(undoButton(page), "looking changes nothing").toBeDisabled();
});

test("the folders of the sidebar are apart, and one opened from two places is there once", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const open: EditAction = { kind: "app", action: "app.open_folder:raid" };
  // From another page too.
  await openPages(page, withButtons({ attack: { longPress: open } }));
  await expect(branch(page, "Raid")).toHaveCount(1);
  await expect(pageTree(page).getByRole("group", { name: "From the sidebar", exact: true })).toHaveCount(0);

  const side: EditButton = { ...template.buttons[0], id: "side", label: "Side", tap: open, place: { kind: "sidebar" }, row: 1, col: 0 };
  const other = await page.context().newPage();
  await openPages(other, withTemplate({ buttons: [...template.buttons, side] }));
  const apart = pageTree(other).getByRole("group", { name: "From the sidebar", exact: true });
  await expect(apart.getByRole("treeitem")).toHaveCount(2);
  await expect(apart.getByRole("treeitem").first()).toHaveAccessibleName(/^Raid/);
  await expect(branches(other)).toHaveCount(4);
});

test("a_page_is_added_filled_and_saved", async ({ page }) => {
  await openPages(page);
  await addPage(page).click();
  await expectPageShown(page, "Page 3", "3");
  await expect(pageNameField(page), "its name is asked for first").toBeFocused();
  await page.keyboard.type("Fishing");
  await expectPageShown(page, "Fishing");
  await expect(save(page)).toBeDisabled();
  await pageGaps(page).first().click();
  await expect(pagesPane(page), "a button that is added has its card").toHaveCount(0);
  await anyCard(page).getByRole("textbox", { name: "Name", exact: true }).fill("Rod");
  await giveKey(page, "Rod", "x");

  const sent = await savedTemplate(page);
  const place = { kind: "page", folder: null, page: "page_1" };
  const made = sent.pages.find((one) => JSON.stringify(one.place) === JSON.stringify(place));
  expect(made).toEqual({ place, name: "Fishing", nameLanguage: null, rows: 2, cols: 3, minRows: 0, minCols: 0, background: null });
  expect(sent.pages.map(({ name }) => name)).toEqual(["Menus", "Combat", "Fishing", "Marks"]);
  expect(find(sent, "button_1")).toMatchObject({ place, row: 0, col: 0, label: "Rod", tap: { kind: "keys", keys: ["x"] } });
  expect(sent.buttons.filter(({ id }) => id !== "button_1")).toEqual(DEFAULT_EDITOR.template.buttons);
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");

  // Undone and done again, there is nothing to save.
  while (await undoButton(page).isEnabled()) await undoButton(page).click();
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks"]);
  while (await redoButton(page).isEnabled()) await redoButton(page).click();
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Fishing", "Raid › Marks"]);
  await expect(save(page)).toBeDisabled();
});

test("it_has_the_size_of_the_one_in_sight", async ({ page }) => {
  await openPages(page);
  for (const [name, rowsThere, colsThere, number] of [
    ["Combat", 1, 1, 3],
    ["Marks", 1, 2, 4],
    ["Menus", 2, 3, 5],
  ] as const) {
    await branch(page, name).click();
    await addPage(page).click();
    await expectPageShown(page, `Page ${number}`, String(number));
    await expect(pageGaps(page)).toHaveCount(rowsThere * colsThere);
    await expectSize(page, rowsThere, colsThere);
  }
});

test("an_empty_page_is_not_saved_and_is_named", async ({ page }) => {
  await openPages(page);
  await addPage(page).click();
  await expect(foot(page)).toHaveAttribute("role", "alert");
  // By what is seen of it, and not by the id nobody gave it.
  await expect(foot(page)).toContainText("3");
  await expect(foot(page)).not.toContainText("page_1");
  await expect(save(page)).toBeDisabled();
  const isMarked = (name: string) => branch(page, name).getAttribute("data-problem");
  expect(await isMarked("Page 3")).not.toBeNull();
  expect(await isMarked("Menus")).toBeNull();
  await pageNameField(page).fill("Fishing");
  await expect(foot(page)).toContainText("Fishing");

  // Without it there is nothing wrong, nor anything to save.
  await deletePage(page).click();
  await expect(goneAsked(page)).toContainText(/Fishing.*\b0 buttons/);
  await sayYes(page);
  await expect(foot(page)).toHaveText("Everything is saved.");
  expect(await saved(page)).toEqual([]);
});

test("a page that is empty in a folder is said with its path, and is the only one marked", async ({ page }) => {
  // Another one is called the same.
  const { template } = DEFAULT_EDITOR;
  const place = { kind: "page" as const, folder: "raid", page: "extra" };
  await openPages(page, withTemplate({ pages: [...template.pages, { ...template.pages[2], place, name: "Combat" }] }));
  await tab(page, "Menus").click();
  await pageNameField(page).fill("Start");
  await expect(foot(page)).toContainText("Raid › Combat");
  await expect(pageTree(page).locator("[data-problem]")).toHaveCount(1);
  await expect(branches(page).nth(3)).toHaveAttribute("data-problem");
  await expect(branches(page).nth(3)).toHaveAccessibleName(/^Combat/);
});

test("a_page_of_a_folder_has_its_way_back", async ({ page }) => {
  await openPages(page);
  await branch(page, "Raid").click();
  await expect(branch(page, "Raid")).toHaveAttribute("aria-selected", "true");
  await addPageInside(page).click();
  await expectTree(page, [
    [1, "Menus"],
    [2, "Raid"],
    [3, "Marks"],
    [3, "Page 2"],
    [1, "Combat"],
  ]);
  await expectPageShown(page, "Page 2", "Raid › 2");
  await expect(onPanel(page, "Back")).toBeVisible();
  const sent = await savedTemplate(page);
  const place = { kind: "page", folder: "raid", page: "page_1" };
  expect(sent.buttons.filter((one) => JSON.stringify(one.place) === JSON.stringify(place))).toEqual([
    expect.objectContaining({ label: "Back", tap: { kind: "app", action: "app.back" }, row: 0, col: 0 }),
  ]);
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
});

test("the_buttons_say_the_new_name", async ({ page }) => {
  await openPages(page, withButtons({ build: { tap: goToCombat }, attack: { longPress: goToCombat } }));
  await expect(row(page, "Build")).toContainText("Go to: page Combat");
  await branch(page, "Combat").click();
  await pageNameField(page).fill("Fights");
  await expect(tabs(page)).toHaveText(["Menus", "Fights", "Raid › Marks"]);
  await expect(branch(page, "Fights")).toBeVisible();
  await expect(row(page, "Attack")).toContainText("Go to: page Fights");
  await tab(page, "Menus").click();
  await expect(row(page, "Build")).toContainText("Go to: page Fights");
  // Without one, by its number.
  await tab(page, "Fights").click();
  await pageNameField(page).fill("");
  await expect(tabs(page)).toHaveText(["Menus", "2", "Raid › Marks"]);
  await expect(row(page, "Attack")).toContainText("Go to: page 2");
  const sent = await savedTemplate(page);
  expect(sent.pages[1]).toMatchObject({ name: null });
  expect(sent.buttons.find(({ id }) => id === "build")?.tap, "what it does is the same").toEqual(goToCombat);
});

test("a name has up to twenty-four letters, whatever they take", async ({ page }) => {
  await openPages(page);
  await branch(page, "Combat").click();
  for (const letter of ["a", "ñ", "가", "🗡"]) {
    await pageNameField(page).fill(letter.repeat(24));
    await expect(pageNameField(page), letter).toHaveValue(letter.repeat(24));
    await pageNameField(page).pressSequentially(letter);
    await expect(pageNameField(page), `${letter}, one more`).toHaveValue(letter.repeat(24));
    await pageNameField(page).fill(letter.repeat(30));
    const { length } = [...(await pageNameField(page).inputValue())];
    expect(length, `${letter}, pasted`).toBeLessThanOrEqual(24);
    await pageNameField(page).fill("");
  }
});

/** What goes with `Combat`: a button by its tap, a long press, a double tap, two macros and one of the sidebar. */
const LEADING = withButtons({
  map: { tap: goToCombat, longPress: { kind: "keys", keys: ["n"] } },
  build: { longPress: goToCombat },
  heal: { doubleTap: goToCombat },
  wolf: { tap: { kind: "steps", steps: [tapOne("k"), waitFor(200), { kind: "app", action: "app.go_to_page:combat" }] } },
  lock: { tap: { kind: "steps", steps: [{ kind: "app", action: "app.go_to_page:combat" }] } },
});

test("the_question_lists_what_goes", async ({ page }) => {
  await openPages(page, LEADING);
  await branch(page, "Combat").click();
  await deletePage(page).click();
  const asked = goneAsked(page);
  await expect(asked).toHaveAccessibleName(/Combat/);
  const lines = asked.getByRole("listitem");
  await expect(lines).toHaveCount(6);
  await expect(lines.first()).toContainText(/Combat.*\b1 button(?!s)/);
  for (const [name, where, what] of [
    ["Map", "Menus", null],
    ["Build", "Menus", /long press/i],
    ["Heal", "Menus", /double tap/i],
    ["Wolf", "Raid › Marks", /step/i],
    ["Lock", "sidebar", null],
  ] as const) {
    const line = lines.filter({ hasText: new RegExp(`\\b${name}\\b`) });
    await expect(line, name).toHaveCount(1);
    await expect(line).toContainText(where);
    if (what === null) await expect(line, "all of it goes").not.toContainText(/press|tap|step/i);
    else await expect(line).toContainText(what);
  }
  expect((await calls(page)).filter(({ cmd }) => cmd === "save_edit")).toEqual([]);

  // Enter, pressed without reading, deletes nothing; nor does Escape.
  await expect(asked.getByRole("button", { name: "Delete", exact: true })).not.toBeFocused();
  await asked.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(asked).toHaveCount(0);
  await expect(branch(page, "Combat")).toBeVisible();
  await deletePage(page).click();
  await expect(asked).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(asked).toHaveCount(0);
  await expect(deletePage(page), "the focus is where it was").toBeFocused();
  await expect(undoButton(page)).toBeDisabled();

  // The first page has a folder that is only opened from it.
  await branch(page, "Menus").click();
  await deletePage(page).click();
  await expect(goneAsked(page)).toContainText("Raid › Marks");
  await expect(goneAsked(page)).toContainText(/Menus.*\b4 buttons/);
  await expect(goneAsked(page)).toContainText(/Marks.*\b2 buttons/);
});

test("one_undo_brings_it_all_back", async ({ page }) => {
  await openPages(page, LEADING);
  await branch(page, "Combat").click();
  await deletePage(page).click();
  await sayYes(page);
  await expect(branch(page, "Combat")).toHaveCount(0);
  await expect(pagesPane(page), "the pages stay").toBeVisible();
  await expect(pageTree(page).locator('[aria-selected="true"]')).toBeFocused();
  await tab(page, "Menus").click();
  await expect(onPanel(page, "Map")).toHaveCount(0);
  await expect(onPanel(page, "Lock")).toHaveCount(0);
  await expect(row(page, "Build")).not.toContainText("Long press");
  await expect(row(page, "Heal")).not.toContainText("Double tap");
  await tab(page, "Raid › Marks").click();
  await expect(row(page, "Wolf")).toContainText("1 step: K");

  await undoButton(page).click();
  await expect(undoButton(page)).toBeDisabled();
  await expect(save(page)).toBeDisabled();
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks"]);
  await tab(page, "Menus").click();
  await expect(row(page, "Map")).toContainText("Go to: page Combat");
  await expect(row(page, "Build")).toContainText("Long press: Go to: page Combat");
  await redoButton(page).click();
  const sent = await savedTemplate(page);
  const { template } = LEADING.editor ?? {};
  expect(sent.pages.map(({ name }) => name)).toEqual(["Menus", "Marks"]);
  expect(find(sent, "wolf")?.tap).toEqual({ kind: "steps", steps: [tapOne("k")] });
  expect(find(sent, "build")).toEqual({ ...(template && find(template, "build")), longPress: null });
  expect(sent.buttons.map(({ id }) => id)).toEqual(["build", "heal", "open_raid", "wolf", "back"]);
});

test("undoing_after_saving_brings_icons_and_colours_back", async ({ page }) => {
  const look: ButtonLook = {
    ...NO_LOOK,
    image: { kind: "file", path: "images/fire.svg" },
    tone: "danger",
    style: { "color.button.border": "#336699" },
  };
  const { editor } = withButtons({ attack: { look, shows: true, faces: [{ value: "on", label: "On", labelLanguage: null, tap: null, look: { ...NO_LOOK, tone: "info" } }] } });
  await openPages(page, { editor: { ...editor, images: { "images/fire.svg": { uri: OWN_FIRE.uri, mask: false } } } });
  await branch(page, "Combat").click();
  const drawn = await onPanel(page, "Attack").evaluate((one) => [one.outerHTML, getComputedStyle(one).borderTopColor]);
  await expect(smallImage(page, "Attack")).toHaveAttribute("src", OWN_FIRE.uri);
  await deletePage(page).click();
  await sayYes(page);
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");

  await undoButton(page).click();
  await tab(page, "Combat").click();
  await expect
    .poll(() => onPanel(page, "Attack").evaluate((one) => [one.outerHTML, getComputedStyle(one).borderTopColor]))
    .toEqual(drawn);
  await save(page).click();
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  const [gone, back] = await saved(page);
  expect(back.revision).toBeGreaterThan(gone.revision);
  expect(back.base, "it is made of the text that had it").toBe(gone.base);
  expect((back as unknown as { draft: unknown }).draft).toEqual(editor?.template);
});

test("what_cannot_go_says_why", async ({ page }) => {
  // The only one of its folder: nothing is asked.
  await openPages(page, { editor: { without: [{ id: "attack", problem: problemOf("no-way-out", "There would be no way back from the folder `Raid`.") }] } });
  await branch(page, "Marks").click();
  await expect(paneAlert(page)).toHaveCount(0);
  await deletePage(page).click();
  await expect(goneAsked(page)).toHaveCount(0);
  await expect(paneAlert(page)).toContainText(/\bonly page\b.*\bfolder\b/);
  // It is said until something else is done.
  await branch(page, "Combat").click();
  await expect(paneAlert(page)).toHaveCount(0);

  // What Rust does not let go, once it is accepted.
  await deletePage(page).click();
  await sayYes(page);
  await expect(goneAsked(page)).toHaveCount(0);
  await expect(paneAlert(page)).toHaveText("There would be no way back from the folder Raid.");
  await expect(branch(page, "Combat")).toBeVisible();
  await expect(undoButton(page)).toBeDisabled();

  // The only one of the template.
  const { template } = DEFAULT_EDITOR;
  const other = await page.context().newPage();
  await openPages(other, withTemplate({ pages: [template.pages[0]], folders: [], buttons: template.buttons.filter(({ id }) => id === "map" || id === "lock") }));
  await deletePage(other).click();
  await expect(goneAsked(other)).toHaveCount(0);
  await expect(paneAlert(other)).toContainText(/\bonly page\b.*\btemplate\b/);
  await expect(branches(other)).toHaveCount(1);
});

test("a page whose going empties another one stays, and it is said which", async ({ page }) => {
  await openPages(page, withButtons({ attack: { tap: { kind: "app", action: "app.go_to_page:menus" } } }));
  await deletePage(page).click();
  await sayYes(page);
  await expect(paneAlert(page)).toHaveText("The page Combat would have no buttons.");
  await expect(branches(page)).toHaveCount(4);
  await expect(save(page)).toBeDisabled();
});

test("a page without a name that would be left empty is said by its number", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const pages = template.pages.map((one) => ({ ...one, name: null }));
  const buttons = template.buttons.map((one) => (one.id === "attack" ? { ...one, tap: { kind: "app" as const, action: "app.go_to_page:menus" } } : one));
  await openPages(page, withTemplate({ pages, buttons }));
  await deletePage(page).click();
  await sayYes(page);
  await expect(paneAlert(page)).toHaveText("The page 2 would have no buttons.");
});

test("what goes with a page is read with the keyboard, and only that is asked", async ({ page }) => {
  await installFakeBackend(page, MANY_PAGES);
  await page.goto("/#settings");
  await menu(page).getByRole("button", { name: "Buttons", exact: true }).click();
  await pagesButton(page).click();
  await deletePage(page).click();
  const list = page.locator(".gone-dialog__list");
  await expect(goneAsked(page).getByRole("button", { name: "Cancel", exact: true })).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(list).toBeFocused();
  await page.keyboard.press("End");
  await expect.poll(() => list.evaluate((one) => one.scrollTop)).toBeGreaterThan(0);
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await expect(goneAsked(page).getByRole("button", { name: "Delete", exact: true })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(list, "it goes round").toBeFocused();
});

test("why a page stays is not said of the one of another tab", async ({ page }) => {
  const problem = problemOf("no-way-out", "There would be no way back from the folder `Raid`.");
  await openPages(page, { editor: { without: [{ id: "attack", problem }] } });
  await branch(page, "Combat").click();
  await deletePage(page).click();
  await sayYes(page);
  await expect(paneAlert(page)).toBeVisible();
  await tab(page, "Menus").click();
  await expect(paneAlert(page)).toHaveCount(0);
});

test("what closes the pages gives the focus to what opens them", async ({ page }) => {
  await openPages(page);
  await pagesPane(page).getByRole("button", { name: "Back to the button", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(pagesPane(page)).toHaveCount(0);
  await expect(pagesButton(page)).toBeFocused();
});

// A page that was just added has no button to show: the column says what to do, and not nothing.
test("with no button chosen, what to do is said in place of its card", async ({ page }) => {
  await openPages(page);
  await addPage(page).click();
  await pagesPane(page).getByRole("button", { name: "Back to the button", exact: true }).click();
  await expect(pagesPane(page)).toHaveCount(0);
  const column = page.locator(".editor__main");
  await expect(column.getByRole("region")).toHaveCount(0);
  await expect(column).toHaveText(/\bbutton\b/i);
  await expect(column.getByText(/\bbutton\b/i)).toBeInViewport({ ratio: 1 });
  await expect(column.getByRole("alert"), "nothing is wrong").toHaveCount(0);
  // It goes once there is one, and comes back without it.
  await panel(page).getByRole("button", { name: "Add a button here", exact: true }).first().click();
  await expect(column.getByRole("region")).toHaveCount(1);
  await expect(column.locator(":scope > :not(section)")).toHaveCount(0);
  await undoButton(page).click();
  await expect(column).toHaveText(/\bbutton\b/i);
  // And in the pages it is not said.
  await pagesButton(page).click();
  await expect(column.locator(":scope > *")).toHaveCount(1);
});

test("the_order_changes_with_the_keyboard", async ({ page }) => {
  await openPages(page, withButtons({ build: { tap: goToCombat } }));
  await expect(pageUp(page, "Menus")).toBeDisabled();
  await expect(pageDown(page, "Combat")).toBeDisabled();
  await expect(branch(page, "Marks").getByRole("button"), "alone in its folder").toHaveCount(0);
  await pageUp(page, "Combat").focus();
  await page.keyboard.press("Enter");
  await expectTree(page, [
    [1, "Combat"],
    [1, "Menus"],
    [2, "Raid"],
    [3, "Marks"],
  ]);
  await expect(tabs(page)).toHaveText(["Combat", "Menus", "Raid › Marks"]);
  // What was pressed cannot be any more: the focus is not lost, and is still on that page.
  const isIn = () => branch(page, "Combat").evaluate((one) => one.contains(document.activeElement));
  await expect.poll(isIn).toBe(true);
  await expect(tab(page, "Menus"), "the page shown is the same").toHaveAttribute("aria-selected", "true");
  await expect(row(page, "Build")).toContainText("Go to: page Combat");
  const sent = await savedTemplate(page);
  expect(sent.pages.map(({ name }) => name)).toEqual(["Combat", "Menus", "Marks"]);
  expect(sent.buttons.map(({ id }) => id)).toEqual(DEFAULT_EDITOR.template.buttons.map(({ id }) => id));
  await pageDown(page, "Combat").focus();
  await page.keyboard.press("Space");
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks"]);
  await expect.poll(isIn).toBe(true);
});

test("the tree is walked with the arrows, and Enter chooses", async ({ page }) => {
  await openPages(page);
  const at = async (name: string) => expect(branch(page, name)).toBeFocused();
  await branch(page, "Menus").focus();
  // One of them is reached with Tab, and only one.
  await expect(pageTree(page).locator('[role=treeitem][tabindex="0"]')).toHaveCount(1);
  for (const [key, name] of [
    // The template as a whole goes before the first page now.
    ["ArrowUp", "The whole template"],
    ["ArrowUp", "The whole template"],
    ["ArrowDown", "Menus"],
    ["ArrowDown", "Raid"],
    ["ArrowDown", "Marks"],
    ["ArrowDown", "Combat"],
    ["ArrowDown", "Combat"],
    ["ArrowUp", "Marks"],
    ["Home", "The whole template"],
    ["End", "Combat"],
    ["Home", "The whole template"],
    // It has nothing inside: what comes after is beside it.
    ["ArrowRight", "The whole template"],
    ["ArrowDown", "Menus"],
    // Into what it has, and back to what has it.
    ["ArrowRight", "Raid"],
    ["ArrowRight", "Marks"],
    ["ArrowLeft", "Raid"],
    ["ArrowLeft", "Menus"],
    ["ArrowLeft", "Menus"],
    ["End", "Combat"],
  ] as const) {
    await page.keyboard.press(key);
    await at(name);
  }
  await page.keyboard.press("Enter");
  await expectPageShown(page, "Combat");
  await at("Combat");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Space");
  await expectPageShown(page, "Marks", "Raid › Marks");
  expect(await page.evaluate(() => document.documentElement.scrollTop + document.body.scrollTop)).toBe(0);
  await expect(undoButton(page)).toBeDisabled();
});

test("the focus is not lost when a page is added, taken away or undone", async ({ page }) => {
  await openPages(page);
  await addPage(page).focus();
  await page.keyboard.press("Enter");
  await expect(pageNameField(page)).toBeFocused();
  await page.keyboard.type("Fishing");
  await deletePage(page).focus();
  await page.keyboard.press("Enter");
  await expect(goneAsked(page)).toBeVisible();
  await goneAsked(page).getByRole("button", { name: "Delete", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(goneAsked(page)).toHaveCount(0);
  await expect(branch(page, "Fishing")).toHaveCount(0);
  const chosen = pageTree(page).locator('[role=treeitem][aria-selected="true"]');
  await expect(chosen).toBeFocused();
  // From there everything goes on with the keyboard.
  await page.keyboard.press("Home");
  await expect(wholeTemplate(page)).toBeFocused();
  await page.keyboard.press("Control+KeyZ");
  await expect(branch(page, "Fishing")).toHaveCount(1);
  await expect.poll(() => page.evaluate(() => document.activeElement?.tagName)).not.toBe("BODY");
});

test("the focus stays in the pages while they are open, and goes to the button chosen once they are not", async ({ page }) => {
  await openPages(page);
  const isInPages = (what: string) =>
    expect.poll(() => page.evaluate(() => document.activeElement?.closest(".pages-pane") !== null), what).toBe(true);
  await addPage(page).focus();
  await page.keyboard.press("Enter");
  await expect(pageNameField(page)).toBeFocused();
  await page.keyboard.type("Fishing");
  // What has the focus goes with the change that is undone.
  await branch(page, "Fishing").focus();
  await page.keyboard.press("Control+KeyZ");
  await isInPages("the name undone");
  await page.keyboard.press("Control+KeyZ");
  await expect(branches(page)).not.toContainText(["Fishing"]);
  await isInPages("the page undone");
  await page.keyboard.press("Control+KeyY");
  await isInPages("the page again");
  await branch(page, "Combat").click();
  await deletePage(page).focus();
  await page.keyboard.press("Enter");
  await sayYes(page);
  await expect(branch(page, "Combat")).toHaveCount(0);
  await isInPages("a page taken away");
  await page.keyboard.press("Control+KeyZ");
  await expect(branch(page, "Combat")).toHaveCount(1);
  await isInPages("and back");
  // Also with the button chosen in sight, which could take it at each letter.
  await branch(page, "Menus").click();
  await small(page, "map").click();
  await pagesButton(page).click();
  await expect(small(page, "map")).toHaveAttribute("aria-pressed", "true");
  await pageNameField(page).focus();
  await page.keyboard.press("End");
  await page.keyboard.type("AB");
  await expect(pageNameField(page)).toBeFocused();
  await expect(pageNameField(page)).toHaveValue("MenusAB");

  // In the card of a button it is the one of the small panel that has it.
  await small(page, "map").click();
  await duplicateButton(page, "Map").focus();
  await page.keyboard.press("Enter");
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Control+KeyZ");
  await expect(small(page, "button_1")).toHaveCount(0);
  await expect(small(page, "map")).toBeFocused();
});

test("the tree brings what is chosen in sight, and only it scrolls", async ({ page }) => {
  await installFakeBackend(page, MANY_PAGES);
  await page.goto("/#settings");
  await menu(page).getByRole("button", { name: "Buttons", exact: true }).click();
  await pagesButton(page).click();
  const last = branches(page).nth(14);
  await expect(branches(page)).toHaveCount(17);
  await expect(last).not.toBeInViewport({ ratio: 0.9 });
  await tabs(page).nth(12).click();
  await expect(last).toHaveAttribute("aria-selected", "true");
  await expect(last).toBeInViewport({ ratio: 0.9 });
  await expect(deletePage(page)).toBeInViewport({ ratio: 1 });
});

test("the pages of a template that is only to be read are seen, and not changed", async ({ page }) => {
  await openPages(page, { editor: { readOnly: true } });
  await branch(page, "Combat").click();
  await expectPageShown(page, "Combat");
  await expect(pageNameField(page)).toBeDisabled();
  await expect(deletePage(page)).toBeDisabled();
  await expect(addPage(page)).toBeDisabled();
  for (const button of await branches(page).getByRole("button").all()) await expect(button).toBeDisabled();
  await branch(page, "Raid").click();
  await expect(addPageInside(page)).toBeDisabled();
});

// --- Folders ---

const addFolder = (page: Page): Locator => pagesPane(page).getByRole("button", { name: "Add a folder", exact: true });
const folderNameField = (page: Page): Locator => pagesPane(page).getByRole("textbox", { name: "Name of the folder", exact: true });
const deleteFolder = (page: Page): Locator => page.getByRole("button", { name: "Delete the folder", exact: true });
/** What the folder does after one of its buttons, and one of the three things. */
const afterButton = (page: Page): Locator => pagesPane(page).getByRole("group", { name: "After one of its buttons is touched", exact: true });
const does = (page: Page, name: string): Locator => afterButton(page).getByRole("button", { name, exact: true });
/** What is asked before a folder goes. */
const folderAsked = (page: Page): Locator => page.getByRole("dialog", { name: /^Delete .*\?$/ });
const sayYesToFolder = (page: Page): Promise<void> => folderAsked(page).getByRole("button", { name: "Delete", exact: true }).click();
const openRaid: EditAction = { kind: "app", action: "app.open_folder:raid" };

/** The folder `name` is the one chosen in the tree, and its card is the one there is. */
async function expectFolderShown(page: Page, name: string): Promise<void> {
  await expect(branch(page, name)).toHaveAttribute("aria-selected", "true");
  await expect(pageTree(page).locator('[aria-selected="true"]')).toHaveCount(1);
  await expect(folderNameField(page)).toHaveValue(name);
  await expect(pageNameField(page)).toHaveCount(0);
}

test("a folder is added with its way back, and its button in the page in sight", async ({ page }) => {
  await openPages(page);
  await addFolder(page).click();
  await expect(folderNameField(page), "its name is asked for first").toBeFocused();
  await page.keyboard.type("Spells");
  await expectFolderShown(page, "Spells");
  await expectTree(page, [
    [1, "Menus"],
    [2, "Raid"],
    [3, "Marks"],
    [2, "Spells"],
    [3, "Page 1"],
    [1, "Combat"],
  ]);
  await expect(does(page, "It closes")).toHaveAttribute("aria-pressed", "true");
  await expect(foot(page)).not.toHaveAttribute("role", "alert");
  await tab(page, "Menus").click();
  // The page in sight is chosen in the tree, and the pages stay.
  await expect(branch(page, "Menus")).toHaveAttribute("aria-selected", "true");
  await expect(onPanel(page, "Spells")).toBeVisible();
  await expect(row(page, "Spells")).toContainText("folder Spells");
  await tab(page, "Spells › 1").click();
  await expect(onPanel(page, "Back")).toBeVisible();

  const sent = await savedTemplate(page);
  expect(sent.folders).toEqual([
    ...DEFAULT_EDITOR.template.folders,
    { id: "folder_1", name: "Spells", nameLanguage: null, afterPress: "close", parent: null },
  ]);
  const made = sent.buttons.filter(({ id }) => find(DEFAULT_EDITOR.template, id) === undefined);
  expect(made).toEqual([
    expect.objectContaining({ label: "Back", tap: { kind: "app", action: "app.back" }, place: inPage("page_1", "folder_1"), row: 0, col: 0 }),
    expect.objectContaining({ label: "Spells", tap: { kind: "app", action: "app.open_folder:folder_1" }, place: inPage("menus"), row: 0, col: 2 }),
  ]);
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");

  // It was the name and the folder: two steps, and nothing is left of it.
  await undoButton(page).click();
  await undoButton(page).click();
  await expect(undoButton(page)).toBeDisabled();
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks"]);
  await tab(page, "Menus").click();
  await expect(onPanel(page, "Spells")).toHaveCount(0);
});

test("a_folder_inside_a_folder_is_saved_and_opened", async ({ page }) => {
  await openPages(page, withTemplate({ pages: DEFAULT_EDITOR.template.pages.map((one) => ({ ...one, rows: 2 })) }));
  await branch(page, "Marks").click();
  await addFolder(page).click();
  await page.keyboard.type("Fire");
  const nested: [number, string][] = [
    [1, "Menus"],
    [2, "Raid"],
    [3, "Marks"],
    [4, "Fire"],
    [5, "Page 1"],
    [1, "Combat"],
  ];
  await expectTree(page, nested);
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks", "Raid › Fire › 1"]);
  // And one inside that one, from its page.
  await branch(page, "Page 1").click();
  await addFolder(page).click();
  await page.keyboard.type("Ice");
  nested.splice(5, 0, [6, "Ice"], [7, "Page 1"]);
  await expectTree(page, nested);
  const sent = await savedTemplate(page);
  expect(sent.folders.map(({ id, parent }) => [id, parent])).toEqual([
    ["raid", null],
    ["folder_1", "raid"],
    ["folder_2", "folder_1"],
  ]);
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  // It is opened again as it was saved, and there is nothing to save.
  await emitPanelChanged(page);
  await expectTree(page, nested);
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(save(page)).toBeDisabled();
});

test("without a gap on the page a folder is not added, and it is said", async ({ page }) => {
  await openPages(page);
  await branch(page, "Combat").click();
  await addFolder(page).click();
  await expect(paneAlert(page)).toHaveText(/\bno room\b.*\bpage\b/);
  await expect(branches(page)).toHaveCount(4);
  await expect(undoButton(page)).toBeDisabled();
  await expect(addFolder(page), "the focus stays").toBeFocused();
  // It is of that page: in another one there is room.
  await tab(page, "Menus").click();
  await expect(paneAlert(page)).toHaveCount(0);
  await addFolder(page).click();
  await expect(branches(page)).toHaveCount(6);
});

test("a_folder_without_a_name_is_told", async ({ page }) => {
  await openPages(page);
  await addFolder(page).click();
  await expect(foot(page)).toHaveAttribute("role", "alert");
  await expect(foot(page)).toHaveText("The folder needs a name.");
  await expect(save(page)).toBeDisabled();
  // Which one is seen in the tree, and its id is nowhere: nobody gave it that one.
  const unnamed = pageTree(page).locator("[data-problem]");
  await expect(unnamed).toHaveCount(1);
  await expect(unnamed).toHaveAttribute("aria-selected", "true");
  await expect(unnamed).toHaveAttribute("aria-level", "2");
  const said = () =>
    page.evaluate(() => {
      const names = [...document.querySelectorAll("[aria-label], [title]")].flatMap((one) => [one.getAttribute("aria-label"), one.getAttribute("title")]);
      return [document.body.innerText, ...names].join("\n");
    });
  expect(await said()).not.toContain("folder_1");
  await tab(page, "Menus").click();
  expect(await said(), "nor in what opens it").not.toContain("folder_1");
  await unnamed.click();
  await deleteFolder(page).click();
  await expect(folderAsked(page)).toBeVisible();
  expect(await said(), "nor in the question").not.toContain("folder_1");
  await folderAsked(page).getByRole("button", { name: "Cancel", exact: true }).click();

  await folderNameField(page).fill("S");
  await expect(foot(page)).not.toHaveAttribute("role", "alert");
  await expect(save(page)).toBeEnabled();
  // One that had it cannot lose it.
  await branch(page, "Raid").click();
  await folderNameField(page).fill("");
  await expect(foot(page)).toHaveText("The folder needs a name.");
  await expect(pageTree(page).locator('[data-problem][aria-selected="true"]')).toHaveCount(1);
  await folderNameField(page).fill("Raid");
  await expect(save(page)).toBeEnabled();
  expect(await saved(page)).toEqual([]);
});

test("the name of a folder has up to twenty-four letters, whatever they take", async ({ page }) => {
  await openPages(page);
  await branch(page, "Raid").click();
  for (const letter of ["a", "ñ", "가", "🗡"]) {
    await folderNameField(page).fill(letter.repeat(24));
    await expect(folderNameField(page), letter).toHaveValue(letter.repeat(24));
    await folderNameField(page).pressSequentially(letter);
    await expect(folderNameField(page), `${letter}, one more`).toHaveValue(letter.repeat(24));
    await folderNameField(page).fill(letter.repeat(30));
    const { length } = [...(await folderNameField(page).inputValue())];
    expect(length, `${letter}, pasted`).toBeLessThanOrEqual(24);
  }
});

test("the button that opens a folder is called as it while they are the same", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  const other: EditButton = { ...template.buttons[0], id: "other", label: "To the raid", tap: openRaid, row: 0, col: 2 };
  await openPages(page, withTemplate({ buttons: [...template.buttons, other] }));
  await branch(page, "Raid").click();
  await folderNameField(page).fill("Bosses");
  await tab(page, "Menus").click();
  await expect(onPanel(page, "Bosses")).toBeVisible();
  await expect(onPanel(page, "To the raid")).toBeVisible();
  await expect(row(page, "To the raid")).toContainText("folder Bosses");
  const sent = await savedTemplate(page);
  expect(sent.folders).toEqual([{ ...template.folders[0], name: "Bosses" }]);
  expect(find(sent, "open_raid")).toEqual({ ...find(template, "open_raid"), label: "Bosses" });
  expect(find(sent, "other")).toEqual(other);
  expect(sent.pages).toEqual(template.pages);
});

test("what_it_does_after_a_key_is_chosen", async ({ page }) => {
  await openPages(page);
  await branch(page, "Raid").click();
  const names = ["It closes", "Goes back to the start", "Stays open"];
  const expectChosen = async (chosen: string) => {
    for (const name of names) await expect(does(page, name)).toHaveAttribute("aria-pressed", String(name === chosen));
  };
  await expectChosen("It closes");
  for (const [name, afterPress] of [
    ["Goes back to the start", "home"],
    ["Stays open", "stay"],
    ["It closes", "close"],
  ] as const) {
    await does(page, name).focus();
    await page.keyboard.press("Enter");
    await expectChosen(name);
    await expect(does(page, name)).toBeFocused();
    const sent = await savedTemplate(page);
    expect(sent).toEqual({ ...DEFAULT_EDITOR.template, folders: [{ ...DEFAULT_EDITOR.template.folders[0], afterPress }] });
    await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  }
  await undoButton(page).click();
  await expectChosen("Stays open");
});

/** The only way into Raid, which has another folder inside; and a macro and a long press that lead there from others. */
const INTO_RAID = ((): FakeOptions => {
  const { template } = DEFAULT_EDITOR;
  const bosses = { id: "bosses", name: "Bosses", nameLanguage: null, afterPress: "close" as const, parent: "raid" };
  const openBosses: EditAction = { kind: "app", action: "app.open_folder:bosses" };
  return withTemplate({
    folders: [...template.folders, bosses],
    pages: [...template.pages, { ...template.pages[2], place: inPage("first", "bosses"), name: null }],
    buttons: [
      ...template.buttons.map((one) => (one.id === "wolf" ? { ...one, longPress: openBosses } : one)),
      { ...template.buttons[0], id: "bosses_back", label: "Back", tap: { kind: "app", action: "app.back" }, place: inPage("first", "bosses"), row: 0, col: 0 },
    ],
  });
})();

test("the_only_way_in_offers_to_delete_the_folder", async ({ page }) => {
  await openButtons(page, INTO_RAID);
  await onPanel(page, "Raid").click();
  await expect(deleteFolder(page), "until it is asked for").toHaveCount(0);
  await removeButton(page, "Raid").click();
  const alert = card(page, "Raid").getByRole("alert");
  await expect(alert).toContainText("Nothing would open the folder Raid.");
  await expect(onPanel(page, "Raid")).toBeVisible();
  await deleteFolder(page).click();
  const lines = folderAsked(page).getByRole("listitem");
  await expect(folderAsked(page)).toHaveAccessibleName(/Raid/);
  await expect(lines).toHaveText([/Raid › Marks.*2 buttons/, /Raid › Bosses › Page 1.*1 button(?!s)/, /Raid.*Menus/]);
  // Saying no leaves it all as it was, and what was said.
  await page.keyboard.press("Escape");
  await expect(folderAsked(page)).toHaveCount(0);
  await expect(undoButton(page)).toBeDisabled();
  await expect(deleteFolder(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await sayYesToFolder(page);
  await expect(onPanel(page, "Raid")).toHaveCount(0);
  await expect(tabs(page)).toHaveText(["Menus", "Combat"]);
  await expect.poll(() => page.evaluate(() => document.activeElement?.tagName), "the focus is not lost").not.toBe("BODY");
  await undoButton(page).click();
  await expect(undoButton(page), "one step").toBeDisabled();
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks", "Raid › Bosses › 1"]);
  await expect(save(page)).toBeDisabled();
});

/** `editor` with another folder beside `Raid`, `Vault`, which `Safe` opens. */
const WITH_VAULT: FakeOptions = (() => {
  const { template } = DEFAULT_EDITOR;
  const [raid] = template.folders;
  const place = { kind: "page" as const, folder: "vault", page: "chest" };
  const its = (id: string): EditButton => template.buttons.find((one) => one.id === id)!;
  return withTemplate({
    folders: [raid, { ...raid, id: "vault", name: "Vault" }],
    pages: [...template.pages, { ...template.pages[2], place, name: "Chest" }],
    buttons: [
      ...template.buttons,
      { ...its("open_raid"), id: "open_vault", label: "Safe", row: 0, col: 2, tap: { kind: "app", action: "app.open_folder:vault" } },
      { ...its("wolf"), id: "coin", label: "Coin", place },
      { ...its("back"), id: "leave", place },
    ],
  });
})();

test("a folder cut off already does not let another be cut off", async ({ page }) => {
  await openButtons(page, WITH_VAULT);
  await onPanel(page, "Raid").click();
  await kindOf(page, "Raid", "Key").click();
  await keyOf(page, "Raid").click();
  await page.keyboard.press("r");
  await expect(alert(page)).toHaveText("Nothing would open the folder Raid.");

  await onPanel(page, "Safe").click();
  await removeButton(page, "Safe").click();
  await expect(card(page, "Safe").getByRole("alert")).toHaveText("Nothing would open the folder Vault.");
  await expect(onPanel(page, "Safe")).toBeVisible();
  // One that is no way in goes, and so does the folder once it is said.
  await onPanel(page, "Build").click();
  await removeButton(page, "Build").click();
  await expect(onPanel(page, "Build")).toHaveCount(0);
  await onPanel(page, "Safe").click();
  await removeButton(page, "Safe").click();
  await deleteFolder(page).click();
  await sayYesToFolder(page);
  await expect(onPanel(page, "Safe")).toHaveCount(0);
  await expect(alert(page), "the first is still to be mended").toHaveText("Nothing would open the folder Raid.");
});

test("a folder that is lost already takes with it what only it led to, and the question says so", async ({ page }) => {
  const { template } = WITH_VAULT.editor!;
  const raid = template!.pages[2].place;
  const inside = { place: raid, row: 1, col: 0 };
  const buttons = template!.buttons.map((one) => (one.id === "open_vault" ? { ...one, ...inside } : one));
  const pages = template!.pages.map((one) => (one.place === raid ? { ...one, rows: 2 } : one));
  await openButtons(page, withTemplate({ ...template, pages, buttons }));
  await onPanel(page, "Raid").click();
  await kindOf(page, "Raid", "Key").click();
  await keyOf(page, "Raid").click();
  await page.keyboard.press("r");
  await expect(alert(page)).toHaveText("Nothing would open the folder Raid.");

  await pagesButton(page).click();
  await branch(page, "Raid").click();
  await deleteFolder(page).click();
  const asked = folderAsked(page);
  await expect(asked).toHaveAccessibleName("Delete the folder Raid?");
  await expect(asked.getByRole("listitem")).toHaveText([/^Raid › Marks · 3 buttons$/, /^Vault › Chest · 2 buttons$/]);
  await sayYesToFolder(page);
  await expect(branch(page, "Vault")).toHaveCount(0);
  // Nothing is left to be mended.
  expect((await savedTemplate(page)).folders).toEqual([]);
  await undoButton(page).click();
  await expect(branch(page, "Vault")).toHaveCount(1);
});

test("what is offered is the folder that only that button opens, and nothing for another reason", async ({ page }) => {
  // Two folders with one name: the first has another way in.
  const { template } = DEFAULT_EDITOR;
  const twin = { ...template.folders[0], id: "twin" };
  const openTwin: EditAction = { kind: "app", action: "app.open_folder:twin" };
  const back = { ...template.buttons[0], id: "twin_back", label: "Out", tap: { kind: "app" as const, action: "app.back" }, place: inPage("one", "twin"), row: 0, col: 0 };
  await openButtons(
    page,
    withTemplate({
      folders: [...template.folders, twin],
      pages: [...template.pages, { ...template.pages[1], place: inPage("one", "twin"), name: "Second" }],
      buttons: [...template.buttons.map((one) => (one.id === "build" ? { ...one, tap: openRaid, longPress: openTwin } : one)), back],
    }),
  );
  await onPanel(page, "Build").click();
  await removeButton(page, "Build").click();
  await deleteFolder(page).click();
  await expect(folderAsked(page).getByRole("listitem")).toHaveText([/Second.*1 button/, /long press.*Build.*Menus/i]);
  await sayYesToFolder(page);
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks"]);
  await expect(row(page, "Build")).not.toContainText("Long press");
  // By now it can go.
  await onPanel(page, "Build").click();
  await removeButton(page, "Build").click();
  await expect(onPanel(page, "Build")).toHaveCount(0);

  // The last button of a page is of no folder.
  await tab(page, "Combat").click();
  await onPanel(page, "Attack").click();
  await removeButton(page, "Attack").click();
  await expect(card(page, "Attack").getByRole("alert")).toBeVisible();
  await expect(deleteFolder(page)).toHaveCount(0);
});

test("a_folder_that_goes_comes_back_with_one_undo", async ({ page }) => {
  await openPages(page, INTO_RAID);
  const before = await tabs(page).allTextContents();
  await branch(page, "Raid").click();
  await deleteFolder(page).click();
  await expect(folderAsked(page).getByRole("button", { name: "Delete", exact: true }), "Enter deletes nothing").not.toBeFocused();
  await sayYesToFolder(page);
  await expectTree(page, [
    [1, "Menus"],
    [1, "Combat"],
  ]);
  await expect(pageTree(page).locator('[aria-selected="true"]'), "the focus is not lost").toBeFocused();
  await expect(tabs(page)).toHaveText(["Menus", "Combat"]);
  const { template } = INTO_RAID.editor ?? {};
  const gone = await savedTemplate(page);
  expect(gone.folders).toEqual([]);
  expect(gone.buttons.map(({ id }) => id)).toEqual(["map", "build", "heal", "attack", "lock"]);
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  // Undone once it is saved, all of it is as it was.
  await undoButton(page).click();
  await expect(undoButton(page)).toBeDisabled();
  await expect(tabs(page)).toHaveText(before);
  expect(await savedTemplate(page)).toEqual(template);
  const [first, second] = await saved(page);
  expect(second.base, "it is made of the text that had it").toBe(first.base);
});

test("a folder that cannot go says why, in the pages", async ({ page }) => {
  const problem = problemOf("no-way-out", "There would be no way back from the folder `Bosses`.");
  await openPages(page, { editor: { ...INTO_RAID.editor, without: [{ id: "open_raid", problem }] } });
  await branch(page, "Raid").click();
  await deleteFolder(page).click();
  await sayYesToFolder(page);
  await expect(paneAlert(page)).toHaveText("There would be no way back from the folder Bosses.");
  await expect(branches(page)).toHaveCount(6);
  await expect(undoButton(page)).toBeDisabled();
  await branch(page, "Combat").click();
  await expect(paneAlert(page)).toHaveCount(0);
});

test("a folder is added, named, changed and taken away with the keyboard", async ({ page }) => {
  await openPages(page);
  await addFolder(page).focus();
  await page.keyboard.press("Enter");
  await expect(folderNameField(page)).toBeFocused();
  await page.keyboard.type("Spells");
  await expect(folderNameField(page), "each letter leaves it there").toBeFocused();
  // The tree is walked through the new one, into its page and back to what opens it.
  await branch(page, "Spells").focus();
  await expect(pageTree(page).locator('[role=treeitem][tabindex="0"]')).toHaveCount(1);
  for (const [key, name] of [
    ["ArrowRight", "Page 1"],
    ["ArrowLeft", "Spells"],
    ["ArrowLeft", "Menus"],
    ["ArrowDown", "Raid"],
  ] as const) {
    await page.keyboard.press(key);
    await expect(branch(page, name)).toBeFocused();
  }
  await page.keyboard.press("Enter");
  await expectFolderShown(page, "Raid");
  await expect(branch(page, "Raid")).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Space");
  await expectFolderShown(page, "Spells");

  await deleteFolder(page).focus();
  await page.keyboard.press("Enter");
  await expect(folderAsked(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(deleteFolder(page), "the focus is where it was").toBeFocused();
  await page.keyboard.press("Enter");
  await folderAsked(page).getByRole("button", { name: "Delete", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(branch(page, "Spells")).toHaveCount(0);
  await expect(pageTree(page).locator('[role=treeitem][aria-selected="true"]')).toBeFocused();
  await page.keyboard.press("Control+KeyZ");
  await expect(branch(page, "Spells")).toHaveCount(1);
  await expect.poll(() => page.evaluate(() => document.activeElement?.tagName)).not.toBe("BODY");
});

test("the folders of a template that is only to be read are seen, and not changed", async ({ page }) => {
  await openPages(page, { editor: { readOnly: true } });
  await branch(page, "Raid").click();
  await expect(folderNameField(page)).toBeDisabled();
  await expect(folderNameField(page)).toHaveValue("Raid");
  await expect(does(page, "It closes")).toHaveAttribute("aria-pressed", "true");
  for (const one of await afterButton(page).getByRole("button").all()) await expect(one).toBeDisabled();
  await expect(deleteFolder(page)).toBeDisabled();
  await expect(addFolder(page)).toBeDisabled();
});

// --- What the pages left to mend ---

test("what goes with a page in another language is asked and goes too", async ({ page }) => {
  const inSpanish = (action: EditAction): Partial<EditButton> => ({
    keysLanguage: "en",
    changesEveryLanguage: true,
    apart: [{ gesture: "tap", language: "es", shown: false, action }],
  });
  const goThere = { kind: "app" as const, action: "app.go_to_page:combat" };
  await openPages(
    page,
    withButtons({
      map: inSpanish(goThere),
      build: inSpanish({ kind: "steps", steps: [tapOne("k"), waitFor(200), goThere] }),
      heal: inSpanish({ kind: "keys", keys: ["j"] }),
    }),
  );
  await branch(page, "Combat").click();
  await deletePage(page).click();
  await expect(goneAsked(page).getByRole("listitem")).toHaveText([/Combat.*1 button/, /^Map.*Menus/, /step.*Build.*Menus/i]);
  await sayYes(page);
  await expect(branch(page, "Combat")).toHaveCount(0);
  const sent = await savedTemplate(page);
  expect(find(sent, "map")).toBeUndefined();
  expect(find(sent, "build")?.apart).toEqual([{ gesture: "tap", language: "es", shown: false, action: { kind: "steps", steps: [tapOne("k")] } }]);
  expect(find(sent, "build")?.tap, "what is seen of it is the same").toEqual({ kind: "keys", keys: ["b"] });
  expect(find(sent, "heal")?.apart).toHaveLength(1);
  await undoButton(page).click();
  await expect(branch(page, "Combat")).toHaveCount(1);
});

test("a new page that would be left empty stays, and it is said which", async ({ page }) => {
  await openPages(page);
  await addPage(page).click();
  await pageGaps(page).first().click();
  await anyCard(page).getByRole("textbox", { name: "Name", exact: true }).fill("Fight");
  await kindOf(page, "Fight", "Go to…").click();
  await card(page, "Fight").getByRole("combobox", { name: "Where to", exact: true }).selectOption({ label: "Page Combat" });
  await pagesButton(page).click();
  await branch(page, "Combat").click();
  await deletePage(page).click();
  await sayYes(page);
  await expect(paneAlert(page)).toHaveText("The page 3 would have no buttons.");
  await expect(branch(page, "Combat")).toBeVisible();
  // In the card of its button it is said as in the pages.
  await tab(page, "3").click();
  await onPanel(page, "Fight").click();
  await removeButton(page, "Fight").click();
  await expect(card(page, "Fight").getByRole("alert")).toHaveText("The page 3 would have no buttons.");
});

test("what a new button lacked is not said while it is checked again", async ({ page }) => {
  await openButtons(page);
  await pageGaps(page).first().click();
  await anyCard(page).getByRole("textbox", { name: "Name", exact: true }).fill("Rod");
  await expect(foot(page)).toContainText("Choose what the button does.");
  await expect(card(page, "Rod")).toContainText("Choose what the button does.");
  // From now on Rust takes its time.
  await holdAnswers(page, "check_edit");
  await giveKey(page, "Rod", "x");
  await expect(row(page, "Rod")).toHaveText(/^Rod\s*X$/);
  await expect.poll(() => heldAnswers(page, "check_edit")).toBeGreaterThan(0);
  await expect(card(page, "Rod")).not.toContainText("Choose what the button does.");
  await expect(foot(page)).not.toContainText("Choose what the button does.");
});

test("the only way into a folder without a name does not say its id either", async ({ page }) => {
  await openPages(page);
  await addFolder(page).click();
  await expect(folderNameField(page)).toBeFocused();
  await tab(page, "Menus").click();
  const opens = row(page, "New button");
  await expect(opens).toContainText("folder No name");
  await opens.click();
  await removeButton(page, "New button").click();
  const alert = card(page, "New button").getByRole("alert");
  await expect(alert).toHaveText("Nothing would open the folder No name.");
  // What it does is copied, and once it is gone it cannot be put anywhere.
  await card(page, "New button").getByRole("button", { name: "Copy", exact: true }).click();
  await deleteFolder(page).click();
  await expect(folderAsked(page)).toHaveAccessibleName("Delete the folder No name?");
  await sayYesToFolder(page);
  await expect(tabs(page)).toHaveText(["Menus", "Combat", "Raid › Marks"]);
  await expect(anyCard(page)).toContainText("This template does not have that folder.");
  await expect(page.locator("body")).not.toContainText("folder_1");
});

test("a button whose kind of action changes leads nowhere in its other languages any more", async ({ page }) => {
  const goThere = { kind: "app" as const, action: "app.go_to_page:combat" };
  const build: Partial<EditButton> = { keysLanguage: "en", changesEveryLanguage: true, tap: { kind: "app", action: "app.home" }, apart: [{ gesture: "tap", language: "es", shown: false, action: goThere }] };
  await openButtons(page, withButtons({ build }));
  await onPanel(page, "Build").click();
  await giveKey(page, "Build", "x");
  await pagesButton(page).click();
  await branch(page, "Combat").click();
  await deletePage(page).click();
  await expect(goneAsked(page).getByRole("listitem")).toHaveText([/Combat.*1 button/]);
  await sayYes(page);
  const sent = await savedTemplate(page);
  expect(find(sent, "build")).toMatchObject({ tap: { kind: "keys", keys: ["x"] } });
  expect(find(sent, "build")).not.toHaveProperty("apart");
});

test("a button called as the folder is only while its name is written keeps its own", async ({ page }) => {
  const { template } = DEFAULT_EDITOR;
  await openPages(page, withTemplate({ folders: [{ ...template.folders[0], name: "Raids" }] }));
  const name = folderNameField(page);
  await branch(page, "Raids").click();
  await name.click();
  await page.keyboard.press("End");
  for (let letter = 0; letter < "Raids".length; letter += 1) await page.keyboard.press("Backspace");
  await expect(name).toHaveValue("");
  await page.keyboard.type("Bosses");
  await expect(name).toHaveValue("Bosses");
  await tab(page, "Menus").click();
  await expect(onPanel(page, "Raid")).toBeVisible();
  await expect(onPanel(page, "Bosses")).toHaveCount(0);
  const sent = await savedTemplate(page);
  expect(sent.folders[0].name).toBe("Bosses");
  expect(find(sent, "open_raid")?.label).toBe("Raid");

  // Left called the same, and written again, they go together.
  await branch(page, "Bosses").click();
  await name.click();
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.type("Raid");
  await branch(page, "Combat").click();
  await branch(page, "Raid").click();
  await name.click();
  await page.keyboard.press("End");
  await page.keyboard.type("er");
  await tab(page, "Menus").click();
  await expect(onPanel(page, "Raider")).toBeVisible();
});

/** Checks that the focus is in sight, and on the button chosen in the small panel or on something of its card. */
async function expectFocusOnChosen(page: Page, what: string): Promise<void> {
  await expectFocus(page, what);
  const where = () =>
    page.evaluate(() => {
      const now = document.activeElement;
      return now !== null && (now.closest(".editor-card") !== null || now.matches('.editor-panel [data-button][aria-pressed="true"]'));
    });
  await expect.soft.poll(where, { message: `the focus is with the button chosen after ${what}`, timeout: 1_000 }).toBe(true);
}

/** Writes `text` over what the field has, with the keys alone. */
async function writeOver(page: Page, field: Locator, text: string, what: string): Promise<void> {
  await tabTo(page, field, what);
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type(text);
  await expectFocus(page, `writing ${what}`);
}

/** Opens Plinth settings at the buttons, with the keyboard, and chooses one. */
async function openWithKeys(page: Page, options: FakeOptions, id: string): Promise<void> {
  await installFakeBackend(page, options);
  await page.goto("/#settings");
  await enterOn(page, menu(page).getByRole("button", { name: "Buttons", exact: true }), "Buttons, in the menu");
  await enterOn(page, small(page, id), `${id}, on the panel`);
}

/** Chooses the first icon found for `text`, from the row of the icon, and checks where the focus goes. */
async function pickIconWithKeys(page: Page, text: string): Promise<void> {
  const choose = partOf(page, "Icon").getByRole("button").first();
  await enterOn(page, choose, "Choose…, of the icon");
  await expect(icons(page)).toBeVisible();
  await tabTo(page, searchIcon(page), "the search of an icon");
  await page.keyboard.type(text);
  await expect(iconsIn(page).first()).toHaveAttribute("aria-label", new RegExp(text));
  await expect.poll(() => iconsIn(page).count()).toBeLessThan(ICON_BATCH);
  await enterOn(page, iconsIn(page).first(), "the first icon found");
  await expect(icons(page)).toHaveCount(0);
  await expect.soft(choose, "what opened the icons has the focus again").toBeFocused();
}

test("everything_with_the_keyboard: how a button looks", async ({ page }) => {
  test.setTimeout(90_000);
  await openWithKeys(page, inFolder(OWN_FIRE), "build");
  await enterOn(page, partCalled(page, /^Look/), "Look");

  await test.step("its icon is chosen and taken away", async () => {
    await pickIconWithKeys(page, "sword");
    await expect(partOf(page, "Icon")).toContainText("sword");
    await enterOn(page, takeAway(page, "Icon"), "Remove the icon");
    await expect.soft(partOf(page, "Icon").getByRole("button").first(), "there is nothing left to take away").toBeFocused();
    await pickIconWithKeys(page, "sword");
  });

  await test.step("its image is chosen and taken away", async () => {
    const choose = partOf(page, "Image").getByRole("button").first();
    await enterOn(page, choose, "Choose…, of the image");
    await expect(partOf(page, "Image")).toContainText("fire.svg");
    await expect.soft(choose).toBeFocused();
    await enterOn(page, takeAway(page, "Image"), "Remove the image");
    await expect(partOf(page, "Image")).toContainText("No image");
    await expect.soft(choose).toBeFocused();
  });

  await test.step("its name is hidden and shown", async () => {
    const isShown = anyCard(page).getByRole("checkbox", { name: "Show it on the button", exact: true });
    for (const now of [false, true]) {
      await tabTo(page, isShown, "Show it on the button");
      await page.keyboard.press("Space");
      await expect(isShown).toBeChecked({ checked: now });
      await expectFocus(page, "Space on Show it on the button");
    }
  });

  await test.step("its size", async () => {
    const step = (name: SizeButton) => partOf(page, "Size").getByRole("button", { name, exact: true });
    await enterOn(page, step("One column more"), "One column more");
    await expectCells(page, WIDE_BUILD);
    await page.keyboard.press("Enter");
    await expect(whyNot(page, "Build")).toHaveText(PAGE_ENDS);
    await expectFocus(page, "a size that cannot be");
    await enterOn(page, step("One column less"), "One column less");
    await expectCells(page, MENUS);
    await expect.soft(step("One column more"), "with one cell the other one is off").toBeFocused();
  });

  await test.step("its tone", async () => {
    for (const name of ["Danger", "Info"]) {
      await enterOn(page, toneCalled(page, name), name);
      await expect(toneCalled(page, name)).toHaveAttribute("aria-pressed", "true");
      await expect.soft(toneCalled(page, name)).toBeFocused();
    }
  });

  await test.step("its colours", async () => {
    const [background, text] = ["Background", "Text"].map((name) => colourOf(page, "Build", name));
    await enterOn(page, background, "Background");
    await writeOver(page, codeOf(page, "Background"), "#102030", "the code of the background");
    await writeOver(page, opacityOf(page, "Background"), "50", "its opacity");
    await tabTo(page, pickerOf(page, "Background"), "the picker of the system");
    await enterOn(page, colourField(page, "Background").getByRole("button", { name: "Close", exact: true }), "Close");
    await expect.soft(background, "what opened the colour has the focus again").toBeFocused();
    await expect.poll(async () => (await lookNow(page, "build"))?.style).toEqual({ [REST]: "#10203080" });

    await enterOn(page, text, "Text");
    await writeOver(page, codeOf(page, "Text"), "#405060", "the code of the text");
    await enterOn(page, colourField(page, "Text").getByRole("button", { name: /^Back to/ }), "Back to the one of the tone");
    await page.keyboard.press("Escape");
    await expectFocus(page, "Esc in a colour");
    await expect.soft(text).toBeFocused();
    await expect(dotted(page)).toHaveText(["Background"]);
    await enterOn(page, allBack(page, "Build"), "Back to the tone’s");
    await expect(dotted(page)).toHaveCount(0);
    await expectFocusOnChosen(page, "taking every colour away");
  });

  await test.step("it is saved", async () => {
    await tabTo(page, save(page), "Save");
    await page.keyboard.press("Enter");
    await expect(foot(page)).toHaveText("Saved. The panel has it now.");
    await expectFocus(page, "Enter on Save");
    const [{ draft }] = (await saved(page)) as unknown as { draft: EditTemplate }[];
    const look = find(draft, "build")?.look;
    expect(look).toEqual({ ...NO_LOOK, tone: "info", icon: icon("lucide:sword") });
  });
});

test("everything_with_the_keyboard: a copy of a button, and one that is taken away", async ({ page }) => {
  test.setTimeout(60_000);
  await openWithKeys(page, { editor: { without: [{ id: "open_raid", problem: problemOf("no-way-in", rustSays.en.noWayIn) }] } }, "map");
  await enterOn(page, duplicateButton(page, "Map"), "Duplicate");
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  await expectFocusOnChosen(page, "duplicating Map");
  // From there it goes on: the copy is another button already.
  await writeOver(page, nameInCard(page), "Atlas", "the name of the copy");
  await expect(small(page, "map").locator(".editor-panel__name")).toHaveText("Map");

  await enterOn(page, removeButton(page, "Atlas"), "Remove the button");
  await expect(small(page, "button_1")).toHaveCount(0);
  await expectFocusOnChosen(page, "taking the copy away");
  // Undone and done again from the keyboard, what had the focus goes with its card.
  for (const [press, there] of [["Control+KeyZ", 1], ["Control+KeyY", 0], ["Control+KeyZ", 1]] as const) {
    await tabTo(page, anyCard(page).locator(".editor-card__top").getByRole("button", { name: "Duplicate", exact: true }), "Duplicate, of the one chosen");
    await page.keyboard.press(press);
    await expect(small(page, "button_1")).toHaveCount(there);
    await expectFocusOnChosen(page, `${press}, with the focus in a card that goes`);
  }

  // One that cannot be taken away stays, with the focus where it was.
  await enterOn(page, small(page, "open_raid"), "Raid");
  await enterOn(page, removeButton(page, "Raid"), "Remove the button, that cannot be");
  await expect(whyNot(page, "Raid")).toBeVisible();
  await expect.soft(removeButton(page, "Raid")).toBeFocused();

  // One of the sidebar too.
  await enterOn(page, small(page, "lock"), "Lock");
  await enterOn(page, partCalled(page, /^Look/), "Look, of the sidebar");
  await pickIconWithKeys(page, "sword");
});

test("everything_with_the_keyboard: the states of a button", async ({ page }) => {
  test.setTimeout(90_000);
  const look: ButtonLook = { ...NO_LOOK, icon: icon("lucide:lock"), tone: "danger", style: { [BORDER]: "#ff0000" } };
  await openWithKeys(page, lamp({ label: "Lit", tap: oneKey("f13"), look }), "build");

  await test.step("one is chosen, with its name and its keys", async () => {
    await enterOn(page, stateCalled(page, "On"), "On");
    await expect.soft(stateCalled(page, "On"), "it is still where it was").toBeFocused();
    await writeOver(page, nameInCard(page), "Burning", "the name of the state");
    await enterOn(page, keyInCard(page), "its key");
    await expect(keyInCard(page)).toHaveText(WAITING);
    await page.keyboard.press("h");
    await expect(keyInCard(page)).toHaveText("H");
    await expectFocus(page, "giving a state its key");
    await enterOn(page, backToKeys(page), "Back to the button’s keys");
    await expect(keyInCard(page)).toHaveText("B");
    await expectFocusOnChosen(page, "going back to the keys of the button");
  });

  await test.step("what is the same in every state is read", async () => {
    for (const name of [/^Long press/, /^Double tap/]) {
      await enterOn(page, partCalled(page, name), String(name));
      await expect(partCalled(page, name)).toHaveAttribute("aria-selected", "true");
    }
  });

  await test.step("its look goes back to that of the button, one by one", async () => {
    await enterOn(page, partCalled(page, /^Look/), "Look");
    await enterOn(page, takeAway(page, "Icon"), "Back to the icon of the button");
    await expect.soft(partOf(page, "Icon").getByRole("button").first()).toBeFocused();
    await pickIconWithKeys(page, "sword");
    await enterOn(page, noTone(page), "Like the button");
    await enterOn(page, colourOf(page, "Build", "Border"), "Border");
    await enterOn(page, colourField(page, "Border").getByRole("button", { name: /^Back to/ }), "Back to the one of the button");
    await enterOn(page, colourField(page, "Border").getByRole("button", { name: "Close", exact: true }), "Close");
    await expect.soft(colourOf(page, "Build", "Border")).toBeFocused();
    await expect(dotted(page)).toHaveCount(0);
  });

  await test.step("the other one, from where it is", async () => {
    await enterOn(page, stateCalled(page, "Off"), "Off");
    await expect(stateCalled(page, "Off")).toHaveAttribute("aria-pressed", "true");
    await expect.soft(stateCalled(page, "Off")).toBeFocused();
    await expect(anyCard(page).getByRole("checkbox", { name: "Show it on the button", exact: true })).toBeVisible();
    await page.keyboard.press("Control+KeyZ");
    await expectFocusOnChosen(page, "Ctrl+Z on a state");
  });
});

test("everything_with_the_keyboard: with many states they are chosen in the list", async ({ page }) => {
  await openWithKeys(page, withButton("build", { shows: true, faces: EIGHT_LIMITS }), "build");
  await tabTo(page, stateList(page), "the list of states");
  // By its first letters, as in any list of Windows.
  await page.keyboard.type("below 40");
  await expect(stateList(page).locator("option:checked")).toHaveText(/^below 40$/i);
  await expect(nameInCard(page)).toHaveValue("");
  await expectFocus(page, "choosing a state in the list");
  await expect.soft(stateList(page)).toBeFocused();
});

test("a state goes back to the name of the button, also from one that is empty", async ({ page }) => {
  await openButtons(page, withButton("build", { shows: true, look: NO_LOOK, faces: [face("on", { label: "" }), face("off", { label: "Out" })] }));
  await small(page, "build").click();
  const back = anyCard(page).getByRole("button", { name: "Back to the button’s name", exact: true });
  await expect(back, "the button itself has no other one to go back to").toHaveCount(0);

  await chooseState(page, "On");
  await expect(nameInCard(page)).toHaveAttribute("placeholder", "Empty: nothing is read");
  await expect(smallName(page, "build"), "nor on the small panel").toHaveCount(0);
  await expect(small(page, "build")).toHaveAccessibleName("Build");
  await back.click();
  await expect(nameInCard(page)).toBeFocused();
  await expect(nameInCard(page)).toHaveAttribute("placeholder", "Build");
  await expect(smallName(page, "build")).toHaveText("Build");
  await expect(back).toBeDisabled();
  // From here on it is as any other without a name: written and deleted, it has that of the button.
  await page.keyboard.type("L");
  await page.keyboard.press("Backspace");
  await expect(nameInCard(page)).toHaveAttribute("placeholder", "Build");

  await chooseState(page, "Off");
  await expect(nameInCard(page)).toHaveValue("Out");
  await back.click();
  await expect(nameInCard(page)).toHaveValue("");
  const labels = async () => find(await savedTemplate(page), "build")?.faces.map(({ label }) => label);
  expect(await labels()).toEqual([null, null]);
  await undoButton(page).click();
  await expect(nameInCard(page)).toHaveValue("Out");
});

test("a name that was empty in the file is so again once deleted, after another button too", async ({ page }) => {
  await openButtons(page, withButton("build", { shows: true, faces: [face("on", { label: "" })] }));
  await small(page, "build").click();
  await chooseState(page, "On");
  await nameInCard(page).fill("Lit");
  await small(page, "map").click();
  await small(page, "build").click();
  await chooseState(page, "On");
  await expect(nameInCard(page)).toHaveValue("Lit");
  await nameInCard(page).fill("");
  await expect(nameInCard(page)).toHaveAttribute("placeholder", "Empty: nothing is read");
  await expect(save(page), "it is as it was").toBeDisabled();
});

test("a name that was asked to be the one of the button is so again once deleted, after another button too", async ({ page }) => {
  await openButtons(page, withButton("build", { shows: true, look: NO_LOOK, faces: [face("on", { label: "" })] }));
  await small(page, "build").click();
  await chooseState(page, "On");
  await anyCard(page).getByRole("button", { name: "Back to the button’s name", exact: true }).click();
  await expect(nameInCard(page)).toHaveAttribute("placeholder", "Build");
  await nameInCard(page).fill("Fire");
  await small(page, "map").click();
  await small(page, "build").click();
  await chooseState(page, "On");
  await expect(nameInCard(page)).toHaveValue("Fire");
  await nameInCard(page).fill("");
  await expect(nameInCard(page), "the last thing that was asked, and not what the file has").toHaveAttribute("placeholder", "Build");
  await expect(smallName(page, "build")).toHaveText("Build");
  expect(find(await savedTemplate(page), "build")?.faces[0].label).toBeNull();
});

// What was undone is not: nothing was asked then.
test("a name that is empty again after undoing is deleted as the file has it", async ({ page }) => {
  await openButtons(page, withButton("build", { shows: true, look: NO_LOOK, faces: [face("on", { label: "" })] }));
  await small(page, "build").click();
  await chooseState(page, "On");
  await anyCard(page).getByRole("button", { name: "Back to the button’s name", exact: true }).click();
  await undoButton(page).click();
  await expect(nameInCard(page)).toHaveAttribute("placeholder", "Empty: nothing is read");
  await nameInCard(page).fill("Fire");
  await nameInCard(page).fill("");
  await expect(nameInCard(page)).toHaveAttribute("placeholder", "Empty: nothing is read");
  await expect(save(page), "it is as it was").toBeDisabled();
});

test("what is put back as it was leaves nothing to undo", async ({ page }) => {
  await openButtons(page);
  await onPanel(page, "Map").click();
  await nameInCard(page).press("End");
  await nameInCard(page).pressSequentially("s");
  await expect(undoButton(page)).toBeEnabled();
  await page.keyboard.press("Backspace");
  await expect(nameInCard(page)).toHaveValue("Map");
  await expect(undoButton(page)).toBeDisabled();
  await expect(save(page)).toBeDisabled();
});

/** What has the focus, by its button in the small panel or in the list, or what it is. */
const focused = (page: Page): Promise<string> =>
  page.evaluate(() => {
    const one = document.activeElement;
    return one?.getAttribute("data-button") ?? `${one?.tagName.toLowerCase()} ${one?.getAttribute("aria-label") ?? one?.textContent ?? ""}`.trim();
  });

test("the focus is on the button that is chosen after one is taken away, of another page or of the sidebar", async ({ page }) => {
  await openButtons(page);
  // One of «Menus», with «Combat» open.
  await onPanel(page, "Build").click();
  await tab(page, "Combat").click();
  await expect(onPanel(page, "Attack")).toBeVisible();
  await removeButton(page, "Build").focus();
  await page.keyboard.press("Enter");
  await expect(tab(page, "Menus")).toHaveAttribute("aria-selected", "true");
  const chosen = panel(page).locator('[data-button][aria-pressed="true"]');
  await expect(chosen).toHaveCount(1);
  expect(await focused(page), "it is not lost").not.toMatch(/^body/);
  await expect(chosen).toBeFocused();

  // And the last one of the sidebar.
  await tab(page, "Combat").click();
  await onPanel(page, "Lock").click();
  await removeButton(page, "Lock").focus();
  await page.keyboard.press("Enter");
  await expect(onPanel(page, "Lock")).toHaveCount(0);
  await expect(chosen).toHaveCount(1);
  await expect(chosen).toBeFocused();
});

/** A state that has an icon of the button, and an image of its own. */
const HALF_ITS_OWN: Partial<EditButton> = {
  shows: true,
  look: { ...NO_LOOK, icon: icon("lucide:sword") },
  faces: [face("on", { look: { ...NO_LOOK, image: FIRE } })],
};

test("what an icon and an image are called is written beside them", async ({ page }) => {
  await giveWindow(page);
  await openButtons(page, withButton("build", HALF_ITS_OWN));
  await openLookOf(page, "build");
  /** The row says `text` where all can read it, between its picture and what changes it; whole in its title if it is cut. */
  const says = async (row: string, text: string) => {
    const said = partOf(page, row).getByText(text, { exact: true });
    await expect(said, text).toHaveCount(1);
    await expect(said).toBeInViewport({ ratio: 1 });
    const [box, tile, choose] = [said, partOf(page, row).locator(".look-panel__tile"), partOf(page, row).getByRole("button").first()].map((one) => one.boundingBox());
    const [its, before, after] = [(await box)!, (await tile)!, (await choose)!];
    expect(its.width, "it is drawn").toBeGreaterThan(20);
    expect(its.x).toBeGreaterThanOrEqual(before.x + before.width);
    expect(its.x + its.width).toBeLessThanOrEqual(after.x);
    const isCut = await said.evaluate((one) => one.scrollWidth > one.clientWidth);
    if (isCut) await expect(said).toHaveAttribute("title", text);
  };
  await says("Icon", "lucide:sword");
  await says("Image", "No image");
  for (const row of ["Icon", "Image"]) await expect(partOf(page, row)).not.toContainText("Like the button");
  await chooseState(page, "On");
  await says("Icon", "lucide:sword");
  await says("Icon", "Like the button");
  await says("Image", "the-gates-of-the-burning-fortress.png");
  await expect(partOf(page, "Image")).not.toContainText("Like the button");
});

// They shared a row, with the names only in their titles, and what a state does not have was cut to a line: the window was
// taken for one that does not grow.
for (const { tag } of TEN_LANGUAGES) {
  test(`the icon and the image have a row each, and what a state does not have is said whole, in ${tag}`, async ({ page }) => {
    const say = CATALOGUES[tag as UiLanguage].editor;
    await widenLetters(page, tag);
    await giveWindow(page);
    await openButtonsIn(page, tag as UiLanguage, withButton("map", HALF_ITS_OWN));
    await reachLook(page);
    await stateButtons(page).last().click();
    await expect(page.locator(".look-panel__why")).toHaveText(say.lookOfState);
    await settled(page);
    const { rows, starts, over } = await page.evaluate(() => {
      const box = (selector: string) => document.querySelector(selector)!.getBoundingClientRect();
      const [icon, image] = [".look-panel__icon", ".look-panel__image"];
      return {
        rows: box(image).top - box(icon).bottom,
        starts: box(`${image} .look-panel__tile`).left - box(`${icon} .look-panel__tile`).left,
        over: Math.max(box(icon).right, box(image).right) - box(".editor-card").right,
      };
    });
    expect(rows, "one under the other").toBeGreaterThanOrEqual(0);
    expect(Math.abs(starts), "in line").toBeLessThanOrEqual(0.5);
    expect(over).toBeLessThanOrEqual(0.5);
    await expectFits(page, `${tag}: Buttons, the look of a state`);
  });
}

/** Buttons with a name as long as people write: the window is for what Plinth says, and these are cut or go on under. */
test("a name of the user does not make the window wider", async ({ context }) => {
  const sizes: Record<string, Size> = {};
  for (const [what, its] of [
    ["short", {}],
    ["long", { label: "W".repeat(60), look: { ...NO_LOOK, image: { kind: "file" as const, path: `images/${"w".repeat(120)}.png` } } }],
  ] as [string, Partial<EditButton>][]) {
    const page = await context.newPage();
    await giveWindow(page);
    await openButtonsIn(page, "en", withButton("map", its));
    await reachLook(page);
    await settled(page);
    sizes[what] = await windowSizeOf(page);
    await page.close();
  }
  expect(sizes.long.width).toBe(sizes.short.width);
});

// --- The theme ---

const THEMED = themeFixture as unknown as { opened: EditTemplate; own: Record<string, string> };
/** A template on `arte` with three values of its own, and buttons with a tone, with colours of their own and with states. */
const ON_ARTE: FakeOptions & { editor: FakeEditor } = { editor: { template: THEMED.opened, ownValues: THEMED.own } };
/** Each theme by its name in the format, as the window calls it. */
const THEMES = { default: "Plinth", neon: "Neon", mosaico: "Mosaic", continuo: "Continuous", arte: "Art", cristal: "Glass" } as const;
const PANEL = "color.panel.background";

const themes = (page: Page): Locator => pagesPane(page).getByRole("radiogroup", { name: "Theme", exact: true }).getByRole("radio");
const themeCalled = (page: Page, name: keyof typeof THEMES): Locator =>
  pagesPane(page).getByRole("radio", { name: THEMES[name], exact: true });
/** How many values of its own the template has is said, and what takes them away. */
const ownSaid = (page: Page): Locator => pagesPane(page).getByText(/\bof its own\b/);
const dropOwn = (page: Page): Locator => pagesPane(page).getByRole("button", { name: "Remove them", exact: true });

/** Opens the pages, with the template as a whole chosen. */
async function openTheme(page: Page, options: FakeOptions = {}): Promise<void> {
  await openPages(page, options);
  await wholeTemplate(page).click();
  await expect(themes(page)).toHaveCount(6);
}
const expectOnTheme = async (page: Page, name: keyof typeof THEMES): Promise<void> => {
  await expect(themeCalled(page, name)).toBeChecked();
  await expect(pagesPane(page).getByRole("radio", { checked: true })).toHaveCount(1);
};
const expectPanelOf = (page: Page, colour: string, why?: string): Promise<void> => expectDrawn(page, panel(page), "backgroundColor", colour, why);

test("the whole template is chosen before its pages, and the page in sight stays", async ({ page }) => {
  await openPages(page);
  const all = pageTree(page).getByRole("treeitem");
  await expect(all).toHaveCount(5);
  await expect(all.first()).toHaveAccessibleName(/^The whole template\b/);
  await expect(all.first()).toHaveAttribute("aria-level", "1");
  await expect(all.first().getByRole("button"), "it goes nowhere").toHaveCount(0);
  await expect(themes(page)).toHaveCount(0);
  await branch(page, "Combat").click();

  await wholeTemplate(page).click();
  await expect(wholeTemplate(page)).toHaveAttribute("aria-selected", "true");
  await expect(pageTree(page).locator('[aria-selected="true"]')).toHaveCount(1);
  await expect(tab(page, "Combat")).toHaveAttribute("aria-selected", "true");
  await expect(onPanel(page, "Attack")).toBeVisible();
  await expect(themes(page)).toHaveText(Object.values(THEMES).map((name) => new RegExp(name)));
  await expect(pageNameField(page)).toHaveCount(0);
  await expect(deletePage(page)).toHaveCount(0);
  // Another tab, a page of the tree or a new one leave it.
  await tab(page, "Menus").click();
  await expectPageShown(page, "Menus");
  await expect(themes(page)).toHaveCount(0);
  for (const [name, choose] of [
    ["Menus", () => branch(page, "Menus").click()],
    ["Raid", () => branch(page, "Raid").click()],
    ["Page 3", () => addPage(page).click()],
  ] as const) {
    await wholeTemplate(page).click();
    await expect(themes(page)).toHaveCount(6);
    await choose();
    await expect(branch(page, name)).toHaveAttribute("aria-selected", "true");
    await expect(themes(page), name).toHaveCount(0);
  }
});

test("each theme has a sample of its own, and the template is on one", async ({ page }) => {
  await openTheme(page);
  await expectOnTheme(page, "default");
  await expect(ownSaid(page), "there is nothing to say").toHaveCount(0);
  await expect(dropOwn(page)).toHaveCount(0);
  for (const { name, vars } of DEFAULT_EDITOR.themes) {
    const inside = await themeCalled(page, name as keyof typeof THEMES).evaluate((radio) =>
      [...radio.querySelectorAll("*")].map((one) => {
        const { backgroundColor, borderTopColor } = getComputedStyle(one);
        return { backgroundColor, borderTopColor };
      }),
    );
    const behind = inside.map(({ backgroundColor }) => backgroundColor);
    expect(behind, `the panel of ${name}`).toContain(await asDrawn(page, colourIn(vars, PANEL)));
    expect(behind, `a key of ${name}`).toContain(await asDrawn(page, colourIn(vars, REST)));
    expect(inside.map(({ borderTopColor }) => borderTopColor), `its border, ${name}`).toContain(await asDrawn(page, colourIn(vars, BORDER)));
  }
});

test("a_theme_is_chosen_saved_and_undone", async ({ page }) => {
  await openTheme(page, ON_ARTE);
  await expectOnTheme(page, "arte");
  await expect(save(page)).toBeDisabled();
  await themeCalled(page, "neon").click();
  await expectOnTheme(page, "neon");
  await themeCalled(page, "cristal").click();
  await expectOnTheme(page, "cristal");
  await undoButton(page).click();
  await expectOnTheme(page, "neon");
  expect(await savedTemplate(page), "only the theme, and its own values stay").toEqual({ ...THEMED.opened, theme: { base: "neon", own: 3 } });
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(save(page)).toBeDisabled();
  await expectOnTheme(page, "neon");
  await expect(wholeTemplate(page), "what was chosen in the pages stays").toHaveAttribute("aria-selected", "true");

  // Undone once it is saved, and saved so; and done again.
  await undoButton(page).click();
  await expectOnTheme(page, "arte");
  await expect(undoButton(page)).toBeDisabled();
  expect(await savedTemplate(page)).toEqual(THEMED.opened);
  const [first, second] = await saved(page);
  expect(second.base, "it is made of the text that had it").toBe(first.base);
  await redoButton(page).click();
  await expectOnTheme(page, "neon");
  await expect(save(page)).toBeEnabled();
  await discardButton(page).click();
  await expectOnTheme(page, "arte");
});

test("going to another theme and back leaves nothing to save, nor does Plinth's own once it is saved", async ({ page }) => {
  await openTheme(page);
  await themeCalled(page, "default").click();
  await expect(undoButton(page), "it is on it already").toBeDisabled();
  await themeCalled(page, "neon").click();
  await expect(save(page)).toBeEnabled();
  await themeCalled(page, "default").click();
  await expectOnTheme(page, "default");
  await expect(save(page)).toBeDisabled();

  // The file says nothing of a theme then, which is not another one.
  await themeCalled(page, "neon").click();
  await savedTemplate(page);
  await themeCalled(page, "default").click();
  await savedTemplate(page);
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await emitPanelChanged(page);
  await expectOnTheme(page, "default");
  await expect(save(page)).toBeDisabled();
});

test("the_small_panel_changes_at_once", async ({ page }) => {
  await openTheme(page, { editor: { template: THEMED.opened } });
  /** What the small panel has to be on `theme`. */
  const expectAllOf = async (theme: typeof neon, name: string) => {
    await expectPanelOf(page, colourIn(theme.vars, PANEL), `the panel, on ${name}`);
    // Without colours of its own, with a tone, and one of the sidebar.
    await expectDrawn(page, small(page, "map"), "backgroundColor", colourIn(theme.vars, REST), name);
    await expectDrawn(page, small(page, "map"), "borderTopColor", colourIn(theme.vars, BORDER), name);
    await expectDrawn(page, small(page, "heal"), "borderTopColor", colourIn(theme.tones.danger, BORDER), name);
    await expectDrawn(page, small(page, "heal"), "backgroundColor", colourIn(theme.tones.danger, REST), name);
    await expectDrawn(page, small(page, "lock"), "backgroundColor", colourIn(theme.vars, REST), name);
    // Its text is its own, and the rest is of the theme.
    await expectDrawn(page, small(page, "chat"), "color", "#969696", name);
    await expectDrawn(page, small(page, "chat"), "backgroundColor", colourIn(theme.vars, REST), name);
  };
  await themeCalled(page, "neon").click();
  await expectAllOf(neon, "neon");
  await themeCalled(page, "default").click();
  await expectAllOf(defaultTheme, "default");
  await undoButton(page).click();
  await expectAllOf(neon, "neon again");
  expect(await saved(page), "nothing is saved for it").toEqual([]);

  // So do the samples in the look of a button: its tones and its colours, and those of one of its states.
  await openLookOf(page, "heal");
  const toneSamples = () =>
    toneCalled(page, "Success").evaluate((tone) => [tone, ...tone.querySelectorAll("*")].map((one) => getComputedStyle(one).borderTopColor));
  await expect.poll(toneSamples).toContain(await asDrawn(page, colourIn(neon.tones.success, BORDER)));
  const swatch = (name: string) => partOf(page, "Colours").locator(".colour-list__one", { hasText: name }).locator(".colour-list__swatch > *");
  await expectDrawn(page, swatch("Border"), "backgroundColor", colourIn(neon.tones.danger, BORDER));
  // Undone, what was chosen by then is what is chosen again.
  await undoButton(page).click();
  await openLookOf(page, "heal");
  await expect.poll(toneSamples, "and back").not.toContain(await asDrawn(page, colourIn(neon.tones.success, BORDER)));
  // The window is always as Plinth.
  await expectDrawn(page, page.locator(".settings-window"), "color", colourIn(defaultTheme.vars, "color.text.default"));
});

test("the answer of an older theme is not shown over that of the last one", async ({ page }) => {
  await openTheme(page);
  await expectPanelOf(page, colourIn(defaultTheme.vars, PANEL));
  await holdAnswers(page, "look_edit");
  await themeCalled(page, "arte").click();
  await themeCalled(page, "neon").click();
  await expect.poll(() => heldAnswers(page, "look_edit")).toBe(2);
  await expectOnTheme(page, "neon");
  await letAnswerGo(page, "look_edit", 1);
  await expectPanelOf(page, colourIn(neon.vars, PANEL));
  await letAnswerGo(page, "look_edit", 0);
  await isPainted(page);
  await expectPanelOf(page, colourIn(neon.vars, PANEL));
});

test("the_own_values_are_counted_and_taken_away", async ({ page }) => {
  await openTheme(page, ON_ARTE);
  const its = THEMED.own["--plinth-color-panel-background"];
  await expect(ownSaid(page)).toContainText(/\b3 colours and sizes\b.*\bstay\b/);
  await expectPanelOf(page, its);
  // They stay over any theme, and what they do not say is of the theme.
  await themeCalled(page, "neon").click();
  await expectDrawn(page, small(page, "map"), "backgroundColor", colourIn(neon.vars, REST));
  await expectPanelOf(page, its);
  await expect(ownSaid(page)).toContainText(/\b3\b/);

  await dropOwn(page).click();
  await expect(ownSaid(page)).toHaveCount(0);
  await expect(dropOwn(page)).toHaveCount(0);
  await expectOnTheme(page, "neon");
  await expectPanelOf(page, colourIn(neon.vars, PANEL));
  await undoButton(page).click();
  await expect(ownSaid(page)).toContainText(/\b3\b/);
  await expectPanelOf(page, its);
  await redoButton(page).click();
  await expectPanelOf(page, colourIn(neon.vars, PANEL));

  expect((await savedTemplate(page)).theme).toEqual({ base: "neon", own: 0 });
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expect(ownSaid(page)).toHaveCount(0);
  // The file has none any more, and undoing brings back those it had.
  await undoButton(page).click();
  await expect(ownSaid(page)).toContainText(/\b3\b/);
  await expectPanelOf(page, its);
  await undoButton(page).click();
  await expectOnTheme(page, "arte");
  expect(await savedTemplate(page)).toEqual(THEMED.opened);
  const [first, second] = await saved(page);
  expect(second.base).toBe(first.base);
});

test("one value of its own is said as one", async ({ page }) => {
  await openTheme(page, withTemplate({ theme: { base: null, own: 1 } }));
  await expect(ownSaid(page)).toContainText(/\b1 colour or size\b/);
  await expectOnTheme(page, "default");
  await dropOwn(page).click();
  await expect(ownSaid(page)).toHaveCount(0);
  expect((await savedTemplate(page)).theme.own).toBe(0);
});

test("a_button_that_reads_badly_with_the_new_theme_says_so", async ({ page }) => {
  // As Rust says it of this template: the grey text on the keys of one theme, and a pale state on any of them.
  const badly = [
    { id: "chat", theme: "default", failures: [{ ...BAD.name, ratio: 3.77 }] },
    { id: "door", face: 1, failures: [{ ...BAD.name, ratio: 1.17 }] },
  ];
  await openTheme(page, { editor: { ...ON_ARTE.editor, badly } });
  await openLookOf(page, "chat");
  const said = anyCard(page).locator(".look-warnings");
  await expect(said).toHaveText("");
  // With its card open it is said at once, also for what the theme comes back with.
  await pagesButton(page).click();
  await wholeTemplate(page).click();
  await themeCalled(page, "default").click();
  await expectOnTheme(page, "default");
  await openLookOf(page, "chat");
  await expectSaidBadly(said, [["name", 3.7, 4.5]]);
  await undoButton(page).click();
  await expect(said).toHaveText("");
  await redoButton(page).click();
  await expectSaidBadly(said, [["name", 3.7, 4.5]]);
  expect(await saved(page), "nobody had to save it").toEqual([]);
  // It is no fault: it is saved all the same. And one without that text says nothing.
  await expect(alert(page)).toHaveCount(0);
  await openLookOf(page, "heal");
  await expect(said).toHaveText("");
  expect((await savedTemplate(page)).theme.base).toBe("default");
});

test("a theme is chosen with the keyboard", async ({ page }) => {
  await openTheme(page, ON_ARTE);
  await wholeTemplate(page).focus();
  await tabTo(page, themeCalled(page, "arte"), "the theme it is on");
  await expectFocus(page, "Tab");
  // The arrows choose, and go round; Home and End go to the ends.
  for (const [key, name] of [
    ["ArrowRight", "cristal"],
    ["ArrowRight", "default"],
    ["ArrowDown", "neon"],
    ["ArrowLeft", "default"],
    ["ArrowUp", "cristal"],
    ["Home", "default"],
    ["Home", "default"],
    ["End", "cristal"],
    ["ArrowLeft", "arte"],
  ] as const) {
    await page.keyboard.press(key);
    await expect(themeCalled(page, name), key).toBeFocused();
    await expectOnTheme(page, name);
    await expectFocus(page, key);
  }
  // The group is one stop: the next one is what takes its own values away, and before it, what is over it.
  await page.keyboard.press("Tab");
  await expect(dropOwn(page)).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(themeCalled(page, "arte"), "back on the one chosen").toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(dropOwn(page)).toHaveCount(0);
  await expectFocus(page, "taking its own values away");
  const isInPane = () => pagesPane(page).evaluate((pane) => pane.contains(document.activeElement));
  await expect.poll(isInPane, "the focus stays in the pages").toBe(true);
  await page.keyboard.press("Control+KeyZ");
  await expect(dropOwn(page)).toBeVisible();
  await expectFocus(page, "Ctrl+Z");
});

test("the theme of a template that is only to be read is seen, and not changed", async ({ page }) => {
  await openTheme(page, { editor: { ...ON_ARTE.editor, readOnly: true } });
  await expectOnTheme(page, "arte");
  for (const one of await themes(page).all()) await expect(one).toBeDisabled();
  await expect(ownSaid(page)).toContainText(/\b3\b/);
  await expect(dropOwn(page)).toBeDisabled();
});

test("the theme of one of Plinth is saved in a copy", async ({ page }) => {
  await openTheme(page, { editor: { ...ON_ARTE.editor, own: false } });
  await themeCalled(page, "neon").click();
  expect((await savedTemplate(page)).theme).toEqual({ base: "neon", own: 3 });
  await expect(foot(page)).toContainText("editor 2");
  await expectOnTheme(page, "neon");
});

// --- What is behind the panel and its pages ---

/** Pictures the template has, each of its own colour. */
const BEHIND = Object.fromEntries(
  Object.entries({ mist: "#305070", stone: "#705030", glow: "#30a050", cave: "#a03090" }).map(([name, colour]) => [name, { path: `images/${name}.svg`, uri: svgOf(colour), colour }]),
) as Record<"mist" | "stone" | "glow" | "cave", { path: string; uri: string; colour: string }>;
type BehindName = keyof typeof BEHIND;
const fileOf = (name: BehindName) => ({ kind: "file", path: BEHIND[name].path }) as const;

/** The template of the tests in a folder, with these behind it: the whole panel, its pages, `Combat` and the page of `Raid`. */
function backedBy({ panel, pages, combat, marks }: Partial<Record<"panel" | "pages" | "combat" | "marks", BehindName>>, more: Partial<FakeEditor> = {}): FakeOptions & { editor: FakeEditor } {
  const { template } = DEFAULT_EDITOR;
  const its = (name: BehindName | undefined) => (name === undefined ? null : fileOf(name));
  const active = { key: "editor/", label: "editor/" };
  return {
    templates: { active, user: [active] },
    editor: {
      template: {
        ...template,
        panelBackground: its(panel),
        background: its(pages),
        pages: template.pages.map((page) => {
          const id = page.place.kind === "page" ? page.place.page : "";
          return { ...page, background: its(id === "combat" ? combat : id === "marks" ? marks : undefined) };
        }),
      },
      images: Object.fromEntries(Object.values(BEHIND).map(({ path, uri }) => [path, { uri, mask: false }])),
      ...more,
    },
  };
}

/** What is said of each background in sight, and its buttons: what opens a file ends in an ellipsis. */
const backgrounds = (page: Page): Locator => pagesPane(page).getByRole("group", { name: "Background", exact: true });
const pickOf = (one: Locator): Locator => one.getByRole("button", { name: /…$/ });
const removeOf = (one: Locator): Locator => one.getByRole("button", { name: "Remove", exact: true });
const whereOf = (one: Locator, where: keyof typeof WHERE): Locator => one.getByRole("button", { name: WHERE[where], exact: true });
const WHERE = { panel: "Behind the whole panel", pages: "Only behind the pages" } as const;
/** With one behind each, the one that says it is there. */
const backgroundAt = (page: Page, where: keyof typeof WHERE): Locator => backgrounds(page).filter({ hasText: WHERE[where] });

/** What the small panel has behind all of it and behind its page: each covers its place, cropped, as in the panel. */
async function expectBehind(page: Page, wanted: { panel: string | null; page: string | null }, why?: string): Promise<void> {
  const drawn = () =>
    panel(page).evaluate((all) =>
      [all, all.querySelector(".editor-panel__page")!].map((one) => {
        const { backgroundImage, backgroundSize, backgroundPosition } = getComputedStyle(one);
        return backgroundImage === "none" ? null : [backgroundImage, backgroundSize, backgroundPosition];
      }),
    );
  const as = (uri: string | null) => (uri === null ? null : [`url("${uri}")`, "cover", "50% 50%"]);
  await expect.poll(drawn, why).toEqual([as(wanted.panel), as(wanted.page)]);
}
const uriOf = (name: BehindName | undefined): string | null => (name === undefined ? null : BEHIND[name].uri);

async function openWhole(page: Page, options: FakeOptions = {}): Promise<void> {
  await openPages(page, options);
  await wholeTemplate(page).click();
  await expect(backgrounds(page).first()).toBeVisible();
}

test("a_background_is_seen_at_once", async ({ page }) => {
  await openWhole(page, inFolder(OWN_FIRE, WATER));
  const one = backgrounds(page);
  await expect(one).toHaveCount(1);
  await expect(one).toContainText("No image");
  await expect(removeOf(one)).toHaveCount(0);
  await expectBehind(page, { panel: null, page: null });

  await pickOf(one).click();
  await expect.poll(() => argsOf(page, "pick_picture")).toEqual([{ use: "background" }]);
  await expect(one).toContainText("fire.svg");
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null }, "at once");
  await expect(whereOf(one, "panel"), "behind the whole panel, if nothing else was said").toHaveAttribute("aria-pressed", "true");
  await expect(pickOf(one), "what asked for it has the focus").toBeFocused();
  await expect(foot(page)).toHaveText("There are unsaved changes.");
  expect(await saved(page), "nothing is written for it").toEqual([]);
  // On every page, and with the card of a button too.
  for (const name of ["Combat", "Raid › Marks", "Menus"]) {
    await tab(page, name).click();
    await expectBehind(page, { panel: OWN_FIRE.uri, page: null }, name);
  }
  await onPanel(page, "Map").click();
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null });

  const sent = await savedTemplate(page);
  expect(sent).toEqual({ ...DEFAULT_EDITOR.template, panelBackground: { kind: "new", id: 1 } });
  await expect(foot(page)).toHaveText("Saved. The panel has it now.");
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null }, "saved");
  await undoButton(page).click();
  await expectBehind(page, { panel: null, page: null }, "undone");
  await redoButton(page).click();
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null }, "done again");
  await expect(save(page), "it is as it was saved").toBeDisabled();

  // Another one in its place, and none.
  await pagesButton(page).click();
  await wholeTemplate(page).click();
  await pickOf(one).click();
  await expect(one).toContainText("water.svg");
  await expectBehind(page, { panel: WATER.uri, page: null });
  await removeOf(one).click();
  await expectBehind(page, { panel: null, page: null });
  await expect(pickOf(one), "and the focus is still in the row").toBeFocused();
  expect((await savedTemplate(page)).panelBackground).toBeNull();
});

test("without a picture chosen nothing changes behind the panel", async ({ page }) => {
  await openWhole(page, inFolder(null));
  await pickOf(backgrounds(page)).click();
  await expect.poll(async () => (await argsOf(page, "pick_picture")).length).toBe(1);
  await isPainted(page);
  await expect(backgrounds(page)).toContainText("No image");
  await expect(undoButton(page)).toBeDisabled();
  await expect(pagesPane(page).getByRole("alert")).toHaveCount(0);
});

test("it_goes_behind_the_whole_panel_or_only_the_pages", async ({ page }) => {
  await openWhole(page, inFolder(OWN_FIRE));
  const one = backgrounds(page);
  // Said before there is one, it is no change yet.
  await whereOf(one, "pages").click();
  await expect(whereOf(one, "pages")).toHaveAttribute("aria-pressed", "true");
  await expect(undoButton(page)).toBeDisabled();
  await expect(save(page)).toBeDisabled();
  await pickOf(one).click();
  await expectBehind(page, { panel: null, page: OWN_FIRE.uri });
  await whereOf(one, "panel").click();
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null });
  await expect(whereOf(one, "panel")).toHaveAttribute("aria-pressed", "true");
  await expect(whereOf(one, "pages")).toHaveAttribute("aria-pressed", "false");
  await expect(whereOf(one, "panel")).toBeFocused();
  // Each is one step.
  await undoButton(page).click();
  await expectBehind(page, { panel: null, page: OWN_FIRE.uri });
  await expect(whereOf(one, "pages")).toHaveAttribute("aria-pressed", "true");
  expect(await savedTemplate(page)).toMatchObject({ background: { kind: "new", id: 1 }, panelBackground: null });
  await whereOf(one, "panel").click();
  expect(await savedTemplate(page), "it is a file by now").toMatchObject({ background: null, panelBackground: { kind: "file", path: "images/fire.svg" } });
});

// Every way the three can be: what is behind the whole panel is always seen, and over it, in the page, its own or that of all.
for (const panelHas of [undefined, "mist"] as const) {
  for (const pagesHave of [undefined, "stone"] as const) {
    for (const own of [undefined, "own"] as const) {
      const has = [panelHas && "the panel", pagesHave && "its pages", own && "two of them"].filter(Boolean).join(", ");
      test(`what is seen with a background behind ${has || "nothing"}`, async ({ page }) => {
        await openPages(page, backedBy({ panel: panelHas, pages: pagesHave, ...(own && { combat: "glow", marks: "cave" }) }));
        for (const [name, its] of [
          ["Menus", undefined],
          ["Combat", own && "glow"],
          ["Raid › Marks", own && "cave"],
        ] as const) {
          await tab(page, name).click();
          await expectBehind(page, { panel: uriOf(panelHas), page: uriOf(its ?? pagesHave) }, name);
        }
        await wholeTemplate(page).click();
        const both = panelHas !== undefined && pagesHave !== undefined;
        await expect(backgrounds(page)).toHaveCount(both ? 2 : 1);
        await expect(pagesPane(page).getByRole("button", { name: WHERE.pages, exact: true }), "with the two neither moves").toHaveCount(both ? 0 : 1);
      });
    }
  }
}

test("a_page_goes_back_to_the_one_of_the_template", async ({ page }) => {
  const options = backedBy({ panel: "mist", pages: "stone" }, { picks: [OWN_FIRE, WATER] });
  await openPages(page, options);
  await branch(page, "Combat").click();
  const one = backgrounds(page);
  await expect(one).toHaveCount(1);
  await expect(one, "it has that of the template").toContainText(/template/i);
  await expect(pagesPane(page).getByRole("button", { name: WHERE.panel }), "where it goes is of the template").toHaveCount(0);
  await pickOf(one).click();
  await expect.poll(() => argsOf(page, "pick_picture")).toEqual([{ use: "background" }]);
  await expect(one).toContainText("fire.svg");
  await expectBehind(page, { panel: uriOf("mist"), page: OWN_FIRE.uri });
  // Only of that page.
  await tab(page, "Menus").click();
  await expectBehind(page, { panel: uriOf("mist"), page: uriOf("stone") });
  await expect(one).not.toContainText("fire.svg");
  await branch(page, "Marks").click();
  await pickOf(one).click();
  await expectBehind(page, { panel: uriOf("mist"), page: WATER.uri }, "one of a folder");
  const pages = (await savedTemplate(page)).pages;
  expect(pages.map(({ background }) => background)).toEqual([null, { kind: "new", id: 1 }, { kind: "new", id: 2 }]);

  await branch(page, "Combat").click();
  await removeOf(one).click();
  await expectBehind(page, { panel: uriOf("mist"), page: uriOf("stone") }, "back to that of the template");
  await expect(one).toContainText(/template/i);
  await expect(pickOf(one)).toBeFocused();
  await undoButton(page).click();
  await expectBehind(page, { panel: uriOf("mist"), page: OWN_FIRE.uri });
  await redoButton(page).click();
  expect((await savedTemplate(page)).pages.map(({ background }) => background)).toEqual([null, null, { kind: "file", path: "images/water.svg" }]);
});

test("with_both_each_one_changes_alone", async ({ page }) => {
  const options = backedBy({ panel: "mist", pages: "stone", combat: "glow" }, { picks: [OWN_FIRE, WATER] });
  await openWhole(page, options);
  await expect(backgrounds(page)).toHaveCount(2);
  await expect(backgroundAt(page, "panel")).toContainText("mist.svg");
  await expect(backgroundAt(page, "pages")).toContainText("stone.svg");
  for (const where of ["panel", "pages"] as const) await expect(whereOf(pagesPane(page), where)).toHaveCount(0);

  await pickOf(backgroundAt(page, "pages")).click();
  await expect(backgroundAt(page, "pages")).toContainText("fire.svg");
  await expect(backgroundAt(page, "panel")).toContainText("mist.svg");
  await expectBehind(page, { panel: uriOf("mist"), page: OWN_FIRE.uri });
  await pickOf(backgroundAt(page, "panel")).click();
  await expectBehind(page, { panel: WATER.uri, page: OWN_FIRE.uri });
  await expect(backgroundAt(page, "pages")).toContainText("fire.svg");
  await undoButton(page).click();
  await expectBehind(page, { panel: uriOf("mist"), page: OWN_FIRE.uri });

  // With one of them gone, the other one can be moved to its place, and it can come back.
  await removeOf(backgroundAt(page, "panel")).click();
  await expect(backgrounds(page)).toHaveCount(1);
  await expect(backgrounds(page)).toContainText("fire.svg");
  await expectBehind(page, { panel: null, page: OWN_FIRE.uri });
  const isInPane = () => pagesPane(page).evaluate((pane) => pane.contains(document.activeElement));
  await expect.poll(isInPane, "the focus stays in the pages").toBe(true);
  await expect(whereOf(backgrounds(page), "pages")).toHaveAttribute("aria-pressed", "true");
  await whereOf(backgrounds(page), "panel").click();
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null });
  const sent = await savedTemplate(page);
  expect(sent).toEqual({ ...options.editor.template, panelBackground: { kind: "new", id: 1 }, background: null });
  while (await undoButton(page).isEnabled()) await undoButton(page).click();
  await expect(backgrounds(page)).toHaveCount(2);
  await expectBehind(page, { panel: uriOf("mist"), page: uriOf("stone") });
  expect(await savedTemplate(page)).toEqual(options.editor.template);
});

test("it_says_it_was_made_smaller: a background", async ({ page }) => {
  const large = { ...LARGE, width: 2048, height: 1365 };
  await openWhole(page, inFolder(large, OWN_FIRE, large));
  const told = pagesPane(page).getByRole("status").filter({ hasText: "3000 × 2000" });
  await pickOf(backgrounds(page)).click();
  await expect(told).toContainText("2048 × 1365");
  await undoButton(page).click();
  await expect(told, "it goes with the picture").toHaveCount(0);
  await pickOf(backgrounds(page)).click();
  await expect(backgrounds(page)).toContainText("fire.svg");
  await expect(pagesPane(page), "one that fits says nothing").not.toContainText("8 × 8");
  // Of a page too, and only of that one.
  await branch(page, "Combat").click();
  await pickOf(backgrounds(page)).click();
  await expect(told).toContainText("2048 × 1365");
  await branch(page, "Menus").click();
  await expect(told).toHaveCount(0);
});

test("why a picture is not put behind the panel is said, and what there was stays", async ({ page }) => {
  const heavy = { message: "`mist.gif` takes 5 MB, and the most for a background is 4 MB. What moves and SVGs are not made smaller.", original: null };
  const other = { message: "`photo.heic` is in no format Plinth can use: PNG, JPG, WebP, GIF or SVG.", original: null };
  await openWhole(page, backedBy({ panel: "mist" }, { picks: [{ refuse: heavy }, { refuse: other }, OWN_FIRE] }));
  await pickOf(backgrounds(page)).click();
  await expect(paneAlert(page)).toHaveText(asRead(heavy.message));
  await expectBehind(page, { panel: uriOf("mist"), page: null });
  await expect(undoButton(page)).toBeDisabled();
  // It is of the template, and not of the page that is chosen then.
  await branch(page, "Combat").click();
  await expect(paneAlert(page)).toHaveCount(0);
  await pickOf(backgrounds(page)).click();
  await expect(paneAlert(page)).toHaveText(asRead(other.message));
  await pickOf(backgrounds(page)).click();
  await expect(backgrounds(page)).toContainText("fire.svg");
  await expect(paneAlert(page), "it goes once one is put").toHaveCount(0);
});

test("one that makes the template too large cannot be saved, and it is said", async ({ page }) => {
  const problem = {
    ...{ reason: "template", message: "The images of the template are more than 64 files or 16 MB.", original: null },
    ...{ button: null, face: null, gesture: null, step: null, place: null, folder: null },
  };
  await openWhole(page, { ...inFolder(OWN_FIRE), editor: { picks: [OWN_FIRE], problem } });
  await pickOf(backgrounds(page)).click();
  await expect(alert(page)).toContainText("16 MB");
  await expect(save(page)).toBeDisabled();
  await undoButton(page).click();
  await expect(alert(page)).toHaveCount(0);
});

test("cancelling_the_folder_keeps_the_background", async ({ page }) => {
  await openWhole(page, alone());
  await pickOf(backgrounds(page)).click();
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null });
  for (const cancel of [() => folderAnswer(page, "Cancel").click(), () => page.keyboard.press("Escape")]) {
    await save(page).click();
    await expect(folderQuestion(page)).toBeVisible();
    await cancel();
    await expect(folderQuestion(page)).toHaveCount(0);
    await expect(foot(page), "it is no failure").toHaveText("There are unsaved changes.");
    await expectBehind(page, { panel: OWN_FIRE.uri, page: null });
    await expect(save(page)).toBeEnabled();
  }
  expect(await foldersSent(page), "it was never accepted").toEqual([null, null]);
  await save(page).click();
  await folderAnswer(page, "Save").click();
  await expect(foot(page)).toContainText("Saved");
  expect(await foldersSent(page)).toEqual([null, null, null, "editor"]);
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null });
  await expect(backgrounds(page)).toContainText("fire.svg");
  // One less, or behind the pages, asks nothing.
  await whereOf(backgrounds(page), "pages").click();
  await save(page).click();
  await expect.poll(async () => (await foldersSent(page)).length).toBe(5);
  await expect(folderQuestion(page)).toHaveCount(0);
});

test("a picture that is read while another page is chosen is put behind none of them", async ({ page }) => {
  await openPages(page, inFolder(OWN_FIRE, WATER));
  await branch(page, "Combat").click();
  await holdAnswers(page, "pick_picture");
  await pickOf(backgrounds(page)).click();
  await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(1);
  await branch(page, "Menus").click();
  await letAnswerGo(page, "pick_picture", 0);
  await isPainted(page);
  await expectBehind(page, { panel: null, page: null });
  await expect(undoButton(page)).toBeDisabled();
  await expect(notPut(page)).toContainText("fire.svg");
  // What is changed of the same page meanwhile stays.
  await branch(page, "Combat").click();
  await pickOf(backgrounds(page)).click();
  await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(2);
  await pageNameField(page).fill("Fights");
  await letAnswerGo(page, "pick_picture", 1);
  await expectBehind(page, { panel: null, page: WATER.uri });
  await expect(pageNameField(page)).toHaveValue("Fights");
});

// Which one it is for is what was pressed, whatever row is there once it is read.
for (const { picked, removed } of [
  { picked: "panel", removed: "panel" },
  { picked: "panel", removed: "pages" },
  { picked: "pages", removed: "pages" },
  { picked: "pages", removed: "panel" },
] as const) {
  const isGone = picked === removed;
  test(`a picture read for ${WHERE[picked]} goes ${isGone ? "nowhere" : "there"}, with the one of ${WHERE[removed]} taken away meanwhile`, async ({ page }) => {
    const had = { panel: "mist", pages: "stone" } as const;
    await openWhole(page, backedBy(had, { picks: [OWN_FIRE] }));
    await holdAnswers(page, "pick_picture");
    await pickOf(backgroundAt(page, picked)).click();
    await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(1);
    await removeOf(backgroundAt(page, removed)).click();
    const left = { panel: uriOf(had.panel), page: uriOf(had.pages) };
    const key = (where: "panel" | "pages") => (where === "panel" ? "panel" : "page");
    await expectBehind(page, { ...left, [key(removed)]: null });

    await letAnswerGo(page, "pick_picture", 0);

    if (isGone) {
      await expect(notPut(page)).toContainText("fire.svg");
      await expectBehind(page, { ...left, [key(removed)]: null });
      await undoButton(page).click();
      await expectBehind(page, left);
      await expect(notPut(page), "it goes with the next change").toHaveCount(0);
      return;
    }
    await expectBehind(page, { ...left, [key(removed)]: null, [key(picked)]: OWN_FIRE.uri });
    // Each is a step of its own.
    await undoButton(page).click();
    await expectBehind(page, { ...left, [key(removed)]: null });
    await undoButton(page).click();
    await expectBehind(page, left);
    await expect(undoButton(page)).toBeDisabled();
  });
}

// With that one gone, the other one can be moved to where it was: it is still another one.
for (const picked of ["panel", "pages"] as const) {
  const other = picked === "panel" ? "pages" : "panel";
  test(`a picture read for the one of ${WHERE[picked]}, taken away, does not go over the other one, moved there meanwhile`, async ({ page }) => {
    await openWhole(page, backedBy({ [picked]: "mist", [other]: "stone" }, { picks: [OWN_FIRE, WATER] }));
    await holdAnswers(page, "pick_picture");
    await pickOf(backgroundAt(page, picked)).click();
    await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(1);
    await removeOf(backgroundAt(page, picked)).click();
    await whereOf(backgrounds(page), picked).click();
    const moved = { panel: null, page: null, [picked === "panel" ? "panel" : "page"]: uriOf("stone") };
    await expectBehind(page, moved);
    await letAnswerGo(page, "pick_picture", 0);
    await expect(notPut(page)).toContainText("fire.svg");
    await expectBehind(page, moved);

    // Back meanwhile, it is the one that was pressed again.
    await undoButton(page).click();
    await undoButton(page).click();
    await pickOf(backgroundAt(page, picked)).click();
    await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(2);
    await removeOf(backgroundAt(page, picked)).click();
    await undoButton(page).click();
    await letAnswerGo(page, "pick_picture", 1);
    await expectBehind(page, { panel: uriOf("stone"), page: uriOf("stone"), [picked === "panel" ? "panel" : "page"]: WATER.uri });
    await expect(notPut(page)).toHaveCount(0);
  });
}

// It takes the place of the one that was pressed, wherever that is by then: there are not two.
for (const from of ["panel", "pages"] as const) {
  const to = from === "panel" ? "pages" : "panel";
  const at = (where: "panel" | "pages", uri: string | null) => ({ panel: null, page: null, [where === "panel" ? "panel" : "page"]: uri });
  test(`a picture read for the one of ${WHERE[from]} takes its place, moved meanwhile`, async ({ page }) => {
    const refuse = { message: "`photo.heic` is not in a format Plinth can use.", original: null };
    await openWhole(page, backedBy({ [from]: "mist" }, { picks: [OWN_FIRE, WATER, { refuse }, null] }));
    const one = backgrounds(page);
    await holdAnswers(page, "pick_picture");
    const answered = async (n: number) => {
      await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(n + 1);
      return () => letAnswerGo(page, "pick_picture", n);
    };
    await pickOf(one).click();
    const first = await answered(0);
    await whereOf(one, to).click();
    await first();
    await expectBehind(page, at(to, OWN_FIRE.uri));
    await expect(one).toHaveCount(1);
    await expect(notPut(page)).toHaveCount(0);

    // Moved and moved back, or saved meanwhile, it is the same one.
    await pickOf(one).click();
    const second = await answered(1);
    await whereOf(one, from).click();
    await undoButton(page).click();
    await save(page).click();
    await expect(foot(page)).toHaveText("Saved. The panel has it now.");
    await second();
    await expectBehind(page, at(to, WATER.uri));

    // Why it is not put is said by the row it was asked in.
    await pickOf(one).click();
    const third = await answered(2);
    await whereOf(one, from).click();
    await third();
    await expect(pagesPane(page).getByRole("alert")).toHaveText(asRead(refuse.message));
    await expect(notPut(page)).toHaveCount(0);
    await expectBehind(page, at(from, WATER.uri));
  });
}

test("the first background goes where it is said to by the time it is read", async ({ page }) => {
  await openWhole(page, backedBy({}, { picks: [OWN_FIRE] }));
  await holdAnswers(page, "pick_picture");
  await pickOf(backgrounds(page)).click();
  await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(1);
  await whereOf(backgrounds(page), "pages").click();
  await letAnswerGo(page, "pick_picture", 0);
  await expectBehind(page, { panel: null, page: OWN_FIRE.uri });
});

// Between its row and what comes after: said farther down, it would be of another one.
for (const place of ["panel", "pages", "a page"] as const) {
  for (const [what, picks, role] of [
    ["was made smaller", { ...OWN_FIRE, was: [3000, 2000] }, "status"],
    ["weighs less", { ...OWN_FIRE, weighed: [6 * 1024 * 1024, 3 * 1024 * 1024] }, "status"],
    ["is not put", { refuse: { message: "`photo.heic` is not in a format Plinth can use.", original: null } }, "alert"],
  ] as [string, NonNullable<FakeEditor["picks"]>[number], "status" | "alert"][]) {
    test(`that a background ${what} is said under its row: ${place}`, async ({ page }) => {
      const options = backedBy({ panel: "mist", pages: "stone" }, { picks: [picks] });
      if (place === "a page") {
        await openPages(page, options);
        await branch(page, "Combat").click();
      } else await openWhole(page, options);
      const row = place === "a page" ? backgrounds(page) : backgroundAt(page, place);
      await pickOf(row).click();
      const said = pagesPane(page).getByRole(role);
      await expect(said).toBeVisible();
      const box = async (one: Locator) => (await one.boundingBox())!;
      const [its, { y, height }] = [await box(row), await box(said)];
      expect(y).toBeGreaterThanOrEqual(its.y + its.height);
      expect(y - its.y - its.height, "right under it").toBeLessThan(12);
      const next = place === "panel" ? backgroundAt(page, "pages") : place === "a page" ? page.locator(".page-card__delete") : null;
      if (next !== null) expect((await box(next)).y).toBeGreaterThanOrEqual(y + height);
    });
  }
}

test("the changes cannot be let go while they are saved", async ({ page }) => {
  await openButtons(page, alone());
  await putImage(page, "Raid");
  await save(page).click();
  await holdAnswers(page, "save_edit");
  await folderAnswer(page, "Save").click();
  await expect.poll(() => heldAnswers(page, "save_edit")).toBe(1);
  await emitCloseAsked(page, { kind: "template", key: "editor.yaml" });
  // The other question is still there: once it is answered there is this one, or neither.
  await letAnswerGo(page, "save_edit", 0);
  await expect.poll(() => argsOf(page, "close_settings")).toEqual([{ then: { kind: "template", key: "editor/" } }]);

  await onPanel(page, "Map").click();
  await nameField(page, "Map").fill("Atlas");
  await save(page).click();
  await expect.poll(() => heldAnswers(page, "save_edit")).toBe(2);
  await emitCloseAsked(page, { kind: "close" });
  await expect(question(page)).toBeVisible();
  await expect(answer(page, "Discard")).toBeDisabled();
  await expect(answer(page, "Save")).toBeDisabled();
  await expect(answer(page, "Stay here")).toBeFocused();
  await letAnswerGo(page, "save_edit", 1);
  await expect.poll(async () => (await argsOf(page, "close_settings")).length).toBe(2);
});

// The panel changes its template with the application in use, and with it what is open here: the pages and the buttons
// of the other one can be called the same.
for (const { where, reach, pick } of [
  { where: "the whole panel", reach: (page: Page) => wholeTemplate(page).click(), pick: (page: Page) => pickOf(backgrounds(page)).click() },
  { where: "a page", reach: (page: Page) => branch(page, "Menus").click(), pick: (page: Page) => pickOf(backgrounds(page)).click() },
  { where: "a button", reach: null, pick: (page: Page) => page.locator(".look-panel__image button").first().click() },
  {
    where: "the icon of a button",
    reach: null,
    pick: async (page: Page) => {
      await page.locator(".look-panel__icon button").first().click();
      await ownIcon(page).click();
    },
  },
]) {
  test(`a picture read for ${where} is put in no other template`, async ({ page }) => {
    await openButtons(page, alone());
    if (reach === null) await openLook(page, "Map");
    else {
      await pagesButton(page).click();
      await reach(page);
    }
    await holdAnswers(page, "pick_picture");
    await pick(page);
    await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(1);

    await emitTemplatePicked(page, "other.yaml");
    await expect(onPanel(page, "Chart")).toBeVisible();
    await letAnswerGo(page, "pick_picture", 0);
    await isPainted(page);
    await expect(notPut(page)).toContainText("fire.svg");
    // The list of icons may be there still, over the other one.
    if (await icons(page).isVisible()) await page.keyboard.press("Escape");
    await expect(icons(page)).toHaveCount(0);

    const isAsItWas = async (first: string) => {
      await expect(foot(page)).not.toHaveText("There are unsaved changes.");
      await expect(undoButton(page)).toBeDisabled();
      await expectBehind(page, { panel: null, page: null });
      await tab(page, "Combat").click();
      await expectBehind(page, { panel: null, page: null });
      await tab(page, "Menus").click();
      await expect(smallImage(page, first)).toHaveCount(0);
      expect(await smallIcon(page, first).evaluate((icon) => getComputedStyle(icon).backgroundImage + getComputedStyle(icon).maskImage)).not.toContain(OWN_FIRE.uri);
    };
    await isAsItWas("Chart");
    // Nor in the one it was for, which is as it was left.
    await emitTemplatePicked(page, "editor.yaml");
    await expect(onPanel(page, "Map")).toBeVisible();
    await isAsItWas("Map");
    // The next one goes where it is asked for.
    if (reach === null) await openLook(page, "Map");
    else {
      if ((await pagesPane(page).count()) === 0) await pagesButton(page).click();
      await reach(page);
    }
    await pick(page);
    await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(2);
    await letAnswerGo(page, "pick_picture", 1);
    await expect(undoButton(page)).toBeEnabled();
  });
}

test("the sidebar has room for as many buttons as its theme lets", async ({ page }) => {
  await openTheme(page, {
    editor: { template: { ...THEMED.opened }, ownValues: THEMED.own, limits: { maxSidebar: 1 }, roomWithoutOwn: { maxSidebar: 4 } },
  });
  const gaps = page.locator(".editor-panel__sidebar .editor-panel__gap");
  await expect(gaps).toHaveCount(0);
  await dropOwn(page).click();
  await expect(gaps).toHaveCount(1);
  await undoButton(page).click();
  await expect(gaps).toHaveCount(0);
});

/** What is behind the whole panel, behind its pages and behind each of them. */
const behindEach = ({ panelBackground, background, pages }: EditTemplate) => [panelBackground, background, ...pages.map((page) => page.background)];

test("a page and a folder that come back have what was behind them", async ({ page }) => {
  const options = backedBy({ pages: "stone", combat: "glow", marks: "cave" });
  await openPages(page, options);
  await branch(page, "Combat").click();
  await deletePage(page).click();
  await sayYes(page);
  await expect(branch(page, "Combat")).toHaveCount(0);
  await expectBehind(page, { panel: null, page: uriOf("stone") });
  await savedTemplate(page);
  await undoButton(page).click();
  await tab(page, "Combat").click();
  await expectBehind(page, { panel: null, page: uriOf("glow") });
  expect(behindEach(await savedTemplate(page))).toEqual(behindEach(options.editor.template!));

  await branch(page, "Raid").click();
  await deleteFolder(page).click();
  await sayYesToFolder(page);
  await expect(branch(page, "Raid")).toHaveCount(0);
  await savedTemplate(page);
  await undoButton(page).click();
  await tab(page, "Raid › Marks").click();
  await expectBehind(page, { panel: null, page: uriOf("cave") });
  expect(behindEach(await savedTemplate(page))).toEqual(behindEach(options.editor.template!));
});

test("the same picture goes behind the panel and on a button", async ({ page }) => {
  await openWhole(page, inFolder(OWN_FIRE, OWN_FIRE));
  await pickOf(backgrounds(page)).click();
  await expect(backgrounds(page)).toContainText("fire.svg");
  await putImage(page, "Raid");
  expect((await argsOf(page, "pick_picture")) as { use: string }[]).toEqual([{ use: "background" }, { use: "image" }]);
  await expect(smallImage(page, "Raid")).toHaveAttribute("src", OWN_FIRE.uri);
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null });
  await savedTemplate(page);
  // Taken away from one of them, it is still in the other.
  await removeImage(page, "Raid").click();
  await expect(smallImage(page, "Raid")).toHaveCount(0);
  await expectBehind(page, { panel: OWN_FIRE.uri, page: null });
});

/** The colour that is drawn in the middle of `box` of the window. */
async function colourAt(page: Page, { x, y }: Point): Promise<string> {
  const shot = await page.screenshot({ clip: { x: Math.round(x), y: Math.round(y), width: 1, height: 1 } });
  return page.evaluate(async (png) => {
    const image = new Image();
    image.src = `data:image/png;base64,${png}`;
    await image.decode();
    const context = Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d")!;
    context.drawImage(image, 0, 0);
    return `#${[...context.getImageData(0, 0, 1, 1).data].slice(0, 3).map((one) => one.toString(16).padStart(2, "0")).join("")}`;
  }, shot.toString("base64"));
}

test("the buttons are over what is behind them, and the sidebar is over that of the panel", async ({ page }) => {
  await openPages(page, backedBy({ panel: "mist", pages: "stone" }));
  await expectBehind(page, { panel: uriOf("mist"), page: uriOf("stone") });
  await isPainted(page);
  const all = (await panel(page).boundingBox())!;
  const inPage = (await panel(page).locator(".editor-panel__page").boundingBox())!;
  const sidebar = (await panel(page).locator(".editor-panel__sidebar").boundingBox())!;
  // Beside a button of the page that is not chosen, at the edge of the panel, and before its sidebar.
  const [map, build] = [(await onPanel(page, "Map").boundingBox())!, (await onPanel(page, "Build").boundingBox())!];
  const y = inPage.y + inPage.height / 4;
  await expect.poll(() => colourAt(page, { x: build.x + build.width + 2, y })).toBe(BEHIND.stone.colour);
  expect(await colourAt(page, { x: all.x + all.width / 2, y: all.y + 2 })).toBe(BEHIND.mist.colour);
  expect(await colourAt(page, { x: sidebar.x - 2, y })).toBe(BEHIND.mist.colour);
  // A key is as opaque as its colour is.
  expect(await colourAt(page, { x: map.x + 6, y: map.y + map.height - 6 })).toBe(colourIn(defaultTheme.vars, REST).toLowerCase());
});

test("what reads badly of a button over a background says that the picture is not measured", async ({ page }) => {
  const bad = { badly: [{ id: "map", failures: [BAD.name] }, { id: "attack", failures: [BAD.name] }] };
  await openPages(page, backedBy({ combat: "glow" }, { ...bad, picks: [OWN_FIRE] }));
  const said = anyCard(page).locator(".look-warnings");
  await openLookOf(page, "map");
  await expect.poll(async () => (await said.innerText()).match(AS_BAD)?.length ?? 0).toBe(1);
  await expect(said, "there is nothing behind it").not.toContainText(/background/i);
  await tab(page, "Combat").click();
  await openLookOf(page, "attack");
  // What is measured is still said: against the colours of the template.
  await expect.poll(async () => (await said.innerText()).match(AS_BAD)?.length ?? 0).toBe(1);
  await expect(said).toContainText(/background/i);
  // At once with one of the template, and not once it is gone.
  await pagesButton(page).click();
  await wholeTemplate(page).click();
  await pickOf(backgrounds(page)).click();
  await tab(page, "Menus").click();
  await openLookOf(page, "map");
  await expect(said).toContainText(/background/i);
  await undoButton(page).click();
  // What was in sight by then is so again.
  await tab(page, "Menus").click();
  await openLookOf(page, "map");
  await expect(said).not.toContainText(/background/i);
  await expect.poll(async () => (await said.innerText()).match(AS_BAD)?.length ?? 0).toBe(1);
});

test("everything_with_the_keyboard: what is behind the panel", async ({ page }) => {
  test.setTimeout(60_000);
  await openWhole(page, inFolder(OWN_FIRE, WATER));
  const one = backgrounds(page);
  await wholeTemplate(page).focus();
  await enterOn(page, pickOf(one), "Choose an image…");
  await expect(one).toContainText("fire.svg");
  await expectFocus(page, "choosing one");
  await expect(pickOf(one)).toBeFocused();
  await tabTo(page, whereOf(one, "pages"), WHERE.pages);
  await page.keyboard.press("Space");
  await expectBehind(page, { panel: null, page: OWN_FIRE.uri });
  await expect(whereOf(one, "pages")).toBeFocused();
  await enterOn(page, removeOf(one), "Remove");
  await expectBehind(page, { panel: null, page: null });
  await expect(pickOf(one)).toBeFocused();
  await page.keyboard.press("Control+KeyZ");
  await expectBehind(page, { panel: null, page: OWN_FIRE.uri });
  await expectFocus(page, "Ctrl+Z");

  // Of a page, from the tree.
  await tabTo(page, pageTree(page).locator('[tabindex="0"]'), "the tree");
  await page.keyboard.press("Home");
  await expect(wholeTemplate(page)).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(one).toContainText(/template/i);
  await enterOn(page, pickOf(one), "the one of the page");
  await expectBehind(page, { panel: null, page: WATER.uri });
  await enterOn(page, removeOf(one), "back to that of the template");
  await expectBehind(page, { panel: null, page: OWN_FIRE.uri });
  const isInPane = () => pagesPane(page).evaluate((pane) => pane.contains(document.activeElement));
  await expect.poll(isInPane, "the focus stays in the pages").toBe(true);
});

test("the backgrounds of a template that is only to be read are seen, and not changed", async ({ page }) => {
  await openWhole(page, backedBy({ panel: "mist", pages: "stone", combat: "glow" }, { readOnly: true }));
  await expect(backgrounds(page)).toHaveCount(2);
  await expectBehind(page, { panel: uriOf("mist"), page: uriOf("stone") });
  for (const one of await backgrounds(page).getByRole("button").all()) await expect(one).toBeDisabled();
  await branch(page, "Combat").click();
  await expect(backgrounds(page)).toContainText("glow.svg");
  await expectBehind(page, { panel: uriOf("mist"), page: uriOf("glow") });
  for (const one of await backgrounds(page).getByRole("button").all()) await expect(one).toBeDisabled();
});

// --- The pages, the folders, the theme and the backgrounds in every language ---

/** What there is to look at in the pages, from the first of them on, and what only they say. */
const PAGE_LOOKS: Look[] = [
  ...LOOKS.slice(LOOKS.findIndex(({ name }) => name === "the pages and the folders, with a page chosen")),
  {
    name: "no button chosen, once the pages are closed",
    options: () => MANY_PAGES,
    reach: async (page) => {
      await reachPages(page);
      await page.locator(".pages-pane .settings-window__buttons button").first().click();
      await page.locator(".editor__pages").click();
      await expect(page.locator(".pages-pane")).toHaveCount(0);
      await expect(page.locator(".editor__main")).toHaveText(/\S/);
    },
  },
  ...["template", "page"].map((at) => ({
    name: `a background of the ${at} that only weighed too much, with something wrong at the foot and another template on the panel`,
    options: (tag: UiLanguage): FakeOptions => {
      const { template } = MANY_ON_ARTE.editor;
      const its = { kind: "file" as const, path: `images/${LONG_FILE}.png` };
      const problem = { ...BAD_KEY, reason: "template", message: rustSays[tag].tooSlow, button: "b1_0" };
      return {
        ...TWO,
        editor: {
          template: template && { ...template, background: its, panelBackground: its },
          images: { [its.path]: { uri: WATER.uri, mask: false } },
          problem,
          picks: [{ ...LIGHTER, name: `${LONG_FILE}.jpg`, weighed: [31.9 * 1024 * 1024, 3.9 * 1024 * 1024] as [number, number] }],
        },
      };
    },
    reach: async (page: Page) => {
      await reachPages(page);
      await treeAt(page, 0).click();
      await page.locator(".page-card input").fill("Wwwwwwwwwwwwwwwwwwwwwwww");
      await emitTemplatePicked(page, "other.yaml");
      await expect(page.locator(".editor__foot [role=alert]")).toBeVisible();
      if (at === "template") await expectThemeInSight(page);
      await page.locator(".page-card button", { hasText: /…$/ }).first().click();
      const said = page.locator(".pages-pane [role=status]").filter({ hasText: /31[.,]9\D+3[.,]9/ });
      await expect(said).toBeInViewport({ ratio: 1 });
      for (const one of await page.locator(".pages-pane .page-card button").all()) await expect(one).toBeInViewport({ ratio: 1 });
    },
  })),
  {
    name: "a new folder whose choice and applications could not be kept",
    options: () => alone({ unchosen: NO_PREFS, still: { applications: ["Enshrouded", "V Rising", "Discord"], reason: NO_APPLICATIONS } }),
    reach: async (page) => {
      await reachLook(page);
      await choosePicture(page);
      await page.locator(".editor__save").click();
      await page.locator(".folder-dialog[open] .editor__save").click();
      await expect(page.locator(".editor__foot [role=alert]")).toContainText("no space left");
    },
  },
  {
    name: "a picture that was not put, with something wrong at the foot and another template on the panel",
    options: (tag) => ({
      ...TWO,
      editor: { ...MANY_PAGES.editor, problem: { ...BAD_KEY, reason: "template", message: rustSays[tag].tooSlow, button: "b1_0" }, picks: [{ ...OWN_FIRE, name: `${LONG_FILE}.svg` }] },
    }),
    reach: async (page) => {
      await reachPages(page);
      await treeAt(page, 0).click();
      await page.locator(".page-card input").fill("Wwwwwwwwwwwwwwwwwwwwwwww");
      await emitTemplatePicked(page, "other.yaml");
      await holdAnswers(page, "pick_picture");
      await page.locator(".page-card button", { hasText: /…$/ }).first().click();
      await expect.poll(() => heldAnswers(page, "pick_picture")).toBe(1);
      await treeAt(page, 1).click();
      await letAnswerGo(page, "pick_picture", 0);
      await expect(notPut(page)).toBeInViewport({ ratio: 1 });
      await expect(page.locator(".editor__status")).toBeInViewport({ ratio: 1 });
    },
  },
  {
    name: "a picture of a button that only weighed too much, with everything a card can say",
    options: (tag) => picking(wholly(tag, { faces: EIGHT_LIMITS }, {}, [BAD.border]), { ...LIGHTER, weighed: [31.9 * 1024 * 1024, 0.9 * 1024 * 1024] }),
    reach: async (page) => {
      await reachColours(page);
      await choosePicture(page);
      await expect(page.locator(".editor-card [role=status]").filter({ hasText: /31[.,]9\D+0[.,]9/ })).toBeInViewport({ ratio: 1 });
      await expectBad(page, 1);
    },
  },
];

for (const tag of TEN_LANGUAGES.map((one) => one.tag as UiLanguage)) {
  test(`nothing_is_cut_in_the_pages in ${tag}`, async ({ context }) => {
    test.setTimeout(300_000);
    for (const { name, options, reach } of PAGE_LOOKS) {
      await test.step(name, async () => {
        const page = await context.newPage();
        page.setDefaultTimeout(5_000);
        await widenLetters(page, tag);
        await giveWindow(page);
        await openButtonsIn(page, tag, options(tag));
        await reach(page).catch((why: Error) => expect.soft(why.message.split("\n")[0], `${tag}: ${name}`).toBeNull());
        await expectFits(page, `${tag}: Buttons, ${name}`);
        await page.close();
      });
    }
  });
}

// --- The lock and the mouse button ---

/** What is said of them. The words were agreed: they are those of the texts. */
const ALWAYS_DOES = "On or off, this button does the same: its keys cannot be changed here.";
const NOT_PRESSED = "While it is on, its background does not change when it is touched.";
const SAME_WHEN_ON = "On looks the same as off, so nobody will see when it is on. Change its image or its icon.";
const REST_AS_OFF = "The rest looks as in “Off”.";
const LOSES_ON = "Its look when on is gone. You can undo it.";
const inCard = (page: Page, text: string): Locator => anyCard(page).getByText(text, { exact: true });
const TURNS_MOUSE: EditAction = { kind: "app", action: "app.toggle_mouse_guard" };
/** `lock` in the sidebar, as the template has it, and `build` on a page as a mouse button, with `its` in both. */
const turning = (its: Partial<EditButton> = {}): FakeOptions => withButtons({ lock: its, build: { tap: TURNS_MOUSE, ...its } });
/** The colour the theme gives to what is on, for what `token` is at rest. */
const onIn = (token: string): string => colourIn(defaultTheme.vars, token.replace(/\.rest$/, ".toggled"));
const pressedIn = (page: Page): Locator => partOf(page, "Colours").getByRole("button", { name: "Touched" });

/** Checks that what has the focus is there to be seen and used, and in the card. */
async function expectFocusInCard(page: Page, after: string): Promise<void> {
  await expect
    .poll(
      () =>
        page.evaluate(() => {
          const one = document.activeElement;
          return one !== null && one.closest(".editor-card") !== null && one.checkVisibility() && !one.matches(":disabled");
        }),
      { message: `after ${after}` },
    )
    .toBe(true);
}

test("the_lock_has_off_and_on", async ({ page }) => {
  await openButtons(page, turning());
  for (const id of ["lock", "build"]) {
    await small(page, id).click();
    await expect(states(page), id).toHaveText([/^off$/i, /^on$/i]);
    await expect(stateCalled(page, "Off")).toHaveAttribute("aria-pressed", "true");
    await chooseState(page, "On");
    await expect(nameInCard(page), "it has none of its own").toHaveValue("");
    await expect(nameInCard(page)).toHaveAttribute("placeholder", id === "lock" ? "Lock" : "Build");
    await partCalled(page, /^Look/).click();
    await expect(partOf(page, "Icon"), "what it has not is of the button").toContainText(id === "lock" ? "lucide:lock" : "lucide:hammer");
    await expect(dotted(page)).toHaveCount(0);
    await expect(inCard(page, REST_AS_OFF), "it is as the theme says until it has something").toHaveCount(0);
    await expect(stateCalled(page, "On"), "it stays from a tab to another").toHaveAttribute("aria-pressed", "true");
  }
  await expect(undoButton(page), "looking at it changes nothing").toBeDisabled();
  await expect(save(page)).toBeDisabled();
  await small(page, "map").click();
  await expect(states(page), "one that does something else has none").toHaveCount(0);
});

for (const [what, faces, names] of [
  ["on", [face("on")], ["off", "on"]],
  ["only off", [face("off")], ["off", "on"]],
  ["both", [face("on"), face("off")], ["in both", "off", "on"]],
  ["on twice", [face("on"), face("on")], ["off", "on", "on \\(2\\)"]],
] as [string, EditButton["faces"], string[]][]) {
  test(`the states of a lock that writes ${what}`, async ({ page }) => {
    await openButtons(page, turning({ shows: true, faces }));
    for (const id of ["lock", "build"]) {
      await small(page, id).click();
      await expect(states(page)).toHaveText(names.map((name) => new RegExp(`^${name}$`, "i")));
      await expect(states(page).first()).toHaveAttribute("aria-pressed", "true");
    }
  });
}

/** Each thing that can be put in on, from the card with it chosen, how it goes back, and what it is in the draft. */
const PUT_IN_ON: { what: string; put: (page: Page) => Promise<void>; back: (page: Page) => Promise<void>; its: Partial<EditButton["faces"][number]> }[] = [
  {
    what: "a picture",
    put: (page) => partOf(page, "Image").getByRole("button").first().click(),
    back: (page) => takeAway(page, "Image").click(),
    its: { look: { ...NO_LOOK, image: { kind: "new", id: 1 } } },
  },
  {
    what: "a tone",
    put: (page) => toneCalled(page, "Warning").click(),
    back: (page) => noTone(page).click(),
    its: { look: { ...NO_LOOK, tone: "warning" } },
  },
  {
    what: "a colour",
    put: async (page) => {
      await partOf(page, "Colours").locator(".colour-list__one").filter({ hasText: "Border" }).click();
      await writeIn(codeOf(page, "Border"), "#112233");
      await closeColour(page, "Border");
    },
    back: (page) => partOf(page, "Colours").getByRole("button", { name: /^Back to/ }).click(),
    its: { look: { ...NO_LOOK, style: { [BORDER]: "#112233" } } },
  },
  {
    what: "a name",
    put: (page) => nameInCard(page).fill("Locked"),
    back: (page) => anyCard(page).getByRole("button", { name: "Back to the button’s name", exact: true }).click(),
    its: { label: "Locked" },
  },
];

for (const { what, put, back, its } of PUT_IN_ON) {
  test(`${what} for on is put and taken back`, async ({ page }) => {
    await openButtons(page, { editor: { ...turning().editor, picks: [OWN_FIRE] } });
    for (const id of ["lock", "build"]) {
      if (what === "a picture" && id === "build") break; // One picture is chosen, and once is enough.
      await openLookOf(page, id);
      await chooseState(page, "On");
      await put(page);
      await expect.poll(() => faceNow(page, id, 0)).toEqual(face("on", its));
      await expect(inCard(page, REST_AS_OFF), "what the rest is, now that it has something").toBeVisible();
      await expect(save(page)).toBeEnabled();
      // The button itself is as it was.
      await chooseState(page, "Off");
      await expect(inCard(page, REST_AS_OFF)).toHaveCount(0);
      expect(await lookNow(page, id)).toEqual(find(DEFAULT_EDITOR.template, id)?.look);
      await chooseState(page, "On");
      await back(page);
      await expect(inCard(page, REST_AS_OFF)).toHaveCount(0);
      await expectFocusInCard(page, `taking ${what} back`);
      await expect(stateCalled(page, "On"), "it is still the one that is chosen").toHaveAttribute("aria-pressed", "true");
      await expect(save(page), "there is nothing to save: it is as it was").toBeDisabled();
      await undoButton(page).click();
      await expect.poll(() => faceNow(page, id, 0)).toEqual(face("on", its));
      await undoButton(page).click();
      await expect.poll(() => faceNow(page, id, 0)).toBeUndefined();
      await expect(undoButton(page)).toBeDisabled();
    }
  });
}

test("a_picture_for_on_is_put_and_taken_back", async ({ page }) => {
  await openButtons(page, { editor: { picks: [OWN_FIRE], own: true } });
  await openLookOf(page, "lock");
  await chooseState(page, "On");
  const shown = small(page, "lock").locator(".editor-panel__image");
  await partOf(page, "Image").getByRole("button").first().click();
  await expect(partOf(page, "Image")).toContainText("fire.svg");
  await expect(shown).toHaveAttribute("src", OWN_FIRE.uri);
  await chooseState(page, "Off");
  await expect(shown, "only while it is on").toHaveCount(0);
  await chooseState(page, "On");
  await save(page).click();
  if ((await folderQuestion(page).count()) > 0) await folderAnswer(page, "Save").click();
  await expect(foot(page)).toContainText("Saved");
  const sent = async () => {
    const all = (await argsOf(page, "save_edit")) as { draft: EditTemplate }[];
    return find(all.at(-1)!.draft, "lock");
  };
  const before = find(DEFAULT_EDITOR.template, "lock");
  expect(await sent()).toEqual({ ...before, shows: true, faces: [face("on", { look: { ...NO_LOOK, image: { kind: "new", id: 1 } } })] });
  // Saved, it is its file, and it is still there to be taken away: what is sent then has nothing of it.
  await expect(stateCalled(page, "On")).toHaveAttribute("aria-pressed", "true");
  await expect(shown).toHaveAttribute("src", OWN_FIRE.uri);
  await takeAway(page, "Image").click();
  await expect(shown).toHaveCount(0);
  await save(page).click();
  await expect(save(page)).toBeDisabled();
  await expect.poll(sent).toEqual(before);
});

test("on_says_why_it_has_no_keys", async ({ page }) => {
  await openButtons(page, turning());
  await onPanel(page, "Map").click();
  await copy(page, "Map", "M");
  for (const id of ["lock", "build"]) {
    await small(page, id).click();
    await partCalled(page, /^Tap/).click();
    await expect(inCard(page, ALWAYS_DOES), "while it is off it can do something else").toHaveCount(0);
    await expect(anyCard(page).getByRole("combobox", { name: "Action", exact: true })).toBeEnabled();
    await chooseState(page, "On");
    await expect(inCard(page, ALWAYS_DOES), "once").toHaveCount(1);
    await expect(inCard(page, ALWAYS_DOES)).toBeVisible();
    // There is nothing there that seems to change it: no kind, no key, no list, and nothing to paste.
    const inTab = anyCard(page).getByRole("tabpanel");
    for (const one of await inTab.locator("button, select, input").all()) {
      const isCopy = (await one.textContent()) === "Copy";
      if (!isCopy) await expect(one).toBeDisabled();
    }
    for (const name of [/^Long press/, /^Double tap/]) {
      await partCalled(page, name).click({ force: true });
      await expect(inTab).toHaveText(/\S/);
      await expect(inTab.locator("button:enabled, select:enabled, input:enabled")).toHaveCount(0);
    }
    // What it does is still said in its tab.
    await expect(partCalled(page, /^Tap/)).toContainText(id === "lock" ? /lock/i : /mouse/i);
  }
  await expect(undoButton(page)).toBeDisabled();
});

test("what is on does not change as it is touched, and it is said", async ({ page }) => {
  await openButtons(page, turning());
  for (const id of ["lock", "build"]) {
    await openLookOf(page, id);
    await expect(pressedIn(page)).toBeVisible();
    await expect(inCard(page, NOT_PRESSED)).toHaveCount(0);
    await chooseState(page, "On");
    await expect(pressedIn(page)).toHaveCount(0);
    await expect(partOf(page, "Colours").locator(".colour-list__one")).toHaveCount(7);
    await expect(inCard(page, NOT_PRESSED)).toBeVisible();
  }
  // In a state of any other it is there: it changes as it is touched.
  const other = await page.context().newPage();
  await openButtons(other, lamp());
  await openLookOf(other, "build");
  await chooseState(other, "On");
  await expect(pressedIn(other)).toBeVisible();
  await expect(inCard(other, NOT_PRESSED)).toHaveCount(0);
});

test("it_warns_that_on_will_not_be_noticed", async ({ page }) => {
  const { editor } = turning({ look: { ...NO_LOOK, image: FIRE, hideLabel: true } });
  await openButtons(page, { editor: { ...editor, images: { [FIRE.path]: { uri: FIRE_DRAWN, mask: false } }, picks: [OWN_FIRE] } });
  const told = anyCard(page).locator(".look-warnings");
  for (const id of ["lock", "build"]) {
    await openLookOf(page, id);
    await expect(told).not.toContainText(SAME_WHEN_ON);
    await chooseState(page, "On");
    await expect(told).toContainText(SAME_WHEN_ON);
    // One that is not seen does not change it, and one that is does.
    await toneCalled(page, "Warning").click();
    await expect(told, "its border is another one").not.toContainText(SAME_WHEN_ON);
    await undoButton(page).click();
    await expect(told).toContainText(SAME_WHEN_ON);
  }
  // It is only a warning: it can be saved so.
  await nameInCard(page).fill("Kept off");
  await expect(told, "its name is hidden: nobody reads another one").toContainText(SAME_WHEN_ON);
  expect(find(await savedTemplate(page), "build")?.faces).toEqual([face("on", { label: "Kept off" })]);
  await expect(foot(page)).toContainText("Saved");
  // With a picture of its own it is seen.
  await partOf(page, "Image").getByRole("button").first().click();
  await expect(partOf(page, "Image")).toContainText("fire.svg");
  await expect(told).not.toContainText(SAME_WHEN_ON);
});

test("the_small_panel_shows_on", async ({ page }) => {
  const its = { ...NO_LOOK, tone: "danger", icon: icon("lucide:hammer"), style: { [TEXT]: "#ddeeff" } };
  await openButtons(page, turning({ look: its }));
  for (const id of ["lock", "build"]) {
    const drawn = small(page, id);
    await openLookOf(page, id);
    await expectDrawn(page, drawn, "backgroundColor", colourIn(defaultTheme.tones.danger, REST));
    await chooseState(page, "On");
    await expectDrawn(page, drawn, "backgroundColor", onIn(REST), "with nothing of its own, as the theme says");
    await expectDrawn(page, drawn, "color", onIn(TEXT));
    await expectDrawn(page, drawn, "borderTopColor", colourIn(defaultTheme.tones.danger, BORDER), "the border has no other one");
    // With a name, the rest is what it is while it is off, and with a tone, that one.
    await nameInCard(page).fill("While on");
    await expectDrawn(page, drawn, "backgroundColor", colourIn(defaultTheme.tones.danger, REST));
    await expectDrawn(page, drawn, "color", "#ddeeff");
    await toneCalled(page, "Success").click();
    await expectDrawn(page, drawn, "backgroundColor", colourIn(defaultTheme.tones.success, REST));
    // Only while it is chosen.
    await small(page, "map").click();
    await expectDrawn(page, drawn, "backgroundColor", colourIn(defaultTheme.tones.danger, REST));
  }
});

test("another_action_takes_its_look_while_it_is_on_away, and says so", async ({ page }) => {
  const on = [face("on", { label: "Locked", look: { ...NO_LOOK, tone: "warning" } })];
  await openButtons(page, turning({ shows: true, faces: on }));
  const action = anyCard(page).getByRole("combobox", { name: "Action", exact: true });
  await small(page, "lock").click();
  await expect(inCard(page, LOSES_ON)).toHaveCount(0);
  // From one of the two to the other nothing goes, and nothing is said.
  await action.selectOption({ label: "Keep the mouse off" });
  await expect.poll(() => faceNow(page, "lock", 0)).toEqual(on[0]);
  await expect(states(page)).toHaveCount(2);
  await expect(inCard(page, LOSES_ON)).toHaveCount(0);
  await undoButton(page).click();

  await action.focus();
  await action.selectOption({ label: "Move the sidebar to the other side" });
  await expect(states(page)).toHaveCount(0);
  await expect(inCard(page, LOSES_ON)).toBeVisible();
  await expect(anyCard(page).getByRole("status").filter({ hasText: LOSES_ON }), "a screen reader reads it").toHaveCount(1);
  await expect(action, "and the keyboard goes on from there").toBeFocused();
  // Undone it is all there again, and it is not said any more.
  await undoButton(page).click();
  await expect(states(page)).toHaveCount(2);
  await expect(inCard(page, LOSES_ON)).toHaveCount(0);
  await expect.poll(() => faceNow(page, "lock", 0)).toEqual(on[0]);
  await redoButton(page).click();
  await expect(states(page)).toHaveCount(0);
  await small(page, "map").click();
  await expect(inCard(page, LOSES_ON), "it is not of another button").toHaveCount(0);
  const sent = find(await savedTemplate(page), "lock");
  expect(sent).toMatchObject({ tap: { kind: "app", action: "app.switch_sidebar" }, shows: false, faces: [] });

  // One that had nothing of it loses nothing.
  const other = await page.context().newPage();
  await openButtons(other);
  await small(other, "lock").click();
  await anyCard(other).getByRole("combobox", { name: "Action", exact: true }).selectOption({ label: "Quit Plinth" });
  await expect(states(other)).toHaveCount(0);
  await expect(inCard(other, LOSES_ON)).toHaveCount(0);
});

test("what is pasted over the lock takes its look while it is on away too", async ({ page }) => {
  await openButtons(page, turning({ shows: true, faces: [face("on", { label: "Locked" })] }));
  await onPanel(page, "Map").click();
  await copy(page, "Map", "M");
  await small(page, "lock").click();
  await pasteOf(page, "Lock").click();
  await expect(states(page)).toHaveCount(0);
  await expect(inCard(page, LOSES_ON)).toBeVisible();
  expect(find(await savedTemplate(page), "lock")).toMatchObject({ tap: oneKey("m"), shows: false, faces: [] });
});

// The state goes with its name, and what was asked for it is still what is asked.
test("the empty name of on goes back to the one of the button for good", async ({ page }) => {
  await openButtons(page, turning({ shows: true, faces: [face("on", { label: "" })], look: NO_LOOK }));
  for (const id of ["lock", "build"]) {
    const [name, back] = [id === "lock" ? "Lock" : "Build", anyCard(page).getByRole("button", { name: "Back to the button’s name", exact: true })];
    await small(page, id).click();
    await chooseState(page, "On");
    await expect(nameInCard(page), "it is one of its own").toHaveAttribute("placeholder", "Empty: nothing is read");
    await expect(smallName(page, id)).toHaveCount(0);
    await back.click();
    await expect(nameInCard(page)).toBeFocused();
    await expect(nameInCard(page)).toHaveAttribute("placeholder", name);
    await expect(smallName(page, id)).toHaveText(name);
    await page.keyboard.type("L");
    await page.keyboard.press("Backspace");
    await expect(nameInCard(page)).toHaveAttribute("placeholder", name);
  }
  const sent = await savedTemplate(page);
  for (const id of ["lock", "build"]) expect(find(sent, id)).toMatchObject({ shows: false, faces: [] });
});

test("the look of the lock while it is on is seen and not changed in a template that is only to be read", async ({ page }) => {
  await openButtons(page, { editor: { ...turning().editor, readOnly: true } });
  await openLookOf(page, "lock");
  await chooseState(page, "On");
  for (const one of await anyCard(page).getByRole("tabpanel").getByRole("button").all()) await expect(one).toBeDisabled();
  await expect(nameInCard(page)).toBeDisabled();
});

test("everything_with_the_keyboard: the lock while it is on", async ({ page }) => {
  test.setTimeout(90_000);
  await openWithKeys(page, turning(), "lock");
  await enterOn(page, stateCalled(page, "On"), "On");
  await expect.soft(stateCalled(page, "On"), "it is still where it was").toBeFocused();
  await enterOn(page, stateCalled(page, "Off"), "Off");
  await expect.soft(stateCalled(page, "Off")).toBeFocused();
  await enterOn(page, stateCalled(page, "On"), "On");
  await enterOn(page, partCalled(page, /^Look/), "Look");
  await pickIconWithKeys(page, "sword");
  await expect(inCard(page, REST_AS_OFF)).toBeVisible();
  // The last thing it had: the state goes, and the focus and what is chosen stay.
  await enterOn(page, takeAway(page, "Icon"), "Back to the icon of the button");
  await expect.soft(partOf(page, "Icon").getByRole("button").first()).toBeFocused();
  await expect(stateCalled(page, "On")).toHaveAttribute("aria-pressed", "true");
  await expect(save(page)).toBeDisabled();
  await enterOn(page, toneCalled(page, "Warning"), "Warning");
  await enterOn(page, noTone(page), "Like the button");
  await expect.soft(noTone(page)).toBeFocused();
  // Its name, and the focus goes to the field.
  await writeOver(page, nameInCard(page), "Locked", "the name of on");
  await enterOn(page, anyCard(page).getByRole("button", { name: "Back to the button’s name", exact: true }), "Back to its name");
  await expect.soft(nameInCard(page)).toBeFocused();
  await expect(save(page)).toBeDisabled();
  await page.keyboard.press("Tab");
  await expectFocus(page, "going on from there");
});

// --- How the buttons look, while it is not known yet ---

const quitRed = colourIn(defaultTheme.vars, "color.quit.background");

test("a button that is made to quit is not shown as it was while its colours come", async ({ page }) => {
  await openButtons(page);
  await small(page, "lock").click();
  const lock = small(page, "lock");
  await expectDrawn(page, lock, "backgroundColor", colourIn(defaultTheme.vars, REST));
  await holdAnswers(page, "look_edit");
  await anyCard(page).getByRole("combobox", { name: "Action", exact: true }).selectOption({ label: "Quit Plinth" });
  await expect.poll(() => heldAnswers(page, "look_edit")).toBeGreaterThan(0);
  // It is red at once; or, if that has to wait, it says that what is seen is not known yet.
  const red = await asDrawn(page, quitRed);
  await expect
    .poll(async () => {
      const isWaiting = await lock.evaluate((one) => one.closest('[aria-busy="true"]') !== null);
      return isWaiting || (await drawnWith(lock, "backgroundColor")) === red;
    })
    .toBe(true);
  for (let at = 0; at < (await heldAnswers(page, "look_edit")); at += 1) await letAnswerGo(page, "look_edit", at);
  await expectDrawn(page, lock, "backgroundColor", quitRed);
  await expect.poll(() => lock.evaluate((one) => one.closest('[aria-busy="true"]') !== null)).toBe(false);
});

/** All that is said to a screen reader in the section. */
const saidInEditor = (page: Page): Promise<string> =>
  page.locator(".editor").evaluate((editor) =>
    [...editor.querySelectorAll<HTMLElement>("[role=alert], [role=status]")]
      .filter((one) => one.checkVisibility())
      .map((one) => one.innerText.trim())
      .filter((text) => text !== "")
      .join("\n"),
  );

for (const tag of ["en", "es"] as const) {
  test(`that how the buttons look could not be read is said in ${tag}, and goes once it is`, async ({ context }) => {
    // The same is done with one that is read, and with one that is not: what it says is all there is between them.
    const said: string[] = [];
    const pages: Page[] = [];
    for (const failLooks of [[], [2]]) {
      const page = await context.newPage();
      await openButtonsIn(page, tag, { editor: { failLooks } });
      await small(page, "lock").click();
      await expect.poll(async () => (await argsOf(page, "look_edit")).length).toBe(1);
      await page.locator(".editor-card select").selectOption("app.quit");
      await expect.poll(async () => (await argsOf(page, "look_edit")).length).toBe(2);
      await isPainted(page);
      if (failLooks.length === 0) said.push(await saidInEditor(page));
      else await expect.poll(async () => (await saidInEditor(page)).length).toBeGreaterThan(said[0].length + 10);
      pages.push(page);
    }
    // The next one that is read has it all right again.
    await pages[1].locator(".editor__name").fill("Leave");
    await expect.poll(async () => (await argsOf(pages[1], "look_edit")).length).toBeGreaterThan(2);
    await expectDrawn(pages[1], small(pages[1], "lock"), "backgroundColor", quitRed);
    await pages[0].locator(".editor__name").fill("Leave");
    await isPainted(pages[0]);
    const right = await saidInEditor(pages[0]);
    await expect.poll(() => saidInEditor(pages[1])).toBe(right);
  });

  // The panel says its own word: the small one, the list and the card say the same.
  test(`one that quits without a name is called in ${tag} as the panel calls it`, async ({ page }) => {
    const word = tag === "en" ? "Quit" : "Salir";
    const nameless = { ...QUITS, label: "" };
    await openButtonsIn(page, tag, withButtons({ lock: { ...nameless, id: "way_out" }, build: { ...nameless, look: { ...NO_LOOK, hideLabel: true } } }));
    for (const id of ["way_out", "build"]) {
      await expect(small(page, id)).toHaveAccessibleName(word);
      await small(page, id).click();
      await expect(anyCard(page)).toHaveAccessibleName(word);
    }
    await expect(smallName(page, "way_out")).toHaveText(word);
    // The list has those of the page and of the sidebar.
    await expect(page.locator(".editor-list__name").filter({ hasText: new RegExp(`^${word}$`) })).toHaveCount(2);
    // One that does something else is called as before, by its id.
    const other = await page.context().newPage();
    await openButtonsIn(other, tag, withButtons({ lock: { label: "" } }));
    await expect(small(other, "lock")).toHaveAccessibleName("lock");
  });
}

// --- The sidebar, what moves and the lock, with the theme, the backgrounds and the pages ---

/** A background that moves, with what is drawn in its place. */
const TIDE: FakePick = { ...WATER, name: "tide.svg", still: svgOf("#081030"), balanced: svgOf("#102080") };

for (const [chosen, options, copy] of [
  ["Quality", { movingPictures: "quality" }, "uri"],
  ["Balanced", { movingPictures: "balanced" }, "balanced"],
  ["Performance", { movingPictures: "performance" }, "still"],
  ["Reduce motion", { movingPictures: "quality", motion: "reduced" }, "still"],
] satisfies [string, FakeOptions, "uri" | "still" | "balanced"][]) {
  test(`with ${chosen} a background moves as that of the panel`, async ({ page }) => {
    const backed = backedBy({ panel: "mist" }, { picks: [TIDE, { ...TIDE, name: "tide-2.svg", uri: svgOf("#203040"), still: svgOf("#304050"), balanced: svgOf("#405060") }] });
    const { mask, uri, still, balanced } = { mask: false, uri: FLAME.uri, still: FLAME.still, balanced: FLAME.balanced };
    const images = { [BEHIND.mist.path]: { mask, uri, still, balanced } };
    await openWhole(page, { ...backed, ...options, editor: { ...backed.editor, images } });
    const tile = backgrounds(page).first().locator("img");
    await expectBehind(page, { panel: FLAME[copy]!, page: null }, "one of the template");
    await expect(tile, "and in its row").toHaveAttribute("src", FLAME[copy]!);
    // The copies are heavy: they are asked for only to be drawn.
    if (copy !== "balanced") expect(await argsOf(page, "slowed_pictures")).toEqual([]);
    if (copy !== "still") expect(await argsOf(page, "still_pictures")).toEqual([]);

    await pickOf(backgrounds(page)).click();
    await expectBehind(page, { panel: TIDE[copy]!, page: null }, "one just chosen");
    await expect(tile, "and in its row").toHaveAttribute("src", TIDE[copy]!);
    await branch(page, "Combat").click();
    await pickOf(backgrounds(page)).click();
    const other = { uri: svgOf("#203040"), still: svgOf("#304050"), balanced: svgOf("#405060") }[copy];
    await expectBehind(page, { panel: TIDE[copy]!, page: other }, "and that of a page");
    await expect(tile).toHaveAttribute("src", other);
    await savedTemplate(page);
    await expect(foot(page)).toHaveText("Saved. The panel has it now.");
    await expectBehind(page, { panel: TIDE[copy]!, page: other }, "and once they are saved");
  });
}

/** What is painted behind the buttons of the small sidebar. */
const barColour = (page: Page): Promise<string> => page.locator(".editor-panel__sidebar").evaluate((bar) => getComputedStyle(bar).backgroundColor);

test("a picture behind the whole panel goes on behind the small sidebar", async ({ page }) => {
  await openWhole(page, backedBy({ panel: "mist" }));
  await expect.poll(() => barColour(page), "as on the panel, which paints no colour over it").toBe("rgba(0, 0, 0, 0)");
  await whereOf(backgrounds(page), "pages").click();
  const own = await asDrawn(page, colourIn(defaultTheme.vars, "color.sidebar.background"));
  await expect.poll(() => barColour(page), "behind the pages there is none").toBe(own);
});

test("what cannot be measured in the sidebar is said by what is behind it in the draft", async ({ page }) => {
  const NOT_MEASURED = "The background is not measured.";
  const failures = [{ ...BAD.border, background: "color.sidebar.background" }];
  const backed = backedBy({ pages: "stone" }, { badly: [{ id: "lock", failures }, { id: "map", failures: [BAD.name] }] });
  const { template } = backed.editor;
  const buttons = template!.buttons.map((one) => (one.id === "lock" ? { ...one, look: { ...one.look, style: { [BORDER]: "#202230" } } } : one));
  await openPages(page, { ...backed, editor: { ...backed.editor, template: { ...template!, buttons } } });
  const told = async (id: string) => {
    await small(page, id).click();
    await partCalled(page, /^Look/).click();
    return anyCard(page).locator(".look-warnings");
  };
  // One behind the pages is not behind the sidebar: there it is measured, and nothing else is said.
  await expect(await told("map")).toContainText(NOT_MEASURED);
  await expectSaidBadly(await told("lock"), [["border", 1.2, 3]]);
  await expect(await told("lock")).not.toContainText(NOT_MEASURED);
  await expect(await told("lock")).not.toContainText(BEHIND_THE_BAR);

  await pagesButton(page).click();
  await wholeTemplate(page).click();
  await whereOf(backgrounds(page), "panel").click();
  await expect(await told("lock"), "at once, without saving").toHaveText(BEHIND_THE_BAR);
  await expect(await told("map")).toContainText(NOT_MEASURED);
  await undoButton(page).click();
  await expect(await told("lock")).not.toContainText(BEHIND_THE_BAR);
});

test("another theme changes the sidebar with one of its buttons chosen", async ({ page }) => {
  const badly = [{ id: "lock", theme: "arte", failures: [{ ...BAD.border, background: "color.sidebar.background" }] }];
  await openButtons(page, { editor: { template: DEFAULT_EDITOR.template, badly } });
  await openLookOf(page, "lock");
  await chooseState(page, "On");
  const told = anyCard(page).locator(".look-warnings");
  await expect(told).toHaveText("");
  const on = (theme: typeof neon) => colourIn(theme.vars, "color.button.background.toggled");
  await expectDrawn(page, small(page, "lock"), "backgroundColor", on(defaultTheme));
  for (const [name, theme, isBad] of [
    ["neon", neon, false],
    ["arte", arte, true],
  ] as const) {
    await pagesButton(page).click();
    await wholeTemplate(page).click();
    await holdAnswers(page, "look_edit");
    const held = await heldAnswers(page, "look_edit");
    await themeCalled(page, name).click();
    await expect.poll(() => heldAnswers(page, "look_edit")).toBeGreaterThan(held);
    await expect(small(page, "lock"), "what is seen is still that of the other").toHaveAttribute("aria-busy", "true");
    for (let at = held; at < (await heldAnswers(page, "look_edit")); at += 1) await letAnswerGo(page, "look_edit", at);
    await expect(small(page, "lock")).not.toHaveAttribute("aria-busy", "true");
    const bar = await asDrawn(page, colourIn(theme.vars, "color.sidebar.background"));
    await expect.poll(() => barColour(page), name).toBe(bar);
    await openLookOf(page, "lock");
    await chooseState(page, "On");
    await expectDrawn(page, small(page, "lock"), "backgroundColor", on(theme), name);
    if (isBad) await expectSaidBadly(told, [["border", 1.2, 3]]);
    else await expect(told).toHaveText("");
  }
  expect((await savedTemplate(page)).theme).toEqual({ base: "arte", own: 0 });
});

test("what the lock has while it is on goes and comes back with its page and its folder, and a copy has it", async ({ page }) => {
  const on = [face("on", { label: "Locked", look: { ...NO_LOOK, tone: "warning" } })];
  const turns = { tap: { kind: "app", action: "app.toggle_lock" }, shows: true, faces: on } as const;
  // One in the page of a folder, and one in a page of the root.
  await openPages(page, withButtons({ wolf: { ...turns, faces: [...on] }, attack: { ...turns, faces: [...on] } }));
  for (const [where, ids] of [
    ["Raid", ["wolf"]],
    ["Combat", ["attack"]],
  ] as const) {
    await branch(page, where).click();
    await pagesPane(page).getByRole("button", { name: /^Delete the (page|folder)$/ }).click();
    await page.getByRole("dialog").getByRole("button", { name: /^Delete/ }).click();
    await expect(page.getByRole("dialog")).toHaveCount(0);
    const draft = async () => ((await argsOf(page, "look_edit")).at(-1) as { draft: EditTemplate }).draft;
    for (const id of ids) await expect.poll(async () => find(await draft(), id), where).toBeUndefined();
    await undoButton(page).click();
    for (const id of ids) await expect.poll(async () => find(await draft(), id)?.faces, where).toEqual(on);
  }
  await expect(save(page), "it is all as it was").toBeDisabled();

  await tab(page, "Combat").click();
  await small(page, "attack").click();
  await expect(states(page)).toHaveCount(2);
  await page.getByRole("button", { name: "One column more", exact: true }).click();
  await anyCard(page).getByRole("button", { name: "Duplicate", exact: true }).click();
  const sent = await savedTemplate(page);
  const copy = sent.buttons.find(({ copyOf }) => copyOf === "attack");
  expect(copy).toMatchObject({ shows: true, faces: on });
});

test("the lock and the mouse are pasted in another template with nothing of what they have while they are on", async ({ page }) => {
  const TURNS: EditAction = { kind: "app", action: "app.toggle_mouse_guard" };
  const on = [face("on", { label: "Kept off", look: { ...NO_LOOK, tone: "warning" } })];
  const there = numbered({ page: "Combat", folder: "Raid" }, "Chart");
  const theirs = [face("on", { label: "Locked", look: { ...NO_LOOK, tone: "success" } })];
  const buttons = there.buttons.map((one) => (one.id === "lock" ? { ...one, shows: true, faces: theirs } : one));
  const options = twoNumbered(TURNS, { page: "Combat", folder: "Raid" }, { ...there, buttons });
  const template = options.editor!.template!;
  const having = template.buttons.map((one) => (one.id === "map" ? { ...one, shows: true, faces: on } : one));
  await openButtons(page, { ...options, editor: { template: { ...template, buttons: having } } });
  await onPanel(page, "Map").click();
  await copyOf(page, "Map").click();
  await emitTemplatePicked(page, "other.yaml");

  await onPanel(page, "Chart").click();
  await expect(states(page)).toHaveCount(0);
  await pasteOf(page, "Chart").click();
  await expect(states(page), "it can have its own").toHaveCount(2);
  await chooseState(page, "On");
  await expect(nameInCard(page), "that of the other one stays there").toHaveValue("");
  await nameInCard(page).fill("Held");
  // Over a lock that has its own, they stay: it is still one of the two.
  await small(page, "lock").click();
  await pasteOf(page, "Lock").click();
  await expect(states(page)).toHaveCount(2);
  const sent = await savedTemplate(page);
  expect(find(sent, "map")).toMatchObject({ tap: TURNS, shows: true, faces: [face("on", { label: "Held" })] });
  expect(find(sent, "lock")).toMatchObject({ tap: TURNS, shows: true, faces: theirs });
});
