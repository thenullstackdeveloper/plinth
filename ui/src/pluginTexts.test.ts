import { expect, test } from "vitest";

import card from "../../plugins/performance-meter/plugin.json";
import { LANGUAGES } from "./texts/languages";

/** A gigabyte as the panel writes it beside a number in `language`: `GB`, `Go`, `ГБ`. */
const gigabyte = (language: string): string | undefined =>
  new Intl.NumberFormat(language, { style: "unit", unit: "gigabyte" }).formatToParts(0).find(({ type }) => type === "unit")?.value;

test("the unit that is chosen is called as the panel writes it", () => {
  const option = card.params.find(({ id }) => id === "unit")?.of.find(({ id }) => id === "gb");
  const written = Object.fromEntries(Object.keys(option?.label ?? {}).map((language) => [language, gigabyte(language)]));
  expect(Object.keys(written).sort()).toEqual(LANGUAGES.map(({ tag }) => tag).sort());
  expect(written).toMatchObject({ en: "GB", fr: "Go", ru: "ГБ" });
  expect(option?.label).toEqual(written);
});
