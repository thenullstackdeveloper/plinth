import { expect, type Locator, type Page, test } from "@playwright/test";

import type { EditAction, EditButton, Editor } from "../src/adapters/panelApi";
import allKeys from "../src/testing/fixtures/key-names.json" with { type: "json" };
import {
  calls,
  DEFAULT_EDITOR,
  emitCloseAsked,
  emitLanguageChanged,
  emitTemplatePicked,
  type FakeOptions,
  installFakeBackend,
  TEN_LANGUAGES,
} from "./fakeBackend";

// The page of the settings window as it opens, as in settings.e2e.ts.
test.use({ viewport: { width: 1040, height: 660 } });

/** What the key says while it waits for the new one. */
const WAITING = "Press the key…";

/** What is sent with `save_edit`, as far as these tests read it. */
type SentButton = { label: string; tap: unknown; longPress: unknown };
type SentEdit = { draft: { buttons: SentButton[] } };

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

const search = (page: Page): Locator => page.getByRole("searchbox", { name: "Search a button or a key", exact: true });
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
  { name: "between the panel and the applications", options: {}, entries: ["Panel", "Buttons", "Applications"] },
  {
    name: "after the panel where the applications are not followed",
    options: { applications: { supported: false } },
    entries: ["Panel", "Buttons"],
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
  expect(sent.filter((cmd) => !["open_editor", "check_edit", "template_images"].includes(cmd))).toEqual([]);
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

const status = (page: Page): Locator => page.locator(".editor").getByRole("status");
const alert = (page: Page): Locator => page.locator(".editor").getByRole("alert");
const readAgain = (page: Page): Locator => page.getByRole("button", { name: "Read it again", exact: true });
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
  await expect(status(page)).toHaveText("Saving makes `editor 2` in My templates, and the panel changes to it.");
  await expect(save(page)).toBeEnabled();
  expect(await saved(page), "nothing is saved before it is asked for").toEqual([]);

  await save(page).click();
  await expect(status(page)).toHaveText("Saved in `editor 2`. The panel has it now.");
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
  await expect(status(page)).toHaveText(/^Saved in `.+`\. The panel has it now\.$/);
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
  gesture: "tap" as const,
  step: null,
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
  await expect(otherLine(page)).toHaveText("You are changing `editor`. The panel shows `other`.");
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
  await expect(foot(page)).toHaveText("Saved `editor`. The panel shows it when its turn comes.");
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
  await expect(foot(page)).toHaveText("Saved `editor`. The panel cannot show it now: It needs 9 columns.");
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
const searchKey = (page: Page): Locator => picker(page).getByRole("searchbox", { name: "Search a key", exact: true });
/** The key in the card, also while the list is over it. */
const keyBehind = (page: Page): Locator => page.locator(".key-field__key");
const offer = (page: Page, label: string): Locator => card(page, label).getByRole("button", { name: /^Use Ctrl \+ Alt/ });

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

/** AltGr with the key `code`, which types `key`. */
const altGrWith = (page: Page, code: string, key: string): Promise<void> =>
  send(page, [
    ...ALTGR_DOWN,
    ["keydown", { code, key, ...HELD }],
    ["keyup", { code, key, ...HELD }],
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
  await expect(card(page, "Map").getByText(NO_ALTGR, { exact: true })).toBeVisible();
  await expect(field, "the key there was").toHaveText("M");
  await expect(save(page)).toBeDisabled();
  await expect(offer(page, "Map")).toHaveText("Use Ctrl + Alt + E");

  await offer(page, "Map").click();
  await expect(field).toHaveText("Ctrl + Alt + E");
  await expect(card(page, "Map").getByText(NO_ALTGR, { exact: true })).toHaveCount(0);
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

const gestureTabs = (page: Page, label: string): Locator =>
  card(page, label).getByRole("tablist", { name: "Gestures", exact: true }).getByRole("tab");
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
  quitLook: "The quit button always looks the same, and this one has a look of its own.",
  showsPanel: "A button that shows something cannot do that with its tap.",
  showsRuns: "A button that shows something cannot leave a key held or repeating with its tap.",
  repeatAlone: "«While you touch» does not go with a long press or a double tap.",
  oneRuns: "Another gesture of this button already holds or repeats a key.",
};

test("each_gesture_gets_its_action", async ({ page }) => {
  await openButtons(page, withButton("build", {}));
  await onPanel(page, "Build").click();
  await expect(gestureTabs(page, "Build")).toHaveText([/^Tap\s*B$/, /^Long press\s*Nothing$/, /^Double tap\s*Nothing$/]);
  await expect(gestureTab(page, "Build", "Tap")).toHaveAttribute("aria-selected", "true");
  await expectPressed(whatItDoes(page, "Build"), "Key");
  await expect(whatItDoes(page, "Build").getByRole("button"), "the tap always does something").toHaveText([
    "Key",
    "Open an app",
    "Go to…",
    "From Plinth",
  ]);

  await goToGesture(page, "Build", "Long press");
  await expect(gestureTab(page, "Build", "Tap")).toHaveAttribute("aria-selected", "false");
  await expect(whatItDoes(page, "Build").getByRole("button")).toHaveText([
    "Nothing",
    "Key",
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
      return shown ? called : `${called} (not on this computer)`;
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
  await application.selectOption({ label: "Steam (not on this computer)" });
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
  await expect(row(page, "Build")).toContainText("The panel does not show it: `steam` is not on this computer.");
  await expect(row(page, "Map")).not.toHaveAttribute("data-absent");
  await expect(row(page, "Map")).not.toContainText("The panel does not show it");
  await row(page, "Build").click();
  await expect(card(page, "Build").getByText("The panel does not show it: `steam` is not on this computer.")).toBeVisible();
  await expect(choice(page, "Build", "Application").locator("option:checked")).toHaveText("Steam (not on this computer)");
  await row(page, "Map").click();
  await expect(card(page, "Map").getByText(/The panel does not show it/)).toHaveCount(0);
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
  const folders = [...template.folders, { id: "bosses", name: "Bosses", parent: "raid" }];
  await openButtons(page, { editor: { template: { ...template, folders } } });
  await onPanel(page, "Map").click();
  await kindOf(page, "Map", "Go to…").click();
  await choice(page, "Map", "Where to").selectOption({ label: "Folder Raid › Bosses" });
  expect((await savedButton(page, "Map")).tap).toEqual({ kind: "app", action: "app.open_folder:bosses" });
});

test("what Plinth does is chosen by its name", async ({ page }) => {
  // It has no look of its own, so it can be the quit button.
  await openButtons(page);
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
  // «While you touch» and a long press, from both sides.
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

  // Only quitting minds the look.
  await onPanel(page, "Map").click();
  await kindOf(page, "Map", "From Plinth").click();
  await expect(option("Map", "Quit Plinth")).toBeDisabled();
  await expect(option("Map", "Lock the panel")).toBeEnabled();
  await expect(option("Map", "Keep the mouse off")).toBeEnabled();
  await expect(line(page, "Map", REASONS.quitLook)).toBeVisible();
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

test("a_button_of_two_states_shows_what_it_sends", async ({ page }) => {
  const faces: EditButton["faces"] = [
    { value: "on", label: "Mute", tap: { kind: "keys", keys: ["f13"] } },
    { value: "off", label: null, tap: null },
  ];
  await openButtons(page, withButton("build", { shows: true, faces, tap: { kind: "keys", keys: ["f14"] } }));
  await onPanel(page, "Build").click();
  const states = card(page, "Build").getByRole("list", { name: "What it sends in each state", exact: true });
  // The second says nothing of its own: it sends what the tap does.
  await expect(states.getByRole("listitem")).toHaveText(["on: Mute — F13", /^off\b.*\bF14$/]);
  await expect(states.locator("button, input, select, textarea, [tabindex]"), "it is only read").toHaveCount(0);

  await goToGesture(page, "Build", "Long press");
  await kindOf(page, "Build", "Key").click();
  await keyOf(page, "Build").click();
  await page.keyboard.press("n");
  await goToGesture(page, "Build", "Double tap");
  await kindOf(page, "Build", "Go to…").click();
  await expect(states.getByRole("listitem")).toHaveCount(2);
  expect(await savedButton(page, "Build")).toMatchObject({
    tap: { kind: "keys", keys: ["f14"] },
    longPress: { kind: "keys", keys: ["n"] },
    doubleTap: { kind: "app", action: "app.next_page" },
    faces,
  });

  await onPanel(page, "Map").click();
  await expect(card(page, "Map").getByRole("list", { name: "What it sends in each state", exact: true })).toHaveCount(0);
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

test("a macro is read, and stays when another gesture is changed", async ({ page }) => {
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
  await expect(card(page, "Map").getByRole("tabpanel")).toContainText("wait 200 ms");

  // It is not offered where there is none.
  await goToGesture(page, "Map", "Long press");
  await expect(kindOf(page, "Map", "Key")).toBeVisible();
  await expect(kindOf(page, "Map", "Macro")).toHaveCount(0);
  await kindOf(page, "Map", "Go to…").click();
  expect(await savedButton(page, "Map")).toMatchObject({ tap, longPress: { kind: "app", action: "app.next_page" } });
});
