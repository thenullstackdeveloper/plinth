// The five pieces of Contraband, one for each folder, on the bench: each its own picture, without a frame.

import { f, lg, rep, rg, rng, svg } from "../template-pictures/svg.mjs";
import { bolt, cable, CY, glyph, ground, GS, hole, led, MG, scr, vol, YE } from "./kit.mjs";

const R = (n) => Math.round(n);

/** A piece a tenth smaller, on the same spot of the bench: it leaves sky above it. */
const small = (w, h, b, ...x) => svg(w, h, `<g transform="translate(17.200 27.800) scale(.9)">${b}</g>`, ...x);

// The browser: a hologram of the planet over its projector. Every parallel is a real circle seen from above, so
// to turn it is only to rotate it, and the land is the same every half turn.
const GR = 110,
  TI = 0.36,
  CT = Math.sqrt(1 - TI * TI);

const PH = 1.05;

const land = (la, lo) => Math.sin(lo * 2 + la * 1.6 + .4) * .8 + Math.sin(lo * 4 - la * 4.2 + 2) * .62 + Math.sin(lo * 6 + la * 7.1 + .5) * .4 + Math.sin(lo * 10 - la * 9 + 1) * .26 + Math.cos(la * 4.4 + .6) * .25 - (la > 1.2 ? -.4 : la < -1.1 ? .1 : .1);

const arcs = (la, test) => {
  const c = GR * Math.cos(la),
    N = 90;
  let d = "",
    st = null;
  const pt = (i) => {
    const a = i / N * Math.PI * 2;
    return `${f(c * Math.cos(a))} ${f(c * Math.sin(a))}`;
  };
  for (let i = 0; i <= N; i++) {
    const on = i < N && test(la, i / N * Math.PI * 2 + PH);
    if ((!on || i === N / 2) && st !== null) {
      if (i - st > 1) d += `M${pt(st)}A${f(c)} ${f(c)} 0 ${i - st > N / 2 ? 1 : 0} 1 ${pt(i - .35)}`;
      st = null;
    }
    if (on && st === null) st = i;
  }
  return d;
};

let gd = "",
  gFront = "",
  gBack = "",
  gc = "";

const q5 = rng(18);

for (let k = 0, deg = -78; deg <= 81; deg += 4.1, k++) {
  const la = deg * Math.PI / 180,
    y = f(-GR * Math.sin(la) * CT),
    lim = f(-GR * Math.sin(la) * TI / CT),
    c = GR * Math.cos(la);
  const a = arcs(la, (p, o) => land(p, o) > 0),
    n = Math.abs(deg) < 62 ? rep(3, () => {
      const o = q5() * Math.PI;
      return land(la, o + PH) > .25 ? [o, o + Math.PI].map((z) => `<path d="M${f(c * Math.cos(z))} ${f(c * Math.sin(z))}h.1" vector-effect="non-scaling-stroke"/>`).join("") : "";
    }) : "";
  gd += `<clipPath id="k${k}"><path d="M-130 ${lim}h260v260h-260z"/></clipPath><g id="n${k}"><path d="${a}" vector-effect="non-scaling-stroke"/>${n ? `<g stroke="#ffd36b" stroke-width="5.500" stroke-linecap="round">${n}</g>` : ""}</g>`;
  const t = `transform="translate(0 ${y}) scale(1 ${TI})"`;
  gBack += `<g ${t}><g class="tu"><use href="#n${k}"/></g></g>`;
  gFront += `<g ${t}><g clip-path="url(#k${k})"><g class="tu"><use href="#n${k}"/></g></g></g>`;
  if (k % 5 === 2) gc += `<g ${t}><g clip-path="url(#k${k})"><circle r="${f(c)}" vector-effect="non-scaling-stroke"/></g></g>`;
}

const orbit = (half) => `<g transform="rotate(-17) scale(1 .24)"><g clip-path="url(#o${half})"><circle r="140" fill="none" stroke="${half ? "#8fe6e2" : "#3a8088"}" stroke-width="1.600" stroke-dasharray="180 14 60 9 12 9 210 40" vector-effect="non-scaling-stroke"/><g class="ob" stroke-linecap="round" fill="none"><path d="M140 0A140 140 0 0 1 128 57" stroke="${MG}" stroke-width="3.500" vector-effect="non-scaling-stroke"/><path d="M128 57v.1M-140 0v.1M-60 -126v.1" stroke="#ffd9e6" stroke-width="7" vector-effect="non-scaling-stroke"/></g></g></g>`;

