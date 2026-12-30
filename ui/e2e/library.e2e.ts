import { expect, type Locator, type Page, test } from "@playwright/test";

import { asRead } from "../src/testing/saying";
import { CATALOGUES } from "../src/texts";
import { LANGUAGES } from "../src/texts/languages";
import { drawnWrong } from "./drawnWrong";
import {
  calls,
  changeTemplates,
  DEFAULT_EDITOR,
  emitAnswered,
  emitLocked,
  type FakeOptions,
  type FakeTemplate,
  game,
  heldAnswers,
  holdAnswers,
  installFakeBackend,
  letAnswerGo,
} from "./fakeBackend";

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
const DESKTOP: FakeTemplate = { key: "builtin:desktop/", label: "Desktop", game: "Windows" };

/** `editor`, on the panel, and `other/`, both of the user's, with `Desktop` of Plinth. */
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
  await expect(menu(page).getByRole("button")).toHaveText(["Panel", "Templates", "Buttons", "Applications"]);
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
    { group: "Built-in", label: "Desktop", says: ["Windows", "Files"] },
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
  const desktop = row(page, "Built-in", "Desktop");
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
  await expect(put(row(page, "Built-in", "Desktop"))).toBeDisabled();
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
    templates: { ...TWO.templates, app: "Enshrouded", waiting: { key: "builtin:desktop/", label: "Desktop" } },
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
  await expect(line(page)).toHaveText("Enshrouded is in use. Desktop comes back when you leave it.");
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
  await put(row(page, "Built-in", "Desktop")).click();
  await expect(edit(row(page, "Built-in", "Desktop"))).toHaveCount(1);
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
  await expect(rename(row(page, "Built-in", "Desktop"))).toHaveCount(0);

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
  await duplicate(row(page, "Built-in", "Desktop")).click();
  await expect(titleIn(library(page))).toHaveValue("Desktop 2");
  await page.keyboard.press("Enter");
  await expect(titleIn(library(page))).toHaveCount(0);
  await expect(row(page, "My templates", "Desktop 2")).toBeVisible();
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
  await titleIn(library(page)).fill("Desktop");
  await page.keyboard.press("Enter");
  await expect(row(page, "My templates", "Desktop")).toBeVisible();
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
    await expect(entries).toHaveCount(4);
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
