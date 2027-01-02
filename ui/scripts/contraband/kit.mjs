// What every picture of Contraband is made with: its light, its metals, its cables and its plates. The
// haze of the city comes cold from the left, a broken sign lights the other side in magenta, and there
// is a dirty yellow where somebody works. Its letters are of nobody's alphabet.

import { f, lg, rep, rg, rng, svg } from "../template-pictures/svg.mjs";

// The cold light, the sign and the lamp.
export const CY = "#6fd3d6";
export const MG = "#e0387f";
export const YE = "#d9b23c";

const round = (n) => Math.round(n);

/** Strokes of an invented letter at `x`, `y`, `s` wide, on a grid of 4 by 5; `q` gives the chances. */
export const glyph = (q, x, y, s) => {
  let d = "";
  const n = 4 + (q() * 3 | 0);
  for (let i = 0; i < n; i++) {
    const a = q() * 4 | 0,
      b = q() * 5 | 0;
    d += `M${f(x + a * s / 3)} ${f(y + b * s / 3.4)}` + (q() < 0.55 ? `h${f((q() < 0.5 && a < 2 ? 2 : a > 2 ? -1 : 1) * s / 3)}` : `v${f((b > 3 ? -1 : 1 + (q() * 2 | 0)) * s / 3.4)}`);
  }
  return d + `M${x} ${f(y + s * .6)}h${s}`;
};

/** The filter `id`, which makes a painted surface of a flat shape: grime, an inner shadow, and the two lights along its real outline. */
export const vol = (id, {
  g = 0.9,
  fr = 0.03,
  seed = 4,
  hl = "#a9e2e4",
  hlo = 0.85,
  rim = "#ff4a92",
  ro = 0.8,
  sh = 7,
  so = 0.75,
  w = 1.5,
  gc = [.02, .025, .04]
} = {}) => `<filter id="${id}" x="-8%" y="-8%" width="116%" height="116%" color-interpolation-filters="sRGB">
<feTurbulence type="fractalNoise" baseFrequency="${fr} ${f(fr * 100) * 1.7 / 100}" numOctaves="4" seed="${seed}"/><feColorMatrix values="0 0 0 0 ${gc[0]} 0 0 0 0 ${gc[1]} 0 0 0 0 ${gc[2]} ${f(1.5 * g)} ${f(.9 * g)} 0 0 ${f(-0.98 * g) - .02}"/><feComposite in2="SourceAlpha" operator="in" result="g"/>
<feOffset in="SourceAlpha" dx="${-sh}" dy="${-sh * 1.1}"/><feGaussianBlur stdDeviation="${sh * 0.8}"/><feComposite in="SourceAlpha" operator="out" in2="b0" result="x"/>
<feOffset in="SourceAlpha" dx="${-sh}" dy="${-sh * 1.1}"/><feGaussianBlur stdDeviation="${sh * 0.8}" result="b1"/><feComposite in="SourceAlpha" in2="b1" operator="out" result="s"/><feFlood flood-color="#03060d" flood-opacity="${so}"/><feComposite in2="s" operator="in" result="s"/>
<feOffset in="SourceAlpha" dx="${w}" dy="${w * 1.2}"/><feGaussianBlur stdDeviation=".5" result="b2"/><feComposite in="SourceAlpha" in2="b2" operator="out" result="k"/><feFlood flood-color="${hl}" flood-opacity="${hlo}"/><feComposite in2="k" operator="in" result="k"/>
<feOffset in="SourceAlpha" dx="${-w * 1.3}" dy="${w * 0.5}"/><feGaussianBlur stdDeviation=".6" result="b3"/><feComposite in="SourceAlpha" in2="b3" operator="out" result="r"/><feFlood flood-color="${rim}" flood-opacity="${ro}"/><feComposite in2="r" operator="in" result="r"/>
<feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="g"/><feMergeNode in="s"/><feMergeNode in="k"/><feMergeNode in="r"/></feMerge></filter>`.replace(/<feOffset in="SourceAlpha" dx="[^"]*" dy="[^"]*"\/><feGaussianBlur stdDeviation="[^"]*"\/><feComposite in="SourceAlpha" operator="out" in2="b0" result="x"\/>\n/, "");

/** The filter `id`, a blur of `s`. */
export const soft = (id, s, box = 40) => `<filter id="${id}" x="-${box}%" y="-${box}%" width="${100 + 2 * box}%" height="${100 + 2 * box}%"><feGaussianBlur stdDeviation="${s}"/></filter>`;