export const planet = svg(344, 456, `<path d="M22 362L50 340H294L322 362z" fill="#1b2a34"/><path d="M22 362L50 340H294L322 362" stroke="#6fb4ba" stroke-width="1.200" fill="none" opacity=".7"/><g transform="translate(0 -20)">${ground(172, 364, 96, CY, 1.6)}</g>
<g filter="url(#v)"><path d="M16 361H328V456H16z" fill="url(#bl)"/></g><path d="M16 362H328" stroke="#9ff3ee" stroke-width="2"/><path d="M16 366H328" stroke="#02050a" stroke-width="2.500"/><path d="M34 368V456M310 368V456" stroke="#01030a" stroke-width="1.500" opacity=".5"/>${bolt(25, 374, .7)}${bolt(319, 374, .7)}${bolt(25, 440, .7)}${bolt(319, 440, .7)}<path d="M262 362h44l-6 7h-28z" fill="#7a6322" opacity=".7"/>
<path d="M100 288L60 140Q172 316 284 140L244 288z" fill="url(#co)"/>
<g transform="translate(172 136)"><circle r="150" fill="url(#ha)"/>${orbit(0)}<circle r="${GR + 1}" fill="url(#sp)"/>
<g fill="none" stroke-width="2.400" stroke="#4fb4bb" opacity=".34">${gBack}</g><g fill="none" stroke="#6fd3d6" stroke-width=".8" opacity=".5">${gc}</g>
<g fill="none" stroke-width="3.100" stroke="#8ff0ea">${gFront}</g>
<path d="M-${GR + 1} 0A${GR + 1} ${GR + 1} 0 0 1 60 -${f(GR * .85)}" stroke="#d6fffa" stroke-width="2.600" fill="none" opacity=".9"/><path d="M${f(GR * .72)} -${f(GR * .72)}A${GR + 2} ${GR + 2} 0 0 1 20 ${GR + .5}" stroke="${MG}" stroke-width="3" fill="none" opacity=".85"/><circle r="${GR}" fill="url(#sd)"/>
<g class="sc"><path d="M-108 0H108" stroke="#d6fffa" stroke-width="1.500" opacity=".7"/><path d="M-112 0H112V-16H-112z" fill="url(#sl)"/></g>
<path d="M-134 -38h30M92 -30h44M-126 46h24M86 62h34M-118 -31h12" stroke="#9ff3ee" stroke-width="2.200" opacity=".7"/><path d="M96 -25h26M-116 51h18" stroke="${MG}" stroke-width="1.800" opacity=".8"/>${orbit(1)}</g>
<g fill="#9ff3ee">${rep(16, () => {
  const y = 248 + q5() * 36,
    w = 60 + (284 - y) * .7;
  return `<rect x="${R(172 - w + q5() * w * 2)}" y="${R(y)}" width="${f(1.500 + q5() * 2.500)}" height="${f(1.500 + q5() * 2.500)}" opacity="${f(.3 + q5() * .6)}"/>`;
})}</g>
${hole(46, 352)}${hole(300, 351)}<g transform="translate(0 -20)">${cable("M92 352Q62 322 50 344T46 372", 8)}${cable("M250 346Q290 318 298 344T303 371", 6)}${cable("M246 362Q270 372 280 360T297 371", 4, "#3b1428", "#c24a80")}
<g filter="url(#v)"><path d="M88 312v44q10 22 84 22t84-22v-44z" fill="url(#dr)"/></g>
<g filter="url(#v2)"><path d="M106 330v40l22 6v-42zM144 337v42l20 1v-43zM216 334v42l22-6v-40z" fill="#101a23"/><path d="M174 338h34v38l-34 3z" fill="#7a6322"/></g>
<path d="M110 340l14 3M110 347l14 3M110 354l14 3M110 361l14 3M148 346h12M148 353h12M148 360h12M148 367h12" stroke="#02050a" stroke-width="3"/><path d="M178 372l12-32h8l-12 32zM196 371l11-29v14l-5 14z" fill="#0c0d10" opacity=".85"/>${led(222, 344, CY)}${led(231, 342, MG, 1.8)}<path d="M220 354l14-3M220 361l14-3" stroke="${YE}" stroke-width="2"/>
<g filter="url(#v2)"><ellipse cx="172" cy="312" rx="86" ry="20" fill="#2a3a45"/></g><ellipse cx="172" cy="311" rx="70" ry="14.500" fill="#04080d"/><ellipse cx="172" cy="311" rx="62" ry="12" fill="url(#le)"/><ellipse cx="172" cy="310" rx="38" ry="6.500" fill="#e6fffb"/><path d="M104 316a70 14.500 0 0 0 60 10" stroke="#bff6f0" stroke-width="1.500" fill="none"/>
${bolt(94, 316, .8)}${bolt(120, 326, .8)}${bolt(172, 329.500, .8)}${bolt(224, 326, .8)}${bolt(250, 316, .8)}${scr(5, 26, 92, 334, 156, 34)}
<path d="M98 368q8 8 24 10l-2 8h-18zM222 379q18-3 26-10l-4 16h-20z" fill="#060a10"/></g>`, GS + vol("v", {
  seed: 8,
  sh: 9,
  hl: "#9ff3ee",
  fr: .04
}) + vol("v2", {
  seed: 3,
  sh: 3,
  w: 1,
  so: .6,
  hl: "#9ff3ee"
}) + gd + `<clipPath id="o0"><path d="M-170-170h340v170h-340z"/></clipPath><clipPath id="o1"><path d="M-170 0h340v170h-340z"/></clipPath>` + lg("co", [[0, "#6fd3d6", 0], [.4, "#6fd3d6", .1], [1, "#a8fff6", .62]]) + rg("ha", [[0, "#5fc6cb", .3], [.7, "#3f9ea3", .16], [1, "#3f9ea3", 0]]) + rg("sp", [[0, "#06202b", .82], [.72, "#0b3440", .8], [.94, "#2f8a92", .75], [1, "#8ff0ea", .8]], 'cx=".46" cy=".46" r=".54"') + rg("sd", [[0, "#02121a", 0], [.6, "#02121a", 0], [1, "#02121a", .62]], 'cx=".36" cy=".34" r=".8"') + lg("sl", [[0, "#9ff3ee", 0], [1, "#9ff3ee", .3]]) + lg("dr", [[0, "#13212b"], [.24, "#3d5560"], [.55, "#1c2a34"], [1, "#0c131a"]], "h") + lg("bl", [[0, "#16222b"], [.25, "#0a1118"], [1, "#04070b"]]) + rg("le", [[0, "#e6fffb"], [.5, "#6fd3d6"], [1, "#155058"]]), `.tu{animation:t 8s linear infinite}@keyframes t{to{transform:rotate(-180deg)}}.ob{animation:o 8s linear infinite}@keyframes o{to{transform:rotate(360deg)}}.sc{animation:z 8s ease-in-out infinite}@keyframes z{0%,100%{transform:translateY(-92px);opacity:0}10%,90%{opacity:.9}50%{transform:translateY(92px)}}`).replace(/<g fill="none" stroke-width="4"/, '<g fill="none" stroke-width="4"');

// The applications: a smuggler's case, open, with one module out of its place.
const q6 = rng(31);

