// @vitest-environment node
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const read = (path) => readFileSync(join(repo, path), "utf8");

// Fenced code blocks hold shell comments and examples, not headings or links.
const prose = (markdown) => markdown.replace(/^```[^\n]*\n[\s\S]*?^```[^\n]*$/gm, "");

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
    // Both layouts, and the key size as the smallest a key can get in the default one.
    for (const doc of ["docs/templates.md", "docs/theming.md", "README.md"]) {
      expect(read(doc), doc).toContain("Fill screen");
      expect(read(doc), doc).toContain("Fixed keys");
    }
    expect(templates).toContain("the smallest a key can get");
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

  it("the architecture doc no longer calls plinth-tauri a later phase", () => {
    const architecture = read("docs/architecture.md");
    expect(architecture).not.toContain("does not exist yet");
    expect(architecture).not.toContain("later phase");
  });
});
