// @vitest-environment node
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { storyNameFromExport, toId } from "storybook/internal/csf";
import { describe, expect, it } from "vitest";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const read = (path) => readFileSync(join(repo, path), "utf8");

// Fenced code blocks hold shell comments and examples, not headings or links.
const prose = (markdown) => markdown.replace(/^```[^\n]*\n[\s\S]*?^```[^\n]*$/gm, "");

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

// The first picture of the readme's opening that is a link: its text, its file and what it opens.
const linkedPicture = () => {
  const found = opening().match(/\[!\[([^\]]*)\]\(([^)\s]+)\)\]\(([^)\s]+)\)/);
  expect(found, "no picture with a link before the first section").not.toBeNull();
  const [, alt, file, link] = found;
  return { alt, file, link };
};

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

const README_SECTIONS = [
  "What it is",
  "Install (Windows)",
  "Using the panel",
  "Templates",
  "What Plinth never does",
  "Status",
  "Development",
  "Contributing",
  "License",
];

describe("docs", () => {
  it("the readme has the sections a user needs, in order", () => {
    const headings = prose(read("README.md"))
      .split("\n")
      .filter((line) => line.startsWith("## "))
      .map((line) => line.slice(3).trim());
    expect(headings).toEqual(README_SECTIONS);
  });

  it("every relative link in the readme points to a file that exists", () => {
    const targets = [...prose(read("README.md")).matchAll(/\]\(([^)\s]+)\)/g)]
      .map((match) => match[1])
      .filter((target) => !target.startsWith("http") && !target.startsWith("#"));
    expect(targets.length).toBeGreaterThanOrEqual(6);
    const missing = targets.filter((target) => {
      const path = join(repo, decodeURIComponent(target.split("#")[0]));
      return !existsSync(path) || !statSync(path).isFile();
    });
    expect(missing).toEqual([]);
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
        [/niebla/i, /enshrouded/i, /unofficial/i, /keen games/i].every((words) => words.test(plain(paragraph))),
      );
      expect(notice, `${path} has no paragraph with the notice`).toBeDefined();
    }
    // Among the reference templates too, on its own line of the list.
    const list = section(read("docs/templates.md"), "The reference templates") ?? "";
    expect(plain(list.split(/^- /m).find((item) => item.startsWith("`niebla/`")) ?? "")).toMatch(/Enshrouded.*unofficial/);
    // The sentence as it is read, without the addresses of its links.
    expect(plain(opening().replace(/\[([^[\]]*)\]\([^)\s]+\)/g, "$1"))).toContain(NIEBLA_NOTICE);
    expect(hasAddress(opening(), NIEBLA_EXAMPLE), `no ${NIEBLA_EXAMPLE} in the readme`).toBe(true);
  });

  it("the readme links the template format guide", () => {
    const readme = prose(read("README.md"));
    const templates = readme.split(/^## /m).find((section) => section.startsWith("Templates\n"));
    expect(templates).toBeDefined();
    expect(templates).toContain("](docs/templates.md)");
    expect(statSync(join(repo, "docs/templates.md")).isFile()).toBe(true);
  });

  it("the readme states the licence and that contributions are closed", () => {
    const readme = read("README.md");
    expect(readme).toContain("PolyForm Noncommercial 1.0.0");
    expect(readme).toContain("not accepting code contributions");
  });

  it("the docs explain built-in and user templates", () => {
    for (const path of ["README.md", "docs/templates.md"]) {
      const doc = read(path);
      expect(doc, path).toContain("%APPDATA%\\plinth\\templates");
      expect(doc, path).toContain("Reload templates");
      expect(doc, path).toContain("Open templates folder");
      expect(doc, path).not.toContain("greyed out");
    }
  });

  it("the docs explain the display settings", () => {
    const readme = read("README.md");
    expect(readme).toContain("Plinth settings");
    expect(readme).toContain("Full screen");
    expect(read("docs/templates.md")).toContain("checked against the size of the panel");
  });

  it("the docs describe fixed square keys", () => {
    const templates = read("docs/templates.md");
    expect(templates).toContain("square keys");
    expect(templates).toContain("size.button.min");
    // Both layouts, and the key size, which only counts with one of them.
    for (const doc of ["docs/templates.md", "docs/theming.md", "README.md"]) {
      expect(read(doc), doc).toContain("Fill screen");
      expect(read(doc), doc).toContain("Fixed keys");
    }
    expect(plain(templates)).not.toContain("the smallest a key can get");
    expect(plain(templates)).toMatch(/key size`?[^.]*\bonly\b[^.]*Fixed keys|\bonly\b[^.]*Fixed keys[^.]*key size/i);
    // Where the icon goes depends on the layout and the button's shape.
    expect(templates).toContain("the icon above the text");
    expect(templates).toContain("the icon beside the text");
    expect(read("docs/theming.md")).toContain("square keys");
    expect(read("README.md")).not.toContain("10 columns");
    expect(read("README.md")).not.toContain("(80, the default)");
  });

  it("the readme explains the key size", () => {
    const using = prose(read("README.md"))
      .split(/^## /m)
      .find((section) => section.startsWith("Using the panel\n"));
    expect(using).toBeDefined();
    // In bold, as the settings name them; a bullet's own name ends with a period.
    for (const name of ["Key size", "Small", "Medium", "Large"]) {
      expect(using, name).toMatch(new RegExp(`\\*\\*${name}\\.?\\*\\*`));
    }
  });

  it("the readme explains both layouts", () => {
    const using = prose(read("README.md"))
      .split(/^## /m)
      .find((section) => section.startsWith("Using the panel\n"));
    expect(using).toBeDefined();
    // A bullet of its own, with the choices in bold as the settings name them.
    expect(using).toContain("**Layout.**");
    for (const name of ["Fill screen", "Fixed keys", "Key size"]) {
      expect(using, name).toContain(`**${name}**`);
    }
    // The desktop shortcuts are those of Windows in English.
    expect(using).toContain("Windows in English");
  });

  it("the docs name the desktop template as the default", () => {
    const readme = prose(read("README.md"));
    const templates = readme.split(/^## /m).find((section) => section.startsWith("Templates\n"));
    expect(templates).toBeDefined();
    // The built-in templates, the default one first.
    const builtIn = ["**`desktop/`**", "**`wow-default-keys`**", "**`wow-demo`**"].map((name) =>
      templates.indexOf(name),
    );
    expect(builtIn.every((index) => index >= 0), builtIn.join(", ")).toBe(true);
    expect([...builtIn].sort((a, b) => a - b)).toEqual(builtIn);
    expect(templates).toContain("Plinth opens with the template you chose last, or with the built-in `desktop/`");
    expect(readme).toContain("Lucide");
    expect(readme).not.toContain("or with the built-in `wow-default-keys`");

    const guide = read("docs/templates.md");
    expect(guide).toContain("`desktop/` is the template Plinth opens");
    expect(guide).toContain("`wow-default-keys.yaml` and `wow-demo.yaml`, stay in **Built-in**");
  });

  it("the docs name the V Rising template", () => {
    const templates = section(prose(read("README.md")), "Templates");
    expect(templates).toBeDefined();
    expect(templates).toContain("**`v-rising/`**");
    expect(plain(templates)).toContain("default keys of V Rising 1.1");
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
      "No key without a human gesture. Every keystroke starts with a human gesture on the panel (tap, long press, double tap, a finger held down). A gesture may fire a sequence, hold keys or repeat them; what is held or repeated stops when the user stops it (lifting the finger, another gesture, or closing Plinth). Nothing is fired or stopped by game state.",
      "The panel may show data the game exposes, including what an addon the user installed writes through the game's own addon API (logs, saved variables), and data of the system Plinth reads itself (the time, the CPU load, the memory in use). A reading may choose what a key shows, including which action the next human gesture fires; it never fires one.",
      "Never touch the game's memory or write its files.",
      "An interface the game publishes for other programs to read (a telemetry stream, a documented shared memory such as Assetto Corsa's, a local API) is a reading, not touching its memory.",
      "Closed catalog for templates. Templates may only describe panel actions, catalog game actions, literal keys, named launchers, sequences of these and sources of data from Plinth's closed catalog; a template never carries a path or a command. Launchers are defined by the user or shipped by Plinth, and the user can hide them. Schema validation stays fully offline",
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

  it("the roadmap plans auto-detection as smart profiles and settles the launcher rule", () => {
    const roadmap = read("docs/roadmap.md");
    const parked = section(roadmap, "Parked / future");
    const open = section(roadmap, "Open decisions");
    expect(parked).toBeDefined();
    expect(open).toBeDefined();
    expect(plain(parked)).not.toContain("auto-detection");
    for (const text of [
      "Pick the template when an application starts → PLANNED FOR LATER (2026-12-02), as smart profiles.",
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
    expect(plain(read("README.md"))).toContain("Quit asks first");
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
      const text = section(prose(read("README.md")), "Development");
      expect(text).toBeDefined();
      return text;
    };
    // By the names the files give them, so the readme cannot keep an old one.
    const said = (file) => {
      const names = ["ci.yml", "windows.yml"].map((each) => workflow(each).get("name"));
      const name = workflow(file).get("name");
      const text = saidOf(development(), names).get(name);
      expect(text, `Development does not name the workflow «${name}»`).toBeDefined();
      return text;
    };

    it("the readme says what the CI workflow checks, and where", () => {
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

    it("the readme says what the Windows workflow checks", () => {
      const text = said("windows.yml");
      expect(text).toMatch(/\bClippy\b/i);
      expect(text).toMatch(/\b(?:all|every|whole|full)\b[^.;]*\btests?\b/i);
      expect(text).toMatch(/\b(?:architectur|fitness)/i);
    });

    it("the readme says the workflows run on every push, to any branch", () => {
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

    it("the workflows run what the readme says", () => {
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
      // All the crates, plinth-tauri too.
      expect(steps).toMatch(/cargo test\b.*--workspace\b/);
      expect(steps).not.toContain("--exclude");
      expect(steps).toContain("scripts/fitness.sh");

      // A warning of Clippy that does not fail is one nobody reads.
      for (const file of ["ci.yml", "windows.yml"]) {
        const lints = jobsOf(file).flatMap(({ job }) => (job.get("steps") ?? "").match(/cargo clippy\b.*/g) ?? []);
        expect(lints.length, file).toBeGreaterThan(0);
        expect(lints.filter((lint) => !lint.endsWith("-- -D warnings")), file).toEqual([]);
      }
    });

    it("the Windows workflow opens the real panel, and the readme says so", () => {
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
          expect(job.get("timeout-minutes"), `timeout-minutes of ${id}`).toBe("20");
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
