import { expect, type Locator, type Page, test } from "@playwright/test";

import { calls, DEFAULT_EDITOR, type FakeOptions, installFakeBackend } from "./fakeBackend";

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
