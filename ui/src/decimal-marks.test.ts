// @vitest-environment node
import { describe, expect, test } from "vitest";

/**
 * A reading on a button is written by Rust, and a number of the settings by `Intl`: both write the
 * decimals of a language the same way. `decimal-marks.json` has those of Rust, written by
 * `crates/plinth-tauri/tests/generated.rs`.
 */
const recorded = import.meta.glob<Record<string, string>>("./testing/fixtures/decimal-marks.json", {
  eager: true,
  import: "default",
});
const marks = Object.values(recorded)[0] ?? {};

const markOf = (language: string) =>
  new Intl.NumberFormat(language).formatToParts(24.5).find(({ type }) => type === "decimal")?.value;

test("the languages of Plinth and the regions that write otherwise are compared", () => {
  expect(Object.keys(marks)).toEqual(
    expect.arrayContaining(["en", "es", "pt-BR", "fr", "de", "pl", "ru", "zh-Hans", "ja", "ko", "es-MX", "de-CH", "it-CH"]),
  );
  expect(new Set(Object.values(marks))).toEqual(new Set([".", ","]));
});

describe("Rust writes the decimals as the browser does", () => {
  test("in every language it has", () => {
    // Each is one the browser knows, and not the language of this machine in its place.
    const known = Object.keys(marks).filter((tag) => Intl.NumberFormat.supportedLocalesOf(tag).length === 1);
    expect(known).toEqual(Object.keys(marks));
    expect(marks).toEqual(Object.fromEntries(known.map((tag) => [tag, markOf(tag)])));
  });
});
