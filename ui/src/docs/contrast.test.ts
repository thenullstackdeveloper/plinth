import { expect, test } from "vitest";

import { composite, contrastRatio } from "./contrast";

test("contrastRatio follows the WCAG formula", () => {
  expect(contrastRatio("#000000", "#ffffff")).toBe(21);
  expect(contrastRatio("#ffffff", "#ffffff")).toBe(1);
  // Danger's text on its background, in either order, to two decimals.
  const twoDecimals = (ratio: number) => Math.round(ratio * 100) / 100;
  expect(twoDecimals(contrastRatio("#f7e3e5", "#491d20"))).toBe(11.54);
  expect(twoDecimals(contrastRatio("#491d20", "#f7e3e5"))).toBe(11.54);
});

test("composite paints a translucent colour over an opaque one", () => {
  expect(composite("#ffffff80", "#000000")).toBe("#808080");
  expect(composite("#262a3b", "#ffffff")).toBe("#262a3b");
  // Rounded to the nearest byte, like the domain in Rust.
  expect(composite("#ffffff40", "#11121a")).toBe("#4d4d53");
  // A black key at 20 % over a white panel is light grey: white text on it is unreadable.
  expect(contrastRatio("#ffffff", composite("#00000033", "#ffffff"))).toBeLessThan(1.7);
});
