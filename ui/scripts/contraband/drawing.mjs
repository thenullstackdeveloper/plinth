// The pictures of Contraband: a roof in the rain over a city of rooms piled up, and on the bench of its
// workshop a piece that fell off a lorry for each folder. Each is an SVG written here, all strokes: no
// text, no logo and nothing from elsewhere.
//
// `render.mjs` draws them as the images of the template, and `sheet.mjs` says where each one goes.

import { svg } from "../template-pictures/svg.mjs";
import { city } from "./city.mjs";
import { back, lockOff, lockOn, mouseOff, mouseOn, quit } from "./controls.mjs";
import { face, press, riv, tube } from "./kit.mjs";
import { pad, planet, stereo, suitcase, terminal } from "./pieces.mjs";

/** The three colours of a plate: its light corner, its middle and its edges. */
const STEEL = ["#2b414d", "#16242e", "#8fc3c8"];

/** The screen of the time, of an amber phosphor. */
const AMBER = { in1: "#140f03", in2: "#2a2008", glow: "#f0c64e", edge: "#d9b23c", rim: "#e0387f" };

/**
 * `piece` with room over it and under it, 344 by 660: for the key of its folder, which is taller than that
 * of the home. It is seen whole in the window, where the key is half as wide as it is tall, and on a wide
 * display it stands at the foot of it, as on the home.
 */
const tall = (piece) => svg(344, 660, `<svg y="200" width="344" height="339">${piece.replace(/^<svg[^>]*>|<\/svg>$/g, "")}</svg>`);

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
  "bar-back": back,
  "bar-lock-off": lockOff,
  "bar-lock-on": lockOn,
  "bar-mouse-off": mouseOff,
  "bar-mouse-on": mouseOn,
  "bar-quit": quit,
};

/** The pictures with nothing behind what they paint: the pieces stand on the bench of the panel. */
export const CLEAR = ["planet", "case", "pad", "terminal", "stereo", "case-tall", "pad-tall", "terminal-tall", "stereo-tall"];

/** The folder of the template the picture `name` is in. */
export const folderOf = () => "images";
