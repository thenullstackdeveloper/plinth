// The controls of the sidebar of Contraband, 264 by 254: an arrow of neon, a bolt, a plug and an emergency
// button. In the window a key is half as tall and cuts them above and below: all that matters is between 56
// and 198.

import { f, lg, rep, rg, rng } from "../template-pictures/svg.mjs";
import { bolt, CY, face, glyph, MG, vol } from "./kit.mjs";

const W = 264;
const H = 254;
/** The colour of a sign that is lit, and of one that is not. */
const ON = "#ffd257";
const OFF = "#86b4b8";

/** The plate of a control, with its bolts, two slots and a line of writing. */
const plate = (seed, body, defs = "") => face(W, H, "#2b414d", "#16242e", "#8fc3c8", seed, `${[[16, 17], [W - 16, 17], [16, H - 18], [W - 16, H - 18]].map(([x, y]) => bolt(x, y, 1.9)).join("")}<path d="${(() => {
  const q = rng(seed * 31);
  return rep(5, (i) => glyph(q, 88 + i * 19, 222, 12));
})()}" stroke="#8fc3c8" stroke-width="2" opacity=".35" fill="none"/><path d="M56 26h152M56 34h152" stroke="#02060a" stroke-width="3.500"/><path d="M56 28.500h152M56 36.500h152" stroke="#6b98a0" stroke-width="1" opacity=".5"/>${body}`).replace("</defs>", vol("v", {
  seed,
  fr: .05,
  sh: 6
}) + vol("v2", {
  seed: seed + 3,
  sh: 4,
  w: 1.4,
  g: .6,
  so: .55
}) + rg("glc", [[0, CY, .5], [.55, CY, .22], [1, CY, 0]]) + rg("gly", [[0, ON, .5], [.55, ON, .22], [1, ON, 0]]) + lg("st", [[0, "#c3d0d2"], [.45, "#8d9ca1"], [1, "#4d5b62"]]) + defs + "</defs>");

/** A small tube screen with its sign, lit or not. */
const screen = (x, y, w, h, c, lit, sign) => `<path d="M${x - 6} ${y - 6}h${w + 12}v${h + 12}h-${w + 12}z" fill="#010306"/><path d="M${x - 6} ${y + h + 6}h${w + 12}v-${h + 12}" stroke="#6b98a0" stroke-width="1.500" fill="none" opacity=".7"/>${lit ? `<ellipse cx="${x + w / 2}" cy="${y + h / 2}" rx="${w * .95}" ry="${h}" fill="url(#gl${c === CY ? "c" : "y"})"/>` : ""}<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="7" fill="${lit ? "#1c1606" : "#07141a"}"/>${lit ? `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="7" fill="${c}" opacity=".13"/>` : ""}
<g class="sign" fill="none" stroke-linecap="round" stroke-linejoin="round">${lit ? `<path d="${sign}" stroke="${c}" stroke-width="15" opacity=".2"/>` : ""}<path d="${sign}" stroke="${c}" stroke-width="7.500"/>${lit ? `<path d="${sign}" stroke="#fffbe8" stroke-width="2.200" opacity=".9"/>` : ""}</g><path d="${rep(Math.floor(h / 4), (i) => `M${x + 1} ${y + 2 + i * 4}h${w - 2}`)}" stroke="#000" opacity=".26"/><path d="M${x + 4} ${y + 10}q0-7 7-7h${f(w * .5)}L${x + 4} ${f(y + h * .62)}z" fill="#dff" opacity=".07"/>`;

/** The strokes of each sign, round the middle of its screen. */
const padlock = (x, y, open) => `M${x - 18} ${y - 2}h36v28h-36zM${x - 11} ${y - 2}v-12a11 11 0 0 1 22 0${open ? "" : "v12"}M${x} ${y + 9}v7`;

const cursor = (x, y) => `M${x - 15} ${y - 20}l33 14-14 5-5 14z`;

const ban = (x, y) => `M${x + 15} ${y + 15}m-11 0a11 11 0 1 0 22 0a11 11 0 1 0-22 0M${x + 7.5} ${y + 7.5}l15 15`;

