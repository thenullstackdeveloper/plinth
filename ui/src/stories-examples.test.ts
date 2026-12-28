import { expect, test } from "vitest";

const stories = import.meta.glob<string>("./**/*.stories.tsx", { query: "?raw", import: "default", eager: true });

// The buttons of the examples are those of the desktop template, never those of a game.
test("no story shows a button of a game", () => {
  expect(Object.keys(stories)).toContain("./components/PageView.stories.tsx");
  const shown = Object.entries(stories).flatMap(([path, source]) =>
    ["World map", "Spellbook", "Bags"]
      .filter((label) => new RegExp(`\\b${label}\\b`).test(source))
      .map((label) => `${path}: ${label}`),
  );
  expect(shown).toEqual([]);
});
