// The pictures of Contraband: a roof in the rain over a city of rooms piled up, and on the bench of its
// workshop a piece that fell off a lorry for each folder. Each is an SVG written here, all strokes: no
// text, no logo and nothing from elsewhere.
//
// `render.mjs` draws them as the images of the template, and `sheet.mjs` says where each one goes.

import { lg, svg } from "../template-pictures/svg.mjs";
import { city } from "./city.mjs";
import { back, lockOff, lockOn, mouseOff, mouseOn, quit } from "./controls.mjs";
import { bolt, face, press, riv, tube, vol } from "./kit.mjs";
import { pad, planet, stereo, suitcase, terminal } from "./pieces.mjs";

/** The three colours of a plate: its light corner, its middle and its edges. */
const STEEL = ["#2b414d", "#16242e", "#8fc3c8"];

/** The screen of the time, of an amber phosphor. */
const AMBER = { in1: "#140f03", in2: "#2a2008", glow: "#f0c64e", edge: "#d9b23c", rim: "#e0387f" };

/** The crate the piece of a folder stands on, down to the foot of its key: the name is written over its front. */
const crate = `<path d="M22 431L50 409H294L322 431z" fill="#1b2a34"/><path d="M22 431L50 409H294L322 431" stroke="#6fb4ba" stroke-width="1.200" fill="none" opacity=".7"/><g filter="url(#crate)"><path d="M16 430H328V660H16z" fill="url(#front)"/></g><path d="M16 431H328" stroke="#9ff3ee" stroke-width="2"/><path d="M16 435H328" stroke="#02050a" stroke-width="2.500"/><path d="M34 437V660M310 437V660" stroke="#01030a" stroke-width="1.500" opacity=".5"/>${[443, 644].flatMap((y) => [25, 319].map((x) => bolt(x, y, 0.7))).join("")}`;
const crateDefs = vol("crate", { seed: 8, sh: 9, hl: "#9ff3ee", fr: 0.04 }) + lg("front", [[0, "#16222b"], [0.25, "#0a1118"], [1, "#04070b"]]);

/** The screens of the meters, cyan, of an amber warning and of a red alarm. */
const CYAN = { in1: "#04161c", in2: "#0a2830", glow: "#6fd3d6", edge: "#6fd3d6", rim: "#e0387f" };
const WARNING = { in1: "#1d1503", in2: "#3b2c08", glow: "#ffd257", edge: "#f3c94b", rim: "#e0387f", metal: ["#5b4a1c", "#261d08"] };
const ALARM = { in1: "#2a0711", in2: "#521123", glow: "#ff8fa6", edge: "#ff8fa6", rim: "#ff6a8c", metal: ["#6b2233", "#2b0d16"] };

/**
 * `piece` on a crate, with room over it, 344 by 660: for the key of its folder, which is taller than that
 * of the home. It is seen whole in the window, where the key is half as wide as it is tall, and its name
 * has two lines of room under the piece.
 */
const tall = (piece) => svg(344, 660, `${crate}<svg y="148" width="344" height="339">${piece.replace(/^<svg[^>]*>|<\/svg>$/g, "")}</svg>`, crateDefs);

/** Each picture by the name of its file. */
export const PICTURES = {
  city,
  planet,
  case: suitcase,
  pad,
  terminal,
  stereo,
  "case-tall": tall(suitcase),
  "pad-tall": tall(pad),
  "terminal-tall": tall(terminal),
  "stereo-tall": tall(stereo),
  panel: face(353, 152, ...STEEL, 4, press(353, 152)),
  plate: face(173, 112, ...STEEL, 9, riv(173, 112)),
  hour: tube(353, 112, AMBER),
  cyan: tube(353, 112, CYAN),
  amber: tube(353, 112, WARNING),
  red: tube(353, 112, ALARM),
  "bar-back": back,
  "bar-lock-off": lockOff,
  "bar-lock-on": lockOn,
  "bar-mouse-off": mouseOff,
  "bar-mouse-on": mouseOn,
  "bar-quit": quit,
};

/** The ones that move, each with the seconds of its loop: what moves in it goes a whole number of times in them. */
export const LOOPS = { city: 8, planet: 8, case: 6, "case-tall": 6, stereo: 4, "stereo-tall": 4 };

/**
 * The second of its loop a picture starts at, 0 if it is not here. The first frame is all that is seen
 * with Reduce motion: at 2 the freighter is whole, clear of the sign, which is lit, and the planet has land
 * in front.
 */
export const STARTS = { city: 2, planet: 2 };

/** The pictures with nothing behind what they paint: the pieces stand on the bench of the panel. */
export const CLEAR = ["planet", "case", "pad", "terminal", "stereo", "case-tall", "pad-tall", "terminal-tall", "stereo-tall"];

/** The folder of the template the picture `name` is in: `images`, but for the three screens of the meters, which are of their widget. */
export const folderOf = (name) => (["cyan", "amber", "red"].includes(name) ? "widgets/performance-meter" : "images");
