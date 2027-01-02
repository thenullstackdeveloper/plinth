// What the drawings of the templates are written with: each is an SVG in a string, all strokes.

/** The stops of a gradient: each its place, its colour and, if it is not opaque, how much. */
const stops = (all) =>
  all.map(([at, colour, opacity]) => `<stop offset="${at}" stop-color="${colour}"${opacity === undefined ? "" : ` stop-opacity="${opacity}"`}/>`).join("");

/** A linear gradient, down (`v`), across (`h`) or from corner to corner (`d`). */
export const lg = (id, all, direction = "v") => {
  const [x2, y2] = { v: [0, 1], h: [1, 0], d: [1, 1] }[direction];
  return `<linearGradient id="${id}" x1="0" y1="0" x2="${x2}" y2="${y2}">${stops(all)}</linearGradient>`;
};

/** A radial gradient; `at` places it. */
export const rg = (id, all, at = "") => `<radialGradient id="${id}" ${at}>${stops(all)}</radialGradient>`;

/** A picture of `width` by `height`. What moves in it is in `css`: without it, it stands still. */
export const svg = (width, height, body, defs = "", css = "") =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${css ? `<style>${css}</style>` : ""}<defs>${defs}</defs>${body}</svg>`;

/** Chances from 0 to 1, always the same ones for a seed. */
export const rng = (seed) => () => ((seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296);

/** A number with one decimal at most. */
export const f = (n) => +n.toFixed(1);

/** What `each` gives for 0 to `n` - 1, in a row. */
export const rep = (n, each) => Array.from({ length: n }, (_, index) => each(index)).join("");