/** The bolt: run into its keeper when it is on. */
const bar = (on) => {
  const x = on ? 62 : 24;
  return `<path d="M20 92h116v70H20z" fill="#010306"/><path d="M20 162h116V92" stroke="#6b98a0" stroke-width="1.500" fill="none" opacity=".6"/><path d="M${x} 106h62v42H${x}z" fill="url(#st)"/><path d="M${x} 107h62" stroke="#fff" stroke-width="2" opacity=".7"/><path d="M${x} 148h62" stroke="#000" stroke-width="3" opacity=".5"/><path d="M${x + 62} 106v42" stroke="${MG}" stroke-width="2" opacity=".8"/>
<g filter="url(#v2)"><path d="M${x + 17} 76h22v62H${x + 17}z" fill="#d9b23c"/></g><path d="M${x + 21} 84h14M${x + 21} 92h14M${x + 21} 100h14" stroke="#4b3a10" stroke-width="2.600"/>
<g filter="url(#v)"><path d="M112 86h26v22h-26zM112 146h26v22h-26z" fill="#4b606c"/></g>${bolt(125, 97, 1.3)}${bolt(125, 157, 1.3)}`;
};

/** The plug of the mouse: out of its socket, and sparking, when the mouse is held. */
const jack = (out) => `<g filter="url(#v)"><path d="M34 76h74v52H34z" fill="#3a4c57"/></g><circle cx="71" cy="102" r="17" fill="#010306"/><circle cx="71" cy="102" r="17" fill="none" stroke="#c9a03a" stroke-width="4"/>${[[42, 84], [100, 84], [42, 120], [100, 120]].map(([a, b]) => bolt(a, b, .9)).join("")}
${out ? `<path d="M50 200Q36 178 52 166" stroke="#010307" stroke-width="13" fill="none"/><path d="M50 200Q36 178 52 166" stroke="#a92c66" stroke-width="9" fill="none"/><g transform="rotate(32 62 156)" ><g filter="url(#v2)"><path d="M52 150h20v30H52z" fill="#56666e"/><path d="M58 128h8v22h-8z" fill="#d9c27a"/></g><path d="M58 135h8M58 141h8" stroke="#4b3a10" stroke-width="2"/></g><path d="M84 138l8 8M92 132l12 3M80 146l3 11" stroke="${ON}" stroke-width="2.600" stroke-linecap="round"/>` : `<path d="M71 132Q71 168 54 176T48 204" stroke="#010307" stroke-width="13" fill="none"/><path d="M71 132Q71 168 54 176T48 204" stroke="#a92c66" stroke-width="9" fill="none"/><path d="M68 134Q68 166 51 174" stroke="#ff9dc1" stroke-width="2" fill="none" opacity=".6"/><g filter="url(#v2)"><path d="M59 96h24v40H59z" fill="#56666e"/></g><path d="M63 104h16M63 111h16M63 118h16" stroke="#0a0f14" stroke-width="2.400"/>`}`;

export const back = plate(21, screen(44, 74, 176, 106, CY, 1, "M168 127H98M126 99L98 127l28 28").replace("#1c1606", "#06222a"));

export const lockOff = plate(22, bar(0) + screen(154, 80, 90, 94, OFF, 0, padlock(199, 126, 1)));

export const lockOn = plate(22, bar(1) + screen(154, 80, 90, 94, ON, 1, padlock(199, 126, 0)));

export const mouseOff = plate(23, jack(0) + screen(154, 80, 90, 94, OFF, 0, cursor(197, 130)));

export const mouseOn = plate(23, jack(1) + screen(154, 80, 90, 94, ON, 1, cursor(185, 115) + ban(203, 133)));

/** A red head on a ring of hazard stripes, with the way out on it. */
export const quit = plate(24, `<circle cx="132" cy="127" r="73" fill="#010306"/><circle cx="132" cy="127" r="69" fill="#c9a03a"/><clipPath id="rg"><circle cx="132" cy="127" r="69"/></clipPath><g clip-path="url(#rg)"><path d="${rep(12, (i) => `M${20 + i * 24} 200l60-150h12l-60 150z`)}" fill="#14110a"/></g><circle cx="132" cy="127" r="69" fill="none" stroke="#000" stroke-width="2" opacity=".6"/><circle cx="133" cy="131" r="57" fill="#000" opacity=".75"/><g filter="url(#v)"><circle cx="132" cy="126" r="53" fill="#c22740"/></g><circle cx="132" cy="122" r="44" fill="url(#hd)"/><path d="M96 104a44 44 0 0 1 46-24" stroke="#ffd0d8" stroke-width="4" fill="none" stroke-linecap="round" opacity=".7"/>
<g class="sign" fill="none" stroke="#fff3ee" stroke-width="6.500" stroke-linejoin="round" stroke-linecap="round"><path d="M134 101h-25v46h25M124 124h38M149 111l13 13-13 13"/></g>`, rg("hd", [[0, "#e8405a"], [1, "#a81c34"]], 'cx=".4" cy=".35" r=".75"'));