const chip = (x, y, s, c, dk, on = 1) => `<rect x="${x}" y="${y + 3}" width="${s}" height="${s}" rx="7" fill="#020408"/><g filter="url(#v2)"><rect x="${x}" y="${y}" width="${s}" height="${s}" rx="7" fill="${on ? c : "#1c262e"}"/></g><rect x="${x + 4}" y="${y + 4}" width="${s - 8}" height="${s - 8}" rx="4" fill="${on ? dk : "#0c1319"}" opacity=".5"/><path d="${glyph(q6, x + s * .28, y + s * .24, s * .44)}" stroke="${on ? "#f6f3e2" : "#34444e"}" stroke-width="${f(s * .085)}" fill="none" stroke-linecap="square"/>${on ? `<path d="M${x + 6} ${y + 3}h${s * .5}" stroke="#fff" stroke-width="1.500" opacity=".6"/>` : ""}`;

const cols = [["#3c7276", "#0f353a"], ["#86713a", "#3b2f12"], ["#7d3a57", "#37132a"], ["#7f9296", "#2f3d42"]];

const bare = (x, y, s) => `<rect x="${x}" y="${y + 3}" width="${s}" height="${s}" rx="7" fill="#020408"/><g filter="url(#v2)"><rect x="${x}" y="${y}" width="${s}" height="${s}" rx="5" fill="#59676b"/></g><rect x="${x + 4}" y="${y + 4}" width="${s - 8}" height="${s - 8}" fill="#0d3a33"/><path d="M${x + 6} ${y + 10}h9l5 5v8M${x + 6} ${y + 33}h8l4-5M${x + 36} ${y + 8}v8h-6M${x + 37} ${y + 35}h-10v-5M${x + 9} ${y + 16}v12" stroke="#c99b3f" stroke-width="1.500" fill="none"/><path d="M${x + 15} ${y + 16}h15v13h-15z" fill="#05080c"/><path d="M${x + 13} ${y + 19}h19M${x + 13} ${y + 22.500}h19M${x + 13} ${y + 26}h19" stroke="#a9bcbc" stroke-width="1.300" stroke-dasharray="2 15"/><path d="M${x + 33} ${y + 36}q-12 6-14-8t-12-16" stroke="#d43a7c" stroke-width="2" fill="none"/>${bolt(x + 7, y + 7, .55)}${bolt(x + s - 7, y + s - 7, .55)}${led(x + 35, y + 21, "#8ff0ea", 1.600)}`;

const lit = (x, y, s) => `<rect x="${x}" y="${y + 3}" width="${s}" height="${s}" rx="7" fill="#020408"/><g filter="url(#v2)"><rect x="${x}" y="${y}" width="${s}" height="${s}" rx="7" fill="#2b3840"/></g><rect x="${x + 5}" y="${y + 5}" width="${s - 10}" height="${s - 14}" rx="2" fill="#0a3a40"/><path d="M${x + 7} ${y + 24}l6-9 5 6 5-12 6 14 7-7" stroke="#8ff0ea" stroke-width="2" fill="none"/><path d="M${x + 7} ${y + 29}h12M${x + 22} ${y + 29}h9" stroke="#8ff0ea" stroke-width="1.700" opacity=".6"/><path d="M${x + 5} ${y + 5}h18l-12 29h-6z" fill="#fff" opacity=".1"/><path d="M${x + 8} ${y + 38.500}h7M${x + 18} ${y + 38.500}h7" stroke="#0a0f14" stroke-width="2.500"/>${led(x + 35, y + 38.500, YE, 1.300)}`;

const crack = (x, y) => `<path d="M${x + 43} ${y + 6}l-12 9 3 7-13 5 1 7-10 9M${x + 34} ${y + 22}l8 5M${x + 21} ${y + 27}l-12-4M${x + 31} ${y + 15}l-6-10" stroke="#020408" stroke-width="2.200" fill="none"/><path d="M${x + 42} ${y + 8}l-10 8 3 6-13 5" stroke="#d6eeee" stroke-width=".8" fill="none" opacity=".7"/><path d="M${x + 43} ${y + 27}v12q0 4-4 4h-11z" fill="#010307"/>`;

