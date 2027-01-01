import { expect, type Locator, type Page, test } from "@playwright/test";

import { comesBackWithout } from "../src/testing/deleting";
import { asRead } from "../src/testing/saying";
import { CATALOGUES } from "../src/texts";
import { LANGUAGES } from "../src/texts/languages";
import { drawnWrong } from "./drawnWrong";
import { expectFits, giveWindow, leaveSection, settled, type Size, sizeOf, widenLetters as widenFromTheStart } from "./windowSize";
import {
  calls,
  changeTemplates,
  DEFAULT_EDITOR,
  emitAnswered,
  emitInUse,
  emitLocked,
  type FakeOptions,
  type FakeTemplate,
  game,
  heldAnswers,
  holdAnswers,
  installFakeBackend,
  letAnswerGo,
} from "./fakeBackend";
import { enterOn, expectFocus, tabTo } from "./keyboard";

// The page of the settings window as it opens, as in settings.e2e.ts.
test.use({ viewport: { width: 1040, height: 660 } });

const menu = (page: Page): Locator => page.getByRole("navigation", { name: "Sections", exact: true });
const section = (page: Page, name: "Panel" | "Templates" | "Buttons" | "Applications"): Locator =>
  menu(page).getByRole("button", { name, exact: true });

/** The section of the templates, and in it the rows of a group and the row of one template. */
const library = (page: Page): Locator => page.getByRole("region", { name: "Templates", exact: true });
type Group = "My templates" | "Built-in";
const rows = (page: Page, group: Group): Locator =>
  library(page).getByRole("list", { name: group, exact: true }).getByRole("listitem");
const row = (page: Page, group: Group, label: string): Locator =>
  rows(page, group).filter({ has: page.getByText(label, { exact: true }) });

/** What a row can be asked for: the name of a button may go on with the one of its template. */
const put = (of: Locator): Locator => of.getByRole("button", { name: /^Put\b.*\bon the panel\b/ });
const edit = (of: Locator): Locator => of.getByRole("button", { name: /^Edit\b/ });
const duplicate = (of: Locator): Locator => of.getByRole("button", { name: /^Duplicate\b/ });

const rename = (of: Locator): Locator => of.getByRole("button", { name: /^Rename\b/ });
/** The fields of a row whose template is being given a title. */
const titleIn = (of: Locator): Locator => of.getByRole("textbox", { name: /^Title\b/ });
const gameIn = (of: Locator): Locator => of.getByRole("textbox", { name: /^Game\b/ });

/** What the row of the one on the panel says. */
const MARK = "On the panel";

const picker = (page: Page): Locator => page.getByRole("combobox", { name: "Template", exact: true });
/** The line under the template, at the head of the window. */
const line = (page: Page): Locator => page.locator(".settings-window__waiting");

/** The small panel of the buttons, and the button `label` in it. */
const onPanel = (page: Page, label: string): Locator =>
  page.getByRole("group", { name: "Panel", exact: true }).getByRole("button", { name: label, exact: true });
const keyOfMap = (page: Page): Locator =>
  page.getByRole("region", { name: "Map", exact: true }).getByRole("button", { name: /^Press (a new key|the key…)/ });

/** What `cmd` was sent, in order. */
const argsOf = async (page: Page, cmd: string): Promise<unknown[]> =>
  (await calls(page)).filter((call) => call.cmd === cmd).map(({ args }) => args);

/** The question of what would lose the changes of `editor`. */
const question = (page: Page): Locator =>
  page.getByRole("dialog", { name: "There are unsaved changes in `editor`", exact: true });

const EDITOR: FakeTemplate = { key: "editor.yaml", label: "editor", game: "Enshrouded" };
const OTHER: FakeTemplate = {
  key: "other/",
  label: "other/",
  game: "V Rising",
  editor: {
    template: {
      ...DEFAULT_EDITOR.template,
      buttons: DEFAULT_EDITOR.template.buttons.map((one) => (one.id === "map" ? { ...one, label: "Chart" } : one)),
    },
  },
};
const BROKEN: FakeTemplate = {
  key: "broken.yaml",
  label: "broken (invalid)",
  game: "Diablo IV",
  refuse: "components `a` and `b` share a cell on page main",
};
const DESKTOP: FakeTemplate = { key: "builtin:desktop/", label: "Night Shift", game: "Windows" };

/** `editor`, on the panel, and `other/`, both of the user's, with `Night Shift` of Plinth. */
const TWO: FakeOptions = {
  templates: { active: { key: "editor.yaml", label: "editor" }, builtin: [DESKTOP], user: [EDITOR, OTHER] },
};

/** Goes to the templates by the menu. */
async function goToLibrary(page: Page): Promise<void> {
  await expect(section(page, "Templates")).toBeVisible();
  await section(page, "Templates").click();
  await expect(library(page)).toBeVisible();
}

/** Opens Plinth settings on the backend of `options`, and goes to the templates. */
async function openLibrary(page: Page, options: FakeOptions = TWO): Promise<void> {
  await installFakeBackend(page, options);
  await page.goto("/#settings");
  await goToLibrary(page);
}

/** Changes the key of `Map` in the buttons, without saving it, and goes to the templates. */
async function openWithChanges(page: Page, options: FakeOptions = TWO): Promise<void> {
  await installFakeBackend(page, options);
  await page.goto("/#settings");
  await section(page, "Buttons").click();
  await onPanel(page, "Map").click();
  await keyOfMap(page).click();
  await page.keyboard.press("h");
  await expect(keyOfMap(page)).toHaveText("H");
  await goToLibrary(page);
}

/** Back in the buttons, the change of `openWithChanges` is there, not saved, and can be undone. */
async function expectTheDraft(page: Page): Promise<void> {
  await section(page, "Buttons").click();
  await expect(keyOfMap(page)).toHaveText("H");
  await expect(page.locator(".editor__status")).toHaveText("There are unsaved changes.");
  await expect(page.getByRole("button", { name: "Save", exact: true })).toBeEnabled();
  expect(await argsOf(page, "save_edit")).toEqual([]);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(keyOfMap(page)).toHaveText("M");
}

test("the_menu_has_the_library_between_the_panel_and_the_buttons", async ({ page }) => {
  await installFakeBackend(page, {
    templates: { active: { key: "editor.yaml", label: "editor" }, builtin: [DESKTOP], user: [BROKEN, EDITOR, OTHER] },
    applications: {
      saved: [
        { program: "one.exe", name: "First game", template: "other/" },
        { program: "two.exe", name: "Second game", template: "other/" },
        { program: "files.exe", name: "Files", template: "builtin:desktop/" },
      ],
    },
  });
  await page.goto("/#settings");
  await expect(menu(page).getByRole("button")).toHaveText(["Panel", "Templates", "Buttons", "Applications", "Plugins"]);
  await section(page, "Templates").click();
  await expect(section(page, "Templates")).toHaveAttribute("aria-current", "page");
  await expect(section(page, "Panel")).not.toHaveAttribute("aria-current", "page");

  // Mine and those of Plinth, each with its game, its applications, whether it is on the panel and why it cannot be.
  await expect(rows(page, "My templates")).toHaveCount(3);
  await expect(rows(page, "Built-in")).toHaveCount(1);
  const why = asRead("components `a` and `b` share a cell on page main");
  const applications = ["First game", "Second game", "Files"];
  for (const { group, label, says } of [
    { group: "My templates", label: "broken (invalid)", says: ["Diablo IV", why] },
    { group: "My templates", label: "editor", says: ["Enshrouded", MARK] },
    { group: "My templates", label: "other/", says: ["V Rising", "First game", "Second game"] },
    { group: "Built-in", label: "Night Shift", says: ["Windows", "Files"] },
  ] as const) {
    const one = row(page, group, label);
    for (const said of says) await expect(one, label).toContainText(said);
    for (const other of [...applications, MARK, why].filter((text) => !(says as readonly string[]).includes(text))) {
      await expect(one, label).not.toContainText(other);
    }
  }
});

