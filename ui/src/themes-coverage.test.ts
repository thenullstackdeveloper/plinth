import { composeStory } from "@storybook/react-vite";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import preview from "../.storybook/preview.ts";
import meta, { Gallery } from "./components/ThemeGallery.stories.tsx";

type ThemeFixture = { vars: Record<string, string>; tones: Record<string, Record<string, string>> };

/** Every theme Rust generated a fixture for, by name: `themes/default.json` is `default`. */
const fixtures = Object.fromEntries(
  Object.entries(
    import.meta.glob<ThemeFixture>("./testing/fixtures/themes/*.json", { eager: true, import: "default" }),
  ).map(([path, fixture]) => [path.replace(/^.*\/(.+)\.json$/, "$1"), fixture]),
);

afterEach(cleanup);

test("every theme fixture is in the theme toolbar", () => {
  expect(Object.keys(fixtures).length).toBeGreaterThan(0);
  const items = (preview.globalTypes?.theme?.toolbar as { items?: unknown[] } | undefined)?.items ?? [];
  const names = items.map((item) => (typeof item === "string" ? item : (item as { value: string }).value));
  expect(names.sort()).toEqual(Object.keys(fixtures).sort());
});

test.each(Object.keys(fixtures))("every tone of %s is in the gallery", (theme) => {
  const story = composeStory(Gallery, meta, { ...preview, initialGlobals: { theme } });
  render(story());
  const gallery = screen.getByTestId("gallery");
  const shown = [...gallery.querySelectorAll<HTMLElement>("[data-tone]")].map((row) => row.dataset.tone);
  expect(Object.keys(fixtures[theme].tones).length).toBeGreaterThan(0);
  for (const tone of Object.keys(fixtures[theme].tones)) expect(shown).toContain(tone);
});
