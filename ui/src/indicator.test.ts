import { expect, test } from "vitest";

import { dotsFit, trailText } from "./indicator";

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

test("the whole path when it fits", () => {
  expect(trailText(["Tools", "Marks"], " · 1/2", () => true)).toBe("Tools › Marks · 1/2");
});

test("drops the outer folders first", () => {
  // "Tools › Marks › Ground" has 21 characters and "… › Marks › Ground" 18.
  const fits = (text: string) => text.length <= 14;
  expect(trailText(["Tools", "Marks", "Ground"], "", fits)).toBe("… › Ground");
});

test("keeps the last folder even if nothing fits", () => {
  expect(trailText(["Tools", "Marks", "Ground"], " · 2/3", () => false)).toBe("… › Ground · 2/3");
});

test("a single folder is never prefixed", () => {
  expect(trailText(["Tools"], "", () => false)).toBe("Tools");
});
