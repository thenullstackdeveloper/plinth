import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

import { gameIconSvg, sizedSvg } from "./render-icons.mjs";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const gameIcons = join(repo, "assets", "icons", "game-icons");

/** Every `<author>/<name>.svg` of assets/icons/game-icons/, sorted. */
function gameIconFiles() {
  return readdirSync(gameIcons, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .flatMap((author) =>
      readdirSync(join(gameIcons, author.name))
        .filter((name) => name.endsWith(".svg"))
        .map((name) => `${author.name}/${name}`),
    )
    .sort();
}

/** The name game-icons.net shows for the author of a folder: `delapouite` is "Delapouite". */
const authorName = (folder) => folder[0].toUpperCase() + folder.slice(1);

describe("render-icons", () => {
  it("the game-icons adapter drops the background, recolours the icon and sizes it", () => {
    const svg =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="M0 0h512v512H0z"/><path fill="#fff" d="M1 1h10v10H1z"/></svg>';

    const sized = gameIconSvg(svg, 256, "#e6e8f0");

    expect(sized).not.toContain('<path d="M0 0h512v512H0z"/>');
    expect(sized).not.toContain('fill="#fff"');
    expect(sized).toContain('<path fill="#e6e8f0" d="M1 1h10v10H1z"/>');
    expect(sized).toMatch(/^<svg\b[^>]*\swidth="256"/);
    expect(sized).toMatch(/^<svg\b[^>]*\sheight="256"/);
    expect(sized).toContain('viewBox="0 0 512 512"');
  });

  it("the game-icons adapter fits every game icon in the repository", () => {
    const files = gameIconFiles();
    expect(files.length).toBeGreaterThan(0);
    for (const file of files) {
      const sized = gameIconSvg(readFileSync(join(gameIcons, file), "utf8"), 256, "#e6e8f0");
      expect(sized, file).not.toContain("M0 0h512v512H0z");
      expect(sized, file).not.toContain("#fff");
      expect(sized, file).toMatch(/^<svg\b[^>]*\swidth="256" height="256"/);
    }
  });

  it("the Lucide adapter sizes the icon and strokes it in the colour", () => {
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" stroke="currentColor"></svg>';

    expect(sizedSvg(svg, 128, "#e6e8f0")).toBe(
      '<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" stroke="#e6e8f0"></svg>',
    );
  });

  it("every game icon is credited", () => {
    const license = readFileSync(join(gameIcons, "LICENSE"), "utf8").replace(/\r\n?/g, "\n");
    // The licence of the game-icons repository, as it comes, asks for the credit.
    expect(license).toContain('Please, include a mention "Icons made by {author}" in your derivative work.');
    const heading = "\nIcons used in Plinth\n";
    expect(license).toContain(heading);
    const credits = license
      .slice(license.indexOf(heading) + heading.length)
      .split("\n")
      .filter((line) => line.startsWith("- "));

    const files = gameIconFiles();
    expect(files.length).toBeGreaterThan(0);
    for (const file of files) {
      const author = authorName(file.split("/")[0]);
      const line = credits.find((credit) => credit.startsWith(`- ${file}:`));
      expect(line, `${file} is not credited`).toBeDefined();
      expect(line).toContain(`Icons made by ${author}. Available on https://game-icons.net`);
    }
    // And no credit for an icon that is not in the repository.
    expect(credits.map((credit) => credit.slice(2, credit.indexOf(":")))).toEqual(files);
  });
});
