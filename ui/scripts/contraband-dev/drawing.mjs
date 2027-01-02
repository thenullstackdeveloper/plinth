// The pictures of Contraband for developers: the roof of Contraband with its bench higher, so that the keys of
// every day are its drawers, and a piece for each folder. What both have is drawn in `../contraband/`.
//
// `render.mjs` draws them as the images of the reference template `contraband-dev/`.

import { lg, rep, rg, svg } from "../template-pictures/svg.mjs";
import { bolt, face, press, riv, scr } from "../contraband/kit.mjs";
import { PICTURES as CONTRABAND } from "../contraband/drawing.mjs";
import { agents, panes, spaces, tabs } from "./pieces.mjs";

/** The three colours of a plate: its light corner, its middle and its edges. */
const STEEL = ["#2b414d", "#16242e", "#8fc3c8"];

/** How much higher the bench is than in Contraband. */
const UP = 92;

/** The front of the bench: a plate under which the drawers are, with the light of the sign on it. */
const front = `<rect y="318" width="1920" height="162" fill="url(#fr)"/><path d="M0 319H1920" stroke="#7fc3c8" stroke-width="2"/><path d="M0 323H1920" stroke="#01030a" stroke-width="4"/>${rep(26, (i) => bolt(30 + i * 74, 334, .8))}<path d="M0 345H1920" stroke="#010307" stroke-width="3"/><path d="M0 347H1920" stroke="#2f5360"/>${scr(7, 190, 0, 322, 1920, 150, "#9fc6ca", .22)}<g opacity=".6">${rep(4, (i) => `<path d="M${1448 + i * 11} 342l8-12h5l-8 12z" fill="#8f7527"/>`)}</g><rect y="318" width="1920" height="162" fill="url(#lt)"/>`;
const roof = svg(
  1920,
  480,
  `<svg y="${-UP}" width="1920" height="480">${CONTRABAND.city.replace(/^<svg[^>]*>|<\/svg>$/g, "")}</svg>${front}`,
  lg("fr", [[0, "#1d323e"], [.2, "#101c26"], [1, "#05090f"]]) + rg("lt", [[0, "#e0387f", .2], [1, "#e0387f", 0]], 'gradientUnits="userSpaceOnUse" cx="1100" cy="318" r="330"'),
);

/** The handle of a drawer `w` by `h`. */
const slit = (w, h) => `<path d="M14 ${h - 15}h${w - 28}v5h-${w - 28}z" fill="#020509"/><path d="M14 ${h - 10}h${w - 28}" stroke="#6b98a0" stroke-width="1" opacity=".6"/>`;

/** The key that goes to one side: a plate with a dark window for its arrow, lit from inside. */
const side = face(173, 231, ...STEEL, 11, riv(173, 231) + `<path d="M0 30H173M0 186H173" stroke="#01040a" stroke-width="3"/><path d="M0 32H173M0 188H173" stroke="#8fc3c8" stroke-width="1" opacity=".45"/><path d="M22 44h129v130H22z" fill="#04090e" opacity=".75"/><path d="M22 44h129v130H22z" fill="url(#pg)" /><path d="M22 174h129V44" stroke="#6b98a0" fill="none" opacity=".5"/>`).replace(
  "</defs>",
  `${rg("pg", [[0, "#6fd3d6", .3], [1, "#6fd3d6", .02]])}</defs>`,
);

/** The strokes of each digit, from 1 to 9, in a square of 24: signs of a tube, as the ones of the city, and no letters of a font. */
const DIGITS = [
  "M8 7L13 4V20M8 20H18",
  "M6 8L9 4H15L18 8L6 20H18",
  "M6 4H18L12 10H15L18 13V17L15 20H9L6 17",
  "M15 20V4L5 15H19",
  "M17 4H7V11H14L17 14V17L14 20H6",
  "M16 4H10L6 9V17L9 20H15L18 17V14L15 11H6",
  "M6 4H18L10 20",
  "M9 4H15L17 6V9L15 11H9L7 9V6zM9 11L6 14V17L9 20H15L18 17V14L15 11",
  "M8 20H14L18 15V7L15 4H9L6 7V10L9 13H18",
];
const digit = (d) =>
  svg(96, 96, `<g transform="scale(4)" fill="none" stroke-linecap="square" stroke-linejoin="bevel"><path d="${d}" stroke="#6fd3d6" stroke-width="5" opacity=".16"/><path d="${d}" stroke="#86dcdc" stroke-width="2.2"/><path d="${d}" stroke="#e6fffb" stroke-width=".7"/></g>`);
/** The name of the picture of each digit. */
const NUMBERED = DIGITS.map((_, index) => `digit-${index + 1}`);

/** The ones that are the same in Contraband: the plate of the small keys, the screens and the controls of the sidebar. */
const SHARED = ["plate", "hour", "cyan", "amber", "red", "bar-back", "bar-lock-off", "bar-lock-on", "bar-mouse-off", "bar-mouse-on", "bar-quit"];

/** Each picture by the name of its file. */
export const PICTURES = {
  roof,
  agents,
  spaces,
  tabs,
  panes,
  side,
  drawer: face(173, 112, ...STEEL, 5, riv(173, 112) + slit(173, 112)),
  "drawer-wide": face(353, 112, ...STEEL, 3, riv(353, 112) + slit(353, 112)),
  panel: CONTRABAND.panel,
  number: face(173, 152, ...STEEL, 6, press(173, 152)),
  ...Object.fromEntries(NUMBERED.map((name, index) => [name, digit(DIGITS[index])])),
  ...Object.fromEntries(SHARED.map((name) => [name, CONTRABAND[name]])),
};

/** The ones that move, each with the seconds of its loop: what moves in it goes a whole number of times in them. */
export const LOOPS = { roof: 8, agents: 8, tabs: 4, panes: 2 };

/**
 * The second of its loop a picture starts at, 0 if it is not here. The first frame is all that is seen
 * with Reduce motion: at 2 the freighter is whole, clear of the sign, which is lit.
 */
export const STARTS = { roof: 2 };

/** The pictures with nothing behind what they paint: the pieces stand on the bench of the panel, and the digits go on a plate. */
export const CLEAR = ["agents", "spaces", "tabs", "panes", ...NUMBERED];

/** The folder of the template the picture `name` is in: `images`, but for the three screens of the meters, which are of their widget. */
export const folderOf = (name) => (["cyan", "amber", "red"].includes(name) ? "widgets/performance-meter" : "images");