// The shadow a piece has on the bench, and what its drawing defines for it.
export const GS = rg("gs", [[0, "#010307", .95], [.6, "#010307", .8], [1, "#010307", 0]]) + soft("b8", 7, 60);
export const ground = (cx, y, rx, c, o = .5) => `<ellipse cx="${cx}" cy="${y + 4}" rx="${rx * 1.18}" ry="13" fill="url(#gs)"/><ellipse cx="${cx}" cy="${y + 8}" rx="${rx * 1.1}" ry="15" fill="${c}" opacity="${o * .28}" filter="url(#b8)"/>`;

/** The head of a bolt. */
export const bolt = (x, y, k = 1) => `<g transform="translate(${x} ${y}) scale(${k})"><circle r="3.600" fill="#070b11"/><circle r="2.700" fill="#53666f"/><path d="M-1.800-1.100L1.800 1.100" stroke="#0a1016" stroke-width="1.100"/><path d="M-2.200-1.200a2.600 2.600 0 0 1 3-1.200" stroke="#b9d6d8" stroke-width=".8" fill="none"/></g>`;

/** `n` scratches in a box, always the same for the same `seed`. */
export const scr = (seed, n, x, y, w, h, c = "#c4dcdc", o = .3) => {
  const q = rng(seed);
  let d = "",
    e = "";
  for (let i = 0; i < n; i++) {
    const X = x + q() * w,
      Y = y + q() * h,
      l = 3 + q() * 15,
      t = -4 + q() * 5;
    const a = `M${f(X)} ${f(Y)}l${f(l)} ${f(t)}`;
    i % 3 ? d += a : e += a;
  }
  return `<path d="${d}" stroke="${c}" stroke-width=".7" opacity="${o}" fill="none"/><path d="${e}" stroke="#02050a" stroke-width="1.300" opacity=".6" fill="none"/>`;
};

/** A cable along `d`. */
export const cable = (d, w = 6, c = "#0b1119", l = "#43717c") => `<g fill="none" stroke-linecap="round"><path d="${d}" stroke="#010307" stroke-width="${w + 2.500}"/><path d="${d}" stroke="${c}" stroke-width="${w}"/><path d="${d}" stroke="${l}" stroke-width="${w * .22}" transform="translate(-${w * .2} -${w * .24})" opacity=".85"/></g>`;

/** The hole of the bench a cable goes into. */
export const hole = (x, y) => `<ellipse cx="${x}" cy="${y}" rx="11" ry="4.500" fill="#010307"/><path d="M${x - 11} ${y}a11 4.500 0 0 0 22 0" stroke="#5f8d96" stroke-width="1.300" fill="none"/>`;

/** A small light. */
export const led = (x, y, c, k = 2.2) => `<circle cx="${x}" cy="${y}" r="${k * 3.4}" fill="${c}" opacity=".22"/><circle cx="${x}" cy="${y}" r="${k}" fill="${c}"/><circle cx="${f(x - k * .3)}" cy="${f(y - k * .3)}" r="${f(k * .4)}" fill="#fff"/>`;

/** A worn steel plate of `w` by `h`: its colours from corner to corner, `c` that of its edges, and `extra` over it. */
export const face = (w, h, a, b, c, seed, extra = "") => {
  const q = rng(seed * 7);
  const chips = rep(round(w / 14), () => {
    const top = q() < .6,
      x = round(q() * w),
      l = 3 + q() * 12;
    return `<path d="M${x} ${top ? 0 : h}l${f(l)} 0l-${f(l * .3)} ${top ? "" : "-"}${f(1.500 + q() * 3.500)}l-${f(l * .4)} ${top ? "-" : ""}1z"/>`;
  });
  return svg(w, h, `<rect width="${w}" height="${h}" fill="url(#f)"/><rect width="${w}" height="${h}" filter="url(#t)"/><rect width="${w}" height="${h}" filter="url(#u)"/><path d="M${round(w * .16)} 0h${round(w * .13)}L${round(w * .13)} ${h}h-${round(w * .13)}zM${round(w * .34)} 0h${round(w * .03)}L${round(w * .21)} ${h}h-${round(w * .03)}zM${round(w * .78)} 0h${round(w * .1)}L${round(w * .72)} ${h}h-${round(w * .1)}z" fill="#bfe6e8" opacity=".055"/><g fill="${c}" opacity=".6">${chips}</g>${scr(seed, round(w / 9), 0, 6, w, h - 12, c, .3)}<path d="M0 1h${w}" stroke="${c}" stroke-width="2" opacity=".8"/><path d="M0 ${h - 2}h${w}" stroke="#000" stroke-width="4" opacity=".6"/><path d="M1 0V${h}" stroke="${c}" stroke-width="1.500" opacity=".35"/><path d="M${w - 1} 0V${h}" stroke="#e0387f" stroke-width="2" opacity=".5"/>${extra}`, lg("f", [[0, a], [.5, b], [1, "#070d13"]], "d") + `<filter id="t" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency=".018 .03" numOctaves="5" seed="${seed}"/><feColorMatrix values="0 0 0 0 .01 0 0 0 0 .02 0 0 0 0 .04 1.100 .5 0 0 -.660"/></filter><filter id="u" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency=".75" numOctaves="2" seed="${seed}"/><feColorMatrix values="0 0 0 0 .6 0 0 0 0 .75 0 0 0 0 .8 0 0 .3 0 -.115"/></filter>`);
};