test("a_template_is_put_on_the_panel_from_its_row", async ({ page }) => {
  await openLibrary(page, {
    templates: { builtin: [DESKTOP], user: [{ ...OTHER, shows: { pages: [[game("ready", "Ready check", 0, 0)]] } }] },
  });
  const other = row(page, "My templates", "other/");
  const desktop = row(page, "Built-in", "Night Shift");
  await expect(desktop).toContainText(MARK);
  await expect(put(desktop)).toHaveCount(0);

  await put(other).click();
  await expect(other).toContainText(MARK);
  await expect(put(other)).toHaveCount(0);
  await expect(desktop).not.toContainText(MARK);
  await expect(picker(page)).toHaveValue("other/");
  expect(await argsOf(page, "set_template")).toEqual([{ key: "other/" }]);

  // And one of Plinth's comes back.
  await put(desktop).click();
  await expect(desktop).toContainText(MARK);
  await expect(picker(page)).toHaveValue("builtin:desktop/");
  expect(await argsOf(page, "set_template")).toEqual([{ key: "other/" }, { key: "builtin:desktop/" }]);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("with_changes_it_asks_first", async ({ page }) => {
  await openWithChanges(page);
  const other = row(page, "My templates", "other/");
  await put(other).click();
  await expect(question(page)).toBeVisible();
  await question(page).getByRole("button", { name: "Stay here", exact: true }).click();
  await expect(question(page)).toHaveCount(0);
  expect(await argsOf(page, "set_template")).toEqual([]);
  await expect(row(page, "My templates", "editor")).toContainText(MARK);

  await put(other).click();
  await question(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(other).toContainText(MARK);
  expect(await argsOf(page, "set_template")).toEqual([{ key: "other/" }]);
  expect(await argsOf(page, "save_edit")).toEqual([]);

  // Without changes nothing is asked.
  await put(row(page, "My templates", "editor")).click();
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("a_locked_panel_says_so", async ({ page }) => {
  await openLibrary(page);
  const other = row(page, "My templates", "other/");
  await expect(put(other)).toBeEnabled();

  await emitLocked(page, true);
  await expect(put(other)).toBeDisabled();
  await expect(put(row(page, "Built-in", "Night Shift"))).toBeDisabled();
  await expect(page.getByText("Panel locked: unlock it to change template", { exact: true }).first()).toBeInViewport();
  // A copy changes nothing on the panel.
  await expect(duplicate(other)).toBeEnabled();

  await emitLocked(page, false);
  await expect(put(other)).toBeEnabled();

  // One asked for as the lock goes on is refused, and why is said at the foot.
  await holdAnswers(page, "set_template");
  await put(other).click();
  await expect.poll(() => heldAnswers(page, "set_template")).toBe(1);
  await emitLocked(page, true);
  await letAnswerGo(page, "set_template", 0);
  await expect(page.getByRole("alert")).toHaveText("The panel is locked: unlock it to change its template");
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expect(other).not.toContainText(MARK);
});

test("with_an_application_the_panel_asks", async ({ page }) => {
  await openLibrary(page, {
    templates: { ...TWO.templates, app: "Enshrouded", waiting: { key: "builtin:desktop/", label: "Night Shift" } },
    applications: { saved: [{ program: "enshrouded.exe", name: "Enshrouded", template: "editor.yaml" }], inUse: "enshrouded.exe" },
  });
  const mine = row(page, "My templates", "editor");
  const other = row(page, "My templates", "other/");
  await put(other).click();
  await expect(line(page)).toHaveText("Answer on the panel: change to other/?");
  await expect(mine).toContainText(MARK);
  await expect(other).not.toContainText(MARK);
  // It is answered on the panel, not here.
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await emitAnswered(page, false);
  await expect(line(page)).toHaveText("Enshrouded is in use. Night Shift comes back when you leave it.");
  await expect(mine).toContainText(MARK);

  await put(other).click();
  await emitAnswered(page, true);
  await expect(other).toContainText(MARK);
  await expect(mine).not.toContainText(MARK);
});

test("edit_goes_to_the_buttons", async ({ page }) => {
  await openLibrary(page);
  await expect(edit(library(page))).toHaveCount(1);
  await edit(row(page, "My templates", "editor")).click();
  await expect(section(page, "Buttons")).toHaveAttribute("aria-current", "page");
  await expect(library(page)).toHaveCount(0);
  await expect(onPanel(page, "Map")).toBeVisible();

  // It goes with the one on the panel, one of Plinth's too.
  await section(page, "Templates").click();
  await put(row(page, "Built-in", "Night Shift")).click();
  await expect(edit(row(page, "Built-in", "Night Shift"))).toHaveCount(1);
  await expect(edit(library(page))).toHaveCount(1);
});

test("duplicating_the_one_with_changes_says_what_was_copied", async ({ page }) => {
  await openWithChanges(page);
  const said = library(page).getByRole("status").filter({ hasText: /\bsaved\b/i });

  // Of another one all that there is was copied: there is nothing to say. The copy opens to be given a title now,
  // so it is found by its field, and it is called after the title and not after the folder.
  await duplicate(row(page, "My templates", "other/")).click();
  await expect(titleIn(library(page))).toHaveValue("other 2");
  await expect(said).toHaveCount(0);

  await duplicate(row(page, "My templates", "editor")).click();
  await expect(titleIn(library(page))).toHaveValue("editor 2");
  await expect(said).toBeInViewport();
  expect(await argsOf(page, "duplicate_template")).toEqual([{ key: "other/" }, { key: "editor.yaml" }]);
  expect(await argsOf(page, "save_edit")).toEqual([]);
});

test("reload_and_open_the_folder_are_asked_of_rust", async ({ page }) => {
  await openLibrary(page);
  const sent = async () =>
    (await calls(page)).map(({ cmd }) => cmd).filter((cmd) => /^(import_profile|reload_library|open_library_folder)$/.test(cmd));
  const button = (name: string) => library(page).getByRole("button", { name, exact: true });
  expect(await sent()).toEqual([]);

  // A file copied to the folder tells nobody: it is there once they are read again.
  await changeTemplates(page, { user: [EDITOR, OTHER, { key: "raid.yaml", label: "raid", game: "Palworld" }] });
  await expect(row(page, "My templates", "raid")).toHaveCount(0);
  await button("Reload templates").click();
  await expect(row(page, "My templates", "raid")).toContainText("Palworld");
  expect(await sent()).toEqual(["reload_library"]);

  await button("Open templates folder").click();
  await expect.poll(sent).toEqual(["reload_library", "open_library_folder"]);
  await button("Import Stream Deck profile…").click();
  await expect.poll(sent).toEqual(["reload_library", "open_library_folder", "import_profile"]);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

/** Opens the row of `label`, writes `title` and, if it is given, `game` in it, and leaves it with Enter. */
async function renameTo(page: Page, label: string, title: string, newGame?: string): Promise<void> {
  await rename(row(page, "My templates", label)).click();
  // Its name is a field now, so the row is no longer found by it.
  await titleIn(library(page)).fill(title);
  if (newGame !== undefined) await gameIn(library(page)).fill(newGame);
  await page.keyboard.press("Enter");
}

test("a_new_title_is_seen_everywhere", async ({ page }) => {
  await openLibrary(page, {
    ...TWO,
    applications: { saved: [{ program: "enshrouded.exe", name: "Enshrouded", template: "editor.yaml" }] },
  });
  // Those of Plinth keep theirs.
  await expect(rename(row(page, "My templates", "editor"))).toBeVisible();
  await expect(rename(row(page, "Built-in", "Night Shift"))).toHaveCount(0);

  await rename(row(page, "My templates", "editor")).click();
  await expect(titleIn(library(page))).toHaveValue("editor");
  await expect(gameIn(library(page))).toHaveValue("Enshrouded");
  await titleIn(library(page)).fill("霧の谷");
  await gameIn(library(page)).fill("Palworld");
  await page.keyboard.press("Enter");

  const mist = row(page, "My templates", "霧の谷");
  await expect(mist).toContainText("Palworld");
  await expect(mist).toContainText(MARK);
  await expect(titleIn(library(page))).toHaveCount(0);
  await expect(row(page, "My templates", "editor")).toHaveCount(0);
  expect(await argsOf(page, "rename_template")).toEqual([{ key: "editor.yaml", title: "霧の谷", game: "Palworld" }]);
  // It is the same one: on the panel, over the settings and in its applications.
  await expect(picker(page)).toHaveValue("editor.yaml");
  await expect(picker(page).locator("option:checked")).toHaveText("霧の谷");
  await expect(mist).toContainText("Used by Enshrouded");
  expect(await argsOf(page, "set_template")).toEqual([]);
  await section(page, "Applications").click();
  await expect(page.getByRole("region", { name: "Applications", exact: true }).locator("option:checked")).toHaveText("霧の谷");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("renaming_keeps_the_draft", async ({ page }) => {
  await openWithChanges(page);
  await renameTo(page, "other/", "Fog");
  await expect(row(page, "My templates", "Fog")).toBeVisible();
  await renameTo(page, "editor", "Mist");
  await expect(row(page, "My templates", "Mist")).toContainText(MARK);
  // Nothing would be lost, so nothing is asked; what asks says the new title.
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await put(row(page, "My templates", "Fog")).click();
  const asks = page.getByRole("dialog", { name: "There are unsaved changes in `Mist`", exact: true });
  await asks.getByRole("button", { name: "Stay here", exact: true }).click();
  await expectTheDraft(page);

  // And what is saved is that draft, in the one it was made of.
  await page.getByRole("button", { name: "Redo", exact: true }).click();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".editor__status")).toContainText("Saved");
  const [saved, ...more] = await argsOf(page, "save_edit");
  expect(more).toEqual([]);
  expect(saved).toMatchObject({ key: "editor.yaml", asCopy: false });
  await expect(picker(page).locator("option:checked")).toHaveText("Mist");
});

test("a_copy_is_ready_to_be_renamed", async ({ page }) => {
  await openLibrary(page);
  await expect(titleIn(library(page))).toHaveCount(0);
  await duplicate(row(page, "My templates", "other/")).click();
  // The copy is, and only it: what is typed now is its title.
  await expect(titleIn(library(page))).toHaveCount(1);
  await expect(titleIn(library(page))).toHaveValue("other 2");
  await expect(titleIn(library(page))).toBeFocused();
  await expect(titleIn(library(page))).toBeInViewport({ ratio: 1 });
  await expect(rows(page, "My templates")).toHaveCount(3);
  await expect(row(page, "My templates", "other/")).toBeVisible();

  await titleIn(library(page)).fill("Fog");
  await page.keyboard.press("Enter");
  await expect(row(page, "My templates", "Fog")).toContainText("V Rising");
  await expect(titleIn(library(page))).toHaveCount(0);
  expect(await argsOf(page, "rename_template")).toEqual([{ key: "other 2/", title: "Fog", game: null }]);

  // The copy of one of Plinth too, and nothing else opens a row by itself.
  await duplicate(row(page, "Built-in", "Night Shift")).click();
  await expect(titleIn(library(page))).toHaveValue("Night Shift 2");
  await page.keyboard.press("Enter");
  await expect(titleIn(library(page))).toHaveCount(0);
  await expect(row(page, "My templates", "Night Shift 2")).toBeVisible();
  await library(page).getByRole("button", { name: "Reload templates", exact: true }).click();
  await expect(rows(page, "My templates")).toHaveCount(4);
  await expect(titleIn(library(page))).toHaveCount(0);
});

/** What nobody touched is not sent: a template without a title goes on without one. */
test("the_game_changes_without_a_title", async ({ page }) => {
  // Two templates, as a folder and a file with the same name are.
  await openLibrary(page, {
    templates: { ...TWO.templates, user: [EDITOR, { key: "plain/", label: "plain/", game: "V Rising" }, { key: "plain.yaml", label: "plain" }] },
  });
  await rename(row(page, "My templates", "plain/")).click();
  await gameIn(library(page)).fill("Palworld");
  await page.keyboard.press("Enter");
  await expect(row(page, "My templates", "plain/")).toContainText("Palworld");
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await argsOf(page, "rename_template")).toEqual([{ key: "plain/", title: null, game: "Palworld" }]);

  // And the title alone, with the spaces around the game as they were.
  await rename(row(page, "My templates", "plain/")).click();
  await titleIn(library(page)).fill("Mist");
  await page.keyboard.press("Enter");
  await expect(row(page, "My templates", "Mist")).toContainText("Palworld");
  expect((await argsOf(page, "rename_template"))[1]).toEqual({ key: "plain/", title: "Mist", game: null });
});

test("a_title_taken_is_told", async ({ page }) => {
  await openLibrary(page, { templates: { ...TWO.templates, user: [EDITOR, { ...OTHER, label: "Fog" }] } });
  await renameTo(page, "editor", "fOG", "Palworld");
  await expect(page.getByRole("alert")).toHaveText(asRead("Another of your templates is already called `fOG`."));
  await expect(page.getByRole("alert")).toBeInViewport({ ratio: 1 });
  // Nothing changed, the game either.
  await expect(picker(page).locator("option:checked")).toHaveText("editor");
  await expect(row(page, "My templates", "Fog")).toHaveCount(1);
  await expect(library(page).getByText("Palworld")).toHaveCount(0);

  // One of Plinth's is nobody's: with it, there is nothing to say.
  if ((await titleIn(library(page)).count()) === 0) await rename(row(page, "My templates", "editor")).click();
  await titleIn(library(page)).fill("Night Shift");
  await page.keyboard.press("Enter");
  await expect(row(page, "My templates", "Night Shift")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a title has forty letters of any alphabet, and no more are sent", async ({ page }) => {
  await openLibrary(page);
  // Each one is two units of what the browser counts.
  const longest = "🐺".repeat(40);
  await renameTo(page, "editor", longest);
  await expect(row(page, "My templates", longest)).toBeVisible();
  const titles = async () => (await argsOf(page, "rename_template")).map((args) => (args as { title: string }).title);
  expect(await titles()).toEqual([longest]);

  await rename(row(page, "My templates", "other/")).click();
  await titleIn(library(page)).focus();
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.insertText("霧".repeat(41));
  await page.keyboard.press("Enter");
  // It is either cut or not sent: Rust is never asked for a longer one.
  await expect(row(page, "My templates", longest)).toBeVisible();
  for (const title of await titles()) expect([...title].length).toBeLessThanOrEqual(40);
});

test("duplicating_keeps_the_draft", async ({ page }) => {
  await openWithChanges(page);
  for (const [label, copy] of [
    ["other/", "other 2"],
    ["editor", "editor 2"],
  ]) {
    await duplicate(row(page, "My templates", label)).click();
    // It opens to be given a title: left as it is, the row is as any other.
    await expect(titleIn(library(page))).toHaveValue(copy);
    await page.keyboard.press("Enter");
    await expect(row(page, "My templates", copy)).toBeVisible();
    await expect(row(page, "My templates", copy)).not.toContainText(MARK);
  }
  // The panel has the one it had, and nothing was asked.
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expect(picker(page)).toHaveValue("editor.yaml");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await argsOf(page, "set_template")).toEqual([]);
  await expectTheDraft(page);
});

test("the focus stays in the row that is put on the panel with the keyboard", async ({ page }) => {
  await openLibrary(page);
  const other = row(page, "My templates", "other/");
  await put(other).focus();
  await page.keyboard.press("Enter");
  await expect(other).toContainText(MARK);
  // Its button went with it: the next key would start from the top of the window.
  await expect(edit(other)).toBeFocused();
});

test("one that does not load is neither put on the panel nor copied", async ({ page }) => {
  await openLibrary(page, { templates: { ...TWO.templates, user: [BROKEN, EDITOR, OTHER] } });
  const broken = row(page, "My templates", "broken (invalid)");
  await expect(put(broken)).toHaveCount(0);
  await expect(duplicate(broken)).toBeDisabled();
  await expect(duplicate(row(page, "My templates", "other/"))).toBeEnabled();
});

test("one that is gone when it is copied says so, and leaves the list", async ({ page }) => {
  await openLibrary(page);
  await changeTemplates(page, { user: [EDITOR] });
  await duplicate(row(page, "My templates", "other/")).click();
  await expect(page.getByRole("alert")).toHaveText(asRead("`other/` is no longer in its folder"));
  await expect(rows(page, "My templates")).toHaveCount(1);
});

/** The dialog a new template is asked for in, and what it is asked with. */
const newDialog = (page: Page): Locator => page.getByRole("dialog", { name: "New template", exact: true });
const newButton = (page: Page): Locator => library(page).getByRole("button", { name: "New template", exact: true });

/** Asks for a new template called `title`, as it is typed, for `game` if it is given, from the one called `from` or blank. */
async function createOne(page: Page, title: string, { game: newGame, from }: { game?: string; from?: string } = {}): Promise<void> {
  await newButton(page).click();
  await titleIn(newDialog(page)).fill(title);
  if (newGame !== undefined) await gameIn(newDialog(page)).fill(newGame);
  if (from !== undefined) await newDialog(page).getByRole("combobox", { name: "Start from", exact: true }).selectOption({ label: from });
  await newDialog(page).getByRole("button", { name: "Create", exact: true }).click();
}

/** What is said of what was just done, wherever the window is then. */
const said = (page: Page, text: string | RegExp): Locator => page.getByRole("status").filter({ hasText: text });

/**
 * What the title and the game are sent as is what `library.rs` is given in its tests: without the spaces around them,
 * and with an empty game when nobody writes one.
 */
test("a_new_one_opens_in_the_buttons", async ({ page }) => {
  await openLibrary(page);
  await createOne(page, "  Late Shift  ");
  await expect(newDialog(page)).toHaveCount(0);
  await expect(section(page, "Buttons")).toHaveAttribute("aria-current", "page");
  await expect(picker(page)).toHaveValue("Late Shift/");
  await expect(picker(page).locator("option:checked")).toHaveText("Late Shift");
  expect(await argsOf(page, "create_template")).toEqual([{ title: "Late Shift", game: "", from: null }]);
  // What opens is the new one, and not what the panel had.
  for (const name of ["Back", "Lock", "Mouse", "Quit"]) await expect(onPanel(page, name)).toBeVisible();
  await expect(onPanel(page, "Map")).toHaveCount(0);
  // Rust puts it on the panel: the window does not ask for it again.
  expect(await argsOf(page, "set_template")).toEqual([]);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);

  await section(page, "Templates").click();
  await expect(row(page, "My templates", "Late Shift")).toContainText(MARK);
});

test("a_new_one_from_another_says_the_title_it_got", async ({ page }) => {
  await openLibrary(page);
  // One of Plinth, with its game as it is: nothing is sent of it.
  await createOne(page, "Late Shift", { from: "Night Shift" });
  await expect(section(page, "Buttons")).toHaveAttribute("aria-current", "page");
  await expect(said(page, "Late Shift"), "it has the title that was asked for").toHaveCount(0);
  await section(page, "Templates").click();
  await expect(row(page, "My templates", "Late Shift")).toContainText("Windows");

  // The title is taken now.
  await createOne(page, "Late Shift", { from: "other/", game: " Palworld " });
  await expect(section(page, "Buttons")).toHaveAttribute("aria-current", "page");
  await expect(picker(page)).toHaveValue("Late Shift 2/");
  await expect(said(page, "Late Shift 2")).toBeInViewport({ ratio: 1 });
  await expect(onPanel(page, "Chart"), "the buttons of the other one").toBeVisible();
  await section(page, "Templates").click();
  await expect(row(page, "My templates", "Late Shift 2")).toContainText("Palworld");
  await expect(row(page, "My templates", "other/")).toContainText("V Rising");
  expect(await argsOf(page, "create_template")).toEqual([
    { title: "Late Shift", game: "", from: "builtin:desktop/" },
    { title: "Late Shift", game: "Palworld", from: "other/" },
  ]);
});

test("with_changes_it_asks_before_creating", async ({ page }) => {
  await openWithChanges(page);
  await createOne(page, "Late Shift");
  await expect(question(page)).toBeVisible();
  expect(await argsOf(page, "create_template"), "it asks first").toEqual([]);
  await question(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(section(page, "Buttons")).toHaveAttribute("aria-current", "page");
  await expect(picker(page)).toHaveValue("Late Shift/");
  await expect(onPanel(page, "Back")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await argsOf(page, "create_template")).toEqual([{ title: "Late Shift", game: "", from: null }]);
  expect(await argsOf(page, "save_edit")).toEqual([]);
});

test("with_changes_that_are_saved_it_is_created_after", async ({ page }) => {
  await openWithChanges(page);
  await createOne(page, "Late Shift");
  await question(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect(picker(page)).toHaveValue("Late Shift/");
  const sent = (await calls(page)).map(({ cmd }) => cmd).filter((cmd) => cmd === "save_edit" || cmd === "create_template");
  expect(sent).toEqual(["save_edit", "create_template"]);
});

test("staying_creates_nothing", async ({ page }) => {
  await openWithChanges(page);
  await createOne(page, "Late Shift");
  await question(page).getByRole("button", { name: "Stay here", exact: true }).click();
  await expect(question(page)).toHaveCount(0);
  // The dialog of the new one may still be there, to go on with it or not.
  if ((await newDialog(page).count()) > 0) await newDialog(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(newDialog(page)).toHaveCount(0);
  await expect(rows(page, "My templates")).toHaveCount(2);
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expectTheDraft(page);
  expect(await argsOf(page, "create_template")).toEqual([]);
});

test("the dialog of a new one is left with Escape, and creates nothing", async ({ page }) => {
  await openLibrary(page);
  await newButton(page).click();
  await expect(titleIn(newDialog(page))).toBeFocused();
  await page.keyboard.type("Late Shift");
  await page.keyboard.press("Escape");
  await expect(newDialog(page)).toHaveCount(0);
  await expect(newButton(page)).toBeFocused();
  await expect(rows(page, "My templates")).toHaveCount(2);
  expect(await argsOf(page, "create_template")).toEqual([]);
});

test("a_locked_panel_asks_nothing_of_the_changes", async ({ page }) => {
  await openWithChanges(page);
  await emitLocked(page, true);
  await expect(put(row(page, "My templates", "other/"))).toBeDisabled();
  await createOne(page, "Late Shift");
  await expect(row(page, "My templates", "Late Shift")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await argsOf(page, "create_template")).toEqual([{ title: "Late Shift", game: "", from: null }]);
  // The panel has the one it had, and what to do to see the new one is said.
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expect(row(page, "My templates", "Late Shift")).not.toContainText(MARK);
  await expect(section(page, "Templates")).toHaveAttribute("aria-current", "page");
  await expect(said(page, /\bunlock\b/i)).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expectTheDraft(page);
});

test("with_an_application_the_draft_stays", async ({ page }) => {
  await openWithChanges(page, {
    templates: { ...TWO.templates, app: "Enshrouded", waiting: { key: "builtin:desktop/", label: "Night Shift" } },
    applications: { saved: [{ program: "enshrouded.exe", name: "Enshrouded", template: "editor.yaml" }], inUse: "enshrouded.exe" },
  });
  await createOne(page, "Late Shift");
  await expect(line(page)).toHaveText("Answer on the panel: change to Late Shift?");
  await expect(row(page, "My templates", "Late Shift")).not.toContainText(MARK);
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(section(page, "Templates")).toHaveAttribute("aria-current", "page");
  expect(await argsOf(page, "create_template")).toEqual([{ title: "Late Shift", game: "", from: null }]);

  // Neither the question nor its answer takes the changes away.
  await emitAnswered(page, true);
  await expect(row(page, "My templates", "Late Shift")).toContainText(MARK);
  // Not `expectTheDraft`: once undone with another one on the panel, the buttons open that one.
  await section(page, "Buttons").click();
  await expect(keyOfMap(page)).toHaveText("H");
  await expect(page.locator(".editor__status")).toHaveText("There are unsaved changes.");
  await expect(page.locator(".editor__other")).toHaveText("You are changing editor. The panel shows Late Shift.");
  expect(await argsOf(page, "save_edit")).toEqual([]);
  // And they are saved in the one they were made in.
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(async () => (await argsOf(page, "save_edit")).length).toBe(1);
  expect((await argsOf(page, "save_edit"))[0]).toMatchObject({ key: "editor.yaml", asCopy: false });
});

test("a_new_one_that_cannot_be_on_the_panel_says_why", async ({ page }) => {
  await openLibrary(page);
  await newButton(page).click();
  await titleIn(newDialog(page)).fill("Late Shift");
  await newDialog(page).getByRole("combobox", { name: "Start from", exact: true }).selectOption({ label: "other/" });
  // Its file was changed meanwhile, which tells nobody.
  const refuse = "components `a` and `b` share a cell on page main";
  await changeTemplates(page, { user: [EDITOR, { ...OTHER, refuse }] });
  await newDialog(page).getByRole("button", { name: "Create", exact: true }).click();
  // It is made, and it is not on the panel nor in the buttons.
  await expect(row(page, "My templates", "Late Shift (invalid)")).toBeVisible();
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expect(section(page, "Templates")).toHaveAttribute("aria-current", "page");
  await expect(page.getByRole("alert").or(page.getByRole("status")).filter({ hasText: asRead(refuse) })).toBeInViewport({ ratio: 1 });
});

test("a new one starts from any that loads and fits, and from no other", async ({ page }) => {
  await openLibrary(page, { templates: { ...TWO.templates, user: [BROKEN, EDITOR, OTHER] } });
  await newButton(page).click();
  const from = newDialog(page).getByRole("combobox", { name: "Start from", exact: true });
  await expect(from.locator("option")).toHaveText(["Blank", "Night Shift", "editor", "other/"]);
  // One that stops loading while it is chosen is not chosen any more.
  await from.selectOption({ label: "other/" });
  await changeTemplates(page, { user: [EDITOR, { ...OTHER, refuse: "its file is empty" }] });
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(from.locator("option")).toHaveText(["Blank", "Night Shift", "editor"]);
  await expect(from.locator("option:checked")).toHaveText("Blank");
  // And what is asked for is what is seen.
  await titleIn(newDialog(page)).fill("Late Shift");
  await newDialog(page).getByRole("button", { name: "Create", exact: true }).click();
  await expect(section(page, "Buttons")).toHaveAttribute("aria-current", "page");
  expect(await argsOf(page, "create_template")).toEqual([{ title: "Late Shift", game: "", from: null }]);
});

test("the focus does not leave the dialog of a new one", async ({ page }) => {
  await openLibrary(page);
  await newButton(page).click();
  const cancel = newDialog(page).getByRole("button", { name: "Cancel", exact: true });
  await expect(titleIn(newDialog(page))).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(cancel).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(titleIn(newDialog(page))).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(gameIn(newDialog(page))).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await expect(cancel, "there is nothing to create yet").toBeFocused();
});

test("staying goes back to what was written of the new one", async ({ page }) => {
  await openWithChanges(page);
  await createOne(page, "Late Shift", { game: "Palworld", from: "other/" });
  await question(page).getByRole("button", { name: "Stay here", exact: true }).click();
  await expect(titleIn(newDialog(page))).toHaveValue("Late Shift");
  await expect(gameIn(newDialog(page))).toHaveValue("Palworld");
  await expect(newDialog(page).locator("option:checked")).toHaveText("other/");
});

test("one that could not be made says why, and leaves all as it was", async ({ page }) => {
  await openLibrary(page);
  await newButton(page).click();
  await titleIn(newDialog(page)).fill("Late Shift");
  await newDialog(page).getByRole("combobox", { name: "Start from", exact: true }).selectOption({ label: "other/" });
  await changeTemplates(page, { user: [EDITOR] });
  await newDialog(page).getByRole("button", { name: "Create", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("is no longer in its folder");
  await expect(newDialog(page)).toHaveCount(0);
  await expect(section(page, "Templates")).toHaveAttribute("aria-current", "page");
  await expect(rows(page, "My templates")).toHaveCount(1);
});

test("what is said of a new one goes with the next thing that is done", async ({ page }) => {
  await openLibrary(page);
  await createOne(page, "Night Shift");
  await expect(section(page, "Buttons")).toHaveAttribute("aria-current", "page");
  await expect(said(page, "There was already a template called Night Shift: the new one is Night Shift 2.")).toBeInViewport({ ratio: 1 });
  await section(page, "Templates").click();
  await expect(said(page, "Night Shift 2")).toHaveCount(0);

  await emitLocked(page, true);
  await createOne(page, "Night Shift");
  await expect(said(page, "the new one is Night Shift 3. Night Shift 3 is in your templates. Unlock the panel")).toBeVisible();
  await duplicate(row(page, "My templates", "editor")).click();
  await expect(said(page, "Night Shift 3")).toHaveCount(0);
});

/** The button that deletes the template of a row, and the question before it. */
const remove = (of: Locator): Locator => of.getByRole("button", { name: /^Delete\b/ });
const deleteDialog = (page: Page, label: string): Locator =>
  page.getByRole("dialog", { name: new RegExp(`^Delete\\b.*\\b${label}\\b.*\\?$`) });
const confirmDelete = (page: Page, label: string): Locator => remove(deleteDialog(page, label));

/** Asks to delete the template `label`, and says yes. */
async function deleteOne(page: Page, label: string, name = label.replace("/", "")): Promise<void> {
  await remove(row(page, "My templates", label)).click();
  await confirmDelete(page, name).click();
}

/** The one of the game on the panel, or `editor`; the user chose `editor`, and the chat has `other/`. */
const inGame = (template: string): FakeOptions => ({
  templates: { ...TWO.templates, user: [EDITOR, OTHER, { key: "raid/", label: "Raid", game: "Palworld" }] },
  applications: {
    saved: [
      { program: "game.exe", name: "The game", template },
      { program: "chat.exe", name: "The chat", template: "other/" },
    ],
  },
});

test("the_question_says_what_will_happen", async ({ page }) => {
  await openWithChanges(page, inGame("other/"));
  // Those of Plinth stay.
  await expect(remove(row(page, "Built-in", "Night Shift"))).toHaveCount(0);

  // On the panel, with changes, and no application has it.
  await remove(row(page, "My templates", "editor")).click();
  const mine = deleteDialog(page, "editor");
  await expect(mine).toContainText(/\bon the panel\b/i);
  await expect(mine).toContainText(/\bunsaved changes\b/i);
  await expect(mine).toContainText("Recycle Bin");
  await expect(mine).not.toContainText("The game");
  // It is said here, and not asked again.
  await expect(question(page)).toHaveCount(0);
  await mine.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);

  // Somewhere else, with two applications: the changes are not of it.
  await remove(row(page, "My templates", "other/")).click();
  const used = deleteDialog(page, "other");
  for (const name of ["The game", "The chat"]) await expect(used).toContainText(name);
  await expect(used).not.toContainText(/\bon the panel\b/i);
  await expect(used).not.toContainText(/\bunsaved changes\b/i);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);

  // Nothing was done, and what was changed is there.
  expect(await argsOf(page, "delete_template")).toEqual([]);
  await expect(rows(page, "My templates")).toHaveCount(3);
  await expectTheDraft(page);
});

test("it_says_the_applications_do_not_come_back", async ({ page }) => {
  await openLibrary(page, inGame("other/"));
  await remove(row(page, "My templates", "Raid")).click();
  expect(comesBackWithout(await deleteDialog(page, "Raid").innerText()), "nobody has it").toBe(false);
  await page.keyboard.press("Escape");

  await remove(row(page, "My templates", "other/")).click();
  expect(comesBackWithout(await deleteDialog(page, "other").innerText())).toBe(true);
  await confirmDelete(page, "other").click();
  await expect(row(page, "My templates", "other/")).toHaveCount(0);
  expect(await argsOf(page, "delete_template")).toEqual([{ key: "other/", forGood: false }]);
  await section(page, "Applications").click();
  const applications = page.getByRole("region", { name: "Applications", exact: true });
  await expect(applications).toBeVisible();
  for (const name of ["The game", "The chat"]) await expect(applications.getByText(name)).toHaveCount(0);

  // Restored, which tells nobody: it is there once the window has the focus again, and nobody has it.
  await section(page, "Templates").click();
  await expect(rows(page, "My templates")).toHaveCount(2);
  await changeTemplates(page, { user: [EDITOR, OTHER] });
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(row(page, "My templates", "other/")).toContainText("V Rising");
  await expect(row(page, "My templates", "other/")).not.toContainText("Used by");
});

test("without_a_bin_it_asks_again", async ({ page }) => {
  await openWithChanges(page, { ...inGame("other/"), bin: "none" });
  await deleteOne(page, "editor");
  const again = deleteDialog(page, "editor");
  await expect(again).toContainText(/\b(for good|permanently)\b/i);
  await expect(page.getByRole("dialog")).toHaveCount(1);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await again.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expectTheDraft(page);
  expect(await argsOf(page, "delete_template")).toEqual([{ key: "editor.yaml", forGood: false }]);

  // Asked anew it is the first question again; and with a second yes it is gone.
  await section(page, "Templates").click();
  await remove(row(page, "My templates", "Raid")).click();
  await expect(deleteDialog(page, "Raid")).not.toContainText(/\b(for good|permanently)\b/i);
  await confirmDelete(page, "Raid").click();
  await expect(deleteDialog(page, "Raid")).toContainText(/\b(for good|permanently)\b/i);
  await confirmDelete(page, "Raid").click();
  await expect(row(page, "My templates", "Raid")).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect((await argsOf(page, "delete_template")).slice(1)).toEqual([
    { key: "raid/", forGood: false },
    { key: "raid/", forGood: true },
  ]);
});

test("deleting_the_one_with_changes_lets_them_go", async ({ page }) => {
  await openWithChanges(page);
  await deleteOne(page, "editor");
  await expect(row(page, "My templates", "editor")).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  // The panel goes to `Night Shift`, and so do the buttons, with nothing to undo or to save.
  await expect(row(page, "Built-in", "Night Shift")).toContainText(MARK);
  await expect(picker(page)).toHaveValue("builtin:desktop/");
  await section(page, "Buttons").click();
  await onPanel(page, "Map").click();
  await expect(keyOfMap(page)).toHaveText("M");
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeDisabled();
  await expect(page.locator(".editor__other")).toHaveCount(0);
  await section(page, "Templates").click();
  await put(row(page, "My templates", "other/")).click();
  await expect(row(page, "My templates", "other/")).toContainText(MARK);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await argsOf(page, "save_edit")).toEqual([]);
  expect((await argsOf(page, "editor_unsaved")).at(-1)).toEqual({ unsaved: false });
});

test("deleting_another_keeps_the_draft", async ({ page }) => {
  await openWithChanges(page);
  await deleteOne(page, "other/");
  await expect(row(page, "My templates", "other/")).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expectTheDraft(page);
});

for (const [what, bin, says] of [
  ["one that could not be deleted is still there, and why is said", { fails: "The file is in use. (0x80070020)" }, "`editor` could not be deleted: The file is in use. (0x80070020)"],
  ["a no to Windows leaves it there, and there is nothing to say", "kept", null],
] as const) {
  test(what, async ({ page }) => {
    await openWithChanges(page, { ...inGame("editor.yaml"), bin });
    await deleteOne(page, "editor");
    await expect.poll(async () => (await argsOf(page, "delete_template")).length).toBe(1);
    await expect(page.getByRole("dialog")).toHaveCount(0);
    if (says === null) await expect(page.getByRole("alert")).toHaveCount(0);
    else await expect(page.getByRole("alert")).toHaveText(asRead(says));
    await expect(row(page, "My templates", "editor")).toContainText(MARK);
    await expect(row(page, "My templates", "editor")).toContainText("Used by The game");
    await expectTheDraft(page);
  });
}

test("one on a locked panel is not deleted, and it is said", async ({ page }) => {
  await openWithChanges(page);
  await remove(row(page, "My templates", "editor")).click();
  // It is locked while the question is open.
  await emitLocked(page, true);
  await confirmDelete(page, "editor").click();
  await expect(page.getByRole("alert")).toHaveText(asRead("`editor` is on the panel, which is locked: unlock it to delete it."));
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  // Another one can be.
  await deleteOne(page, "other/");
  await expect(row(page, "My templates", "other/")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expectTheDraft(page);
});

test("deleting the choice behind an application leaves the panel, and says what comes after", async ({ page }) => {
  await openLibrary(page, inGame("raid/"));
  await emitInUse(page, "game.exe");
  await expect(row(page, "My templates", "Raid")).toContainText(MARK);
  await remove(row(page, "My templates", "other/")).click();
  await expect(deleteDialog(page, "other")).not.toContainText("Night Shift");
  await page.keyboard.press("Escape");

  await remove(row(page, "My templates", "editor")).click();
  await expect(deleteDialog(page, "editor")).toContainText("Night Shift");
  await confirmDelete(page, "editor").click();
  await expect(row(page, "My templates", "editor")).toHaveCount(0);
  await expect(row(page, "My templates", "Raid")).toContainText(MARK);
  await expect(line(page)).not.toContainText("editor");
  await emitInUse(page, null);
  await expect(row(page, "Built-in", "Night Shift")).toContainText(MARK);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("the applications that could not be taken from it are told", async ({ page }) => {
  const why = "applications.json could not be written: the disk is full";
  const options = inGame("other/");
  await openLibrary(page, { ...options, applications: { ...options.applications, refuse: why } });
  await deleteOne(page, "other/");
  await expect(row(page, "My templates", "other/")).toHaveCount(0);
  const told = library(page).or(page.locator(".settings-window")).getByText(why).first();
  await expect(told).toBeInViewport();
  for (const name of ["The game", "The chat"]) {
    await expect(page.getByRole("alert").or(page.getByRole("status")).filter({ hasText: name })).toBeInViewport({ ratio: 1 });
  }
});

/** Nothing of what it says is looked at to delete it. */
test("one that does not load can be deleted, and so can one with a title in several languages", async ({ page }) => {
  const titled: FakeTemplate = { key: "mist/", label: "霧の谷" };
  await openLibrary(page, { templates: { ...TWO.templates, user: [BROKEN, EDITOR, titled] } });
  await expect(remove(row(page, "My templates", "broken (invalid)"))).toBeEnabled();
  await remove(row(page, "My templates", "broken (invalid)")).click();
  await remove(page.getByRole("dialog")).click();
  await expect(rows(page, "My templates")).toHaveCount(2);
  await remove(row(page, "My templates", "霧の谷")).click();
  await expect(page.getByRole("dialog", { name: /霧の谷/ })).toBeVisible();
  await remove(page.getByRole("dialog")).click();
  await expect(rows(page, "My templates")).toHaveCount(1);
  expect(await argsOf(page, "delete_template")).toEqual([
    { key: "broken.yaml", forGood: false },
    { key: "mist/", forGood: false },
  ]);
});

/** A copy of `other/` that takes its time, and then what waits for it. */
async function whileItCopies(page: Page, ask: () => Promise<void>, wait: () => Promise<void>, then: () => Promise<void>): Promise<void> {
  await holdAnswers(page, "duplicate_template");
  await duplicate(row(page, "My templates", "other/")).click();
  await expect.poll(() => heldAnswers(page, "duplicate_template")).toBe(1);
  await ask();
  await wait();
  await letAnswerGo(page, "duplicate_template", 0);
  await then();
}

/** What is said yes to is done: a dialog that closed with nothing done would tell nobody. */
test("a new one waits for what is being done", async ({ page }) => {
  await openLibrary(page);
  const create = newDialog(page).getByRole("button", { name: "Create", exact: true });
  await whileItCopies(
    page,
    async () => {
      await newButton(page).click();
      await titleIn(newDialog(page)).fill("Late Shift");
    },
    async () => {
      await expect(create).toBeDisabled();
      await titleIn(newDialog(page)).press("Enter");
      await expect(newDialog(page)).toBeVisible();
      expect(await argsOf(page, "create_template")).toEqual([]);
      await expect(titleIn(newDialog(page))).toHaveValue("Late Shift");
    },
    async () => {
      await expect(create).toBeEnabled();
      await create.click();
    },
  );
  await expect(picker(page)).toHaveValue("Late Shift/");
  expect(await argsOf(page, "create_template")).toEqual([{ title: "Late Shift", game: "", from: null }]);
});

test("one is deleted once what is being done ends", async ({ page }) => {
  await openLibrary(page);
  await whileItCopies(
    page,
    () => remove(row(page, "My templates", "editor")).click(),
    async () => {
      await expect(deleteDialog(page, "editor")).toBeVisible();
      await expect(confirmDelete(page, "editor")).toBeDisabled();
      expect(await argsOf(page, "delete_template")).toEqual([]);
    },
    async () => {
      await expect(confirmDelete(page, "editor")).toBeEnabled();
      await confirmDelete(page, "editor").click();
    },
  );
  await expect(row(page, "My templates", "editor")).toHaveCount(0);
  expect(await argsOf(page, "delete_template")).toEqual([{ key: "editor.yaml", forGood: false }]);
});

/** Windows may take a while with many pictures: until it answers, the question is there and is not sent twice. */
test("one that is being deleted is not asked for again", async ({ page }) => {
  await openLibrary(page);
  await holdAnswers(page, "delete_template");
  await deleteOne(page, "other/");
  await expect.poll(() => heldAnswers(page, "delete_template")).toBe(1);
  await expect(confirmDelete(page, "other")).toBeDisabled();
  await page.keyboard.press("Enter");
  await letAnswerGo(page, "delete_template", 0);
  await expect(row(page, "My templates", "other/")).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await argsOf(page, "delete_template")).toHaveLength(1);
});

/** The answer of the bin comes before the second click of two in a row, which would say yes to what nobody has read. */
test("two clicks in a row do not delete it for good, nor does Enter held down", async ({ page }) => {
  await openLibrary(page, { ...TWO, bin: "none" });
  await remove(row(page, "My templates", "other/")).click();
  await confirmDelete(page, "other").dblclick();
  await expect(deleteDialog(page, "other")).toContainText(/\bpermanently\b/i);
  await expect(confirmDelete(page, "other")).toBeEnabled();
  await page.keyboard.press("Escape");

  await remove(row(page, "My templates", "other/")).click();
  await confirmDelete(page, "other").focus();
  await page.keyboard.down("Enter");
  await expect(deleteDialog(page, "other")).toContainText(/\bpermanently\b/i);
  await page.keyboard.down("Enter");
  await page.keyboard.up("Enter");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(row(page, "My templates", "other/")).toHaveCount(1);
  const once = { key: "other/", forGood: false };
  expect(await argsOf(page, "delete_template")).toEqual([once, once]);
});

/** It would say that it was left, and it is not. */
test("one that is being deleted cannot be left, and the focus stays", async ({ page }) => {
  await openLibrary(page, { ...TWO, bin: "none" });
  await holdAnswers(page, "delete_template");
  await deleteOne(page, "other/");
  const dialog = deleteDialog(page, "other");
  await expect(dialog.getByRole("button", { name: "Cancel", exact: true })).toBeDisabled();
  for (const key of ["Escape", "Escape", "Tab", "Shift+Tab", "Escape"]) await page.keyboard.press(key);
  await expect(dialog).toBeVisible();
  await letAnswerGo(page, "delete_template", 0);
  await expect(dialog).toContainText(/\bpermanently\b/i);
  await expect(dialog.getByRole("button", { name: "Cancel", exact: true })).toBeFocused();
});

test("once it is deleted the focus is in the templates", async ({ page }) => {
  await openLibrary(page);
  await deleteOne(page, "other/");
  await expect(row(page, "My templates", "other/")).toHaveCount(0);
  await expect(newButton(page)).toBeFocused();
});

/** What the question says is what there is on the panel then. */
test("the question says which one the panel changes to", async ({ page }) => {
  const asks = async (label: string, next: string) => {
    await remove(row(page, "My templates", label)).click();
    await expect(deleteDialog(page, label.replace("/", ""))).toContainText(`will change to ${next}.`);
    await confirmDelete(page, label.replace("/", "")).click();
    await expect(row(page, "My templates", label)).toHaveCount(0);
    await expect(rows(page, "My templates").or(rows(page, "Built-in")).filter({ hasText: next })).toContainText(MARK);
  };
  await openLibrary(page, inGame("raid/"));
  await emitInUse(page, "game.exe");
  await expect(row(page, "My templates", "Raid")).toContainText(MARK);
  // That of the application, and then that of the user.
  await asks("Raid", "editor");
  await asks("editor", "Night Shift");
});

test("the focus does not leave the question of deleting one, and goes back to its row", async ({ page }) => {
  await openLibrary(page);
  await remove(row(page, "My templates", "other/")).click();
  const dialog = deleteDialog(page, "other");
  await expect(dialog.locator(":focus")).toHaveCount(1);
  for (const key of ["Tab", "Tab", "Tab", "Shift+Tab", "Shift+Tab", "Shift+Tab"]) {
    await page.keyboard.press(key);
    await expect(dialog.locator(":focus"), key).toHaveCount(1);
  }
  await page.keyboard.press("Escape");
  await expect(remove(row(page, "My templates", "other/"))).toBeFocused();
});

/** Six templates: one on the panel, one that does not load, and some with applications. */
const SIX: FakeOptions = {
  templates: {
    active: { key: "mist/", label: "mist/" },
    builtin: [DESKTOP, { key: "builtin:features.yaml", label: "Features", game: "Windows" }, { key: "builtin:v-rising/", label: "V Rising", game: "V Rising" }],
    user: [BROKEN, { key: "mist/", label: "mist/", game: "Enshrouded" }, { key: "my desktop/", label: "my desktop/" }],
  },
  applications: {
    saved: [
      { program: "enshrouded.exe", name: "Enshrouded", template: "mist/" },
      { program: "vrising.exe", name: "V Rising", template: "builtin:v-rising/" },
      { program: "discord.exe", name: "Discord", template: "builtin:v-rising/" },
    ],
  },
};

for (const { tag } of LANGUAGES) {
  test(`the menu and the templates are whole, and nothing scrolls, in ${tag}`, async ({ page }) => {
    await installFakeBackend(page, {
      language: { system: tag, offered: LANGUAGES },
      ...SIX,
    });
    await page.goto(`/?lang=${tag}#settings`);
    // Nothing is looked for by its text: it is in another language.
    const entries = page.locator(".settings-window__menu button");
    await expect(entries).toHaveCount(5);
    await entries.nth(1).click();
    await expect(page.locator(".template-row")).toHaveCount(6);
    await expect(page.locator("html")).toHaveAttribute("lang", tag);
    expect(await page.evaluate(drawnWrong)).toEqual([]);

    // With a row open to give it a title, too.
    const { duplicateOne } = CATALOGUES[tag].library;
    await page.getByRole("button", { name: duplicateOne("V Rising"), exact: true }).click();
    await expect(page.locator(".template-row")).toHaveCount(7);
    await expect(page.locator(".template-row").getByRole("textbox").first()).toHaveValue("V Rising 2");
    expect(await page.evaluate(drawnWrong)).toEqual([]);
  });
}

/** The letters of Windows are somewhat wider than these: what is drawn has to have room for them. */
const widenLetters = (page: Page) => page.addStyleTag({ content: "* { letter-spacing: 0.04em !important; }" });

for (const { tag } of LANGUAGES) {
  test(`a new template is asked for and told of whole in ${tag}`, async ({ page }) => {
    const { library: texts } = CATALOGUES[tag];
    /** As long as a title can be, in the letters of the language. */
    const longest = [...`${texts.newOne}${/\p{Script=Han}|\p{Script=Katakana}/u.test(texts.newOne) ? "" : " "}`.repeat(40)].slice(0, 40).join("").replace(/ $/, "n");
    await installFakeBackend(page, {
      language: { system: tag, offered: LANGUAGES },
      ...SIX,
      templates: { ...SIX.templates, user: [...(SIX.templates?.user ?? []), { key: "long/", label: longest, game: longest }] },
    });
    await page.goto(`/?lang=${tag}#settings`);
    await page.locator(".settings-window__menu button").nth(1).click();
    await page.getByRole("button", { name: texts.newOne, exact: true }).click();
    const dialog = page.getByRole("dialog", { name: texts.newOne, exact: true });
    const [title, newGame] = [dialog.getByRole("textbox").nth(0), dialog.getByRole("textbox").nth(1)];
    const from = dialog.getByRole("combobox");
    await widenLetters(page);
    expect(await page.evaluate(drawnWrong)).toEqual([]);

    // With all it can say: a title that is too long, by one letter.
    await title.fill(`${longest}n`);
    await newGame.fill(longest);
    await from.selectOption({ label: longest });
    await expect(dialog.getByRole("status")).toHaveText(texts.titleTooLong);
    expect(await page.evaluate(drawnWrong)).toEqual([]);
    const box = await dialog.boundingBox();
    expect(box?.height).toBeLessThan(560);

    // With the list open, which goes over it, all is where it was.
    await from.click();
    await expect(dialog.locator("select:open")).toHaveCount(1);
    expect(await page.evaluate(drawnWrong)).toEqual([]);
    expect(await dialog.boundingBox()).toEqual(box);

    // The title is taken: what it got is said, in the buttons too.
    await title.fill(longest);
    await dialog.getByRole("button", { name: texts.create, exact: true }).click();
    await expect(page.locator(".editor")).toBeVisible();
    await expect(page.locator(".settings-window__made")).toContainText(longest);
    // The template at the head of the window ends in an ellipsis when it is as long as this, wherever it comes from.
    const wrong = (await page.evaluate(drawnWrong)).filter((one) => !one.startsWith(".settings-window__select"));
    expect(wrong).toEqual([]);
  });
}

for (const { tag } of LANGUAGES) {
  test(`deleting a template is asked whole in ${tag}`, async ({ page }) => {
    const longest = [..."Late Shift of the mist ".repeat(2)].slice(0, 40).join("").replace(/ $/, "n");
    const long = { key: "long/", label: longest, game: longest };
    await installFakeBackend(page, {
      language: { system: tag, offered: LANGUAGES },
      bin: "none",
      templates: { active: { key: "long/", label: longest }, builtin: [DESKTOP], user: [long] },
      applications: { saved: ["Enshrouded", "V Rising", "Discord"].map((name) => ({ program: `${name}.exe`, name, template: "long/" })) },
    });
    await page.goto(`/?lang=${tag}#settings`);
    await page.locator(".settings-window__menu button").nth(1).click();
    // Nothing is looked for by its text: it is in another language. The last thing of a row is this.
    await page.locator(".template-row").first().getByRole("button").last().click();
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText(longest);
    await widenLetters(page);
    expect(await page.evaluate(drawnWrong)).toEqual([]);
    const first = await dialog.innerText();
    for (const name of ["Enshrouded", "V Rising", "Discord"]) expect(first).toContain(name);

    // And that it cannot go to the bin: the button that goes on is the one that is not `Cancel`.
    await dialog.getByRole("button").filter({ hasNotText: CATALOGUES[tag].library.cancel }).click();
    await expect.poll(async () => (await dialog.innerText()) !== first).toBe(true);
    await expect(dialog).toContainText(longest);
    expect(await page.evaluate(drawnWrong)).toEqual([]);
  });
}

/** A title as long as it can be. */
const LONGEST = "Late Shift of the mist, for the hunters";
const lastDay = (n: number): FakeTemplate => ({ key: `old-${n}/`, label: `The last day of the village ${n}`, game: "V Rising" });

for (const { tag } of LANGUAGES) {
  test(`nothing_is_cut_in_the_library in ${tag}`, async ({ page, context }) => {
    test.setTimeout(60_000);
    const { library: texts } = CATALOGUES[tag];
    const applications = {
      saved: ["Enshrouded", "V Rising", "Discord"].map((name) => ({ program: `${name}.exe`, name, template: "editor.yaml" })),
    };
    const mine: FakeTemplate = { ...EDITOR, label: LONGEST, game: LONGEST };
    /** The templates in `tag`, with the letters of Windows and, if it is said, with a change not saved in that of the buttons. */
    const openIn = async (one: Page, options: FakeOptions, changed = false) => {
      await widenFromTheStart(one, tag);
      await giveWindow(one);
      await installFakeBackend(one, { language: { system: tag, offered: LANGUAGES }, applications, ...options });
      await one.goto(`/?lang=${tag}#settings`);
      const entries = one.locator(".settings-window__menu button");
      await expect(entries).toHaveCount(5);
      await leaveSection(one);
      if (changed) {
        await entries.nth(2).click();
        await one.locator('.editor-panel [data-button="map"]').click();
        await one.locator(".editor__name").fill("Atlas");
        await expect(one.locator(".editor__save")).toBeEnabled();
      }
      await entries.nth(1).click();
      await expect(one.locator(".template-row").first()).toBeVisible();
    };
    const looksRight = (one: Page, what: string) => expectFits(one, `${tag}: Templates, ${what}`);

    await test.step("more templates than fit: only their list scrolls", async () => {
      const many = Array.from({ length: 30 }, (_, n) => lastDay(n));
      await openIn(page, { templates: { active: { key: mine.key, label: LONGEST }, builtin: [DESKTOP], user: [mine, BROKEN, ...many] } });
      const list = page.locator(".library__groups");
      expect(await list.evaluate((one) => one.scrollHeight > one.clientHeight)).toBe(true);
      await looksRight(page, "the list");
      // What makes one, and what is done with all, are in sight wherever the list is.
      await page.locator(".template-row").last().scrollIntoViewIfNeeded();
      await expect(page.locator(".template-row").last()).toBeInViewport({ ratio: 1 });
      await expect(page.locator(".library__new")).toBeInViewport({ ratio: 1 });
      for (const one of await page.locator(".library > .settings-window__buttons button").all()) await expect(one).toBeInViewport({ ratio: 1 });
      await looksRight(page, "the end of the list");
      // The row that opens in the middle of it.
      await page.getByRole("button", { name: texts.renameOne(lastDay(12).label), exact: true }).click();
      await expect(page.locator(".template-row").getByRole("textbox").first()).toBeInViewport({ ratio: 1 });
      await looksRight(page, "a row being given a title");
    });

    await test.step("a new one, with all it can say", async () => {
      await page.getByRole("button", { name: texts.newOne, exact: true }).click();
      const dialog = page.getByRole("dialog", { name: texts.newOne, exact: true });
      await dialog.getByRole("textbox").nth(0).fill(`${LONGEST}, too long`);
      await dialog.getByRole("textbox").nth(1).fill(LONGEST);
      await dialog.getByRole("combobox").selectOption({ label: LONGEST });
      await expect(dialog.getByRole("status")).toHaveText(texts.titleTooLong);
      for (const one of await dialog.getByRole("button").all()) await expect(one).toBeInViewport({ ratio: 1 });
      await looksRight(page, "a new one");
    });

    // All that can be said of deleting one: it is on the panel or was chosen behind that of an application, applications
    // have it and it has changes; and then that it cannot go to the bin.
    for (const [what, templates] of [
      ["the one on the panel", { active: { key: mine.key, label: LONGEST }, builtin: [DESKTOP], user: [mine, OTHER] }],
      [
        "the one chosen, behind another",
        { active: { key: OTHER.key, label: OTHER.label }, waiting: { key: mine.key, label: LONGEST }, app: "Palworld", builtin: [DESKTOP], user: [mine, OTHER] },
      ],
    ] as [string, NonNullable<FakeOptions["templates"]>][]) {
      await test.step(`deleting ${what}`, async () => {
        const one = await context.newPage();
        const isShown = templates.active?.key === mine.key;
        await openIn(one, { bin: "none", templates }, isShown);
        await one.getByRole("button", { name: texts.deleteOne(LONGEST), exact: true }).click();
        const dialog = one.getByRole("dialog");
        const lines = dialog.getByRole("listitem");
        // Where it is, who has it, its changes if it has them, and the bin.
        await expect(lines).toHaveCount(isShown ? 4 : 3);
        await expect(lines.last()).toHaveText(asRead(texts.toBinUsed));
        const buttons = dialog.getByRole("button");
        for (const button of await buttons.all()) await expect(button).toBeInViewport({ ratio: 1 });
        await looksRight(one, `deleting ${what}`);
        await buttons.last().click();
        await expect(lines.first()).toHaveText(asRead(texts.noBin));
        await expect(buttons.last()).toHaveText(texts.deleteForGood);
        for (const button of await buttons.all()) await expect(button).toBeInViewport({ ratio: 1 });
        await looksRight(one, `deleting ${what} for good`);
        await one.close();
      });
    }
  });
}

test("the window is as large for thirty templates as for three, and for a long name as for a short one", async ({ context }) => {
  const sizes: Record<string, Size> = {};
  for (const [what, count, name] of [
    ["few", 3, "Mist"],
    ["many", 30, "Mist"],
    ["long names", 3, "W".repeat(40)],
  ] as const) {
    const page = await context.newPage();
    await giveWindow(page);
    const user = Array.from({ length: count }, (_, n): FakeTemplate => ({ key: `one-${n}/`, label: `${name.slice(0, 37)} ${n}`, game: name }));
    await openLibrary(page, { templates: { active: user[0], builtin: [DESKTOP], user } });
    await expect(rows(page, "My templates")).toHaveCount(count);
    await settled(page);
    sizes[what] = await sizeOf(page);
    // The long ones are read whole by pointing at them, but for the one at the head, which ends in an ellipsis.
    const wrong = (await page.evaluate(drawnWrong)).filter((one) => !one.startsWith(".settings-window__select"));
    expect(wrong).toEqual([]);
    await page.close();
  }
  expect(sizes).toEqual({ few: sizes.few, many: sizes.few, "long names": sizes.few });
});

/** The pages of the template in the buttons, and what is in them. */
const inPages = (page: Page): Locator => page.getByRole("region", { name: "Pages and folders", exact: true });
const inTree = (page: Page, name: string): Locator => inPages(page).getByRole("treeitem", { name: new RegExp(`^${name}\\b`) });
const buttonOf = (of: Page | Locator, name: string | RegExp): Locator => of.getByRole("button", { name, exact: true });

/**
 * From a template that is not there to one with a page, a folder, a theme and a background, saved, with another title, and
 * gone: nothing is pressed but keys, and after each the focus is on something that is there and is seen.
 */
test("everything_is_done_with_the_keyboard", async ({ page }) => {
  test.setTimeout(120_000);
  const colour = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciLz4=";
  await openLibrary(page, { ...TWO, bin: "none", editor: { picks: [{ name: "fire.svg", uri: colour, width: 8, height: 8 }] } });

  await test.step("a new one is made from another", async () => {
    await enterOn(page, newButton(page), "New template");
    await expect(titleIn(newDialog(page))).toBeFocused();
    await page.keyboard.type("Fog");
    const from = newDialog(page).getByRole("combobox", { name: "Start from", exact: true });
    await tabTo(page, from, "Start from");
    // The first letters of its name choose it.
    await page.keyboard.type("other");
    await expect(from).toHaveValue("other/");
    await enterOn(page, buttonOf(newDialog(page), "Create"), "Create");
    await expect(newDialog(page)).toHaveCount(0);
    await expect(picker(page)).toHaveValue("Fog/");
    await expect(onPanel(page, "Chart")).toBeVisible();
    await expectFocus(page, "the new one opens in the buttons");
  });

  const pane = inPages(page);
  const name = pane.getByRole("textbox");
  const chosen = pane.locator('[role=treeitem][aria-selected="true"]');
  /** Goes to the first thing of the tree, which is the whole template. */
  const goToTree = async () => {
    await tabTo(page, buttonOf(pane, "Back to the button"), "what closes the pages");
    await page.keyboard.press("Tab");
    // Those that move a page are in the way: from one of them, what has it is just before.
    if (!(await page.evaluate(() => document.activeElement?.matches("[role=treeitem]")))) await page.keyboard.press("Shift+Tab");
    await page.keyboard.press("Home");
    await expect(inTree(page, "The whole template")).toBeFocused();
    await expectFocus(page, "Home in the tree");
  };
  const asked = page.getByRole("dialog", { name: /^Delete .*\?$/ });

  await test.step("a page is added, moved, renamed and taken away", async () => {
    await enterOn(page, buttonOf(page, "Pages"), "Pages");
    await enterOn(page, buttonOf(pane, "Add a page"), "Add a page");
    await expect(name).toBeFocused();
    await page.keyboard.type("Fishing");
    await expect(name).toHaveValue("Fishing");
    await enterOn(page, buttonOf(inTree(page, "Fishing"), "Move Fishing up"), "Move Fishing up");
    await expectFocus(page, "moving it up");
    await expect(page.getByRole("tab").nth(1)).toHaveText("Fishing");
    await tabTo(page, name, "its name");
    await page.keyboard.press("End");
    await page.keyboard.type(" pond");
    await expect(inTree(page, "Fishing pond")).toHaveCount(1);
    await enterOn(page, buttonOf(pane, "Delete the page"), "Delete the page");
    await expect(asked).toBeVisible();
    await page.keyboard.press("Escape");
    await expectFocus(page, "not deleting it");
    await expect(buttonOf(pane, "Delete the page")).toBeFocused();
    await page.keyboard.press("Enter");
    await enterOn(page, buttonOf(asked, "Delete"), "Delete");
    await expect(inTree(page, "Fishing")).toHaveCount(0);
    await expectFocus(page, "the page is gone");
    await expect(chosen).toBeFocused();
  });

  await test.step("a folder is added, renamed and taken away", async () => {
    await goToTree();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await expectFocus(page, "choosing the first page");
    await enterOn(page, buttonOf(pane, "Add a folder"), "Add a folder");
    await expect(name).toBeFocused();
    await page.keyboard.type("Spells");
    await enterOn(page, buttonOf(pane, "Stays open"), "Stays open");
    await enterOn(page, buttonOf(pane, "Add a page inside"), "Add a page inside");
    await expect(name).toBeFocused();
    await page.keyboard.type("Fire");
    await tabTo(page, chosen, "the page inside");
    await page.keyboard.press("ArrowLeft");
    await page.keyboard.press("Enter");
    await expectFocus(page, "choosing the folder");
    await expect(name).toHaveValue("Spells");
    await enterOn(page, buttonOf(pane, "Delete the folder"), "Delete the folder");
    await enterOn(page, buttonOf(asked, "Delete"), "Delete");
    await expect(inTree(page, "Spells")).toHaveCount(0);
    await expectFocus(page, "the folder is gone");
    await page.keyboard.press("Control+KeyZ");
    await expect(inTree(page, "Spells")).toHaveCount(1);
    await expectFocus(page, "the folder is back");
  });

  await test.step("a theme and a background are chosen", async () => {
    await goToTree();
    await page.keyboard.press("Enter");
    await expectFocus(page, "choosing the whole template");
    await tabTo(page, pane.getByRole("radio", { checked: true }), "the themes");
    await page.keyboard.press("ArrowRight");
    await expectFocus(page, "another theme");
    await expect(pane.getByRole("radio", { name: "Neon", exact: true })).toBeChecked();
    await enterOn(page, buttonOf(pane, "Choose an image…"), "Choose an image…");
    await expect(pane).toContainText("fire.svg");
    await enterOn(page, buttonOf(pane, "Only behind the pages"), "Only behind the pages");
    await enterOn(page, buttonOf(pane, "Remove"), "Remove");
    await expect(pane).not.toContainText("fire.svg");
    await expectFocus(page, "without it");
    await enterOn(page, buttonOf(page, "Undo"), "Undo");
    await expect(pane).toContainText("fire.svg");
    await enterOn(page, buttonOf(page, "Redo"), "Redo");
    await expectFocus(page, "with nothing left to do again");
  });

  await test.step("it is saved", async () => {
    // Its page inside has its way back, so nothing is missing.
    await enterOn(page, buttonOf(page, "Save"), "Save");
    await expect(page.locator(".editor__status")).toHaveText("Saved. The panel has it now.");
    await expectFocus(page, "it is saved");
    expect(await argsOf(page, "save_edit")).toMatchObject([{ key: "Fog/", draft: { theme: { base: "neon" } } }]);
  });

  await test.step("it is given another title, and deleted", async () => {
    await enterOn(page, section(page, "Templates"), "Templates");
    await enterOn(page, rename(row(page, "My templates", "Fog")), "Rename Fog");
    await expect(titleIn(library(page))).toBeFocused();
    await page.keyboard.press("End");
    await page.keyboard.type(" horn");
    await page.keyboard.press("Enter");
    const mine = row(page, "My templates", "Fog horn");
    await expect(mine).toHaveCount(1);
    await expectFocus(page, "it has another title");
    await enterOn(page, remove(mine), "Delete Fog horn");
    const dialog = deleteDialog(page, "Fog horn");
    await expect(buttonOf(dialog, "Cancel"), "what deletes nothing").toBeFocused();
    await enterOn(page, dialog.locator(".delete-template__yes"), "Delete");
    // There is no bin: it is asked again, and again it is `Cancel` that has the focus.
    await expect(buttonOf(dialog, "Delete permanently")).toBeVisible();
    await expect(buttonOf(dialog, "Cancel")).toBeFocused();
    await enterOn(page, buttonOf(dialog, "Delete permanently"), "Delete permanently");
    await expect(mine).toHaveCount(0);
    await expectFocus(page, "it is deleted");
  });
});

// --- The panel off this computer ---

/** What the row of the one the panel will have says while it is off. */
const READY = "Ready for the panel";

/** Goes to the panel, turns it on, and comes back to the templates. */
async function turnOn(page: Page): Promise<void> {
  await section(page, "Panel").click();
  const box = page.getByRole("checkbox", { name: "Show the panel on this PC", exact: true });
  await expect(box).not.toBeChecked();
  await box.click();
  await expect(box).toBeChecked();
  await goToLibrary(page);
}

/** `editor`, there for the application in use as the panel was taken off. */
const OFF_IN_USE: FakeOptions = {
  saved: { onScreen: false },
  templates: { ...TWO.templates, app: "Enshrouded", waiting: { key: "builtin:desktop/", label: "Night Shift" } },
  applications: { saved: [{ program: "enshrouded.exe", name: "Enshrouded", template: "editor.yaml" }], inUse: "enshrouded.exe" },
};

test("with the panel off one is put for when it is back, and nothing says that it is there", async ({ page }) => {
  await openLibrary(page, OFF_IN_USE);
  await expect(row(page, "My templates", "editor")).toContainText(READY);
  await expect(library(page).getByText(MARK, { exact: true })).toHaveCount(0);
  await expect(line(page), "no application changes it").toHaveCount(0);

  await put(row(page, "My templates", "other/")).click();
  await expect(row(page, "My templates", "other/")).toContainText(READY);
  await expect(row(page, "My templates", "editor")).not.toContainText(READY);
  await expect(library(page).getByText(MARK, { exact: true })).toHaveCount(0);
  await expect(line(page)).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await turnOn(page);
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
  await expect(library(page).getByText(READY, { exact: true })).toHaveCount(0);
  await expect(line(page)).toHaveText("Enshrouded is in use. other/ comes back when you leave it.");
});

/** The panel asks nothing, so the new one takes the place of the changes at once: they are asked about first. */
test("with the panel off a new one asks of the changes, whatever is in use", async ({ page }) => {
  await openWithChanges(page, OFF_IN_USE);
  await createOne(page, "Late Shift");
  await expect(question(page)).toBeVisible();
  expect(await argsOf(page, "create_template"), "it asks first").toEqual([]);
  await question(page).getByRole("button", { name: "Discard", exact: true }).click();

  await expect(section(page, "Buttons")).toHaveAttribute("aria-current", "page");
  await expect(picker(page)).toHaveValue("Late Shift/");
  await expect(onPanel(page, "Back")).toBeVisible();
  await expect(line(page)).toHaveCount(0);
  await goToLibrary(page);
  await expect(row(page, "My templates", "Late Shift")).toContainText(READY);
  await expect(library(page).getByText(MARK, { exact: true })).toHaveCount(0);

  await turnOn(page);
  await expect(row(page, "My templates", "editor")).toContainText(MARK);
});

test("with the panel off the one deleted gives way to the choice, and not to that of the application", async ({ page }) => {
  const game = inGame("raid/");
  await openLibrary(page, {
    ...game,
    saved: { onScreen: false },
    templates: {
      ...game.templates,
      active: { key: "other/", label: "other/" },
      app: "The game",
      waiting: { key: "editor.yaml", label: "editor" },
    },
    applications: { ...game.applications, inUse: "game.exe", kept: { "game.exe": "other/" } },
  });
  for (const [label, name, next, group] of [
    ["other/", "other", "editor", "My templates"],
    ["editor", "editor", "Night Shift", "Built-in"],
  ] as const) {
    await remove(row(page, "My templates", label)).click();
    await expect(deleteDialog(page, name)).toContainText(`It is ready for the panel, which will have ${next} instead.`);
    await expect(deleteDialog(page, name)).not.toContainText(/\bon the panel\b/i);
    await confirmDelete(page, name).click();
    await expect(row(page, "My templates", label)).toHaveCount(0);
    await expect(row(page, group, next)).toContainText(READY);
  }
  await expect(row(page, "My templates", "Raid")).not.toContainText(READY);

  await turnOn(page);
  await expect(row(page, "My templates", "Raid")).toContainText(MARK);
});

test("with the panel off what is saved is said to wait for it", async ({ page }) => {
  await openWithChanges(page, { ...TWO, saved: { onScreen: false } });
  await section(page, "Buttons").click();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".editor__status")).toHaveText("Saved. It is ready for the panel.");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

/** The application is no longer in use, and its template is still there: the choice is not refused, it waits. */
test("with the panel off the choice that waits is not said to be refused", async ({ page }) => {
  const waiting = { templates: { ...TWO.templates, waiting: { key: "builtin:desktop/", label: "Night Shift" } } };
  await openLibrary(page, { ...waiting, saved: { onScreen: false } });
  await expect(row(page, "My templates", "editor")).toContainText(READY);
  await expect(line(page)).toHaveCount(0);
});

for (const { tag } of LANGUAGES) {
  test(`with the panel off the templates and what is asked are whole in ${tag}`, async ({ page }) => {
    await installFakeBackend(page, { language: { system: tag, offered: LANGUAGES }, ...SIX, saved: { onScreen: false } });
    await page.goto(`/?lang=${tag}#settings`);
    await page.locator(".settings-window__menu button").nth(1).click();
    await expect(page.locator(".template-row")).toHaveCount(6);
    const { ready, onPanel: there, deleteOne: deletes } = CATALOGUES[tag].library;
    await expect(page.getByText(ready, { exact: true })).toHaveCount(1);
    await expect(page.getByText(there, { exact: true })).toHaveCount(0);
    await widenLetters(page);
    expect(await page.evaluate(drawnWrong)).toEqual([]);

    await page.getByRole("button", { name: deletes("mist/"), exact: true }).click();
    await expect(page.getByRole("dialog")).toContainText(CATALOGUES[tag].library.deleteReady("Night Shift").replaceAll("`", ""));
    expect(await page.evaluate(drawnWrong)).toEqual([]);
  });
}
