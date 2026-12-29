// @vitest-environment node
import { describe, expect, test } from "vitest";

import hostTexts from "../testing/fixtures/host-texts.json";
import { CATALOGUES, type Texts } from "./index";
import type { UiLanguage } from "./languages";

/**
 * The words the pages share with the tray are the same in both, in every language. `host-texts.json` has
 * those of the tray, written by `crates/plinth-tauri/tests/generated.rs`.
 */

type Words = (typeof hostTexts)["en"];

/** What the pages say with the same words, by the keys of the file. */
const wordsOf = ({ common }: Texts): Words => ({
  builtIn: common.builtIn,
  myTemplates: common.myTemplates,
  none: common.none,
  invalid: common.invalid("‹name›"),
  locked: common.locked,
  importProfile: common.importProfile,
  reloadTemplates: common.reloadTemplates,
  openTemplatesFolder: common.openTemplatesFolder,
});

const tags = Object.keys(CATALOGUES) as UiLanguage[];

test("the tray and the pages have the same languages", () => {
  expect(Object.keys(hostTexts).sort()).toEqual([...tags].sort());
});

describe("the pages say the words of the tray", () => {
  test.each(tags)("in %s", (tag) => {
    expect(wordsOf(CATALOGUES[tag]!)).toEqual((hostTexts as Partial<Record<UiLanguage, Words>>)[tag]);
  });
});

test("the words of the tray in English are the ones it had", () => {
  expect(hostTexts.en).toEqual({
    builtIn: "Built-in",
    myTemplates: "My templates",
    none: "(none)",
    invalid: "‹name› (invalid)",
    locked: "Panel locked: unlock it to change template",
    importProfile: "Import Stream Deck profile…",
    reloadTemplates: "Reload templates",
    openTemplatesFolder: "Open templates folder",
  });
});