/** The two folded edges of a pressed plate, with their bolts. */
export const press = (w, h, c = "#8fc3c8") => `<path d="M0 17H${w}V${h - 17}H0z" fill="#04080d" opacity=".34"/><path d="M0 17.500H${w}" stroke="#000" stroke-width="2.500"/><path d="M0 ${h - 16}H${w}" stroke="${c}" stroke-width="1.200" opacity=".55"/>${rep(round(w / 44), (i) => bolt(round(w / 2 + (i - (round(w / 44) - 1) / 2) * 44), 9, .72) + bolt(round(w / 2 + (i - (round(w / 44) - 1) / 2) * 44), h - 8.500, .72))}`;

/** A bolt in each corner. */
export const riv = (w, h) => [[9, 10], [w - 9, 10], [9, h - 11], [w - 9, h - 11]].map(([x, y]) => bolt(x, y, .9)).join("");

/** The filter `id`, a grain of the colour `c`. */
const noise = (id, c, o, fr = ".9") => `<filter id="${id}" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="${fr}" numOctaves="3" seed="8"/><feColorMatrix values="0 0 0 0 ${c[0]} 0 0 0 0 ${c[1]} 0 0 0 0 ${c[2]} 0 0 0 ${o * 3} ${-o * 1.2}"/></filter>`;

/** The screen of an old tube set in a plate: scan lines, dust, a cold edge and a magenta one. A key of another shape cuts its sides, so nothing in it has a place of its own. */
export const tube = (w, h, {
  in1,
  in2,
  glow,
  edge,
  rim,
  metal = ["#31495a", "#15232c"]
}) => {
  const q = rng(w + h),
    b = 3;
  return svg(w, h, `<rect width="${w}" height="${h}" fill="url(#m)"/><rect width="${w}" height="${h}" filter="url(#n)"/><path d="M0 1h${w}" stroke="#8fc3c8" stroke-opacity=".8" stroke-width="2"/><path d="M${w - 1} 0v${h}" stroke="${rim}" stroke-opacity=".75" stroke-width="2"/>
<rect x="${b}" y="${b}" width="${w - 2 * b}" height="${h - 2 * b}" rx="7" fill="#020507"/><rect x="${b + 2}" y="${b + 2}" width="${w - 2 * b - 4}" height="${h - 2 * b - 4}" rx="6" fill="url(#s)"/><rect x="${b + 2}" y="${b + 2}" width="${w - 2 * b - 4}" height="${h - 2 * b - 4}" rx="6" fill="url(#g)"/>
<path d="${rep(Math.floor((h - 2 * b - 6) / 3), (i) => `M${b + 3} ${b + 4 + i * 3}h${w - 2 * b - 6}`)}" stroke="#000" stroke-opacity=".3"/>
${rep(26, () => `<circle cx="${f(b + q() * (w - 2 * b))}" cy="${f(b + q() * (h - 2 * b))}" r="${f(.3 + q() * .7)}" fill="${glow}" opacity="${f(.15 + q() * .3)}"/>`)}
<path d="M${b + 3} ${b + 9}q0-6 6-6h${f(w * .5)}l-16 9H${b + 3}z" fill="#dff" opacity=".07"/><rect x="${b + 2}" y="${b + 2}" width="${w - 2 * b - 4}" height="${h - 2 * b - 4}" rx="6" fill="none" stroke="${edge}" stroke-opacity=".5"/>`, lg("m", [[0, metal[0]], [1, metal[1]]]) + lg("s", [[0, in2], [1, in1]]) + rg("g", [[0, glow, .2], [1, glow, 0]], 'cx=".5" cy=".55" r=".6"') + noise("n", [.01, .02, .03], .5, ".04 .5"));
};
