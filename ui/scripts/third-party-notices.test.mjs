// @vitest-environment node
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import { assetNotice, cratesFrom, jsPackageNotice, jsPackagesFrom, renderNotices } from "./third-party-notices.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "..", "..");
const fixture = (name) => JSON.parse(readFileSync(join(here, "fixtures", name), "utf8"));

const crate = (name, version, text) => ({
  name,
  version,
  license: "MIT",
  licenses: [{ id: "MIT", text }],
});

const occurrences = (haystack, needle) => haystack.split(needle).length - 1;

const tableRows = (notices, heading) => {
  const start = notices.indexOf(`## ${heading}\n`);
  const end = notices.indexOf("\n## ", start + 1);
  return notices
    .slice(start, end)
    .split("\n")
    .filter((line) => line.startsWith("| ") && !line.startsWith("| Crate |") && !line.startsWith("| Package |"));
};

describe("third-party notices", () => {
  const temporary = [];

  afterEach(() => {
    for (const dir of temporary.splice(0)) rmSync(dir, { recursive: true, force: true });
  });

  it("turns the cargo-about json into crates with every licence they use", () => {
    const crates = cratesFrom(fixture("cargo-about.json"));

    expect(crates.map((c) => `${c.name} ${c.version}`).sort()).toEqual([
      "dpi 0.1.2",
      "dtoa-short 0.3.5",
      "tao 0.37.3",
      "webview2-com 0.39.1",
    ]);
    const dpi = crates.find((c) => c.name === "dpi");
    expect(dpi.license).toBe("Apache-2.0 AND MIT");
    expect(dpi.licenses.map((l) => l.id)).toEqual(["Apache-2.0", "MIT"]);
    expect(dpi.licenses[0].text).toContain("Apache License");
    expect(dpi.licenses[1].text).toContain("Permission is hereby granted");
  });

  it("renders every crate with its version, licence and source link", () => {
    const crates = cratesFrom(fixture("cargo-about.json"));
    const notices = renderNotices({ crates, js: [] });

    expect(crates).toHaveLength(4);
    for (const c of crates) {
      expect(notices).toContain(
        `| ${c.name} | ${c.version} | ${c.license} | https://crates.io/crates/${c.name}/${c.version} |\n`,
      );
    }
  });

  it("prints each licence text once, with everyone who uses it", () => {
    const about = fixture("cargo-about.json");
    const apache = about.licenses.find((l) => l.id === "Apache-2.0").text;
    const notices = renderNotices({ crates: cratesFrom(about), js: [] });

    expect(occurrences(notices, apache)).toBe(1);
    expect(occurrences(notices, "### Licence text ")).toBe(3);
    expect(notices).toContain(`Used by: dpi 0.1.2, tao 0.37.3\n\n\`\`\`\`text\n${apache}\n\`\`\`\``);
    expect(notices).toContain("Used by: dpi 0.1.2, webview2-com 0.39.1\n");
    expect(notices).toContain("Used by: dtoa-short 0.3.5\n");
    expect(notices.endsWith("````\n")).toBe(true);
    expect(notices.endsWith("\n\n")).toBe(false);
  });

  it("renders JavaScript packages with their licence texts", () => {
    const makePackage = (name, license, files) => {
      const dir = mkdtempSync(join(tmpdir(), "notices-"));
      temporary.push(dir);
      writeFileSync(join(dir, "package.json"), JSON.stringify({ name, version: "1.0.0", license }));
      writeFileSync(join(dir, "README.md"), "not a licence");
      mkdirSync(join(dir, "dist"));
      for (const [file, text] of Object.entries(files)) writeFileSync(join(dir, file), text);
      return jsPackageNotice({ name, version: "1.0.0", path: dir });
    };
    const dual = makePackage("dual", "Apache-2.0 OR MIT", {
      "LICENSE-MIT": "MIT text of dual",
      "LICENSE-APACHE-2.0": "Apache text of dual",
    });
    const single = makePackage("single", "0BSD", { "LICENSE.txt": "0BSD text\r\nof single" });

    expect(dual.licenses.map((l) => l.id)).toEqual(["LICENSE-APACHE-2.0", "LICENSE-MIT"]);
    const notices = renderNotices({ crates: [], js: [single, dual] });
    expect(notices).toContain(
      "| dual | 1.0.0 | Apache-2.0 OR MIT | https://www.npmjs.com/package/dual/v/1.0.0 |\n",
    );
    expect(notices).toContain("| single | 1.0.0 | 0BSD | https://www.npmjs.com/package/single/v/1.0.0 |\n");
    expect(notices).toContain("Used by: dual 1.0.0\n\n````text\nApache text of dual\n````");
    expect(notices).toContain("Used by: dual 1.0.0\n\n````text\nMIT text of dual\n````");
    expect(notices).toContain("Used by: single 1.0.0\n\n````text\n0BSD text\nof single\n````");
    expect(notices).not.toContain("\r");
    expect(notices).not.toContain("not a licence");
  });

  it("orders entries by name and then by version", () => {
    const notices = renderNotices({
      crates: [crate("foo", "1.10.0", "ten"), crate("bar", "2.0.0", "bar"), crate("foo", "1.9.0", "nine")],
      js: [crate("zeta", "1.0.0", "zeta"), crate("alpha", "1.0.0", "alpha")],
    });

    expect(tableRows(notices, "Rust crates").map((row) => row.split(" | ").slice(0, 2).join(" "))).toEqual([
      "| bar 2.0.0",
      "| foo 1.9.0",
      "| foo 1.10.0",
    ]);
    expect(tableRows(notices, "JavaScript packages").map((row) => row.split(" | ")[0])).toEqual([
      "| alpha",
      "| zeta",
    ]);
    expect(notices.indexOf("Used by: foo 1.9.0")).toBeLessThan(notices.indexOf("Used by: foo 1.10.0"));
    expect(notices.indexOf("Used by: bar 2.0.0")).toBeLessThan(notices.indexOf("Used by: foo 1.9.0"));
    expect(notices.indexOf("Used by: foo 1.10.0")).toBeLessThan(notices.indexOf("Used by: alpha 1.0.0"));
  });

  it("reads an asset whose source lines are in another file", () => {
    const dtcg = join(repo, "crates", "plinth-infra", "tests", "dtcg");
    expect(assetNotice("DTCG test suite and schemas", dtcg, "README.md")).toMatchObject({
      version: "882ebd6716abef9a46d8ef5fb12e82009d6cee2e",
      url: "https://github.com/design-tokens/community-group",
      license: "W3C 3-clause BSD License",
    });
    expect(() => assetNotice("DTCG test suite and schemas", dtcg)).toThrow(/SOURCE\.md/);
  });

  it("renders the icons and other assets", () => {
    const asset = assetNotice("Fixture icons", join(here, "fixtures", "asset"));
    expect(asset).toMatchObject({
      name: "Fixture icons",
      version: "2.3.4",
      url: "https://example.com/fixture-icons",
      license: "ISC AND MIT",
    });
    const text = "ISC License\n\nCopyright (c) Fixture Icons\n\nThe MIT License (MIT) (for the icons listed above)\n";
    const crates = cratesFrom(fixture("cargo-about.json"));
    const notices = renderNotices({ crates, js: [], assets: [asset] });

    expect(occurrences(notices, "## Icons and other assets\n")).toBe(1);
    expect(notices).toContain(
      "| Fixture icons | 2.3.4 | ISC AND MIT | https://example.com/fixture-icons |\n",
    );
    expect(occurrences(notices, text)).toBe(1);
    expect(notices).toContain(`### Fixture icons 2.3.4\n\n\`\`\`\`text\n${text}\n\`\`\`\``);
    expect(notices).not.toContain("\r");
    // Its text is not one of the licence texts of the crates and packages.
    expect(occurrences(notices, "### Licence text ")).toBe(3);
    expect(notices.indexOf("## Icons and other assets")).toBeLessThan(notices.indexOf("## Licence texts"));
    // Without assets, there is no section for them.
    expect(renderNotices({ crates, js: [] })).not.toContain("## Icons and other assets");
  });

  it("gives the notice of a project after its licence, and is of the version that compiles the brains", () => {
    const folder = join(repo, "plugins", "licences", "assemblyscript");
    const asset = assetNotice("AssemblyScript standard library", folder);
    const [licence, notice] = ["LICENSE", "NOTICE"].map((file) => readFileSync(join(folder, file), "utf8"));
    expect(licence).toContain("Apache License");
    expect(notice).toContain("The following authors have all licensed their contributions to AssemblyScript");
    expect(asset.text).toBe(`${licence}\n${notice}`);

    const { devDependencies } = JSON.parse(readFileSync(join(repo, "plugins", "package.json"), "utf8"));
    expect(asset.version).toBe(devDependencies.assemblyscript);
    const notices = readFileSync(join(repo, "THIRD-PARTY-NOTICES.md"), "utf8");
    expect(notices).toContain(`| AssemblyScript standard library | ${asset.version} | Apache-2.0 | https://github.com/AssemblyScript/assemblyscript |`);
    expect(notices).toContain(notice.trim().split("\n")[0]);
  });

  it("walks the whole pnpm dependency tree without duplicates", () => {
    const packages = jsPackagesFrom(fixture("pnpm-list.json"));

    expect(packages.map((p) => `${p.name} ${p.version}`)).toEqual([
      "@tauri-apps/api 2.12.5",
      "react 19.3.1",
      "react-dom 19.3.1",
      "scheduler 0.28.0",
    ]);
    expect(packages.find((p) => p.name === "scheduler").path).toBe(
      "node_modules/.pnpm/scheduler@0.28.0/node_modules/scheduler",
    );
  });

  it("the committed notices cover the production dependencies", () => {
    const path = join(repo, "THIRD-PARTY-NOTICES.md");
    expect(existsSync(path)).toBe(true);
    const notices = readFileSync(path, "utf8");
    const { dependencies } = JSON.parse(readFileSync(join(repo, "ui", "package.json"), "utf8"));

    expect(Object.keys(dependencies).length).toBeGreaterThan(0);
    for (const name of Object.keys(dependencies)) expect(notices).toContain(`| ${name} |`);
    for (const name of ["tauri", "wry", "windows"]) expect(notices).toContain(`| ${name} |`);
    expect(notices).toContain("| Lucide | 1.84.0 | ISC AND MIT | https://github.com/lucide-icons/lucide |");
    expect(notices).toContain(
      "| game-icons.net | 82d948812bfe3f269ef8f731dcdb07b08160edc4 | CC-BY-3.0 | https://github.com/game-icons/icons |",
    );
    expect(notices).toContain(
      "| DTCG test suite and schemas | 882ebd6716abef9a46d8ef5fb12e82009d6cee2e | W3C 3-clause BSD License | https://github.com/design-tokens/community-group |",
    );
    expect(notices).toContain("Contributions to Test Suites and Other Software are made under the");
    expect(tableRows(notices, "Rust crates").length).toBeGreaterThanOrEqual(200);
  });

  it("the game-icons.net licence credits the author of every folder Plinth carries", () => {
    const gameIcons = join(repo, "assets", "icons", "game-icons");
    const license = readFileSync(join(gameIcons, "LICENSE"), "utf8").replace(/\r\n?/g, "\n");
    // The licence of the collection, as it comes, lists its authors and asks for the credit.
    const heading = "\nCredits, by folder:\n\n";
    expect(license).toContain('Please, include a mention "Icons made by {author}" in your derivative work.');
    expect(license).toContain("every SVG file\nof every folder except badges/, 4180 files, without changing them.");
    expect(license).toContain(heading);
    const [collection, credits] = license.split(heading);
    const authors = collection
      .split("\n")
      .filter((line) => line.startsWith("- "))
      .map((line) => line.slice(2).split(",")[0].replace(/ - CC0$/, ""));

    const folders = readdirSync(gameIcons, { withFileTypes: true })
      .filter((entry) => entry.isDirectory())
      .map((entry) => entry.name)
      .sort();
    expect(folders).toHaveLength(36);
    expect(folders).not.toContain("badges");
    const lines = credits.trimEnd().split("\n");
    expect(lines.map((line) => line.slice(2, line.indexOf("/:")))).toEqual(folders);
    for (const [i, folder] of folders.entries()) {
      const match = lines[i].match(/^- ([a-z0-9-]+)\/: Icons made by (.+)\. Available on https:\/\/game-icons\.net$/);
      expect(match, lines[i]).not.toBeNull();
      // Each author is one the collection lists; `various-artists` is not an author.
      if (folder === "various-artists") expect(match[2]).toBe("various artists");
      else expect(authors, folder).toContain(match[2]);
    }
  });
});
