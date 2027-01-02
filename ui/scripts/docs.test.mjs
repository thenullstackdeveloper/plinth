// @vitest-environment node
import { existsSync, readdirSync, readFileSync, realpathSync, statSync } from "node:fs";
import { dirname, join, posix, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

import { storyNameFromExport, toId } from "storybook/internal/csf";
import { describe, expect, it } from "vitest";

import { en } from "../src/texts/en";
import { LANGUAGES } from "../src/texts/languages";
import { SETTINGS_PICTURE } from "./settings-picture.mjs";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const read = (path) => readFileSync(join(repo, path), "utf8");

// Fenced code blocks, those of a list item too, hold shell comments and examples, not headings or links.
const prose = (markdown) => markdown.replace(/^[ \t]*```[^\n]*\n[\s\S]*?^[ \t]*```[^\n]*$/gm, "");

// Markdown as one line of plain text: no bold markers, every run of whitespace one space, so a
// sentence matches wherever the file wraps it.
const plain = (markdown) => markdown.replace(/\*\*/g, "").replace(/\s+/g, " ");

// The `## ` section of `markdown` whose heading is `heading`, or undefined.
const section = (markdown, heading) =>
  markdown.split(/^## /m).find((part) => part.startsWith(`${heading}\n`));

// The part under the heading `heading`, of any level, up to the next heading, or undefined.
const part = (markdown, heading) =>
  prose(markdown)
    .split(/^#{1,6} /m)
    .find((piece) => piece.startsWith(`${heading}\n`));

// Every text of a catalogue that is always the same, whatever zone it is in.
const textsOf = (catalogue) =>
  Object.values(catalogue).flatMap((each) =>
    typeof each === "string" ? [each] : typeof each === "object" && each !== null ? textsOf(each) : [],
  );

// What each kind of background costs, as a share of one core, and the words it goes with.
const COSTS = [
  { name: "still, 3–4 %", figure: "3\\s*%?\\s*(?:[–-]|to)\\s*4", words: [/\bstill\b/i] },
  { name: "WebP or APNG at 15 fps, 10 %", figure: "10", words: [/WebP/, /APNG/, /\b15 (?:fps|frames)/i] },
  { name: "animated SVG, 20 %", figure: "20", words: [/SVG/, /animat|mov/i] },
];

// The costs `text` does not state. The figures cut the text in pieces, and the words of each one
// are all in the piece before it («a still one, 3–4 %») or all in the piece after it («3–4 % for a
// still one»), the same way for the three, so two swapped figures do not pass.
const missingCosts = (text) => {
  const percent = (figure) => `(?<![\\d.,–-])(?:${figure})\\s*(?:%|per ?cent)`;
  const found = [...text.matchAll(new RegExp(COSTS.map((cost) => percent(cost.figure)).join("|"), "g"))];
  const pieces = found.map((match, index) => {
    const end = match.index + match[0].length;
    const previous = found[index - 1];
    return {
      figure: match[0],
      before: text.slice(previous ? previous.index + previous[0].length : Math.max(0, match.index - 200), match.index),
      // The last one, up to the end of its sentence.
      after: found[index + 1] ? text.slice(end, found[index + 1].index) : text.slice(end).split(/\.(?:\s|$)/)[0],
    };
  });
  const missing = (side) =>
    COSTS.filter(
      ({ figure, words }) =>
        !pieces.some(
          (piece) => new RegExp(`^${percent(figure)}`).test(piece.figure) && words.every((word) => word.test(piece[side])),
        ),
    ).map((cost) => cost.name);
  const [before, after] = [missing("before"), missing("after")];
  return after.length < before.length ? after : before;
};

// Whether a sentence of `text` warns that what moves, named in it or in the one before, can
// distract in a game.
const warnsOfDistraction = (text) => {
  const sentences = text.split(/(?<=[.!?:;])\s+/);
  return sentences.some(
    (sentence, index) =>
      /\bgam(?:e|es|ing)\b/i.test(sentence) &&
      /\bdistract/i.test(sentence) &&
      !/\b(?:not|never|cannot|without)\s+(?:\w+\s+)?distract/i.test(sentence) &&
      /\b(?:mov|animat|motion)/i.test(`${sentences[index - 1] ?? ""} ${sentence}`),
  );
};

// The keys of the YAML mapping `yaml` and the text of each one's value, without its indentation:
// enough to read a workflow with block mappings, one level at a time.
const entries = (yaml) => {
  const found = new Map();
  let key;
  for (const line of yaml.replace(/(^|\s)#.*$/gm, "$1").split("\n")) {
    const start = line.match(/^(["']?)([\w-]+)\1:(?:\s+(.*))?$/);
    if (start) {
      key = start[2];
      found.set(key, start[3]?.trim() ? [start[3].trim()] : []);
    } else if (key !== undefined && line.trim() !== "") {
      found.get(key).push(line.trimEnd());
    }
  }
  return new Map(
    [...found].map(([name, lines]) => {
      const indent = Math.min(...lines.map((line) => line.search(/\S/)));
      return [name, lines.map((line) => line.slice(indent)).join("\n")];
    }),
  );
};

const workflow = (file) => entries(read(`.github/workflows/${file}`));
const jobsOf = (file) =>
  [...entries(workflow(file).get("jobs") ?? "")].map(([id, job]) => ({ id, job: entries(job) }));

// An expression without its `${{ }}` or its spaces.
const expression = (text = "") => text.replace(/^\$\{\{|\}\}$/g, "").replace(/\s+/g, "");

// What `markdown` says next to each of `names`, written as a link, in code or in bold: from the
// name up to the next of them or the end of the paragraph or list. A name written more than once
// has its pieces together; one never written has none.
const saidOf = (markdown, names) => {
  const mark = new RegExp(`(?:\\[|\`|\\*\\*)+(${names.join("|")})[.:]?(?:\\]|\`|\\*\\*)+`, "g");
  const said = new Map();
  for (const paragraph of markdown.split(/\n\s*\n/)) {
    const found = [...paragraph.matchAll(mark)];
    found.forEach((match, index) => {
      const piece = paragraph.slice(match.index + match[0].length, found[index + 1]?.index);
      said.set(match[1], `${said.get(match[1]) ?? ""} ${plain(piece)}`);
    });
  }
  return said;
};

// Whether `text` gives each platform its own `words`: all before the platform's name («Clippy on
// Linux») or all after it («on Linux, Clippy»), the same way for all, so two swapped do not pass.
const runsOn = (text, words) => {
  const pieces = text.split(new RegExp(`\\b(${Object.keys(words).join("|")})\\b`));
  const side = (step) =>
    Object.entries(words).every(([platform, all]) => {
      const near = pieces.filter((_, index) => index % 2 === 0 && pieces[index + step] === platform).join(" ");
      return all.every((word) => word.test(near));
    });
  return side(1) || side(-1);
};

const REFERENCE = "https://github.com/thenullstackdeveloper/plinth/tree/main/crates/plinth-tauri/tests/reference";
const NIEBLA_EXAMPLE = `${REFERENCE}/niebla`;
const MOVING_EXAMPLES = [`${REFERENCE}/theme-cristal-motion`, NIEBLA_EXAMPLE];

const NIEBLA_STORY = "https://thenullstackdeveloper.github.io/plinth/?path=/story/views-panel--niebla";
const NIEBLA_NOTICE =
  "«Niebla», a template for Enshrouded, on a 1920 × 480 touch screen. It is an unofficial fan template, not affiliated with Keen Games, and does not come with Plinth.";

const paragraphs = (markdown) => prose(markdown).split(/\n\s*\n/);

// Whether `text` has the address `url` whole, not as the start of a longer one.
const hasAddress = (text, url) => text.split(url).slice(1).some((rest) => !/^[\w/-]/.test(rest));

// What the readme says before its first section.
const opening = () => prose(read("README.md")).split(/^## /m)[0];

// The width and height of the JPEG `bytes`, from its frame header, or undefined if it is not one.
const jpegSize = (bytes) => {
  if (bytes.length < 4 || bytes.readUInt16BE(0) !== 0xffd8) return undefined;
  let at = 2;
  while (at + 9 <= bytes.length && bytes[at] === 0xff) {
    const marker = bytes[at + 1];
    // Every SOF; C4, C8 and CC are in their range and are not frame headers.
    if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) {
      return { width: bytes.readUInt16BE(at + 7), height: bytes.readUInt16BE(at + 5) };
    }
    // A marker can have any number of 0xff before it.
    at += marker === 0xff ? 1 : 2 + bytes.readUInt16BE(at + 2);
  }
  return undefined;
};

// The width and height of the PNG `bytes`, from its header, or undefined if it is not one.
const pngSize = (bytes) =>
  bytes.length >= 24 && bytes.toString("latin1", 0, 8) === "\x89PNG\r\n\x1a\n" && bytes.toString("latin1", 12, 16) === "IHDR"
    ? { width: bytes.readUInt32BE(16), height: bytes.readUInt32BE(20) }
    : undefined;

// The pictures of `markdown`, in Markdown or as an `<img>`: the file and the text of each.
const picturesOf = (markdown) => {
  const attribute = (tag, name) => tag.match(new RegExp(`\\s${name}="([^"]*)"`))?.[1] ?? "";
  return [
    ...[...markdown.matchAll(/!\[([^\]]*)\]\(([^)\s]+)[^)]*\)/g)].map(([, alt, file]) => ({ file, alt })),
    ...[...markdown.matchAll(/<img\s[^>]*>/g)].map(([tag]) => ({ file: attribute(tag, "src"), alt: attribute(tag, "alt") })),
  ];
};

// The pictures of `markdown` that are a link, in order, each one and its link in Markdown or in HTML:
// the file, the text and what it opens.
const linkedPicturesOf = (markdown) => {
  const image = "!\\[[^\\]]*\\]\\([^)]*\\)|<img\\s[^>]*>";
  return [
    ...[...markdown.matchAll(new RegExp(`(?<!!)\\[\\s*(${image})\\s*\\]\\(([^)\\s]+)[^)]*\\)`, "g"))].map((match) => ({
      at: match.index,
      inside: match[1],
      link: match[2],
    })),
    ...[...markdown.matchAll(/<a\s(?:[^>]*\s)?href="([^"]+)"[^>]*>([\s\S]*?)<\/a>/g)].map((match) => ({
      at: match.index,
      inside: match[2],
      link: match[1],
    })),
  ]
    .sort((a, b) => a.at - b.at)
    .flatMap(({ inside, link }) => picturesOf(inside).map((picture) => ({ ...picture, link })));
};

const ICON = "crates/plinth-tauri/icons/128x128.png";
const isAddress = (file) => /^https?:\/\//.test(file);

// The picture of a panel in the readme's opening: the first one with a link that is neither the
// icon nor a badge, which another site draws.
const linkedPicture = () => {
  const found = linkedPicturesOf(opening()).find(({ file }) => file !== ICON && !isAddress(file));
  expect(found, "no picture of a panel with a link before the first section").toBeDefined();
  return found;
};

// `markdown` as it is read: without its pictures, the addresses of its links or its HTML tags.
const readable = (markdown) =>
  plain(
    markdown
      .replace(/!\[[^\]]*\]\([^)]*\)/g, "")
      .replace(/<\/?[a-z][^>]*>/gi, "")
      .replace(/\[([^[\]]*)\]\([^)]*\)/g, "$1"),
  );

