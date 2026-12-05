import { expect, test } from "vitest";

import { dotsFit } from "./indicator";

// The sidebar's content is 112px wide with the default tokens: 128px minus
// 8px of padding on each side.

test("nine dots fit in 112 pixels", () => {
  // 9·6 + 8·6 = 102.
  expect(dotsFit(9, 112)).toBe(true);
});

test("ten dots do not", () => {
  // 10·6 + 9·6 = 114.
  expect(dotsFit(10, 112)).toBe(false);
});

test("dots in a narrow sidebar", () => {
  // 6·6 + 5·6 = 66 and 5·6 + 4·6 = 54.
  expect(dotsFit(6, 64)).toBe(false);
  expect(dotsFit(5, 64)).toBe(true);
});
