import { convert } from "storybook/theming";
import { expect, test } from "vitest";

import { plinthManagerTheme, selectedContrast } from "../.storybook/plinthTheme.ts";
import { version } from "../package.json";
import defaultTheme from "./testing/fixtures/themes/default.json";

const vars: Record<string, string> = defaultTheme.vars;

test("the manager theme takes its colours from the default theme tokens", () => {
  const expected = {
    appBg: "--plinth-color-surface-base",
    barBg: "--plinth-color-surface-base",
    appContentBg: "--plinth-color-surface-raised",
    textColor: "--plinth-color-text-default",
    appBorderColor: "--plinth-color-border-default",
    colorPrimary: "--plinth-color-surface-accent",
    colorSecondary: "--plinth-color-tone-info-border",
  } as const;
  for (const [key, variable] of Object.entries(expected)) {
    expect(vars[variable], variable).toMatch(/^#[0-9a-f]{6}$/i);
    expect(plinthManagerTheme[key as keyof typeof expected], key).toBe(vars[variable]);
  }
});

/** The header as Storybook draws it: with no image, it writes the title as HTML. */
function header(): HTMLElement {
  const brand = convert(plinthManagerTheme).brand;
  expect(brand.image).toBeNull();
  const element = document.createElement("div");
  element.innerHTML = brand.title ?? "";
  return element;
}

test("the brand title carries the version of the package", () => {
  expect(header().textContent?.trim()).toBe(`Plinth ${version}`);
});

test("the brand image is a relative path", () => {
  const icon = header().querySelector("img");
  expect(icon?.getAttribute("src")).toBeTruthy();
  expect(icon?.getAttribute("src")?.startsWith("/")).toBe(false);
});

test("the selected item reaches 4.5:1", () => {
  expect(selectedContrast()).toBeGreaterThanOrEqual(4.5);
});