// The items of the lists of `markdown`, each with what is under it; those of a list inside another
// are part of theirs.
const itemsOf = (markdown) => {
  const items = [];
  let open = false;
  let blank = false;
  for (const line of prose(markdown).split("\n")) {
    if (line.trim() === "") {
      blank = true;
      continue;
    }
    if (/^(?:[-*+]|\d+[.)])\s/.test(line)) {
      items.push(line);
      open = true;
    } else if (open && (!blank || /^\s/.test(line))) {
      items[items.length - 1] += `\n${line}`;
    } else {
      open = false;
    }
    blank = false;
  }
  return items;
};

// The headings of `markdown`, of every level, in order.
const headingsOf = (markdown) =>
  [...prose(markdown).matchAll(/^(#{1,6}) +(.+?) *$/gm)].map(([, marks, text]) => ({ level: marks.length, text }));

// The anchor GitHub gives the heading `text`: its words in lower case, without punctuation, joined by hyphens.
const anchorOf = (text) =>
  text
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, "")
    .replace(/ /g, "-");

// The anchors of the headings of `markdown`: a repeated one takes a number, `-1` the second time.
const anchorsOf = (markdown) => {
  const times = new Map();
  return new Set(
    headingsOf(markdown).map(({ text }) => {
      const anchor = anchorOf(text);
      const before = times.get(anchor) ?? 0;
      times.set(anchor, before + 1);
      return before === 0 ? anchor : `${anchor}-${before}`;
    }),
  );
};

// Where the links and the pictures of `markdown` inside the repository lead, as written.
const relativeLinks = (markdown) =>
  [/\]\(\s*<?([^)\s>]+)/g, /\s(?:href|src)="([^"]+)"/g, /^ *\[[^\]]+\]:\s+(\S+)/gm]
    .flatMap((link) => [...prose(markdown).matchAll(link)].map((match) => match[1]))
    .filter((target) => !/^(?:[a-z][a-z\d+.-]*:|\/\/)/i.test(target));

// Whether `path`, from the root of the repository, is a file or a folder of it, written with the
// same capitals: GitHub tells them apart, and not every disk does.
const inRepo = (path) => {
  if (!existsSync(join(repo, path))) return false;
  const real = relative(realpathSync.native(repo), realpathSync.native(join(repo, path)));
  return real.split(sep).join("/") === path.replace(/^\.?\/?$|\/$/, "");
};

// Whether the relative link `target` of `page` leads to a file or a folder and, with a `#`, to a
// heading of that page.
const leadsSomewhere = (page, target) => {
  const [path, anchor] = target.split("#").map(decodeURIComponent);
  const file = path === "" ? page : posix.join(posix.dirname(page), path);
  if (!inRepo(file)) return false;
  return anchor === undefined || (file.endsWith(".md") && anchorsOf(read(file)).has(anchor));
};

// What is read in one go in `markdown`: each paragraph, and each item of a list without those under
// it. Headings, tables and code blocks are none.
const blocksOf = (markdown) => {
  const item = /^(?:[-*+]|\d+[.)])\s+/;
  const blocks = [];
  let open = false;
  for (const line of prose(markdown).split("\n")) {
    const text = line.replace(/^[\s>]+/, "").trimEnd();
    if (text === "" || /^(?:#{1,6} |\|)/.test(text)) {
      open = false;
      continue;
    }
    if (!open || item.test(text)) blocks.push([]);
    open = true;
    blocks.at(-1).push(text.replace(item, ""));
  }
  return blocks.map((lines) => lines.join(" "));
};

// How many words `text` has, without the addresses of its links or its HTML tags. A sign alone,
// such as `×`, is no word.
const wordCount = (text) =>
  text
    .replace(/\]\([^)]*\)/g, "]")
    .replace(/<\/?[a-z][^>]*>/gi, " ")
    .split(/\s+/)
    .filter((word) => /[\p{L}\p{N}]/u.test(word)).length;

const USING = "docs/using-plinth.md";
const YOURS = "docs/your-templates.md";
const DEVELOPMENT = "docs/development.md";

// The pages a person reads from start to end: none has a long paragraph.
const PAGES_TO_READ = ["README.md", USING, YOURS, DEVELOPMENT];
const LONGEST_BLOCK = 120;
const LONGEST_README = 900;

