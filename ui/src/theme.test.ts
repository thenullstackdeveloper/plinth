import { expect, test } from "vitest";

import { themeStyle } from "./theme";

/** Names the barrier gets from outside, which no type vouches for. */
const untyped = (vars: Record<string, string>) => vars;

test("themeStyle keeps the --plinth- variables", () => {
  expect(
    themeStyle({
      "--plinth-color-button-background-rest": "#262a3b",
      "--plinth-font-label-family": "system-ui, Segoe UI, sans-serif",
    }),
  ).toEqual({
    "--plinth-color-button-background-rest": "#262a3b",
    "--plinth-font-label-family": "system-ui, Segoe UI, sans-serif",
  });
});

test("themeStyle drops names outside --plinth-", () => {
  expect(themeStyle(untyped({ "--evil": "#000000", color: "#000000", "--plinth-X": "#000000" }))).toEqual({});
});

test("themeStyle drops values that could carry CSS", () => {
  const style = themeStyle(
    untyped({
      "--plinth-a": "url(x)",
      "--plinth-b": "red;color:blue",
      "--plinth-c": "var(--a)",
      "--plinth-d": "'a'",
      "--plinth-ok": "#1e1e2e",
    }),
  );
  expect(style).toEqual({ "--plinth-ok": "#1e1e2e" });
});

test("themeStyle applies a button's own variables", () => {
  // Only the tokens the button's `style` gives, through the same barrier as the theme.
  const own = {
    "--plinth-color-button-background-rest": "#7a1f2b",
    "--plinth-color-button-text-rest": "#ffffff",
    "--plinth-color-button-border": "url(x)",
  };
  expect(themeStyle(own)).toEqual({
    "--plinth-color-button-background-rest": "#7a1f2b",
    "--plinth-color-button-text-rest": "#ffffff",
  });
  // Nothing reaches the button that the barrier would not let through on `.panel`.
  expect(themeStyle(untyped({ "--plinth-color-button-text-rest": "var(--plinth-color-quit-text)", "--evil": "#000000" }))).toEqual({});
});