export const suitcase = svg(344, 339, `${ground(172, 274, 124, CY)}
${hole(18, 284)}${cable("M64 236Q26 226 22 256T18 283", 5)}
<g transform="translate(172 0) scale(.93 1) translate(-172 0)"><g filter="url(#v)"><path d="M60 44q0-8 8-8h208q8 0 8 8l5 116H55z" fill="url(#ca)"/></g>
<path d="M70 46h204l4 106H66z" fill="#05090e"/><path d="M70 46h204l4 106H66z" fill="url(#in)"/><path d="M70 46h204v7H70z" fill="#000" opacity=".5"/>
${chip(76, 54, 43, ...cols[0])}${crack(76, 54)}${chip(125.500, 54, 43, ...cols[2])}${bare(175, 54, 43)}${chip(224.500, 54, 43, ...cols[3], 0)}${lit(76, 104, 43)}${chip(125.500, 104, 43, ...cols[1])}<rect x="175" y="104" width="43" height="43" rx="7" fill="#010307"/><path d="M175 143v-32q0-7 7-7h29" stroke="#1d2c36" stroke-width="1.500" fill="none"/><path d="M184 140v5M190 140v5M196 140v5M202 140v5M208 140v5" stroke="#8f7527" stroke-width="2.500"/>${chip(224.500, 104, 43, ...cols[0])}
<path d="M57 148H287L290 168H54z" fill="#060a10"/><path d="M57 154H287" stroke="#31454f" stroke-width="1.500"/><g filter="url(#v2)"><path d="M88 156h26v12H88zM230 156h26v12h-26z" fill="#6b7a80"/></g>
<path d="M55 164h234l14 42H41z" fill="#080d13"/><path d="M66 170h212l9 30H57z" fill="#141c24"/><path d="M66 170h212l1 5H64z" fill="#000" opacity=".7"/>
<g filter="url(#v2)">${rep(9, (i) => i === 5 ? "" : `<path d="M${74 + i * 22} 178h16l2 20h-19z" fill="${["#24424c", "#4d3d18", "#24424c", "#4b1c34", "#2e3b42", "", "#24424c", "#2e3b42", "#4d3d18"][i]}"/><path d="M${76 + i * 22} 181h12" stroke="#c9a94a" stroke-width="1.500"/>`)}</g></g>
<g transform="translate(172 0) scale(.93 1) translate(-172 0)"><g filter="url(#v)"><path d="M40 204h264q3 0 3 4l-6 58q-1 8-9 8H52q-8 0-9-8l-6-58q0-4 3-4z" fill="url(#ca)"/></g>
<path d="M38 212h268" stroke="#02050a" stroke-width="2"/><path d="M40 215h264" stroke="#58747e" stroke-width="1" opacity=".6"/><path d="M60 220h36v44H64zM248 220h36l-3 44h-33zM112 222h120v40H112z" fill="#0a1017" opacity=".55"/><g stroke="#6d8a93" stroke-width="1" opacity=".5" fill="none"><path d="M64 264h32v-44M248 264h33M112 262h120v-40"/></g>
<g filter="url(#v2)"><path d="M130 224h84v7h-10q-2 16-10 18h-44q-8-2-10-18h-10z" fill="#39464d"/><path d="M148 231h48q-1 10-6 11h-36q-5-1-6-11z" fill="#05090e"/><path d="M96 202h22v26q-11 5-22 0zM226 202h22v26q-11 5-22 0z" fill="#8a7230"/><path d="M36 204h20v18l-18-2zM288 204h20l-2 16-18 2zM44 252l16 4v18h-8q-7 0-8-8zM300 252l-16 4v18h8q7 0 8-8z" fill="#4b5a62"/></g>
<path d="M103 208v14M233 208v14" stroke="#2a210b" stroke-width="3"/><g transform="rotate(-5 74 244)"><path d="M58 234h34v18H58z" fill="#b9a45a"/><path d="M58 234h34v18l-4-3-5 3-6-2-7 2z" fill="#8d2a55" opacity=".9"/><path d="${glyph(q6, 63, 237, 9)}${glyph(q6, 77, 237, 9)}" stroke="#efe3c0" stroke-width="1.700" fill="none"/></g>
<g>${rep(5, (i) => `<path d="M${250 + i * 7} 262l5-12h3.500l-5 12z" fill="#a88a2c"/>`)}</g>${scr(9, 60, 48, 210, 232, 56)}${bolt(120, 256, .7)}${bolt(224, 256, .7)}</g>
${led(170, 256, CY, 1.8)}
<path d="M176 146H232L212 190H188z" fill="url(#bb)"/><ellipse cx="200" cy="189" rx="20" ry="4" fill="#ff8fbd" opacity=".75"/><g class="fl"><g transform="rotate(-9 199 122)"><circle cx="199" cy="124" r="56" fill="url(#mh)"/><path d="M174 148h50v7h-50z" fill="#3d0f26"/><path d="M179 150v6M185 150v6M191 150v6M197 150v6M203 150v6M209 150v6M215 150v6" stroke="#e3c25a" stroke-width="3"/>${chip(172, 94, 54, "#d43a7c", "#6b1239")}<path d="M172 101q0-7 7-7h40" stroke="#ffd9e6" stroke-width="2" fill="none"/></g></g>`, GS + vol("v", {
  seed: 21,
  fr: .035,
  sh: 8
}) + vol("v2", {
  seed: 5,
  sh: 3,
  w: 1,
  g: .8,
  so: .6
}) + lg("ca", [[0, "#435560"], [.4, "#2a3943"], [1, "#151f28"]]) + rg("in", [[0, "#27525c", .75], [1, "#27525c", 0]], 'cx=".5" cy=".6" r=".6"') + lg("bb", [[0, "#ff6aa6", .12], [1, "#ff8fbd", .6]]) + rg("mh", [[0, "#e0387f", .55], [1, "#e0387f", 0]]), `.fl{animation:w 6s ease-in-out infinite}@keyframes w{50%{transform:translateY(-6px)}}`);

// The games: half a pad. The other half came from something else, and the join was left open.
const HALF = "M-52-58C-40-63-30-55-20-55H34L44-40L36-26L46-12L38 8L46 24L38 39C24 36 12 36 0 36C-36 36-46 38-54 48C-70 68-83 90-99 85C-117 78-115 46-106 6C-98-32-84-56-52-58z";

const GRIP = "M22-50L70-60L98-50L112-26L106 2L124 62L120 92L98 104L80 94L66 50L50 40L22 42z";

const stick = (x, y, c) => `<circle cx="${x}" cy="${y}" r="25" fill="#07090c"/><circle cx="${x}" cy="${y}" r="23" fill="none" stroke="${c}" stroke-width="2.200"/><circle cx="${x}" cy="${y}" r="25" fill="none" stroke="${c}" stroke-width="6" opacity=".2"/><circle cx="${x + 2}" cy="${y + 3}" r="17" fill="#000"/><g filter="url(#v2)"><circle cx="${x - 1}" cy="${y - 4}" r="17.500" fill="#2b353d"/></g><circle cx="${x - 1}" cy="${y - 4}" r="11.500" fill="#10161c"/><path d="M${x - 11} ${y - 8}a11 11 0 0 1 15-6" stroke="#a9e2e4" stroke-width="1.500" fill="none"/><path d="M${x - 6} ${y - 4}h10M${x - 1} ${y - 9}v10" stroke="#33424b" stroke-width="2"/>`;

const btn = (x, y, c, on = 1) => `<circle cx="${x}" cy="${y + 2}" r="9" fill="#0a0805"/><g filter="url(#v2)"><circle cx="${x}" cy="${y}" r="8" fill="${c}"/></g><circle cx="${x - 2.500}" cy="${y - 3}" r="2" fill="#fff" opacity="${on ? .85 : .3}"/>`;

export const pad = svg(344, 339, `${ground(172, 268, 88, YE)}
${hole(34, 284)}${cable("M90 120Q40 96 34 158T50 246T34 283", 5)}
<g filter="url(#v)"><path d="M104 258q0-10 68-10t68 10v12q0 12-68 12t-68-12z" fill="#26323b"/><path d="M160 182h24l6 70h-36z" fill="#38474f"/><path d="M92 196q20 30 68 24v14q-60 8-80-28zM252 186q-20 34-68 34v14q62 2 80-38z" fill="#2c3942"/></g>
<ellipse cx="172" cy="256" rx="52" ry="6" fill="#05090e"/><ellipse cx="172" cy="256" rx="46" ry="4.500" fill="none" stroke="${YE}" stroke-width="2"/>${led(126, 270, YE)}${led(136, 272, CY, 1.8)}<path d="M196 272h26M196 276h18" stroke="#0a0f14" stroke-width="2.500"/>${bolt(172, 238)}
<g transform="translate(168 134) rotate(-8) scale(1.04)">
<g filter="url(#v)"><path d="M-84-40C-104-72-88-104-46-104L-26-100L-28-88C-58-92-74-78-58-46z" fill="#55646b"/><path d="M58-52q2-22 24-20l12 6 2 18z" fill="#252f37"/></g><path d="M-82-52C-92-78-74-98-34-97" stroke="#c6e6e6" stroke-width="1.800" fill="none" opacity=".7"/><path d="M-78-60l10-5M-79-68l11-3M-76-77l10 1M-70-84l8 5" stroke="#0a0f14" stroke-width="2.600"/>${bolt(-66, -54, 1)}<path d="M-52-60l-4-6 9 0-4-6 9 0-4-6 9 0" stroke="#b9c9c9" stroke-width="2" fill="none"/>
<path d="${GRIP}" fill="#020408" transform="translate(3 10)"/><g filter="url(#v)"><path d="${GRIP}" fill="url(#gm)"/></g>
<path d="M76 52l40-10M80 62l40-10M84 72l39-10M87 82l35-9M91 92l30-9" stroke="#0a0f14" stroke-width="6.500"/><path d="M76 50l40-10M80 60l40-10M84 70l39-10M87 80l35-9M91 90l30-9" stroke="#5d6b70" stroke-width="1.200"/><path d="M62-50l28 1 14 20-4 22" stroke="#8fa6ab" stroke-width="1.200" fill="none" opacity=".6"/>
<path d="${HALF}" fill="#0a0906" transform="translate(3 11)"/><path d="${HALF}" fill="#3a2d0e" transform="translate(1.500 6)"/><g filter="url(#v)"><path d="${HALF}" fill="url(#pa)"/></g>
<path id="hol" d="M-24-42L4-46L30-44L58-36L62-14L54 6L58 26L30 30L6 24L-14 27L-20 8L-12-8z" fill="#04140f"/><g clip-path="url(#hc)"><path d="M-30-50h100v90H-30z" fill="#0c332d"/><path d="M-18-30h16l8 8v20l-12 10v22M10-44v14l12 8h40M28-46v10l12 8M-14 0h12M22 28v-14l10-8h30M44 30v-16M-4-40v10" stroke="#c99b3f" stroke-width="1.700" fill="none"/><path d="M4-20h28v22H4z" fill="#05080c"/><path d="M8-16h20v14H8z" fill="#10181e"/><path d="M8-24v30M13-24v30M18-24v30M23-24v30M28-24v30" stroke="#a9bcbc" stroke-width="1.800" stroke-dasharray="4 22"/><path d="M38-14h16v26H38z" fill="#1b2a30"/><path d="M40-12h12v22H40z" fill="#e0387f" opacity=".75"/><path d="M40-12h4v22h-4z" fill="#ffd9e6" opacity=".7"/><circle cx="-6" cy="14" r="6" fill="#7c8f92"/><circle cx="-6" cy="14" r="3" fill="#2a363b"/><circle cx="8" cy="16" r="3" fill="#c99b3f"/><circle cx="-10" cy="-20" r="2.200" fill="#ff5468"/><path d="M-24-42L4-46L30-44L58-36L62-14" stroke="#000" stroke-width="13" opacity=".6" fill="none"/><path d="M-24-42L-12-8L-20 8L-14 27" stroke="#000" stroke-width="9" opacity=".5" fill="none"/></g><path d="M-14 27L-20 8L-12-8L-24-42L4-46L30-44" stroke="#f1dc93" stroke-width="1.800" fill="none"/>
<circle cx="46" cy="0" r="30" fill="url(#mh)"/>
<g fill="none" stroke-linecap="round" stroke-width="3.400"><path d="M18 2q4 40 34 34t26 8" stroke="#02050a" stroke-width="6"/><path d="M18 2q4 40 34 34t26 8" stroke="#a92c66"/><path d="M26 2q2 28 24 24t30-6" stroke="#2f9298"/><path d="M-4-26q-12 30 2 50t-8 30" stroke="#02050a" stroke-width="5.500"/><path d="M-4-26q-12 30 2 50t-8 30" stroke="#c9a94a" stroke-width="3"/></g>
<g filter="url(#v2)"><path d="M26-58l24-3 6 14-26 5zM36 30l22-2 8 14-24 5z" fill="#7f8d90"/></g>${bolt(35, -51, .75)}${bolt(48, -53, .75)}${bolt(45, 37, .75)}${bolt(57, 36, .75)}
${stick(-62, -20, CY)}<path d="M-51 8h10v10h10v10h-10v9h-10v-9h-10v-10h10z" fill="#000" transform="translate(2 3)"/><g filter="url(#v2)"><path d="M-51 8h10v10h10v10h-10v9h-10v-9h-10v-10h10z" fill="#39464e"/></g>
${btn(76, -36, "#3b474d", 0)}${btn(95, -22, "#3b474d", 0)}<circle cx="78" cy="-12" r="24" fill="url(#mh)"/>${btn(78, -12, "#ff4a92")}<path d="M74 20h22v8H74z" fill="#04070b"/><path d="M76 24h12" stroke="#8ff0ea" stroke-width="2.500"/>
<g transform="rotate(38 -86 40)"><path d="M-104 34h38v12h-38z" fill="#9aa39d"/><path d="M-104 34h38v3h-38z" fill="#d9ded2"/><path d="M-98 38v8M-88 36v9M-76 38v8" stroke="#5d6763"/></g>${scr(14, 44, -100, -50, 190, 90, "#fff2c0", .4)}<path d="M-96-20l7-10 5 3-4 9zM-70 40l9-5 1 5-8 6zM-40-55l14 1-5 5zM88-32l8 14-5-2z" fill="#4a4f4e"/>${bolt(-92, 66, .8)}${bolt(-97, 6, .8)}${bolt(98, 98, .7)}</g>`, GS + vol("v", {
  seed: 13,
  fr: .05,
  sh: 8,
  g: .8,
  gc: [.15, .065, .025]
}) + vol("v2", {
  seed: 6,
  sh: 3,
  w: 1,
  g: .6,
  so: .6
}) + rg("mh", [[0, "#ff4a92", .55], [1, "#ff4a92", 0]]) + lg("gm", [[0, "#7a898d"], [.45, "#47555b"], [1, "#1c252b"]]) + lg("pa", [[0, "#cfa53a"], [.5, "#a67d25"], [1, "#5b4212"]]) + `<clipPath id="hc"><use href="#hol"/></clipPath>`);

// The desktop: a rescued terminal with its windows on, a loose keyboard and the coffee of the night.
const q7 = rng(52);

const win = (x, y, w, h, bar, body, inner) => `<path d="M${x + 4} ${y + 5}h${w}v${h}h-${w}z" fill="#000" opacity=".5"/><path d="M${x} ${y}h${w}v${h}h-${w}z" fill="${body}"/><path d="M${x} ${y}h${w}v11h-${w}z" fill="${bar}"/><path d="M${x + w - 24} ${y + 4}h4v4h-4zM${x + w - 16} ${y + 4}h4v4h-4zM${x + w - 8} ${y + 4}h4v4h-4z" fill="#fff" opacity=".85"/><path d="M${x} ${y}h${w}v${h}h-${w}z" fill="none" stroke="${bar}" stroke-width="1.500"/>${inner}`;

const SCR = "M98 58Q174 50 250 58Q257 112 250 168Q174 176 98 168Q91 112 98 58z";

const keysD = (() => {
  let a = "",
    b = "",
    c = "";
  for (let i = 0; i < 4; i++) {
    const y = 240 + i * 7.600,
      l = 90 - i * 4.600,
      w = 164 + i * 9.200,
      n = 14;
    for (let j = 0; j < n; j++) {
      if (i === 3 && j > 3 && j < 9) {
        if (j === 4) a += `M${f(l + j * w / n)} ${f(y)}h${f(w / n * 5 - 2)}v5h-${f(w / n * 5 - 2)}z`;
        continue;
      }
      const z = q7(),
        p = `M${f(l + j * w / n)} ${f(y)}h${f(w / n - 2)}v5h-${f(w / n - 2)}z`;
      if (z < .05) continue;
      z < .12 ? b += p : z < .17 ? c += p : a += p;
    }
  }
  return `<path d="${a}" fill="#000" transform="translate(0 2)"/><path d="${a}" fill="#7d8a8a"/><path d="${b}" fill="#c23a74"/><path d="${c}" fill="#c9a03a"/>`;
})();

export const terminal = small(344, 339, `${ground(172, 272, 116, MG)}
${hole(326, 280)}${hole(26, 284)}${cable("M236 60Q262 12 296 40T304 180T326 279", 5)}${cable("M82 150Q36 164 38 216T26 283", 6)}
<g filter="url(#v)"><path d="M132 190h84l12 36H120z" fill="#2a363e"/><path d="M104 222h142q8 2 10 10H94q2-8 10-10z" fill="#323f47"/><path d="M80 44L66 58v116l14 14z" fill="#222d35"/><path d="M80 44q0-8 8-9q86-7 172 0q8 1 8 9v138q0 9-8 10q-86 7-172 0q-8-1-8-10z" fill="url(#be)"/></g>
<g filter="url(#v2)"><path d="M104 36l6-14h40l5 12zM196 33v-9h40l6 11z" fill="#33414a"/></g><path d="M112 27h34M114 31h36M202 28h30" stroke="#070b10" stroke-width="2"/>
<path d="M91 52Q174 43 257 52Q265 112 257 175Q174 184 91 175Q83 112 91 52z" fill="#04070b"/><path d="${SCR}" fill="url(#sc)"/>
<g clip-path="url(#sk)"><path d="M88 150q30-40 58-22t54-30t60 10v70H88z" fill="#4b1c4a" opacity=".8"/><path d="M88 160q40-24 80-10t92-20v50H88z" fill="#1a3f52"/><circle cx="222" cy="84" r="15" fill="#e0627f" opacity=".8"/>
${win(106, 68, 82, 60, "#2f9298", "#0c2a33", `<path d="M112 86h26M112 93h40M112 100h18M112 107h34M112 114h22" stroke="#7fdcd8" stroke-width="2.600"/><path d="M158 118v-14h6v14zM167 118v-26h6v26zM176 118v-19h6v19z" fill="#d9b23c"/>`)}
${win(150, 96, 88, 60, "#d43a7c", "#2a1024", `<path d="M156 113h34v36h-34z" fill="#7a2450"/><path d="M156 149l12-18 9 10 6-7 7 15z" fill="#f0a3bf"/><circle cx="181" cy="122" r="4" fill="#ffd9e6"/><path d="M197 116h34M197 124h26M197 132h34M197 140h18" stroke="#f0a3bf" stroke-width="2.600"/>`)}
${win(106, 134, 40, 26, "#c9a03a", "#2b220c", `<path d="M111 150h20M111 155h28" stroke="#f0d68a" stroke-width="2"/>`)}
<path d="M92 164h166v8H92z" fill="#04090e" opacity=".85"/><path d="M100 166h7v4h-7zM111 166h7v4h-7zM122 166h7v4h-7zM230 166h14v4h-14z" fill="#8ff0ea"/><path d="M211 122l11 24 3-9 9-2z" fill="#fff" stroke="#000"/>
<g stroke="#000" opacity=".22">${rep(29, (i) => `<path d="M90 ${54 + i * 4}h170"/>`)}</g><path d="M90 50h100L118 178H90z" fill="#fff" opacity=".07"/><path d="${SCR}" fill="url(#sv)"/></g>
<path d="M250 62l-14 16 5 9-12 13M236 78l-13-3" stroke="#d6fffa" stroke-width="1" fill="none" opacity=".75"/>
<path d="M98 184h36M98 188h28" stroke="#0a0f14" stroke-width="1.700"/>${led(246, 186, MG, 2)}${led(236, 186.500, YE, 1.5)}<g transform="rotate(7 214 184)"><path d="M190 172h26v22h-26z" fill="#c9ab4c"/><path d="M190 172h26v4h-26z" fill="#8f7527"/><path d="M194 181h16M194 186h11" stroke="#4b3a10" stroke-width="1.600"/></g>
<g transform="rotate(-10 78 92)"><path d="M70 84h20v18H70z" fill="#a92c66"/><path d="${glyph(q7, 75, 87, 9)}" stroke="#ffe3ee" stroke-width="1.700" fill="none"/></g>${bolt(88, 180, .7)}${bolt(261, 180, .7)}${bolt(88, 46, .7)}${bolt(261, 46, .7)}${scr(23, 34, 88, 41, 154, 9)}${scr(24, 16, 90, 180, 160, 10)}
<path d="M100 226L76 268H270L244 226z" fill="#e0387f" opacity=".12"/><g filter="url(#v)"><path d="M86 234h172l20 34q1 7-6 7H74q-7 0-6-7z" fill="#28333b"/></g>${keysD}<path d="M88 236h168" stroke="#ff9dc1" stroke-width="1.500" opacity=".7"/>
<g transform="translate(276 226)"><path d="M12 22h8q7 0 7 8t-8 8h-7" fill="none" stroke="#6b767a" stroke-width="4"/><g filter="url(#v2)"><path d="M-14 12h28l-2 34q-12 5-24 0z" fill="#5f6b70"/></g><ellipse cy="12" rx="14" ry="4" fill="#1a1009" stroke="#a9bfc0" stroke-width="1.500"/><path d="M-13 26h26v7h-26z" fill="#a92c66" opacity=".8"/><path d="M-4 6q-8-9 0-17t2-18M5 5q7-8 1-15" stroke="#b9d6d8" stroke-width="3" fill="none" opacity=".28" stroke-linecap="round"/></g>`, GS + vol("v", {
  seed: 17,
  fr: .04,
  sh: 8
}) + vol("v2", {
  seed: 7,
  sh: 3,
  w: 1,
  g: .7,
  so: .6
}) + lg("be", [[0, "#8b9089"], [.35, "#696f6b"], [1, "#353d3f"]]) + lg("sc", [[0, "#12304a"], [.6, "#6a2a5a"], [1, "#152536"]]) + rg("sv", [[0, "#000", 0], [.72, "#000", 0], [1, "#000", .6]]) + `<clipPath id="sk"><path d="${SCR}"/></clipPath>`);

// The media: a street stereo on an ammunition crate, playing light.
const cone = (x, y, torn) => `<circle cx="${x}" cy="${y}" r="46" fill="#04060a"/><g filter="url(#v2)"><circle cx="${x}" cy="${y}" r="44" fill="#59676e"/></g><circle cx="${x}" cy="${y}" r="38" fill="#07090d"/><circle cx="${x}" cy="${y}" r="35" fill="none" stroke="#1d262d" stroke-width="6"/><path d="M${x - 33} ${y - 10}a35 35 0 0 1 24-23" stroke="#6b8a92" stroke-width="2" fill="none"/><circle cx="${x}" cy="${y}" r="29" fill="url(#cn)"/><g fill="none" stroke="#000" opacity=".5"><circle cx="${x}" cy="${y}" r="24"/><circle cx="${x}" cy="${y}" r="19"/></g><circle cx="${x + 1}" cy="${y + 2}" r="13" fill="#000" opacity=".6"/><g filter="url(#v2)"><circle cx="${x}" cy="${y}" r="12" fill="${torn ? "#8a7230" : "#7a8a90"}"/></g><circle cx="${x - 4}" cy="${y - 4}" r="3" fill="#fff" opacity=".6"/>${[45, 135, 225, 315].map((a) => bolt(f(x + 41 * Math.cos(a * Math.PI / 180)), f(y + 41 * Math.sin(a * Math.PI / 180)), .65)).join("")}${torn ? `<path d="M${x + 6} ${y - 27}l5 13-4 5 7 9" stroke="#000" stroke-width="2" fill="none"/>` : ""}`;

const EQ = [24, 40, 30, 56, 68, 44, 60, 36, 50, 26, 34, 16];

export const stereo = small(344, 339, `${ground(172, 274, 122, MG)}
<path d="M66 112L84 34H262L282 112z" fill="url(#eg)"/><g>${EQ.map((h, i) => `<g class="e${i % 4}">${rep(Math.floor(h / 6.500), (j) => `<path d="M${84 + i * 15} ${106 - j * 6.500}h11v-4.200h-11z" fill="${j > 7 ? "#ff5b9a" : "#7fe6e2"}" opacity="${f(.95 - j * .05)}"/>`)}</g>`).join("")}</g>
${hole(20, 284)}${cable("M62 210Q22 196 26 246T20 283", 6)}<path d="M262 112L306 30" stroke="#0a0f14" stroke-width="5"/><path d="M262 112L306 30" stroke="#93a9ae" stroke-width="2.200"/><circle cx="306" cy="29" r="3.500" fill="#b9d6d8"/>
<g filter="url(#v)"><path d="M62 236h220l8 40H54z" fill="#3a3d2a"/></g><path d="M60 250h224M57 263h230" stroke="#0b0d08" stroke-width="2.500"/><path d="M96 238v38M248 238v38" stroke="#15180e" stroke-width="9"/><path d="M92 238v38M244 238v38" stroke="#7b8066" stroke-width="1.200"/><path d="${glyph(rng(12), 118, 241, 8)}${glyph(rng(13), 132, 241, 8)}${glyph(rng(14), 146, 241, 8)}${glyph(rng(19), 160, 241, 8)}" stroke="#a7a77e" stroke-width="1.500" fill="none"/>${rep(5, (i) => `<path d="M${196 + i * 8} 262l5-10h4l-5 10z" fill="#a88a2c"/>`)}
<g filter="url(#v)"><path d="M92 122V108q0-10 10-10h140q10 0 10 10v14h-11v-11q0-3-3-3H106q-3 0-3 3v11z" fill="#3c4950"/><path d="M104 118h20v-6h-20zM130 118h14v-8h-14zM150 118h14v-6h-14zM206 118h26v-7h-26z" fill="#8a9599"/><path d="M54 126q0-8 8-8h220q8 0 8 8v104q0 8-8 8H62q-8 0-8-8z" fill="url(#bo)"/></g>
<path d="M66 124h212v15H66z" fill="#05080c"/><path d="M66 124h212v15H66z" fill="none" stroke="#7d3355"/><path d="M71 128h4v7h-4zM78 128h4v7h-4zM85 128h4v7h-4zM92 128h4v7h-4zM99 128h4v7h-4zM106 128h4v7h-4z" fill="#7fe6e2"/><path d="M113 128h4v7h-4zM120 128h4v7h-4zM127 128h4v7h-4z" fill="#ff5b9a"/><path d="M134 128h4v7h-4zM141 128h4v7h-4z" fill="#33202b"/><path d="M160 131.500h108" stroke="#24353c" stroke-width="3"/><path d="M164 128v7M176 128v7M188 128v7M200 128v7M212 128v7M224 128v7M236 128v7M248 128v7M260 128v7" stroke="#4b6d76"/><path d="M207 126v11" stroke="#ff5468" stroke-width="2.500"/>
${cone(105, 189, 0)}${cone(239, 189, 1)}
<g filter="url(#v2)"><path d="M153 146h38v46h-38z" fill="#39444b"/><path d="M151 198h12v10h-12zM166 198h12v10h-12zM181 198h12v10h-12z" fill="#8a9599"/></g><path d="M157 151h30v32h-30z" fill="#120d05"/><path d="M157 151h30v32h-30z" fill="url(#ta)"/><path d="M160 156h24v20h-24z" fill="#2b2110"/><path d="M160 156h24v5h-24z" fill="#d8cfb0"/><path d="M162 164h20v9h-20z" fill="#0a0805"/><circle cx="166" cy="168.500" r="6.500" fill="#4a3310"/><circle cx="166" cy="168.500" r="2" fill="#e8d59a"/><circle cx="179" cy="168.500" r="3" fill="#4a3310"/><circle cx="179" cy="168.500" r="1.700" fill="#e8d59a"/><path d="M157 183l18-32h7l-18 32z" fill="#fff" opacity=".14"/><path d="M155 201l4 2-4 2zM170 201v4h4v-4zM185 201v4M189 201v4" stroke="#0a0f14" stroke-width="1.500" fill="#0a0f14"/>
<g filter="url(#v2)"><circle cx="160" cy="223" r="7.500" fill="#7a8a90"/><circle cx="184" cy="223" r="7.500" fill="#7a8a90"/></g><path d="M160 223l-4-5M184 223l5-4" stroke="#0a0f14" stroke-width="2.200"/>
<g transform="rotate(-24 74 222)"><path d="M52 212h40v13H52z" fill="#a3aba4"/><path d="M52 212h40v3H52z" fill="#dfe4d8"/><path d="M60 215v10M72 214v11M83 215v10" stroke="#626c68"/></g><path d="M56 144l6-4 2 12-7 9zM282 226l-12 9 14 1zM140 236l10-4 12 4zM272 118l12 4 2 9-7-3zM140 144l7 2-2 8z" fill="#7d8a8c"/>${scr(33, 60, 58, 142, 226, 92, "#ffc4da", .38)}${led(172, 214, YE, 1.6)}`, GS + vol("v", {
  seed: 29,
  fr: .045,
  sh: 8,
  g: .85,
  gc: [.09, .025, .05]
}) + vol("v2", {
  seed: 9,
  sh: 3.500,
  w: 1,
  g: .7,
  so: .6
}) + lg("bo", [[0, "#9c3160"], [.4, "#742146"], [1, "#3d1027"]]) + rg("cn", [[0, "#0a0d12"], [.5, "#1a222a"], [1, "#3b4951"]]) + rg("ta", [[0, "#e6b944", .8], [1, "#e6b944", .1]]) + lg("eg", [[0, "#6fd3d6", 0], [1, "#6fd3d6", .2]]), `.e0,.e1,.e2,.e3{transform-origin:0 108px;animation:x 2s ease-in-out infinite}.e1{animation-name:y}.e2{animation:x 4s ease-in-out infinite}.e3{animation:y 4s ease-in-out infinite}@keyframes x{25%{transform:scaleY(.6)}60%{transform:scaleY(1.150)}80%{transform:scaleY(.75)}}@keyframes y{30%{transform:scaleY(1.200)}70%{transform:scaleY(.55)}}`);
