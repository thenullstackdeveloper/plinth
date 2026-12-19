import { storyNameFromExport } from "storybook/internal/csf";
import { expect, test } from "vitest";

import inventory from "./story-inventory.txt?raw";

type StoryLike = { name?: string; tags?: string[] };
type StoryModule = { default: { title?: string; tags?: string[] } } & Record<string, unknown>;

/** Every story file of the design system, by its path from here: `./components/Panel.stories.tsx`. */
const files = import.meta.glob<StoryModule>("./**/*.stories.tsx", { eager: true });

const roots = ["Getting started/", "Foundations/", "Components/", "Views/"];

/** Every story of a file, with the name the sidebar shows and whether it is hidden from it. */
function storiesOf(module: StoryModule) {
  const metaTags = module.default.tags ?? [];
  return Object.entries(module)
    .filter(([key]) => key !== "default")
    .map(([key, value]) => {
      const story = value as StoryLike;
      const tags = [...metaTags, ...(story.tags ?? [])];
      return { key, name: story.name ?? storyNameFromExport(key), tags, hidden: tags.includes("!dev") };
    });
}

test("every story file sits under one of the four roots", () => {
  expect(Object.keys(files).length).toBeGreaterThan(0);
  const outside = Object.entries(files)
    .filter(([, module]) => !roots.some((root) => module.default.title?.startsWith(root)))
    .map(([path, module]) => `${path}: ${module.default.title}`);
  expect(outside).toEqual([]);
});

test("every visible story has a short name", () => {
  const long = Object.entries(files).flatMap(([path, module]) =>
    storiesOf(module)
      .filter((story) => !story.hidden)
      .filter((story) => story.name.trim().split(/\s+/).length > 3 || story.name.length > 24)
      .map((story) => `${path}#${story.key}: ${story.name}`),
  );
  expect(long).toEqual([]);
});

test("every story file shows at least one story", () => {
  const empty = Object.entries(files)
    .filter(([, module]) => storiesOf(module).every((story) => story.hidden))
    .map(([path]) => path);
  expect(empty).toEqual([]);
});

test("every hidden story is also out of the docs page", () => {
  const inDocs = Object.entries(files).flatMap(([path, module]) =>
    storiesOf(module)
      .filter((story) => story.hidden && !story.tags.includes("!autodocs"))
      .map((story) => `${path}#${story.key}`),
  );
  expect(inDocs).toEqual([]);
});

test("no story of the inventory disappears", () => {
  const lines = inventory.split("\n").filter((line) => line.trim() !== "");
  expect(lines.length).toBeGreaterThan(0);
  const missing = lines.filter((line) => {
    const [file, key] = line.split("#");
    const module = files[`./${file}`];
    return module === undefined || !(key in module) || key === "default";
  });
  expect(missing).toEqual([]);
});
