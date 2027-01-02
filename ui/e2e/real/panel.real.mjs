import { readFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { cutTextsIn, splitWordsIn, tightestOf } from "../cutTexts.ts";
import { centerOf, shot, startPlinth } from "./plinth.mjs";
import { click, kill, notepadText, openNotepad, swipe, touch } from "./windows.mjs";

const folder = (path) => fileURLToPath(new URL(path, import.meta.url));
const TEMPLATE = folder("./panel");
/** The template of Notepad, and one that is picked while it is in use. */
const [NOTES, GLYPHS] = [folder("./notes"), folder("./glyphs")];

/** Two buttons in the same cell: it is read, and does not load. */
const BROKEN = `schema_version: "1.0"
metadata: { game: "Desktop", version: "real-panel", author: "plinth" }
pages:
  - id: main
    components:
      - { id: a, position: { row: 0, col: 0 }, keys: "m", label: "A" }
      - { id: b, position: { row: 0, col: 0 }, keys: "n", label: "B" }
sidebar: { default_side: right, components: [] }
`;

/** The launcher of the button `Music`: a program no computer has. */
const LAUNCHERS = { launchers: [{ name: "music", target: "no-such-plinth.exe" }] };

/** How long to wait before saying that something did not happen, and between two looks at a picture. */
const QUIET_MS = 700;
/** The question about closing takes no answer for the time of a double tap. */
const LISTENS_MS = 400;
/** The limit of what types, which takes well under a second to do. */
const TYPED = { timeout: 5_000 };

/** The real panel, and a Notepad in front for the tests that type. Both are closed even if the test fails. */
const test = base.extend({
  // Playwright reads the first parameter: it has to be a pattern.
  plinth: async ({}, use) => {
    const plinth = await startPlinth({ template: TEMPLATE, launchers: LAUNCHERS });
    try {
      await use(plinth);
    } finally {
      await plinth.stop();
    }
  },
  // `plinth` is asked for so that the Notepad opens after it, in front.
  notepad: async ({ plinth: _ }, use) => {
    const notepad = await openNotepad();
    try {
      await use(notepad);
    } finally {
      await kill(notepad.pid);
    }
  },
});

test.describe.configure({ timeout: 120_000 });

const button = (page, name) => page.getByRole("button", { name, exact: true });
const strip = (page, name) => page.getByRole("img", { name, exact: true });

/** A real click on the button `name` of `scope`, the page or something in it. */
async function press(scope, name) {
  const { x, y } = await centerOf(scope, name);
  await click(x, y);
}

/** Until the change of page or of folder has ended, and the only page left is the one the strip calls `where`. */
async function settledOn(page, where) {
  await expect(strip(page, where)).toBeVisible();
  await expect(page.locator(".page-slide")).toHaveCount(1);
}

/** Until the panel has one page, whatever the strip calls it. */
const settledOnAnyPage = (page) => expect(page.locator(".page-slide")).toHaveCount(1);

/**
 * What goes out of the window or of `box`, a line for each thing, and what scrolls in it: the box, its
 * texts, its buttons, and a reason longer than its room. It runs in the page.
 */
function outIn(box) {
  const wrong = [];
  const isIn = (inner, outer) =>
    inner.left >= outer.left - 0.5 && inner.top >= outer.top - 0.5 && inner.right <= outer.right + 0.5 && inner.bottom <= outer.bottom + 0.5;
  const whole = box.getBoundingClientRect();
  if (!isIn(whole, { left: 0, top: 0, right: innerWidth, bottom: innerHeight })) wrong.push("the box goes out of the window");
  for (const each of box.querySelectorAll("p, button")) {
    if (!isIn(each.getBoundingClientRect(), whole)) wrong.push(`«${each.textContent}» goes out of the box`);
  }
  for (const each of box.querySelectorAll("*")) {
    const { overflowY } = getComputedStyle(each);
    if ((overflowY === "auto" || overflowY === "scroll") && each.scrollHeight > each.clientHeight) {
      wrong.push(`.${each.classList[0]} scrolls, by ${each.scrollHeight - each.clientHeight} px`);
    }
  }
  return wrong;
}

test("a long press sends its own key", async ({ plinth: { page }, notepad }) => {
  const { x, y } = await centerOf(page, "Hold");
  // The tap has a key of its own, so its absence later means something.
  await touch(x, y, 60);
  await expect.poll(() => notepadText(notepad.hwnd), TYPED).toBe("h");

  await touch(x, y, 900);

  await expect.poll(() => notepadText(notepad.hwnd), TYPED).toBe("hl");
  // Nor does the lift send the tap's key after it.
  await pause(QUIET_MS);
  expect(await notepadText(notepad.hwnd)).toBe("hl");
  await shot(page, "long-press");
});

test("a folder opens, and back leaves it", async ({ plinth: { page } }) => {
  await settledOn(page, "Page 1 of 2");

  await press(page, "Tools");
  await settledOn(page, "Folder Tools");
  await expect(button(page, "Hammer")).toBeVisible();
  await expect(button(page, "Key")).toHaveCount(0);
  await shot(page, "folder");

  await press(page, "Back");
  await settledOn(page, "Page 1 of 2");
  await expect(button(page, "Key")).toBeVisible();
  await expect(button(page, "Hammer")).toHaveCount(0);
});

test("the lock stops the swipe", async ({ plinth: { page } }) => {
  await settledOn(page, "Page 1 of 2");
  const right = await centerOf(page, "Key");
  const left = await centerOf(page, "Chord");
  const swipeToNext = () => swipe(right.x, right.y, left.x, 250);

  // Without the lock this swipe does change page, and another one comes back.
  await swipeToNext();
  await settledOn(page, "Page 2 of 2");
  await swipe(left.x, left.y, right.x, 250);
  await settledOn(page, "Page 1 of 2");

  await press(page, "Lock");
  // Locked, it is still called Lock, and it is pressed.
  await expect(button(page, "Lock")).toHaveAttribute("aria-pressed", "true");
  await swipeToNext();
  await pause(QUIET_MS);
  await settledOn(page, "Page 1 of 2");
  await expect(button(page, "Key")).toBeVisible();
  await shot(page, "lock");

  // It was the lock: without it the same swipe works again.
  await press(page, "Lock");
  await expect(button(page, "Lock")).toHaveAttribute("aria-pressed", "false");
  await swipeToNext();
  await settledOn(page, "Page 2 of 2");
});

/** What drags a button over another one, and lets go of it there. */
const DRAGS = {
  "a real finger": async (page, name, over) => {
    const from = await centerOf(page, name);
    await swipe(from.x, from.y, (await centerOf(page, over)).x, 500);
  },
  "the mouse": async (page, name, over) => {
    const middle = async (of) => {
      const box = await button(page, of).boundingBox();
      return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    };
    const [from, to] = [await middle(name), await middle(over)];
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    for (let step = 1; step <= 20; step += 1) {
      await page.mouse.move(from.x + ((to.x - from.x) * step) / 20, from.y);
      await pause(25);
    }
    await page.mouse.up();
  },
};

for (const [who, drag] of Object.entries(DRAGS)) {
  test(`the page follows ${who} from a button with an image`, async ({ plinth: { page } }) => {
    await settledOn(page, "Page 1 of 2");
    // Where the page is on every frame until it is let go, with the buttons shrinking as they are pressed.
    await page.evaluate(() => {
      document.querySelector(".panel").dataset.press = "sink";
      const surface = document.querySelector(".page-surface");
      const start = surface.getBoundingClientRect().x;
      window.followed = [];
      let lifted = false;
      for (const type of ["pointerup", "pointercancel"]) window.addEventListener(type, () => (lifted = true), true);
      const look = () => {
        if (lifted) return;
        window.followed.push(surface.getBoundingClientRect().x - start);
        requestAnimationFrame(look);
      };
      look();
    });

    await drag(page, "Moving", "Chord");

    await settledOn(page, "Page 2 of 2");
    const followed = await page.evaluate(() => window.followed);
    // A fifth of what it is dragged, which is more than half the page: well past these pixels.
    expect(Math.min(...followed)).toBeLessThan(-20);
  });
}

test("an application that does not exist says so", async ({ plinth: { page } }) => {
  await expect(page.getByRole("alert")).toHaveCount(0);

  await press(page, "Music");

  const error = page.getByRole("alert");
  await expect(error.locator(".error-strip__title")).toHaveText('"Music" did not work');
  // The words are Windows' and in its language; the code, "file not found", is the same in all.
  await expect(error.locator(".error-strip__reason")).toHaveText(/^music could not be opened: .+ \(0x80070002\)$/);
  await shot(page, "missing-application");
});

/** Asks for `motion`, as the settings window does, and waits until the panel paints `picture` that way. */
async function setMotion(page, picture, motion) {
  await page.evaluate((value) => window.__TAURI_INTERNALS__.invoke("set_motion", { motion: value }), motion);
  await expect(page.locator(".panel")).toHaveAttribute("data-motion", motion);
  // The still picture is another image: until it is decoded there is nothing to look at.
  await picture.evaluate((image) => image.decode());
}

/** Whether `picture` looks different after a while. */
async function moves(picture) {
  const before = await picture.screenshot();
  await pause(QUIET_MS);
  return !before.equals(await picture.screenshot());
}

test("reduce motion stops an animated picture, and always animate plays it again", async ({ plinth: { page } }) => {
  const picture = button(page, "Moving").locator("img.plinth-button__image");
  await expect(picture).toBeVisible();

  await setMotion(page, picture, "always");
  expect(await moves(picture), "it moves to begin with").toBe(true);

  await setMotion(page, picture, "reduced");
  expect(await moves(picture), "it moves with motion reduced").toBe(false);
  await shot(page, "reduce-motion");

  await setMotion(page, picture, "always");
  expect(await moves(picture), "it moves again").toBe(true);
});

test("quit_asks_and_cancel_stays", async ({ plinth: { page, exited } }) => {
  let ended = null;
  exited.then((code) => (ended = { code }));
  const dialog = page.getByRole("alertdialog", { name: "Quit Plinth?", exact: true });
  /** A press on Quit as a panel would send it that asks nothing, seen on the view there is. */
  const pressUnasked = () =>
    page.evaluate(async () => {
      const { invoke } = window.__TAURI_INTERNALS__;
      const { view } = await invoke("render_state");
      const after = await invoke("press", { componentId: "quit", viewKey: view.key });
      return { before: view.key, after: after?.view.key };
    });
  const staysOpen = async (why) => {
    await pause(QUIET_MS);
    expect(ended, why).toBeNull();
  };

  // Rust closes nothing by itself: without the answer it gives the view, and it is no error.
  const { before, after } = await pressUnasked();
  expect(after).toBe(before);
  await staysOpen("nobody was asked");
  await expect(page.getByRole("alert")).toHaveCount(0);

  // With the lock on there is no question, and with it just off nothing closes either.
  await press(page, "Lock");
  await expect(button(page, "Lock")).toHaveAttribute("aria-pressed", "true");
  await press(page, "Quit");
  await staysOpen("the lock is on");
  await expect(dialog).toHaveCount(0);
  await press(page, "Lock");
  await press(page, "Quit");
  await staysOpen("the lock has just gone");
  await expect(button(page, "Lock")).toHaveAttribute("aria-pressed", "false");
  if ((await dialog.count()) === 0) await press(page, "Quit");

  await expect(dialog).toBeVisible();
  await pause(LISTENS_MS);
  await press(dialog, "Cancel");
  await expect(dialog).toHaveCount(0);
  await staysOpen("it was cancelled");
  await expect(button(page, "Key")).toBeVisible();
});

test("quitting in the tray asks nothing on the panel", async ({ plinth: { page, exited, pickInTray } }) => {
  let ended = null;
  exited.then((code) => (ended = { code }));
  await expect(button(page, "Key")).toBeVisible();
  pickInTray("quit");
  await expect.poll(() => ended, { timeout: 15_000, message: "Plinth ends by itself" }).toEqual({ code: 0 });
});

test("quit asks, and closes Plinth", async ({ plinth: { page, exited } }) => {
  let ended = null;
  exited.then((code) => (ended = { code }));
  const dialog = page.getByRole("alertdialog", { name: "Quit Plinth?", exact: true });

  await press(page, "Quit");
  await expect(dialog).toBeVisible();
  await expect(button(dialog, "Quit")).toBeVisible();
  await shot(page, "quit");
  // It only asks: Plinth is still there, and stays if the answer is no.
  await pause(LISTENS_MS);
  await press(dialog, "Cancel");
  await expect(dialog).toHaveCount(0);
  await pause(QUIET_MS);
  expect(ended).toBeNull();

  await press(page, "Quit");
  await expect(dialog).toBeVisible();
  // The dialog's own Quit, not the sidebar's. A real click: one of Playwright's would wait for a page that is gone.
  await pause(LISTENS_MS);
  await press(dialog, "Quit");
  await expect.poll(() => ended, { timeout: 15_000, message: "Plinth ends by itself" }).toEqual({ code: 0 });
});

for (const [language, tag] of [
  ["de-DE", "de"],
  ["pl-PL", "pl"],
  ["ru-RU", "ru"],
]) {
  test(`the_panels_questions_and_its_error_card_fit_with_the_letters_of_windows in ${tag}`, async () => {
    let plinth;
    let notepad;
    try {
      plinth = await startPlinth({
        template: TEMPLATE,
        templates: [NOTES, GLYPHS],
        files: {
          "templates/broken.yaml": BROKEN,
          "applications.json": JSON.stringify({
            applications: [{ program: "notepad.exe", name: "notepad.exe", template: "notes/" }],
          }),
        },
        language,
      });
      const { page } = plinth;
      // Nothing of Plinth is looked for by its text: it is in another language. What the template says is not.
      await expect(page.locator("html")).toHaveAttribute("lang", tag);
      expect(await page.evaluate(() => ({ width: innerWidth, height: innerHeight }))).toEqual({ width: 900, height: 300 });
      await settledOnAnyPage(page);

      /** `box` is whole in the window, with its `buttons` whole in it, and every letter of it is seen. */
      const look = async (box, buttons, name) => {
        await expect(box).toBeVisible(TYPED);
        await expect(box.getByRole("button")).toHaveCount(buttons);
        await page.evaluate(() => document.fonts.ready);
        // It waits for the dialog to end its fade.
        await shot(page, `${name}-${tag}`);
        expect.soft(await box.evaluate(cutTextsIn), `${tag}: ${name}: what is cut`).toEqual([]);
        expect.soft(await box.evaluate(outIn), `${tag}: ${name}: what is out, or scrolls`).toEqual([]);
      };

      await test.step("the card of a template that did not load", async () => {
        plinth.pickInTray("template:broken.yaml");
        const card = page.getByRole("alert");
        await look(card, 1, "fits-card");
        await card.getByRole("button").click();
        await expect(card).toHaveCount(0);
      });

      const dialog = page.getByRole("alertdialog");
      await test.step("the question before Plinth closes", async () => {
        await press(page, "Quit");
        await look(dialog, 2, "fits-quit");
        await pause(LISTENS_MS);
        // The first is the one that stays.
        await dialog.getByRole("button").first().click();
        await expect(dialog).toHaveCount(0);
      });

      await test.step("the question about changing template", async () => {
        notepad = await openNotepad();
        await expect(button(page, "Notes")).toBeVisible(TYPED);
        plinth.pickInTray("template:glyphs/");
        await look(dialog, 2, "fits-question");
      });
    } finally {
      await plinth?.stop();
      if (notepad) await kill(notepad.pid);
    }
  });
}

/** What the templates of `whose` say in each language, as `tests/generated.rs` writes it. */
const saidBy = (whose) => JSON.parse(readFileSync(folder(`../../src/testing/fixtures/${whose}/in-languages.json`), "utf8"));

/** The template Plinth opens with, and Contraband for developers, whose names have the least room: each with its folder and what it says. */
const NAMED = {
  desktop: { template: folder("../../../crates/plinth-tauri/bundled-templates/desktop"), said: saidBy("bundled")["desktop/"].texts },
  "contraband-dev": {
    template: folder("../../../crates/plinth-tauri/tests/reference/contraband-dev"),
    said: saidBy("reference")["contraband-dev/"].texts,
  },
};

/**
 * Every launcher the keys of `template` name, as a program with no folder: those are shown without being looked for,
 * and with the ones of Plinth the keys of what this computer does not have would be missing.
 */
const everyLauncher = (template) => ({
  launchers: [...new Set([...readFileSync(join(template, "template.yaml"), "utf8").matchAll(/app\.launch:([a-z0-9_-]+)/g)].map(([, name]) => name))].map(
    (name) => ({ name, target: "no-such-plinth.exe" }),
  ),
});

/** What says the time, and not a name: the two meters have one beside their number. */
const READINGS = ["clock"];

/** The names of the keys in `slide`, seen or hidden, in order: all but the clock. */
const namesOn = (slide) =>
  slide.locator(".plinth-button__label, .plinth-visually-hidden").evaluateAll((labels) =>
    labels
      .map((label) => label.textContent)
      .filter((name) => !/^(\d.*:.*|[–-])$/.test(name))
      .sort(),
  );

const IN_EACH_LANGUAGE = Object.entries(NAMED).flatMap(([name, { template, said }]) =>
  Object.entries(said).map(([tag, { pages, sidebar }]) => ({ name, template, tag, pages, sidebar })),
);

for (const { name: which, template, tag, pages, sidebar } of IN_EACH_LANGUAGE) {
  test(`every_${which.replace("-", "_")}_name_is_whole_on_windows in ${tag}`, async () => {
    // What it presses is written down and not sent: one of the keys of Night Shift is F11.
    const plinth = await startPlinth({ template, launchers: everyLauncher(template), record: true, language: tag, prefs: { motion: "reduced" } });
    try {
      const { page } = plinth;
      await expect(page.locator("html")).toHaveAttribute("lang", tag);
      expect(await page.evaluate(() => ({ width: innerWidth, height: innerHeight }))).toEqual({ width: 900, height: 300 });
      const slide = page.locator(".page-slide");
      const faults = [];
      let tightest;

      /** The page `key` on screen, with each button of `on` in its other state: every name is there, and whole. */
      const look = async (key, on = []) => {
        const names = Object.entries(pages[key].buttons).filter(([id]) => !READINGS.includes(id));
        // While the page changes there are two, with the names of both.
        await expect
          .poll(() => namesOn(slide), { message: `${tag}: the names of ${key}` })
          .toEqual(names.map(([id, faces]) => faces[on.includes(id) ? 1 : 0][0]).sort());
        await settledOnAnyPage(page);
        await page.evaluate(() => document.fonts.ready);
        const place = `${key.split("/")[0]}${on.length > 0 ? "-on" : ""}`;
        await shot(page, `${which}-${tag}-${place}`);
        const panel = page.locator(".panel");
        const wrong = [
          ...(await panel.evaluate(cutTextsIn)).map((text) => `${place}: cut: ${text}`),
          ...(await panel.evaluate(splitWordsIn)).map((word) => `${place}: split: ${word}`),
        ];
        faults.push(...wrong);
        if (wrong.length > 0) return;
        const least = await tightestOf(slide, tightest?.spare);
        if (least) tightest = { ...least, place };
      };

      await look("root/home");
      const home = await namesOn(slide);
      for (const key of Object.keys(pages).filter((each) => each !== "root/home")) {
        await button(slide, pages["root/home"].buttons[`open_${key.split("/")[0]}`][0][0]).click();
        await look(key);
        const toggles = Object.entries(pages[key].buttons).filter(([, faces]) => faces.length > 1);
        for (const [, faces] of toggles) await button(slide, faces[0][0]).click();
        if (toggles.length > 0) await look(key, toggles.map(([id]) => id));
        await button(page, sidebar.back[0][0]).click();
        await expect.poll(() => namesOn(slide)).toEqual(home);
      }

      // In the log of GitHub: how near the letters of Windows are to not fitting.
      const said =
        faults.length > 0
          ? "none, as some are not whole"
          : `«${tightest.text}», in ${tightest.place}: ${(tightest.spare * 100).toFixed(1)} % of its ${tightest.room.toFixed(1)} px`;
      console.log(`${which} in ${tag}, the name with the least room to spare: ${said}`);
      expect(faults, `${tag}: names that are not whole`).toEqual([]);
    } finally {
      await plinth.stop();
    }
  });
}