// Checks that `path` has the title and the `## ` parts given, in order, and that the list before
// the first part links each of them, in the same order and by its name.
const expectParts = (path, title, parts) => {
  const markdown = read(path);
  const headings = headingsOf(markdown);
  const named = (level) => headings.filter((heading) => heading.level === level).map(({ text }) => text);
  expect(named(1), `the title of ${path}`).toEqual([title]);
  expect(named(2), `the parts of ${path}`).toEqual(parts);
  const anchors = parts.map((part) => `#${anchorOf(part)}`);
  const items = prose(markdown).split(/^## /m)[0].match(/^ *(?:[-*+]|\d+[.)]) .*$/gm) ?? [];
  const index = items
    .flatMap((line) => [...line.matchAll(/\[([^\]]+)\]\((#[^)\s]+)\)/g)])
    .map(([, name, anchor]) => ({ name: plain(name), anchor }))
    .filter(({ anchor }) => anchors.includes(anchor));
  expect(index, `the index of ${path}`).toEqual(parts.map((name, at) => ({ name, anchor: anchors[at] })));
};

const USING_PARTS = [
  "The panel",
  "The tray icon",
  "Plinth settings",
  "Using a touch screen",
  "What Plinth never does",
  "When something is not right",
];

// The settings, by the name the window gives each one.
const SETTINGS = [
  "Template",
  "Where the panel goes",
  "Show the panel on this PC",
  "Show as",
  "Sidebar side",
  "Keep the mouse off the panel",
  "Keep windows off the panel",
  "Layout",
  "Key size",
  "Animations",
  "Moving pictures",
  "Language",
  "Template check",
  // The section of the window with every template is a part of its own now.
  "Templates",
  "Buttons",
  "Applications",
  "Plugins",
];

// The names Plinth shows in English: those of its windows, the ones the tray and the dialogs say, from
// Rust, and the titles and labels of its own templates.
const shownNames = () => {
  const labels = [...read("crates/plinth-tauri/src/say/en.rs").matchAll(/^\s*Label::\w+ => "([^"]+)"\.into\(\),$/gm)];
  const recorded = JSON.parse(read("ui/src/testing/fixtures/host-texts.json")).en;
  const templates = "crates/plinth-tauri/bundled-templates";
  const buttons = readdirSync(join(repo, templates), { recursive: true })
    .filter((file) => file.endsWith(".yaml"))
    .flatMap((file) => [...read(`${templates}/${file.split(sep).join("/")}`).matchAll(/\blabel: (?:\{ en: )?"([^"]+)"/g)]);
  return new Set([
    ...textsOf(en),
    // Those with a name after them, as the guides write them: without it.
    en.settings.language.system("").replace(" ()", ""),
    en.panel.question.keep("").replace(" ``", ""),
    ...LANGUAGES.map(({ name }) => name),
    ...labels.map(([, name]) => name),
    ...Object.values(recorded),
    ...buttons.map(([, name]) => name),
    ...builtInTemplates(),
  ]);
};

// What `markdown` has in bold and can be the name of a menu or a setting: with a capital, and
// without code or the full stop, comma or colon of a sentence. With `inSentence`, only what does not
// open its paragraph or its item: a reference opens them with what each one is about.
const namesInBold = (markdown, inSentence) => {
  const text = prose(markdown);
  return [...text.matchAll(/\*\*([^*]+)\*\*/g)]
    .filter(({ index }) => !inSentence || !/(?:^|\n\s*\n|\n\s*(?:[-*]|\d+\.)\s+|[.:]\s+)$/.test(text.slice(0, index)))
    .map(([, bold]) => readable(bold).trim())
    .filter((name) => /^\p{Lu}/u.test(name) && !/[.:,?]$|`/.test(name));
};

// What the guides have in bold and is no name of Plinth: of Windows, of its uninstaller, of a game or of
// the Stream Deck, and what a page only stresses.
const NOT_OF_PLINTH = {
  "README.md": [
    ...["More info", "Run anyway", "World of Warcraft", "PolyForm Noncommercial 1.0.0"],
    ...["Plinth", "Open Plinth", "Pick a template", "Tap a button"],
    ...["No key without a gesture", "Templates carry no commands"],
    "Delete the application data",
  ],
  "docs/using-plinth.md": [
    ...["Animation effects", "Tablet PC Settings", "Setup… → Touch input"],
    ...["The size of the panel", "It only counts with Fixed keys", "If your size does not fit"],
    ...["While the panel is locked, its template does not change", "To use another template for a while"],
    "Turn off Windows' three- and four-finger gestures",
  ],
  "docs/your-templates.md": [
    ...["Apps and Games open programs", "The media and volume keys", "Websites and programs", "Two pages", "Each button"],
    // Its title, once it is copied.
    "Contraband Dev",
    "Delete the application data",
  ],
  "docs/templates.md": [
    ...["Hotkey", "Hotkey Switch", "Create Folder", "Parent Folder", "Previous Page", "Go to Page", "Multi Action"],
    ...["Delay", "Show Title", "Website", "Open", "Open Application", "Where it goes"],
  ],
  "docs/theming.md": [],
};

const CONTRABAND_DEV_PART = "Contraband Dev, for herdr-app";

const YOURS_PARTS = [
  "The templates that come with Plinth",
  "Your own templates",
  CONTRABAND_DEV_PART,
  "Importing a Stream Deck profile",
  "With an AI assistant",
  "Your first template",
  "Where to go next",
];

// How a built-in template is seen: its title in English, from its file.
const titleOf = (file) => {
  const yaml = read(`crates/plinth-tauri/bundled-templates/${file}`);
  const title = /^  name: (?:\{ en: )?"([^"]+)"/m.exec(yaml)?.[1];
  if (title === undefined) throw new Error(`${file} has no title`);
  return title;
};

// The templates in the program, by the title the tray and the settings give each one.
const builtInTemplates = () =>
  readdirSync(join(repo, "crates/plinth-tauri/bundled-templates"), { withFileTypes: true })
    .filter((entry) => entry.isDirectory() || entry.name.endsWith(".yaml"))
    .map((entry) => titleOf(entry.isDirectory() ? `${entry.name}/template.yaml` : entry.name))
    .sort();

// The built-in templates that have a `### ` part of their own in the page, in order: the name of
// each, with or without code marks in the heading, and its text.
const templateParts = () =>
  (section(prose(read(YOURS)), YOURS_PARTS[0]) ?? "")
    .split(/^### /m)
    .slice(1)
    .map((piece) => {
      const [heading, ...text] = piece.split("\n");
      return { name: heading.trim().replace(/^`(.*)`$/, "$1"), text: text.join("\n") };
    });

// The folder of Contraband for developers, which is not installed.
const CONTRABAND_DEV = "crates/plinth-tauri/tests/reference/contraband-dev";

// The names of the front page of a template in a table.
const HOME = /^(?:the )?(?:home|front|main)(?: page)?$/i;

// The keys of Contraband for developers that are of Windows, and not of herdr-app.
const OF_WINDOWS = ["cpu", "volume_down", "volume_up"];

// The buttons of a template that send keys, each with the name of its folder in English (none on the front page), its own
// name and its keys. It reads the file as `contraband-dev/` is written: each button begins with its `id`.
const keysOf = (template) => {
  const yaml = read(`${template}/template.yaml`).split(/^sidebar:/m)[0];
  const [front, folders = ""] = yaml.split(/^folders:/m);
  const english = (text) => text.match(/\b(?:label|name): (?:\{ en: )?"([^"]+)"/)?.[1];
  const buttons = (text, folder) =>
    text
      .split(/^ *- (?=\{ id: )/m)
      .slice(1)
      .map((button) => ({
        id: button.match(/^\{ id: (\w+)/)[1],
        folder,
        name: english(button),
        keys: button.match(/\bkeys: "([^"]+)"/)?.[1],
      }))
      .filter(({ keys }) => keys !== undefined);
  return [
    ...buttons(front.split(/^pages:/m)[1], undefined),
    ...folders.split(/^  - (?=id: )/m).slice(1).flatMap((text) => buttons(text, english(text))),
  ];
};

// A shortcut as the template writes it, whatever the page does: `Ctrl + Page Up` is `ctrl+pageup`.
const chordOf = (text) =>
  text
    .toLowerCase()
    .replace(/\s+/g, "")
    .replace(/↑|arrowup|uparrow/, "up")
    .replace(/↓|arrowdown|downarrow/, "down")
    .replace(/pgup/, "pageup")
    .replace(/pgdn|pgdown/, "pagedown");

// What a cell of a table names: what is in code or in bold in it or, without any, what it has between commas. Two that end
// in a digit with `to` or a dash between them are all from one to the other: «`Tab 1` to `Tab 9`».
const namedIn = (cell) => {
  const marked = /`[^`]+`|\*\*[^*]+\*\*/.test(cell);
  const range = /^(?:to|[–—-]|…)$/;
  const words = marked
    ? cell.split(/(`[^`]+`|\*\*[^*]+\*\*)/).map((word) => word.replace(/`|\*\*/g, "").trim()).filter((word) => word !== "" && word !== ",")
    : cell.split(/,|\s(to|–|—)\s/).filter((word) => word?.trim()).map((word) => word.trim());
  return words.flatMap((word, at) => {
    if (range.test(word)) return [];
    const [from, to] = [words[at - 2], word].map((each) => each?.match(/^(.*?)(\d+)$/));
    if (!range.test(words[at - 1] ?? "") || !from || !to || from[1] !== to[1]) return [word];
    return Array.from({ length: Number(to[2]) - Number(from[2]) }, (_, step) => `${to[1]}${Number(from[2]) + step + 1}`);
  });
};

// The rows of the tables of `markdown`, without their headings: the cells of each.
const rowsOf = (markdown) =>
  prose(markdown)
    .split(/\n\s*\n/)
    .filter((block) => /^\s*\|/.test(block))
    .flatMap((table) => table.trim().split("\n").slice(2))
    .map((row) => row.trim().replace(/^\||\|$/g, "").split("|").map((cell) => cell.trim()));

const DEVELOPMENT_PARTS = [
  "What you need",
  "Run it",
  "Test it",
  "What GitHub checks",
  "The real panel on Windows",
  "Measure a template",
  "The Storybook",
  "Texts and languages",
  "Release it",
  "Commits",
  "More",
];

// The code of `markdown`, one line each: those of its code blocks, without their comments, and what
// the text has in code.
const codeOf = (markdown) => [
  ...[...markdown.matchAll(/^[ \t]*```[^\n]*\n([\s\S]*?)^[ \t]*```[^\n]*$/gm)]
    .flatMap(([, block]) => block.split("\n"))
    .map((line) => line.replace(/(^|\s)#\s.*$/, "").trim())
    .filter((line) => line !== ""),
  ...[...prose(markdown).matchAll(/`([^`]+)`/g)].map(([, code]) => code.replace(/\s+/g, " ")),
];

// The files and folders of the repository that the line `code` names, from its root: a `./` or a
// `../`, that of a command that runs in `ui/`, goes away. A path with a part to fill in, such as
// `<author>`, counts up to the folder before it. What a build makes, in `target/`, is none.
const repoPaths = (code) =>
  [...code.matchAll(/(?<![\w./\\-])(?:\.{1,2}\/)*((?:\.githooks|(?:\.github|assets|crates|docs|schema|scripts|ui)\/)[\w@./-]*)([<{*$]?)/g)]
    .map(([, path, open]) => (open ? path.replace(/[^/]*$/, "") : path.replace(/\.$/, "")));

// The `#[ignore]`d tests of plinth-infra: the name cargo gives each one and the file in `tests/`
// it is in, or undefined for those of the library.
const ignoredTests = () => {
  const crate = "crates/plinth-infra";
  const files = (folder) =>
    readdirSync(join(repo, crate, folder), { recursive: true })
      .map((file) => file.split(sep).join("/"))
      .filter((file) => file.endsWith(".rs"))
      .map((file) => ({ file, code: read(`${crate}/${folder}/${file}`) }));
  const ignored = (code) =>
    [...code.matchAll(/^[ \t]*#\[ignore\b[^\n]*\]\s*(?:#\[[^\n]*\]\s*)*(?:async )?fn (\w+)/gm)].map((match) => match[1]);
  return [
    ...files("src").flatMap(({ file, code }) => {
      const module = file.replace(/(?:\/mod)?\.rs$/, "").replaceAll("/", "::");
      return ignored(code).map((name) => ({ name: `${module}::tests::${name}`, target: undefined }));
    }),
    ...files("tests").flatMap(({ file, code }) =>
      ignored(code).map((name) => ({ name, target: file.replace(/\.rs$/, "") })),
    ),
  ];
};

// Which of `tests`, all of them ignored, the line `command`, a `cargo test … -- --ignored`, runs: by
// its `--lib` and its `--test`, and by the names it gives, before the `--` or after it.
const testsRunBy = (command, tests) => {
  const targets = [];
  const names = [];
  const skipped = [];
  let lib = false;
  let exact = false;
  const words = command.replace(/^.*?\bcargo test\b/, "").trim().split(/\s+/).map((word) => word.replace(/["']/g, ""));
  for (let at = 0; at < words.length; at += 1) {
    const [flag, joined] = words[at].split("=");
    const value = () => joined ?? words[(at += 1)];
    if (flag === "--lib") lib = true;
    else if (flag === "--exact") exact = true;
    else if (flag === "--test") targets.push(value());
    else if (flag === "--skip") skipped.push(value());
    else if (["-p", "--package", "--features", "--test-threads"].includes(flag)) value();
    else if (!flag.startsWith("-")) names.push(flag);
  }
  const matches = (name, filter) => (exact ? name === filter : name.includes(filter));
  return tests
    .filter(({ target }) => (!lib && targets.length === 0) || (target === undefined ? lib : targets.includes(target)))
    .map(({ name }) => name)
    .filter((name) => names.length === 0 || names.some((filter) => matches(name, filter)))
    .filter((name) => !skipped.some((filter) => matches(name, filter)));
};

// The pictures of the windows, at twice their size: the page and the part each one is in. One
// without a height is as tall as what it lists.
const WINDOW_PICTURES = [
  { file: "desktop.png", page: USING, heading: "The panel", width: 900, height: 300 },
  { file: "settings.png", page: USING, heading: "Plinth settings", ...SETTINGS_PICTURE },
  { file: "import.png", page: YOURS, heading: "Importing a Stream Deck profile", width: 560 },
];
const WINDOW_PICTURES_WEIGH = 500_000;

const README_SECTIONS = [
  "What it does",
  "Install (Windows)",
  "First steps",
  "What Plinth never does",
  "How it is built",
  "Documentation",
  "Licence and contributions",
];

// The `## ` section of the readme called `heading`.
const readmeSection = (heading) => {
  const text = section(prose(read("README.md")), heading);
  expect(text, `the readme has no section «${heading}»`).toBeDefined();
  return text;
};

// The badges of the readme: what the address of each one has, and what its text says.
const BADGES = [
  { name: "latest release", file: /^https:\/\/img\.shields\.io\/github\/v\/release\/thenullstackdeveloper\/plinth\b/, alt: /release|version/i },
  { name: "tests", file: /^https:\/\/github\.com\/thenullstackdeveloper\/plinth\/actions\/workflows\/[^/]+\/badge\.svg/, alt: /\bCI\b|\btests?\b/i },
  { name: "Windows", file: /^https:\/\/img\.shields\.io\/.*windows/i, alt: /windows/i },
  { name: "licence", file: /^https:\/\/img\.shields\.io\/.*polyform/i, alt: /licen[cs]e|polyform/i },
];

describe("docs", () => {
  it("the readme has the sections a user needs, in order", () => {
    const headings = prose(read("README.md"))
      .split("\n")
      .filter((line) => line.startsWith("## "))
      .map((line) => line.slice(3).trim());
    expect(headings).toEqual(README_SECTIONS);
  });

  it("the readme has a header", () => {
    // What is centred before the first section, and there: the icon, the name, a sentence, the badges.
    const header = [...opening().matchAll(/<(p|div|h1)\s(?:[^>]*\s)?align="center"[^>]*>[\s\S]*?<\/\1>/g)]
      .map(([block]) => block)
      .join("\n");
    const icon = picturesOf(header).find(({ file }) => file === ICON);
    expect(icon, `no ${ICON} in the header`).toBeDefined();
    expect(inRepo(ICON), `${ICON} does not exist`).toBe(true);
    const title = header.match(/<h1\s[^>]*>\s*Plinth\s*<\/h1>/);
    expect(title, "no centred title").not.toBeNull();

    const badges = linkedPicturesOf(header).filter(({ file }) => isAddress(file));
    expect(badges.length, "badges with a link").toBe(BADGES.length);
    for (const { name, file, alt } of BADGES) {
      const found = badges.filter((badge) => file.test(badge.file));
      expect(found.length, `badges of ${name}`).toBe(1);
      expect(found[0].alt, `the text of the badge of ${name}`).toMatch(alt);
    }
    const [, tests] = badges.map(({ file }) => file.match(/\/workflows\/([^/]+)\/badge\.svg/)).find(Boolean);
    expect(inRepo(`.github/workflows/${tests}`), `no workflow ${tests}`).toBe(true);
    expect(workflow(tests).get("name")).toBe("CI");

    const firstBadge = header.indexOf(badges[0].file);
    expect(header.indexOf(ICON), "the icon goes before the title").toBeLessThan(title.index);
    expect(title.index, "the title goes before the badges").toBeLessThan(firstBadge);
    // Up to the last tag or link that opens before the badge, so its own is not cut in half.
    const between = header.slice(title.index + title[0].length, firstBadge).replace(/(?:<a\s[^>]*>\s*)?(?:<img\s[^>]*|\[?!\[[^\]]*\]\()$/, "");
    expect(wordCount(between), "no sentence between the title and the badges").toBeGreaterThan(3);
    const picture = opening().indexOf(linkedPicture().file);
    expect(badges.every(({ file }) => opening().indexOf(file) < picture), "the badges go before the picture").toBe(true);
  });

  it("the readme is read in one go", () => {
    expect(wordCount(readable(prose(read("README.md"))))).toBeLessThanOrEqual(LONGEST_README);
  });

  it("the first steps are four at most", () => {
    const text = readmeSection("First steps");
    const steps = itemsOf(text);
    expect(steps.length, "no steps").toBeGreaterThan(0);
    expect(steps.length, steps.join("\n")).toBeLessThanOrEqual(4);
    expect(steps.filter((step) => !/^\d/.test(step)), "steps without a number").toEqual([]);
    // As the program writes them.
    const said = readable(steps.join("\n"));
    for (const name of [/\bPlinth settings\b/, /\bFull screen\b/, /\bTemplates?\b/]) {
      expect(said).toMatch(name);
    }
    // A new touch screen is set up apart.
    for (const heading of ["Using a touch screen", "Plinth settings"]) {
      expect(relativeLinks(text)).toContain(`${USING}#${anchorOf(heading)}`);
    }
  });

  it("the readme says what plinth never does", () => {
    const text = readmeSection("What Plinth never does");
    expect(itemsOf(text).length, "rules").toBe(4);
    expect(relativeLinks(text)).toContain(`${USING}#${anchorOf("What Plinth never does")}`);
  });

  it("the readme says how it is built", () => {
    const text = readmeSection("How it is built");
    for (const name of [/\bRust\b/, /\bTauri\b/, /\bReact\b/, /\bhexagonal\b/i, /\bStorybook\b/, /\bWindows\b/]) {
      expect(readable(text)).toMatch(name);
    }
    expect(relativeLinks(text)).toContain("docs/architecture.md");
  });

  it("the readme leads to every page", () => {
    const pages = relativeLinks(read("README.md")).map((target) => posix.normalize(target.split("#")[0]));
    for (const guide of ["templates", "theming", "architecture", "status", "roadmap"].map((name) => `docs/${name}.md`)) {
      expect(pages).toContain(guide);
    }
    for (const page of [USING, YOURS, DEVELOPMENT]) {
      expect(pages).toContain(page);
    }
  });

  it("the readme names no version", () => {
    // The licence has a version of its own.
    const text = read("README.md").replace(/noncommercial(?:[\s/_-]|%20)*1\.0\.0/gi, "");
    expect(text).not.toContain(JSON.parse(read("ui/package.json")).version);
    // Nor an old one, once the program has another.
    expect(text.match(/\d+\.\d+\.\d+/g) ?? []).toEqual([]);
  });

  // `docs/assistant/header.md` is apart: its anchors are those of the guide it opens, which
  // `assistant_guide.rs` checks.
  it("every relative link of the docs leads somewhere", () => {
    const guides = readdirSync(join(repo, "docs")).filter((name) => name.endsWith(".md"));
    const links = ["README.md", ...guides.map((name) => `docs/${name}`)].flatMap((page) =>
      relativeLinks(read(page)).map((target) => ({ page, target })),
    );
    expect(links.filter(({ page }) => page === "README.md").length).toBeGreaterThanOrEqual(6);
    expect(links.filter(({ target }) => target.includes("#")).length).toBeGreaterThan(50);
    const broken = links.filter(({ page, target }) => !leadsSomewhere(page, target));
    expect(broken.map(({ page, target }) => `${page}: ${target}`)).toEqual([]);
  });

  // The roadmap and the status page tell what happened, so they may name what is gone.
  it("no page names a template or an action Plinth no longer brings", () => {
    const history = ["docs/roadmap.md", "docs/status.md"];
    const markdownIn = (folder, options) =>
      readdirSync(join(repo, folder), options)
        .map((name) => `${folder}/${name.split(sep).join("/")}`)
        .filter((path) => path.endsWith(".md"));
    const pages = ["README.md", ...markdownIn("docs"), ...markdownIn("docs/assistant", { recursive: true })].filter(
      (path) => !history.includes(path),
    );
    expect(pages).toEqual(
      expect.arrayContaining(["docs/templates.md", YOURS, USING, "docs/assistant/plinth-templates/SKILL.md"]),
    );
    const named = pages.flatMap((path) =>
      read(path)
        .split("\n")
        .flatMap((line, index) =>
          (line.match(/\bwow-demo\b|\bwow-default-keys\b|\bwow\.\w*/g) ?? []).map(
            (name) => `${path}:${index + 1}: ${name}`,
          ),
        ),
    );
    expect(named).toEqual([]);
  });

  it("no paragraph of the pages a person reads is long", () => {
    for (const page of PAGES_TO_READ) {
      const blocks = blocksOf(read(page)).map((text) => ({ words: wordCount(text), start: text.slice(0, 60) }));
      expect(blocks.length, page).toBeGreaterThan(10);
      expect(blocks.filter(({ words }) => words > LONGEST_BLOCK), page).toEqual([]);
    }
  });

  it("using plinth has a part for each thing", () => {
    expectParts(USING, "Using Plinth", USING_PARTS);
    const settings = section(prose(read(USING)), "Plinth settings");
    expect(headingsOf(settings).filter(({ level }) => level === 3).map(({ text }) => text)).toEqual(SETTINGS);
    // As the window writes them, in English.
    const written = textsOf(en);
    expect(SETTINGS.filter((name) => !written.includes(name)), "names the window does not have").toEqual([]);
  });

  it("every menu and setting the guides name is one Plinth has, in English", () => {
    const shown = shownNames();
    // The lists are read: a name of each is there.
    for (const name of ["Key size", "Settings…", "Reload templates", "System default", "Lock", "English"]) {
      expect(shown).toContain(name);
    }
    for (const [page, others] of Object.entries(NOT_OF_PLINTH)) {
      const reference = ["docs/templates.md", "docs/theming.md"].includes(page);
      const names = [...new Set(namesInBold(read(page), reference))];
      expect(names.filter((name) => shown.has(name)).length, `names of Plinth in ${page}`).toBeGreaterThan(1);
      expect(names.filter((name) => !shown.has(name) && !others.includes(name)), `${page} names what Plinth does not have`).toEqual([]);
      expect(others.filter((name) => !names.includes(name)), `${page} no longer says these: take them out of the list`).toEqual([]);
    }
  });

  it("using plinth says how to follow the guides with Plinth in English", () => {
    const text = part(read(USING), "Language");
    expect(text, "no part «Language»").toBeDefined();
    // In one paragraph: these guides, and what to pick to see the names they use.
    const said = paragraphs(text).filter((each) => /\bguides?\b|\bpages?\b/i.test(each) && /\*\*English\*\*/.test(each));
    expect(said.length, "nothing says to pick **English** to follow the guides").toBeGreaterThan(0);
    expect(text).toMatch(/\*\*System default\*\*/);
    // Whoever has Plinth in another language finds it before the parts that name its menus.
    const start = prose(read(USING)).split(/^## /m)[0];
    expect(plain(start)).toMatch(/\bin English\b/);
    expect(start).toContain("](#language)");
    expect(start, "the setting, by the word it always has").toMatch(/\*\*(?:\[)?Language\b/);
  });

  it("your templates has a part for each thing", () => {
    expectParts(YOURS, "Your templates", YOURS_PARTS);
    const names = builtInTemplates();
    expect(names).toContain("Night Shift");
    const parts = templateParts();
    expect(parts.map(({ name }) => name).sort(), "a part for each built-in template").toEqual(names);
    expect(parts.filter(({ text }) => text.trim() === "").map(({ name }) => name), "parts with nothing").toEqual([]);
  });

  it("development has a part for each thing", () => {
    expectParts(DEVELOPMENT, "Development", DEVELOPMENT_PARTS);
    expect(prose(read("README.md"))).toContain(`](${DEVELOPMENT})`);
  });

  it("the commands of development name what the repository has", () => {
    const code = codeOf(read(DEVELOPMENT));
    const { scripts } = JSON.parse(read("ui/package.json"));
    // Commands of pnpm itself, not scripts.
    const own = ["install", "exec"];
    const named = code.flatMap((line) => [...line.matchAll(/\bpnpm --dir ui (?:run )?([\w:-]+)/g)].map((match) => match[1]));
    const used = new Set(named.filter((name) => !own.includes(name)));
    expect(used.size, [...used].join(", ")).toBeGreaterThanOrEqual(8);
    expect([...used].filter((name) => !Object.hasOwn(scripts, name)), "no such script in ui/package.json").toEqual([]);

    const paths = new Set(code.flatMap(repoPaths));
    for (const path of ["scripts/fitness.sh", "scripts/third-party-notices.sh", ".githooks"]) {
      expect([...paths], "the paths the page names").toContain(path);
    }
    expect([...paths].filter((path) => !inRepo(path)), "not in the repository").toEqual([]);
  });

  it("the uinput command of development runs only the uinput test", () => {
    const uinput = "input_uinput::tests::emits_key_a_to_real_uinput";
    const tests = ignoredTests();
    // Without the others, any command would do.
    expect(tests.map(({ name }) => name)).toContain(uinput);
    expect(tests.length).toBeGreaterThan(1);
    const commands = codeOf(read(DEVELOPMENT)).filter((line) => /\bcargo test\b.*\s--(?:include-)?ignored\b/.test(line));
    expect(commands.length, "no command for the uinput test").toBeGreaterThan(0);
    for (const command of commands) {
      expect(command).toMatch(/\s(?:-p|--package)[ =]plinth-infra\b/);
      expect(command).toMatch(/\s-- (?:.*\s)?--ignored\b/);
      expect(testsRunBy(command, tests), command).toEqual([uinput]);
    }
  });

  it("the pictures of the windows are in their part, whole and light", () => {
    let weight = 0;
    for (const { file, page, heading, width, height } of WINDOW_PICTURES) {
      const text = section(prose(read(page)), heading);
      expect(text, `${page} has no part «${heading}»`).toBeDefined();
      const picture = picturesOf(text).find((each) => each.file === `images/${file}`);
      expect(picture, `no images/${file} in «${heading}»`).toBeDefined();
      expect(picture.alt, `the text of ${file}`).toMatch(/\w+\s+\w+/);
      const path = join(repo, "docs/images", file);
      expect(existsSync(path), `docs/images/${file} does not exist`).toBe(true);
      const size = pngSize(readFileSync(path));
      expect(size, `${file} as a PNG`).toEqual({ width: 2 * width, height: height ? 2 * height : expect.any(Number) });
      weight += statSync(path).size;
    }
    expect(weight).toBeLessThan(WINDOW_PICTURES_WEIGH);
  });

  it("the readme shows a picture of a panel", () => {
    const { alt, file, link } = linkedPicture();
    expect(link).toBe(NIEBLA_STORY);
    expect(alt).toContain("Niebla");
    expect(alt).toContain("Enshrouded");
    const path = join(repo, file);
    expect(existsSync(path), `${file} does not exist`).toBe(true);
    expect(jpegSize(readFileSync(path)), `${file} as a JPEG`).toEqual({ width: 1920, height: 480 });
    expect(statSync(path).size).toBeLessThan(300_000);
  });

  it("the story the picture opens exists", () => {
    const file = "components/Panel.stories.tsx";
    const stories = read(`ui/src/${file}`);
    const [meta] = stories.match(/^const meta\b[\s\S]*?^\}/m) ?? [];
    const [story] = stories.match(/^export const Niebla: Story = \{[\s\S]*?^\};/m) ?? [];
    expect(meta, `no meta in ${file}`).toBeDefined();
    expect(story, `no story Niebla in ${file}`).toBeDefined();
    const title = meta.match(/\btitle: "([^"]+)"/)?.[1];
    const id = new URL(linkedPicture().link).searchParams.get("path")?.replace(/^\/story\//, "");
    expect(id).toBe(toId(title, storyNameFromExport("Niebla")));
    expect(read("ui/src/story-inventory.txt").split(/\r?\n/)).toContain(`${file}#Niebla`);
    // A story with `!dev` is not in the menu.
    expect(meta).not.toContain("!dev");
    expect(story).not.toContain("!dev");
  });

  it("the docs say niebla is unofficial", () => {
    // In the readme, next to the picture; in the guides, next to the address of its folder.
    const example = (path) => paragraphs(read(path)).find((paragraph) => hasAddress(paragraph, NIEBLA_EXAMPLE)) ?? "";
    for (const [path, text] of [
      ["README.md", opening()],
      ...["docs/templates.md", "docs/assistant/plinth-templates/SKILL.md"].map((guide) => [guide, example(guide)]),
    ]) {
      const notice = paragraphs(text).find((paragraph) =>
        [/niebla/i, /enshrouded/i, /unofficial/i, /keen games/i].every((words) => words.test(readable(paragraph))),
      );
      expect(notice, `${path} has no paragraph with the notice`).toBeDefined();
    }
    // Among the reference templates too, on its own line of the list.
    const list = section(read("docs/templates.md"), "The reference templates") ?? "";
    expect(plain(list.split(/^- /m).find((item) => item.startsWith("`niebla/`")) ?? "")).toMatch(/Enshrouded.*unofficial/);
    // The sentence as it is read, without the addresses of its links.
    expect(readable(opening())).toContain(NIEBLA_NOTICE);
    expect(hasAddress(opening(), NIEBLA_EXAMPLE), `no ${NIEBLA_EXAMPLE} in the readme`).toBe(true);
  });

  it("the readme links your templates, which links the template format guide", () => {
    expect(prose(read("README.md"))).toContain(`](${YOURS})`);
    const next = section(prose(read(YOURS)), "Where to go next");
    expect(next, "no part «Where to go next»").toBeDefined();
    expect(next).toContain("](templates.md)");
    expect(statSync(join(repo, "docs/templates.md")).isFile()).toBe(true);
  });

  it("the readme states the licence and that contributions are closed", () => {
    // In their section: the badge names the licence too.
    const text = readable(readmeSection("Licence and contributions"));
    expect(text).toContain("PolyForm Noncommercial 1.0.0");
    expect(text).toContain("not accepting code contributions");
  });

  it("the docs explain built-in and user templates", () => {
    for (const path of [YOURS, "docs/templates.md"]) {
      const doc = read(path);
      expect(doc, path).toContain("%APPDATA%\\plinth\\templates");
      expect(doc, path).toContain("Reload templates");
      expect(doc, path).toContain("Open templates folder");
      expect(doc, path).not.toContain("greyed out");
    }
  });

  it("the docs explain the display settings", () => {
    const using = read(USING);
    expect(using).toContain("Plinth settings");
    expect(using).toContain("Full screen");
    expect(read("docs/templates.md")).toContain("checked against the size of the panel");
  });

  it("the docs describe fixed square keys", () => {
    const templates = read("docs/templates.md");
    expect(templates).toContain("square keys");
    expect(templates).toContain("size.button.min");
    // Both layouts, and the key size, which only counts with one of them.
    for (const doc of ["docs/templates.md", "docs/theming.md", USING]) {
      expect(read(doc), doc).toContain("Fill screen");
      expect(read(doc), doc).toContain("Fixed keys");
    }
    expect(plain(templates)).not.toContain("the smallest a key can get");
    expect(plain(templates)).toMatch(/key size`?[^.]*\bonly\b[^.]*Fixed keys|\bonly\b[^.]*Fixed keys[^.]*key size/i);
    // Where the icon goes depends on the layout and the button's shape.
    expect(templates).toContain("the icon above the text");
    expect(templates).toContain("the icon beside the text");
    expect(read("docs/theming.md")).toContain("square keys");
    for (const doc of ["README.md", USING]) {
      expect(read(doc), doc).not.toContain("10 columns");
      expect(read(doc), doc).not.toContain("(80, the default)");
    }
  });

  it("using plinth explains the key size", () => {
    // A part of its own, with the choices in bold as the settings name them.
    const keySize = part(read(USING), "Key size");
    expect(keySize, "no part «Key size»").toBeDefined();
    for (const name of ["Small", "Medium", "Large"]) {
      expect(keySize, name).toMatch(new RegExp(`\\*\\*${name}\\.?\\*\\*`));
    }
  });

  it("using plinth explains how much the pictures move", () => {
    // A part of its own, with the choices in bold as the settings name them.
    const pictures = part(read(USING), "Moving pictures");
    expect(pictures, "no part «Moving pictures»").toBeDefined();
    for (const name of ["Quality", "Balanced", "Performance"]) {
      expect(pictures, name).toMatch(new RegExp(`\\*\\*${name}\\.?\\*\\*`));
    }
    // What cannot be slowed, so nobody takes it for a fault.
    expect(plain(prose(pictures))).toMatch(/\bSVG\b/);
  });

  it("the template guide says how to save a picture that can be slowed", () => {
    const said = paragraphs(prose(read("docs/templates.md"))).filter((each) => /\bBalanced\b/.test(each));
    expect(said.length, "nothing says what Balanced does to a picture").toBeGreaterThan(0);
    // With a tool anybody has, and how.
    expect(read("docs/templates.md")).toMatch(/img2webp[^\n]*-kmax/);
  });

  it("using plinth explains both layouts", () => {
    // A part of its own, with the choices in bold as the settings name them.
    const layout = part(read(USING), "Layout");
    expect(layout, "no part «Layout»").toBeDefined();
    for (const name of ["Fill screen", "Fixed keys"]) {
      expect(layout, name).toContain(`**${name}**`);
    }
    expect(part(read(USING), "Key size"), "no part «Key size»").toBeDefined();
    // The desktop shortcuts are those of Windows in English.
    expect(plain(prose(read(USING)))).toContain("Windows in English");
  });

  it("the docs name the desktop template as the default", () => {
    const page = plain(prose(read(YOURS)));
    // The built-in templates, the default one first.
    const names = templateParts().map(({ name }) => name);
    expect([...names].sort()).toEqual(["Contraband", "Features", "Night Shift", "V Rising"]);
    expect(names[0], "Night Shift is not the first").toBe("Night Shift");
    expect(page).toContain("Plinth opens with the template you chose last, or with the built-in Night Shift");
    // What is seen is the title: its folder is for who writes templates.
    for (const seen of [YOURS, USING]) {
      expect(read(seen), seen).not.toMatch(/`(contraband|desktop|v-rising)\/`|`features(\.yaml)?`/);
    }
    expect(page).toContain("Lucide");

    const guide = read("docs/templates.md");
    expect(guide).toContain("**Night Shift**, in the folder `desktop/`, is the template Plinth opens");
    expect(guide.replace(/\s+/g, " ")).toContain("stays in **Built-in**, and so does `features.yaml`");
  });

  // The two guides that say what Night Shift has: the one for people and the one of the format.
  const ofNightShift = () => [
    [YOURS, templateParts().find(({ name }) => name === "Night Shift").text],
    ["docs/templates.md", prose(read("docs/templates.md")).split(/\n\s*\n/).find((each) => each.startsWith("**Night Shift**"))],
  ];

  it("the guides say what the meters of Night Shift show, and where their limits are changed", () => {
    for (const [page, text] of ofNightShift()) {
      expect(text, `${page} has no part of Night Shift`).toBeDefined();
      const said = plain(text);
      expect(said, page).toMatch(/\bradars?\b/i);
      // The alarm of each, which is at its limit and not only over it.
      for (const limit of ["80 %", "95 %"]) expect(said, page).toContain(limit);
      expect(said, `${page} says what it was`).not.toMatch(/above 8[05] %/);
      expect(said, page).toContain("opens the Task Manager");
      expect(text, page).toMatch(/\]\((?:templates\.md)?#widget\)/);
    }
    // For who only wants another limit, and writes no template.
    expect(ofNightShift()[0][1]).toContain("](using-plinth.md#plugins)");
    expect(read("docs/status.md"), "the state of the widgets").toContain("Performance Meter");
    expect(read("docs/status.md"), "what it was").not.toContain("The built-in `desktop/` and its copy without icons show the time, the CPU load (red above 80)");
  });

  it("the guide says what moves in Contraband, how to slow it, and the screen it asks for", () => {
    const { text } = templateParts().find(({ name }) => name === "Contraband");
    const said = plain(text);
    expect(said, "nothing says that it moves").toMatch(/\b(?:moves?|moving|motion)\b/i);
    // Each of the two settings, by its name.
    expect(said, "what stands it still").toMatch(/\bReduce motion\b/);
    expect(said, "what slows it").toMatch(/\bMoving pictures\b/);
    expect(said).toMatch(/\b826\s?×\s?286\b/);
    // The one for developers is not installed, so it is told apart.
    expect(relativeLinks(text)).toContain(`#${anchorOf(CONTRABAND_DEV_PART)}`);
  });

  // Its part of the page, whole.
  const ofContrabandDev = () => {
    const text = section(read(YOURS), CONTRABAND_DEV_PART);
    expect(text, `no part «${CONTRABAND_DEV_PART}»`).toBeDefined();
    return text;
  };

  it("the guide says where Contraband Dev is, how to copy it and how to give it to herdr-app", () => {
    const text = ofContrabandDev();
    const said = plain(text);
    expect(inRepo(`${CONTRABAND_DEV}/template.yaml`), `${CONTRABAND_DEV} has no template`).toBe(true);
    const folders = [`${REFERENCE}/contraband-dev`, `](../${CONTRABAND_DEV}`];
    expect(folders.some((folder) => hasAddress(text, folder)), "no link to its folder").toBe(true);
    expect(said, "it does not come with Plinth").toMatch(/\bnot\b[^.]*\b(?:come|installed|bring|brings)\b|\bPlinth does not\b/i);
    const copied = paragraphs(text).find((each) => each.includes("%APPDATA%\\plinth\\templates"));
    expect(copied, "nothing says where it is copied to").toBeDefined();
    expect(plain(copied)).toMatch(/\bcopy\b/i);
    expect(said).toContain("Reload templates");
    // To herdr-app alone, which is set in a part of the window.
    const given = paragraphs(text).filter((each) => relativeLinks(each).includes(`using-plinth.md#${anchorOf("Applications")}`));
    expect(given.length, "no link to «Applications»").toBeGreaterThan(0);
    expect(given.map(plain).join(" ")).toMatch(/\bherdr-app\b/);
  });

  it("the guide warns that the shortcuts of Contraband Dev are those of its author", () => {
    const text = ofContrabandDev();
    const notice = paragraphs(text).map(plain).filter((each) => /\bauthor\b|\bwho made (?:it|the template)\b/i.test(each) && /\bdefaults?\b|\bnot\b[^.]*\b(?:comes? with|brings?|out of the box)\b/i.test(each));
    expect(notice.length, "no paragraph says whose they are, and that they are not the default ones").toBeGreaterThan(0);
    // With those of herdr-app, a number of a space is one of a tab.
    const numbers = [/\bspaces?\b/i, /\btabs?\b/i, /\bdefaults?\b|\bwith (?:those|them)\b|\bcomes? with\b/i];
    expect(notice.some((each) => numbers.every((word) => word.test(each))), "nothing says that those of the spaces and of the tabs change places").toBe(true);
  });

  it("the guide says in which layouts Changes and Files of Contraband Dev answer", () => {
    const text = ofContrabandDev();
    // These two only answer in the layouts that have them.
    const layouts = paragraphs(text).map(plain).find((each) => /\bherdr-world\b/.test(each)) ?? "";
    for (const word of [/\bmain\b/, /\bChanges\b/, /\bFiles\b/]) expect(layouts, "where Changes and Files answer").toMatch(word);
  });

  it("the guide says what the panel does when 1Password or Slack come to the front", () => {
    const said = paragraphs(ofContrabandDev()).map(plain).filter((each) => /\b1Password\b/.test(each) && /\bSlack\b/.test(each));
    expect(said.length, "nothing names the two").toBeGreaterThan(0);
    expect(said.some((each) => /\bback\b|\breturns?\b/i.test(each) && /\btemplate\b/i.test(each)), "nothing says that the panel changes and comes back").toBe(true);
  });

  it("the table of Contraband Dev has the shortcut of each of its keys, button by button", () => {
    const buttons = keysOf(CONTRABAND_DEV);
    // The 52 that `key_timeline.rs` has for herdr-app, and the three of Windows.
    expect(buttons.length).toBe(55);
    expect(new Set(buttons.map(({ folder }) => folder))).toEqual(new Set([undefined, "Agents", "Spaces", "Tabs", "Panes"]));
    expect(buttons.at(-1)).toEqual({ id: "close_pane", folder: "Panes", name: "Close pane", keys: "alt+w" });

    const folders = [...new Set(buttons.map(({ folder }) => folder).filter(Boolean))];
    const rows = rowsOf(ofContrabandDev());
    expect(rows.length, "no table").toBeGreaterThan(0);
    // Each name of a row with its shortcut, and the folder the row says, if it says one.
    const told = rows.flatMap((cells) => {
      const all = cells.map(namedIn);
      const isPlace = HOME.test(all[0][0]) || (folders.includes(all[0][0]) && cells.length > 2);
      const place = isPlace ? all[0][0] : undefined;
      const [names, chords] = isPlace ? all.slice(1) : all;
      expect(names.length, `as many names as shortcuts in: ${cells.join(" | ")}`).toBe(chords.length);
      return names.map((name, at) => ({ place, name, keys: chordOf(chords[at]) }));
    });
    const isAt = (place, folder) => place === undefined || (folder === undefined ? HOME.test(place) : place === folder);
    const places = told.map(({ place }) => place).filter((place) => place !== undefined && !HOME.test(place));
    expect(places.filter((place) => !folders.includes(place)), "folders it does not have").toEqual([]);

    const say = ({ folder, place, name, keys }) => `${folder ?? place ?? "home"} / ${name}: ${keys}`;
    const missing = buttons
      .filter(({ id }) => !OF_WINDOWS.includes(id))
      .filter(({ folder, name, keys }) => !told.some((row) => row.name === name && row.keys === keys && isAt(row.place, folder)));
    expect(missing.map(say), "keys the table does not have").toEqual([]);
    const old = told.filter((row) => !buttons.some(({ folder, name, keys }) => row.name === name && row.keys === keys && isAt(row.place, folder)));
    expect(old.map(say), "rows that are of no key").toEqual([]);
  });

  it("the format guide names contraband-dev among the reference templates", () => {
    const list = section(read("docs/templates.md"), "The reference templates") ?? "";
    const item = list.split(/^- /m).find((each) => each.startsWith("`contraband-dev/`"));
    expect(item, "no `contraband-dev/` in the list").toBeDefined();
    expect(plain(item)).toMatch(/\bherdr-app\b/);
  });

  it.each([
    ["Contraband", "crates/plinth-tauri/bundled-templates/contraband"],
    ["Contraband Dev", CONTRABAND_DEV],
  ])("development says what %s weighs, as it is", (name, folder) => {
    const weight = readdirSync(join(repo, folder), { recursive: true, withFileTypes: true })
      .filter((entry) => entry.isFile())
      .reduce((sum, entry) => sum + statSync(join(entry.parentPath, entry.name)).size, 0);
    // In millions of bytes, with one decimal, which may be left out when it is a zero.
    const figure = (weight / 1e6).toFixed(1);
    const said = new RegExp(`(?<![\\d.])${figure.replace(/\.0$/, "(?:.0)?").replaceAll(".", "\\.")}\\s?MB\\b`);
    // By its title, whether the page writes that or its folder.
    const about = paragraphs(read(DEVELOPMENT))
      .filter((each) => /\bMB\b/.test(each) && /\bcontraband\b/i.test(each))
      .map((each) => plain(each).replace(/`contraband-dev\/?`/g, "Contraband Dev").replace(/`contraband\/?`/g, "Contraband"))
      .join(" ");
    // What is between each of the two and the next one is about it.
    const pieces = about.split(/\b(Contraband Dev|Contraband)\b/);
    const isSaid = [1, -1].some((side) => pieces.some((piece, at) => at % 2 === 0 && pieces[at - side] === name && said.test(piece)));
    expect(isSaid, `no paragraph says that ${name} weighs ${figure} MB`).toBe(true);
  });

  it("development says what a template is advised to weigh, and how to measure the three", () => {
    const advice = paragraphs(read(DEVELOPMENT)).map(plain).filter((each) => /\b4\s?MB\b/.test(each));
    expect(advice.some((each) => /\brecommend|\badvis/i.test(each)), "4 MB as an advice").toBe(true);
    const measure = section(read(DEVELOPMENT), "Measure a template");
    const commands = codeOf(measure).filter((line) => line.startsWith("node ui/scripts/measure-templates.mjs"));
    expect(commands.length, "no command of measure-templates.mjs").toBeGreaterThan(0);
  });

  it("the guides have every page of Features", () => {
    const yaml = read("crates/plinth-tauri/bundled-templates/features.yaml").split(/^folders:/m)[0];
    const pages = [...yaml.matchAll(/^  - id: (\w+)\n    name: \{ en: "([^"]+)"/gm)].map(([, id, name]) => ({ id, name }));
    expect(pages.map(({ id }) => id)).toContain("meters");
    const features = templateParts().find(({ name }) => name === "Features").text;
    const rows = [...features.matchAll(/^\| `([^`]+)` \| (.+) \|$/gm)].map(([, name]) => name);
    expect(rows, "the table of the pages").toEqual(pages.map(({ name }) => name));
    const guide = prose(read("docs/templates.md")).split(/^- \*\*/m).find((each) => each.startsWith("`features.yaml`**"));
    expect(pages.filter(({ id }) => !guide.includes(`\`${id}\``)).map(({ id }) => id), "pages the format guide does not say").toEqual([]);
  });

  it("the docs name the V Rising template", () => {
    const vRising = templateParts().find(({ name }) => name === "V Rising");
    expect(vRising, "no part «V Rising»").toBeDefined();
    expect(plain(vRising.text)).toContain("default keys of V Rising 1.1");
    expect(read("docs/templates.md")).toContain("`v-rising/`");
  });

  it("the architecture doc no longer calls plinth-tauri a later phase", () => {
    const architecture = read("docs/architecture.md");
    expect(architecture).not.toContain("does not exist yet");
    expect(architecture).not.toContain("later phase");
  });

  it("the roadmap states the vision and the rules as rewritten", () => {
    const roadmap = plain(read("docs/roadmap.md"));
    for (const text of [
      "takes Stream Deck's interaction model (folders, multi actions, states, gestures, profiles) as its reference, and differs in form factor, game awareness and declarative templates.",
      "Tablet-style multi-page navigation (swipe), plus folders that open on top and close with back/home.",
      "A binding is a finite, bounded plan of steps: keys, game actions, panel actions and waits. Templates never run commands or programs.",
      "A human gesture on the panel fires one finite, bounded plan; nothing fires without one.",
      "No key without a human gesture. Every keystroke starts with a human gesture on the panel (tap, long press, double tap, a finger held down). A gesture may fire a sequence, hold keys or repeat them; what is held or repeated stops when the user stops it (lifting the finger, another gesture, or closing Plinth) and when the template changes, on its own too, as the user goes from one application to another (2026-12-28). Nothing is ever fired by game state, or by which application is in front.",
      "The panel may show data the game exposes, including what an addon the user installed writes through the game's own addon API (logs, saved variables), and data of the system Plinth reads itself (the time, the CPU load, the memory in use). What a widget shows is a reading too. A reading may choose what a key shows, including which action the next human gesture fires; it never fires one.",
      "Never touch the game's memory or write its files.",
      "An interface the game publishes for other programs to read (a telemetry stream, a documented shared memory such as Assetto Corsa's, a local API) is a reading, not touching its memory.",
      "Closed catalog for templates. Templates may only describe panel actions, catalog game actions, literal keys, named launchers, sequences of these, widgets by name, with settings of a closed set of types, and sources of data from Plinth's closed catalog; a template never carries a path or a command. Launchers are defined by the user or shipped by Plinth, and the user can hide them. Widgets are shipped by Plinth. Schema validation stays fully offline",
      "Data the game or the system exposes may be read and shown, never acted on.",
    ]) {
      expect(roadmap, text).toContain(text);
    }
    for (const text of [
      "deliberately differentiated",
      "not a fixed grid + folders",
      "Only keystrokes are representable",
      "One tap fires one finite key",
      "nothing fires without a human tap",
      "A reading may change what the panel displays",
      "Arbitrary commands or programs are unrepresentable",
      "keystrokes only",
      "Data the game exposes may be read and shown",
      "named launchers and sequences of these;",
    ]) {
      expect(roadmap, text).not.toContain(text);
    }
  });

  it("the roadmap settles the template of an application and the launcher rule", () => {
    const roadmap = read("docs/roadmap.md");
    const parked = section(roadmap, "Parked / future");
    const open = section(roadmap, "Open decisions");
    expect(parked).toBeDefined();
    expect(open).toBeDefined();
    expect(plain(parked)).not.toContain("auto-detection");
    for (const text of [
      "The template of an application → DECIDED (2026-12-28): it follows the window in front.",
      "It replaces the parked game auto-detection",
      "Launch programs from a key → DECIDED (2026-12-09): a template names a launcher; being built.",
      "For the editor: a screen to show, hide, order, add and remove launchers; and a key showing the program's own icon, taken from the executable itself",
    ]) {
      expect(plain(open), text).toContain(text);
    }
    for (const text of [
      "→ OPEN (raised 2026-11-29)",
      "→ OPEN (raised 2026-11-30)",
      "whether to build it is still open",
      "PLANNED FOR LATER (2026-12-02), as smart profiles",
    ]) {
      expect(plain(open), text).not.toContain(text);
    }
  });

  it("the architecture doc puts the split by kind at the step", () => {
    const architecture = plain(read("docs/architecture.md"));
    expect(architecture).toContain(
      "Each step does exactly one thing: a panel step never reaches the input layer, a key step never touches state. A button may combine both kinds of step.",
    );
    expect(architecture).not.toContain("an app button never injects keys");
  });

  it("the template guide refuses app.quit while locked by default and states that the format is in development", () => {
    const guide = read("docs/templates.md");
    expect(plain(guide)).toContain(
      "`app.quit` (closes Plinth; refused while the panel is locked, unless the template says otherwise)",
    );
    expect(plain(guide)).not.toContain("even while the panel is locked");
    const status = section(guide, "Format status");
    expect(status).toBeDefined();
    expect(plain(status)).toContain("The template format is in development.");
    expect(plain(status)).toContain(
      "It freezes with the release that announces a stable format, before community templates open.",
    );
  });

  it("the docs drop a press made while a blocking press runs", () => {
    const guide = read("docs/templates.md");
    expect(guide).toContain("### `block_other_presses`");
    for (const doc of ["docs/templates.md", "docs/status.md"]) {
      expect(plain(read(doc)), doc).not.toContain("answers no other press");
    }
  });

  it("the docs say Quit asks first", () => {
    expect(plain(read("docs/templates.md"))).toContain("Quit Plinth?");
    expect(plain(read(USING))).toContain("Quit asks first");
  });

  // The guide carries the same part, written from the format guide.
  describe.each(["docs/templates.md", "docs/assistant/plinth-templates/SKILL.md"])(
    "the moving backgrounds in %s",
    (path) => {
      const formats = () => {
        const text = part(read(path), "Formats");
        expect(text, `${path} has no part «Formats»`).toBeDefined();
        return plain(text);
      };

      it("says what each kind of background costs", () => {
        expect(missingCosts(formats()), "costs not stated").toEqual([]);
        expect(formats()).toMatch(/\b(?:one|a|single) (?:\w+ )?core\b/i);
      });

      it("says what Reduce motion does to an svg", () => {
        const text = plain(formats());
        expect(text).toMatch(/An SVG, on its first instant, and it stays an SVG/);
        expect(text).toMatch(/An image that starts empty[^.]* stands still empty/);
      });

      it("warns that a moving background can distract in a game", () => {
        expect(warnsOfDistraction(formats()), "no warning about games").toBe(true);
      });

      it.each(MOVING_EXAMPLES)("says where the example is and which folder to copy it to: %s", (example) => {
        const text = paragraphs(part(read(path), "Formats") ?? "").find((each) => hasAddress(each, example));
        expect(text, `no ${example}`).toBeDefined();
        // In its own paragraph, so an example does not pass with what another one says.
        expect(text).toContain("%APPDATA%\\plinth\\templates");
      });
    },
  );

  describe("the checks on GitHub", () => {
    const development = () => {
      // Its part alone: the others name Windows too, the system and not the workflow.
      const text = section(prose(read(DEVELOPMENT)), "What GitHub checks");
      expect(text, `${DEVELOPMENT} has no part «What GitHub checks»`).toBeDefined();
      return text;
    };
    // By the names the files give them, so the page cannot keep an old one.
    const said = (file) => {
      const names = ["ci.yml", "windows.yml"].map((each) => workflow(each).get("name"));
      const name = workflow(file).get("name");
      const text = saidOf(development(), names).get(name);
      expect(text, `«What GitHub checks» does not name the workflow «${name}»`).toBeDefined();
      return text;
    };

    it("the page says what the CI workflow checks, and where", () => {
      const text = said("ci.yml");
      expect(text).toMatch(/\b(?:portable|crates)\b/i);
      expect(
        runsOn(text, {
          Linux: [/\bformat/i, /\bClippy\b/i, /\btests?\b/i],
          Windows: [/\binterface\b/i, /\bVitest\b/, /\bPlaywright\b/],
        }),
        `Rust on Linux and the interface on Windows, in: ${text}`,
      ).toBe(true);
    });

    it("the page says what the Windows workflow checks", () => {
      const text = said("windows.yml");
      expect(text).toMatch(/\bClippy\b/i);
      expect(text).toMatch(/\b(?:all|every|whole|full)\b[^.;]*\btests?\b/i);
      expect(text).toMatch(/\b(?:architectur|fitness)/i);
    });

    it("the page says the workflows run on every push, to any branch", () => {
      const sentences = plain(development()).split(/(?<=[.!?])\s+/);
      expect(
        sentences.some(
          (sentence) =>
            /\b(?:every|each|any) push\b/i.test(sentence) &&
            /\b(?:any|every|each|all|whatever the) (?:\w+ )?branch(?:es)?\b/i.test(sentence),
        ),
        "no sentence about every push to any branch",
      ).toBe(true);
    });

    it("the workflows run what the page says", () => {
      const runs = (file, runner, commands) =>
        jobsOf(file).some(
          ({ job }) =>
            job.get("runs-on")?.startsWith(runner) &&
            commands.every((command) => command.test(job.get("steps") ?? "")),
        );
      expect(runs("ci.yml", "ubuntu", [/cargo fmt\b/, /cargo clippy\b/, /cargo test\b/]), "Rust in CI").toBe(true);
      expect(runs("ci.yml", "windows", [/pnpm --dir ui test\b/, /pnpm --dir ui e2e\b/]), "interface in CI").toBe(true);

      const rust = jobsOf("windows.yml").find(({ id }) => id === "rust")?.job;
      expect(rust, "windows.yml has no job «rust»").toBeDefined();
      expect(rust.get("runs-on")).toMatch(/^windows-/);
      const steps = rust.get("steps");
      expect(steps).toMatch(/cargo clippy\b/);
      // All the crates, plinth-tauri too: one it leaves out has a job of its own.
      expect(steps).toMatch(/cargo test\b.*--workspace\b/);
      const apart = [...steps.matchAll(/--exclude[ =](\S+)/g)].map(([, name]) => name);
      for (const name of apart) {
        expect(runs("windows.yml", "windows", [new RegExp(`cargo test -p ${name} --features \\S+$`, "m")]), name).toBe(true);
      }
      expect(steps).toContain("scripts/fitness.sh");

      // A warning of Clippy that does not fail is one nobody reads.
      for (const file of ["ci.yml", "windows.yml"]) {
        const lints = jobsOf(file).flatMap(({ job }) => (job.get("steps") ?? "").match(/cargo clippy\b.*/g) ?? []);
        expect(lints.length, file).toBeGreaterThan(0);
        expect(lints.filter((lint) => !lint.endsWith("-- -D warnings")), file).toEqual([]);
      }
    });

    it("the Windows workflow opens the real panel, and the page says so", () => {
      const panel = jobsOf("windows.yml").find(({ id }) => id === "real-panel")?.job;
      expect(panel, "windows.yml has no job «real-panel»").toBeDefined();
      expect(panel.get("runs-on")).toMatch(/^windows-/);
      const steps = panel.get("steps");
      // The published program first, kept under another name, and the test build in its place.
      const order = [
        // What an earlier run left in the cache of `target` would pass for this one's.
        /actions\/cache@/,
        /Remove-Item target\/real-panel -Recurse/,
        /cargo build -p plinth-tauri --features custom-protocol\n/,
        /target\/debug\/plinth-normal\.exe/,
        /cargo build -p plinth-tauri --features custom-protocol,test-mode\b/,
        /pnpm --dir ui e2e:real\b/,
      ].map((step) => steps.search(step));
      expect(order.every((index) => index >= 0), order.join(", ")).toBe(true);
      expect([...order].sort((a, b) => a - b)).toEqual(order);
      // A failure there fails the workflow.
      expect(steps).not.toContain("continue-on-error");
      expect(panel.has("continue-on-error")).toBe(false);
      expect(said("windows.yml")).toMatch(/\breal panel\b/i);
    });

    describe.each([
      { file: "ci.yml", name: "CI" },
      { file: "windows.yml", name: "Windows" },
    ])("the workflow in $file", ({ file, name }) => {
      it(`is called ${name}`, () => {
        expect(workflow(file).get("name")?.replace(/["']/g, "")).toBe(name);
      });

      it("runs on a push to any branch and on pull requests", () => {
        const triggers = entries(workflow(file).get("on") ?? "");
        for (const trigger of ["push", "pull_request"]) {
          expect(triggers.has(trigger), trigger).toBe(true);
          // No filter, or one that lets every branch through.
          const filters = [...entries(triggers.get(trigger))].filter(
            ([key, value]) => !(key === "branches" && value.replace(/[\s"'[\]-]/g, "") === "**"),
          );
          expect(filters, `filters of ${trigger}`).toEqual([]);
        }
      });

      it("runs each job once, for at most 20 minutes", () => {
        const jobs = jobsOf(file);
        expect(jobs.length).toBeGreaterThan(0);
        for (const { id, job } of jobs) {
          // The pull request of an own branch has had its push already.
          expect(expression(job.get("if")), `if of ${id}`).toBe(
            "github.event_name=='push'||github.event.pull_request.head.repo.fork",
          );
          expect(Number(job.get("timeout-minutes")), `timeout-minutes of ${id}`).toBeGreaterThan(0);
          expect(Number(job.get("timeout-minutes")), `timeout-minutes of ${id}`).toBeLessThanOrEqual(20);
        }
      });

      it("only reads the repository", () => {
        expect([...entries(workflow(file).get("permissions") ?? "")]).toEqual([["contents", "read"]]);
        // The permissions of a job replace those of the workflow.
        expect(jobsOf(file).filter(({ job }) => job.has("permissions")).map(({ id }) => id)).toEqual([]);
      });

      it("cancels the run a newer push replaces, except on main", () => {
        const concurrency = entries(workflow(file).get("concurrency") ?? "");
        // By branch, so a push does not cancel the run of another one; and by workflow, so the two
        // do not cancel each other.
        expect(concurrency.get("group")).toMatch(/github\.(?:ref|head_ref)\b/);
        expect(concurrency.get("group")).toMatch(/github\.workflow\b/);
        expect(expression(concurrency.get("cancel-in-progress"))).toBe("github.ref!='refs/heads/main'");
      });
    });
  });

  it("every property of the template schema is documented", () => {
    // Every key under a `properties` of the schema, at any depth: the format's fields.
    const names = new Set();
    const walk = (node) => {
      if (Array.isArray(node)) node.forEach(walk);
      else if (node !== null && typeof node === "object") {
        Object.keys(node.properties ?? {}).forEach((name) => names.add(name));
        Object.values(node).forEach(walk);
      }
    };
    walk(JSON.parse(read("schema/plinth.template.schema.json")));
    expect(names.size).toBeGreaterThan(30);
    // Named in code in the prose of the template guide or the theming guide, not only in an example.
    const guides = prose(read("docs/templates.md")) + prose(read("docs/theming.md"));
    const missing = [...names].filter((name) => !guides.includes(`\`${name}\``));
    expect(missing).toEqual([]);
  });
});
