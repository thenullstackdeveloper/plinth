import { storyNameFromExport } from "storybook/internal/csf";
import { expect, test } from "vitest";

import storybook from "../.storybook/main";
import inventory from "./story-inventory.txt?raw";

type StoryLike = { name?: string; tags?: string[] };
type StoryModule = { default: { title?: string; tags?: string[] } } & Record<string, unknown>;

/** Every story file of the design system, by its path from here: `./components/Panel.stories.tsx`. */
const files = import.meta.glob<StoryModule>("./**/*.stories.tsx", { eager: true });

/** The source of every module under `src` but this one, which names the fixtures to look for them. */
const sources = Object.entries(
  import.meta.glob<string>(["./**/*.{ts,tsx}", "!./storybook-structure.test.ts"], {
    eager: true,
    query: "?raw",
    import: "default",
  }),
);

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

/** The path of a picture of the template `niebla`, as `import()` takes it: `?inline` gives a `data:` URI. */
const nieblaPicture = (name: string) => String.raw`\/tests\/reference\/niebla\/images\/${name}\.webp\?inline`;

/**
 * What runs on loading a module that names `fixture`: `from "…"` and `import "…"`, and an `import()`
 * a constant of the module runs.
 */
const onLoadingOf = (fixture: string) => [
  new RegExp(String.raw`\b(?:from|import)\s*(?!\x60)${fixture}`),
  new RegExp(String.raw`^(?:export\s+)?(?:const|let|var)\s[^=\n]*=\s*(?:await\s+)?import\(\s*${fixture}`, "m"),
];

/** An `import()` of `fixture`. A type, `typeof import("…")`, loads nothing. */
const onDemandOf = (fixture: string) => new RegExp(String.raw`(?<!typeof\s+)\bimport\(\s*${fixture}`);

/** What moves weighs from one megabyte to several, so only the story that shows it loads it. */
test.each([
  ["cristal-motion.json", String.raw`cristal-motion\.json[^"'\x60\n]*`],
  ["niebla.json", String.raw`\/niebla\.json[^"'\x60\n]*`],
  ["mist.webp?inline", nieblaPicture("mist")],
  ["bonfire.webp?inline", nieblaPicture("bonfire")],
])("%s is only loaded by the story that shows it", (name, path) => {
  const fixture = String.raw`["'\x60][^"'\x60\n]*${path}["'\x60]`;
  const onLoading = onLoadingOf(fixture);
  const eager = sources
    .filter(([, source]) => onLoading.some((pattern) => pattern.test(source)))
    .map(([path]) => path);
  expect(eager, `modules that load ${name} whatever is shown`).toEqual([]);

  const onDemand = onDemandOf(fixture);
  const stories = sources
    .filter(([path, source]) => path.endsWith(".stories.tsx") && onDemand.test(source))
    .map(([path]) => path);
  expect(stories, `no story loads ${name} with import()`).not.toEqual([]);
});

/** The moving pictures of the templates with several, by the folder of each from that of the program. */
const MOVING = {
  "bundled-templates/desktop": ["cabin", "scope", "games", "windows", "media"],
  "bundled-templates/contraband": ["city", "planet", "case", "case-tall", "stereo", "stereo-tall"],
  "tests/reference/contraband-dev": ["roof", "agents", "tabs", "panes"],
};

/**
 * They are over two megabytes in `desktop/`, over four in `contraband/` and near them in `contraband-dev/`, and the fixture of each,
 * which several stories may take, only names them: they come from the folder of the template when one
 * is shown.
 */
test.each(
  Object.entries(MOVING).flatMap(([template, names]) => names.map((name) => [name, template])),
)("%s.webp of %s is only loaded when it is shown", (name, template) => {
  const picture = (query: string) =>
    String.raw`["'\x60][^"'\x60\n]*\/${template.replaceAll("/", String.raw`\/`)}\/images\/${name}\.webp${query}["'\x60]`;
  const loads = (patterns: RegExp[]) =>
    sources.filter(([, source]) => patterns.some((pattern) => pattern.test(source))).map(([path]) => path);
  const eager = loads(onLoadingOf(picture(String.raw`[^"'\x60\n]*`)));
  expect(eager, `modules that load ${name}.webp whatever is shown`).toEqual([]);
  const byUrl = loads([onDemandOf(picture(""))]);
  expect(byUrl, `without ?inline ${name}.webp is a URL, which the panel does not paint`).toEqual([]);
  const onDemand = loads([onDemandOf(picture(String.raw`\?inline`))]);
  expect(onDemand, `nothing loads ${name}.webp?inline with import()`).not.toEqual([]);
});

/** They are outside `ui/`, and a story that asks for a file Vite does not serve shows nothing. */
test.each(Object.keys(MOVING))("the Storybook serves the pictures of %s", async (template) => {
  const { server } = await storybook.viteFinal!({}, {} as never);
  // Its own folder, or one it is in.
  const pictures = `../crates/plinth-tauri/${template}/images`;
  const allowed = (server?.fs?.allow ?? []).filter((folder) => folder !== "." && `${pictures}/`.startsWith(`${folder}/`));
  expect(allowed, `nothing serves ${pictures}`).not.toEqual([]);
});

/** Without `?inline` a WebP comes as a URL, which the panel does not paint: it takes only `data:` images. */
test("the pictures of niebla are only imported inline", () => {
  const imported = /\b(?:from|import)\s*\(?\s*["'\x60]([^"'\x60\n]*\/niebla\/images\/[^"'\x60\n]*)["'\x60]/g;
  const paths = sources.flatMap(([path, source]) =>
    [...source.matchAll(imported)].map(([, picture]) => ({ path, picture })),
  );
  expect(paths, "nothing imports the pictures of niebla").not.toEqual([]);
  expect(paths.filter(({ picture }) => !picture.endsWith(".webp?inline"))).toEqual([]);
});
