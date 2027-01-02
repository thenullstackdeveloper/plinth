// The background of Contraband: a roof in the rain, over a city made of rooms piled up, and the bench of a
// workshop nobody knows of. Everything that moves fits its loop of eight seconds a whole number of times.

import { f, lg, rep, rg, rng, svg } from "../template-pictures/svg.mjs";
import { glyph, MG } from "./kit.mjs";

const R = (n) => Math.round(n);

// The chances of the far city, always the same.
const r = rng(77);

// A tower: an uneven outline with setbacks, a side in shadow, ledges, and floors that are lit in runs.
const tower = (x, w, top, {
  fill,
  side,
  line,
  lit,
  win = [3, 2.4, 5, 6],
  cols
}) => {
  const base = 396,
    n = 1 + (r() * 3 | 0);
  let y = top,
    a = x,
    b = x + w,
    left = [],
    right = [],
    s = "",
    W = {};
  left.push([a + w * 0.18, y]);
  right.push([b - w * (0.1 + r() * 0.25), y]);
  const steps = [[a + w * 0.18, right[0][0], y]];
  for (let i = 0; i < n; i++) {
    y += 14 + r() * 46;
    const l = i === n - 1 ? a : a + w * 0.16 * r(),
      q = i === n - 1 ? b : b - w * 0.14 * r();
    left.push([left.at(-1)[0], y], [l, y]);
    right.push([right.at(-1)[0], y], [q, y]);
    steps.push([l, q, y]);
  }
  const pts = [...left, [a, base], [b, base], ...right.reverse()];
  const d = "M" + pts.map((p) => p.map(R).join(" ")).join("L") + "z";
  s += `<path d="${d}" fill="${fill}"/>`;
  let sd = "";
  steps.forEach(([l, q, yy], i) => {
    const to = steps[i + 1]?.[2] ?? base,
      k = (q - l) * 0.26;
    sd += `M${R(q - k)} ${R(yy)}H${R(q)}V${R(to)}H${R(q - k)}z`;
  });
  s += `<path d="${sd}" fill="${side}"/>`;
  let ln = "";
  steps.forEach(([l, q, yy]) => {
    ln += `M${R(l)} ${R(yy)}H${R(q)}`;
  });
  for (let i = 0; i < w / 16; i++) {
    const xx = R(a + r() * w);
    ln += `M${xx} ${R(y + r() * 30)}V${R(y + 60 + r() * 150)}`;
  }
  s += `<path d="${ln}" stroke="${line}" fill="none"/>`;
  const [ww, wh, gx, gy] = win;
  steps.forEach(([l, q, yy], i) => {
    const to = Math.min(steps[i + 1]?.[2] ?? base, 390);
    for (let j = yy + 6; j < to - 4; j += gy) {
      let on = r() < lit,
        c = r() * cols.length | 0;
      if (r() < 0.25) j += gy;
      let k0 = null;
      const put = (k) => {
        if (k0 !== null) (W[c] ??= []).push(`M${R(k0)} ${R(j)}h${R(k - k0) - gx + ww}`);
        k0 = null;
      };
      let k = l + 5;
      for (; k < q - 5; k += gx) {
        if (r() < 0.24) {
          put(k);
          on = r() < lit;
          if (r() < 0.2) c = r() * cols.length | 0;
        }
        if (on && k0 === null) k0 = k;
      }
      put(k);
    }
  });
  for (const [c, v] of Object.entries(W)) s += `<path d="${v.join("")}" stroke="${cols[c][0]}" stroke-width="${wh}" stroke-dasharray="${ww} ${gx - ww}" opacity="${cols[c][1]}"/>`;
  if (r() < 0.75) {
    const m = R(steps[0][0] + r() * (steps[0][1] - steps[0][0]));
    s += `<path d="M${m} ${R(top)}v-${R(16 + r() * 34)}m-5 ${R(8 + r() * 6)}h10m-8 6h6" stroke="${fill}" stroke-width="2" fill="none"/>`;
  }
  return s;
};

const row = (from, to, wmin, wmax, tmin, tmax, o, gap = 0) => {
  let s = "";
  for (let x = from; x < to;) {
    const w = wmin + r() * (wmax - wmin);
    s += tower(x, w, tmin + r() * (tmax - tmin), o);
    x += w + gap * r() - 4;
  }
  return s;
};

const far = row(-20, 1940, 34, 84, 120, 236, {
  fill: "#1d3d4b",
  side: "#18333f",
  line: "#2a5160",
  lit: 0.36,
  win: [2, 1.5, 4, 5],
  cols: [["#9fd6cf", 0.5], ["#d9c07a", 0.55], ["#b56a93", 0.45]]
}, 12);

const mid = row(-10, 1940, 70, 150, 128, 262, {
  fill: "#10222f",
  side: "#0b1823",
  line: "#1d3847",
  lit: 0.2,
  win: [3, 2, 5, 6],
  cols: [["#d9b860", 0.75], ["#7fc6c4", 0.6], ["#d9b860", 0.4]]
}, 60);

// The two arcologies that dwarf the rest: terraced, hollow, with their own weather.
const arco = (x, w, top, seed) => {
  const q = rng(seed),
    n = 11,
    h = 396 - top;
  let d = "",
    l = "",
    e = "",
    c = "";
  for (let i = 0; i < n; i++) {
    const y = R(top + h * (i / n) ** 1.25),
      y2 = R(top + h * ((i + 1) / n) ** 1.25),
      k = w * (.13 + .37 * (i / n) ** .8),
      a = R(x - k * (1 + q() * .12)),
      b = R(x + k * (.86 + q() * .16));
    d += `M${a} ${y}H${b}V${y2 + 1}H${a}z`;
    e += `M${R(b - (b - a) * .3)} ${y}H${b}V${y2 + 1}H${R(b - (b - a) * .3)}z`;
    l += `M${a - 3} ${y}H${b + 2}`;
    for (let j = y + 6; j < y2 - 2; j += 6) if (q() < .75) {
      const s = a + 6 + q() * (b - a) * .6;
      c += `M${R(s)} ${j}h${R(8 + q() * (b - s - 14))}`;
    }
  }
  return `<path d="${d}" fill="#173340"/><path d="${e}" fill="#122a36"/><path d="${l}" stroke="#3b6b78" stroke-width="1.500"/><path d="${c}" stroke="#a7cdbd" stroke-width="1.600" stroke-dasharray="2 2 2 5 2 2 2 2 2 11" opacity=".5"/><path d="M${x - 18} ${R(top + h * .34)}h30l8 34h-44z" fill="#2f5f6b"/><path d="M${x - 18} ${R(top + h * .34)}h30" stroke="#0e212b" stroke-width="3"/><path d="M${x - 6} ${top}v-26M${x + 5} ${top}v-14M${x - 11} ${top - 10}h10" stroke="#173340" stroke-width="2.500"/><circle cx="${x - 6}" cy="${top - 27}" r="2" fill="#ff5468"/>`;
};

// What people hung halfway: bridges with light inside, signs, tanks and ducts.
const q8 = rng(205),
  life = `<g fill="#0c1a25"><path d="M148 268h92v9h-92zM560 300h110v8H560zM868 246h104v10H868zM1188 288h96v9h-96zM1536 262h112v10h-112zM1640 316h108v8h-108z"/><path d="M160 277l14 18M226 277l-14 18M884 256l16 20M956 256l-16 20M1552 272l18 22M1632 272l-18 22" stroke="#0c1a25" stroke-width="2.500"/></g><path d="M150 272h88M562 304h106M870 251h100M1190 292h92M1538 267h108M1642 320h104" stroke="#e0bd66" stroke-width="2.500" stroke-dasharray="7 3 7 3 7 8" opacity=".75"/><path d="M148 268h92M560 300h110M868 246h104M1188 288h96M1536 262h112M1640 316h108" stroke="#4e8b97" opacity=".8"/>
${[[92, 262, "#d9b23c"], [246, 226, "#5fc6cb"], [486, 252, "#e0387f"], [596, 236, "#d9b23c"], [846, 262, "#5fc6cb"], [962, 214, "#e0387f"], [1216, 246, "#d9b23c"], [1330, 258, "#5fc6cb"], [1560, 214, "#e0387f"], [1628, 282, "#5fc6cb"], [1694, 236, "#d9b23c"]].map(([x, y, c], i) => {
    const v = i % 3 !== 1,
      w = v ? 13 : 40,
      h = v ? 42 : 14;
    return `<g opacity=".85"><circle cx="${x + w / 2}" cy="${y + h / 2}" r="30" fill="${c}" opacity=".07"/><path d="M${x} ${y}h${w}v${h}h-${w}z" fill="${i % 4 ? "#0d1420" : c}"/><path d="${[0, 1, 2].map((k) => glyph(q8, x + 2.500 + (v ? 0 : k * 13), y + 3 + (v ? k * 13 : 0), 8)).join("")}" stroke="${i % 4 ? c : "#0d1420"}" stroke-width="1.600" fill="none"/><path d="M${x} ${y + h}V${y}h${w}" stroke="${c}" fill="none" opacity=".6"/></g>`;
  }).join("")}
<g fill="#0c1a25" stroke="#2c5563"><path d="M430 262h22v16h-22zM1296 232h26v18h-26zM784 270h20v14h-20zM1716 268h24v16h-24z"/><path d="M434 278v8M448 278v8M1300 250v10M1318 250v10" stroke-width="2"/></g>`;

const mega = arco(610, 330, 44, 6) + arco(1590, 300, 92, 19);

// The near blocks: rooms piled up by whoever needed one. Each is a stack of volumes that jut out, with a dark flank and the edge its nearest sign lights.
const block = (x, w, top, seed, neon, side = 1) => {
  const q = rng(seed * 97 + 3);
  q();
  const V = [];
  let y = top;
  while (y < 384) {
    const h = 26 + q() * 54,
      j = (q() - .5) * w * .34,
      k = w * (.78 + q() * .4);
    V.push([x + w / 2 + j - k / 2, x + w / 2 + j + k / 2, y, Math.min(400, y + h)]);
    y += h;
  }
  let body = "",
    flank = "",
    under = "",
    edge = "",
    cold = "",
    warm = "",
    blue = "",
    dead = "",
    ribs = "",
    rail = "",
    stair = "",
    pipe = "";
  V.forEach(([a, b, t, e], i) => {
    const k = (b - a) * (.24 + q() * .14),
      [fa, fb] = side > 0 ? [a, a + k] : [b - k, b],
      [wa, wb] = side > 0 ? [a + k + 3, b - 4] : [a + 4, b - k - 3];
    body += `M${R(a)} ${R(t)}H${R(b)}V${R(e)}H${R(a)}z`;
    flank += `M${R(fa)} ${R(t)}H${R(fb)}V${R(e)}H${R(fa)}z`;
    cold += `M${R(a)} ${R(t)}H${R(b)}`;
    edge += `M${R(side > 0 ? b : a)} ${R(t)}V${R(e)}`;
    const n = V[i + 1];
    if (n) under += `M${R(Math.max(n[0], a))} ${R(e)}H${R(Math.min(n[1], b))}v${R(5 + q() * 5)}H${R(Math.max(n[0], a))}z`;
    if (n && b > n[1] + 5) ribs += `M${R(b - 2)} ${R(e)}L${R(n[1])} ${R(e + 12)}`;
    if (n && a < n[0] - 5) ribs += `M${R(a + 2)} ${R(e)}L${R(n[0])} ${R(e + 12)}`;
    const kind = q() * 4 | 0;
    if (kind === 0) {
      const W = `M${R(wa)} ${R(t + 9)}H${R(wb)}v6H${R(wa)}z`;
      q() < .6 ? warm += W : blue += W;
      dead += `M${R(wa)} ${R(t + 20)}H${R(wb - 8)}v5H${R(wa)}z`;
    } else if (kind === 1) {
      for (let u = wa; u < wb - 7; u += 9 + q() * 7) for (let v = t + 8; v < e - 9; v += 14) {
        const z = q(),
          ww = 4 + q() * 5,
          m = `M${R(u)} ${R(v)}h${R(ww)}v${R(6 + q() * 4)}h-${R(ww)}z`;
        z < .2 ? warm += m : z < .3 ? blue += m : z < .75 ? dead += m : 0;
      }
    } else if (kind === 2) {
      for (let v = t + 14; v < e; v += 15) {
        rail += `M${R(wa - 3)} ${R(v)}H${R(wb + 5)}M${R(wa - 3)} ${R(v - 6)}H${R(wb + 5)}`;
        for (let u = wa; u < wb + 4; u += 5) rail += `M${R(u)} ${R(v)}v-6`;
      }
      const u = wa + q() * (wb - wa - 8);
      warm += `M${R(u)} ${R(t + 5)}h7v9h-7z`;
    } else {
      for (let v = t + 6, u = 0; v < e - 6; v += 9, u ^= 1) stair += `M${R(u ? wa : wa + 18)} ${R(v)}L${R(u ? wa + 18 : wa)} ${R(v + 9)}h${u ? 5 : -5}`;
      dead += `M${R(wb - 12)} ${R(t + 9)}h9v12h-9z`;
    }
    if (q() < .5) pipe += `M${R(wa + q() * (wb - wa))} ${R(t)}V${R(e + 10)}`;
  });
  const [a, b, t] = V[0],
    m = a + (b - a) * (.25 + q() * .2),
    o = a + (b - a) * .74,
    T = R(12 + q() * 6);
  const roof = `<path d="M${R(m - 9)} ${R(t)}v-8M${R(m + 9)} ${R(t)}v-8M${R(m)} ${R(t)}v-8M${R(m - 9)} ${R(t)}l18-8" stroke="#0a131d" stroke-width="2"/><path d="M${R(m - 12)} ${R(t - 8)}v-${T}l12-7l12 7v${T}z" fill="#0c1721"/><path d="M${R(m + (side > 0 ? 12 : -12))} ${R(t - 8)}v-${T}l${side > 0 ? -12 : 12}-7" stroke="${neon}" stroke-width="1.300" fill="none" opacity=".75"/><path d="M${R(m - 12)} ${R(t - 13)}h24M${R(m - 12)} ${R(t - 19)}h24" stroke="#1f3a48"/><path d="M${R(o)} ${R(t)}v-${R(26 + q() * 22)}M${R(o + 6)} ${R(t)}v-${R(12 + q() * 12)}M${R(o - 5)} ${R(t - 20)}h10M${R(o - 4)} ${R(t - 15)}h12" stroke="#0a131d" stroke-width="2.200"/><path d="M${R(o - 12)} ${R(t - 6)}q3 9 12 6z" fill="#1b3140"/>`;
  return roof + `<path d="${body}" fill="#0c1721"/><path d="${flank}" fill="#04080e"/><path d="${under}" fill="#010307" opacity=".7"/><path d="${dead}" fill="#16293a"/><path d="${warm}" fill="#c99b3f" opacity=".85"/><path d="${blue}" fill="#5fb3b5" opacity=".65"/><path d="${ribs}" stroke="#0a131d" stroke-width="3"/><path d="${rail}${stair}" stroke="#2f5060" fill="none"/><path d="${pipe}" stroke="#1f3746" stroke-width="3"/><path d="${cold}" stroke="#4e8b97" stroke-width="1.300" opacity=".65"/><path d="${edge}" stroke="${neon}" stroke-width="5" opacity=".13"/><path d="${edge}" stroke="${neon}" stroke-width="1.600" opacity=".85"/>`;
};

const near = block(-20, 66, 172, 3, "#5fc6cb") + block(40, 50, 262, 31, "#d9b23c") + block(300, 52, 176, 5, "#d9b23c") + block(388, 46, 250, 15, "#d9b23c", -1) + block(636, 44, 216, 9, "#5fc6cb") + block(752, 60, 168, 8, "#5fc6cb", -1) + block(976, 60, 226, 27, "#e0387f") + block(1146, 64, 150, 12, "#e0387f", -1) + block(1416, 56, 200, 16, "#5fc6cb") + block(1480, 46, 262, 14, "#5fc6cb", -1) + block(1728, 60, 150, 21, "#e0387f") + block(1800, 78, 212, 22, "#5fc6cb") + block(1880, 60, 170, 24, "#5fc6cb", -1);

// The broken sign: five boxes on a rusty frame. One is dead, one hangs from its cable and one sputters.
const q1 = rng(41);

const tube = (d, c, w = 3) => `<path d="${d}" stroke="${c}" stroke-width="${w * 2.8}" opacity=".22"/><path d="${d}" stroke="${c}" stroke-width="${w}"/><path d="${d}" stroke="#ffd9e6" stroke-width="${w * .36}" opacity=".9"/>`;

const box = (x, y, on, cls = "") => {
  const d = glyph(q1, x + 10, y + 9, 22);
  return `<rect x="${x}" y="${y}" width="42" height="40" fill="#12101c"/><path d="M${x} ${y + 40}V${y}h42" stroke="#7d3355" stroke-width="1.500" fill="none"/><path d="M${x + 3} ${y + 33}l8 7M${x + 30} ${y}l12 9" stroke="#2c1a29" stroke-width="3"/><g fill="none" stroke-linecap="round"${cls ? ` class="${cls}"` : ""}>${on ? tube(d, MG) : `<path d="${d}" stroke="#432336" stroke-width="3"/>`}</g>`;
};

const sign = `<g transform="translate(36 0)"><circle cx="1050" cy="230" r="170" fill="url(#mg)"/><path d="M1026 126v226M1072 126v226" stroke="#1d1620" stroke-width="5"/><path d="M1072 150h22M1072 236h22M1072 318h22M1080 150l12 86" stroke="#1d1620" stroke-width="4"/>
${box(1028, 132, 1)}${box(1028, 176, 1, "sp")}${box(1028, 220, 0)}<g transform="rotate(11 1030 268)">${box(1028, 268, 1)}</g><path d="M1070 262q10 30 -4 52q-6 16 4 34" stroke="#0a0a12" stroke-width="2.500" fill="none"/><path d="M1030 312l-4 34M1040 320q4 20-2 36" stroke="#0a0a12" stroke-width="2" fill="none"/></g>`;

// A torn screen of light panels.
const q2 = rng(9);

const ad = `<circle cx="712" cy="214" r="130" fill="url(#cg)"/><rect x="680" y="172" width="68" height="104" fill="#0b151d"/>${rep(6, (i) => rep(4, (j) => {
  const z = q2();
  return z < 0.16 ? "" : `<rect x="${683 + j * 16}" y="${175 + i * 16.500}" width="14.500" height="15" fill="${z < .24 ? "#132a33" : j + i < 4 ? "#3f9ea3" : i > 3 ? "#1f5a66" : "#2f7f88"}" opacity="${f(.62 + z * .3)}"/>`;
}))}<g fill="none" stroke="#c9f4ee" stroke-width="3.200" opacity=".85" stroke-linecap="round"><path d="${glyph(q2, 692, 186, 30)}"/></g><path d="M686 238h34M686 245h48M686 252h22" stroke="#d9b23c" stroke-width="2.500" opacity=".8"/><path d="M680 276l-3 14M716 276v20M744 274l4 18" stroke="#0a1118" stroke-width="2"/>`;

const lamp = `<path d="M352 214h22v66h-22z" fill="#1c1710"/><path d="M352 214h22v66h-22z" fill="url(#yl)"/><path d="${glyph(q2, 357, 221, 12)}${glyph(q2, 357, 241, 12)}${glyph(q2, 357, 261, 12)}" stroke="#241a08" stroke-width="2.400" fill="none"/><circle cx="363" cy="246" r="80" fill="url(#yg)"/>`;

// The traffic: strings of cars whose pattern is the same every `per` pixels.
const lane = (y, per, k, dir, seed, cls, op) => {
  const q = rng(seed);
  let one = "";
  const n = R(per / (34 * k));
  for (let i = 0; i < n; i++) {
    const x = f((i + q() * 0.7) * per / n),
      yy = f(y + q() * 15 * k),
      h = dir > 0 ? "#f1e3b4" : "#d8344f",
      t = dir > 0 ? "#d8344f" : "#f1e3b4";
    one += `<path d="M${x} ${yy}h${f(7 * k)}l${f(2 * k)} ${f(1.6 * k)}h-${f(11 * k)}z" fill="#04070d"/><path d="M${f(+x + 7 * k)} ${yy}h${f(2.4 * k)}" stroke="${h}" stroke-width="${f(1.5 * k)}"/><path d="M${f(+x - 1.6 * k)} ${yy}h${f(1.8 * k)}" stroke="${t}" stroke-width="${f(1.3 * k)}"/>`;
  }
  return `<g opacity="${op}"><g class="${cls}"><defs><g id="${cls}l">${one}</g></defs>${rep(Math.ceil(1920 / per) + 2, (i) => `<use href="#${cls}l" x="${R((i - 1) * per)}"/>`)}</g></g>`;
};

// The freighter, slow and heavy, with its cargo hanging and its search light.
const ship = `<g class="ship"><g transform="translate(912 142) scale(1.16)"><g class="beam"><path d="M58 32L6 214h92z" fill="url(#bm)"/></g>
<path d="M-6 14l14-12h70l10-10h26l12 10h22l10 9l-8 12H8z" fill="url(#hu)"/><path d="M8 11h-6M18 11h54" stroke="#e6c258" stroke-width="2" stroke-dasharray="3 5" opacity=".9"/><path d="M144 2l10 9-8 12h-26" stroke="#e0387f" stroke-width="1.800" fill="none"/><path d="M-6 14l14-12h70l10-10h26l12 10h22" stroke="#8fd0d4" stroke-width="1.800" fill="none"/><path d="M8 23h132l-10 7H24z" fill="#060b12"/><path d="M12 10h60M88 4h24M20 17h100" stroke="#1d3440" stroke-width="1.500"/>
<path d="M92-4h18v5H92z" fill="#d9b860"/><path d="M30-3V-16M36-3v-8M24-10h12" stroke="#0b1620" stroke-width="2"/><g stroke="#0a121b"><path d="M30 30v8M52 30v8M78 30v8M100 30v8"/></g><path d="M26 38h30v13H26z" fill="#3b1f30"/><path d="M74 38h32v11H74z" fill="#3a3420"/><path d="M32 38v13M38 38v13M44 38v13M50 38v13M80 38v11M87 38v11M94 38v11" stroke="#0a0d14" opacity=".6"/>
<path d="M-6 14h7v7h-5z" fill="#6fd3d6" opacity=".8"/><circle cx="58" cy="31" r="3" fill="#f6ecc6"/><circle class="bk" cx="30" cy="-17" r="2.200" fill="#ff5468"/></g></g>`;

// Strings of rain that fall exactly one tile.
const rain = (n, seed, l0, l1, w, o, cls) => {
  const q = rng(seed);
  let d = "";
  for (let i = 0; i < n; i++) d += `M${R(q() * 2040)} ${R(q() * 480)}v${R(l0 + q() * (l1 - l0))}`;
  return `<g transform="rotate(8 960 240)"><g class="${cls}" stroke="#b9dcdf" stroke-width="${w}" opacity="${o}"><path id="${cls}p" d="${d}"/><use href="#${cls}p" y="-480"/><use href="#${cls}p" y="480"/></g></g>`;
};

// The steam of the ducts: two breaths out of step, so there is always one.
const puff = (x, y, k, c, o) => ["pa", "pb"].map((p) => `<g class="${p}"><g transform="translate(${x} ${y}) scale(${k})" fill="${c}" opacity="${o}"><ellipse rx="26" ry="22" fill="url(#pf)"/><ellipse cx="14" cy="-34" rx="34" ry="28" fill="url(#pf)"/><ellipse cx="34" cy="-76" rx="42" ry="32" fill="url(#pf)"/></g></g>`).join("");

// The bench, wet, with what is on it.
const q3 = rng(63);

const bench = `<path d="M0 374H1920V480H0z" fill="url(#bt)"/>
<g filter="url(#b6)">${[[1086, 30, "#e0387f"], [712, 34, "#5fc6cb"], [363, 14, "#e6c258"], [970, 26, "#e9e2bd"], [1790, 30, "#3f8f98"], [160, 40, "#2f6f7a"], [1590, 50, "#2f6f7a"]].map(([x, w, c]) => rep(9, (i) => `<rect x="${R(x - w * (.5 + q3() * .7) - i)}" y="${376 + i * 4}" width="${R(w * (.8 + q3() * 1.1))}" height="${f(1.5 + q3() * 2)}" fill="${c}" opacity="${f(.75 - i * .06)}"/>`)).join("")}</g>
<g fill="#aee0e2">${rep(70, () => `<rect x="${R(q3() * 1920)}" y="${R(378 + q3() * 32)}" width="${R(8 + q3() * 60)}" height="1" opacity="${f(.08 + q3() * .3)}"/>`)}</g>
<path d="M0 412H1920V480H0z" fill="url(#bf)"/><path d="M0 411.500H1920" stroke="#5f9aa4" stroke-width="2"/><path d="M0 411.500H1920" stroke="#0a1119" stroke-width="3" stroke-dasharray="3 90 14 210 40 330 6 61"/>
<g stroke="#03060b" stroke-width="3">${[361, 716, 1070, 1428, 1786].map((x) => `<path d="M${x} 413V480"/>`).join("")}</g><g stroke="#24404d">${[363, 718, 1072, 1430, 1788].map((x) => `<path d="M${x} 414V480"/>`).join("")}</g>
<g fill="#2a4350">${rep(22, (i) => `<circle cx="${i * 88 + 30}" cy="421" r="2.200"/>`)}</g><g stroke="#1b2b36" fill="none" opacity=".8">${rep(60, () => {
  const x = R(q3() * 1920),
    y = R(420 + q3() * 54);
  return `<path d="M${x} ${y}l${R(8 + q3() * 34)} ${R(-6 + q3() * 10)}"/>`;
})}</g>
<g stroke="#3a2416" stroke-width="3" opacity=".7">${rep(26, () => {
  const x = R(q3() * 1920);
  return `<path d="M${x} 413v${R(6 + q3() * 34)}"/>`;
})}</g>
<g opacity=".75">${rep(7, (i) => `<path d="M${1090 + i * 13} 424l7-9h6l-7 9z" fill="#8f7527"/>`)}${rep(6, (i) => `<path d="M${22 + i * 13} 424l7-9h6l-7 9z" fill="#8f7527"/>`)}</g>
<path d="M330 414q18 60 70 30t60 40M700 414q-6 40 26 44t60 26M1440 414q-30 50 0 70" stroke="#02050a" stroke-width="7" fill="none"/><path d="M328 414q18 58 70 28t60 40M698 414q-6 38 26 42" stroke="#27414d" stroke-width="1.500" fill="none"/>`;

const clutter = `<g fill="#060a11"><path d="M352 380v-34h10v-12h26v12h8v34z"/><path d="M700 380v-22h40v22z"/><path d="M1420 380v-46h6v-8h10v8h20v46z"/><path d="M1778 380v-60h36v60z"/></g><g stroke="#3f7480" stroke-width="1.500" fill="none"><path d="M352 380v-34h10v-12h26M700 380v-22h40M1420 380v-46h6v-8h10v8h20M1778 380v-60h36"/></g><g stroke="#132129" stroke-width="2"><path d="M356 354h34M356 360h34M356 366h34M704 364h32M704 370h32M1426 344h24M1426 350h24M1426 356h24M1784 330h24M1784 338h24M1784 346h24"/></g><circle cx="1448" cy="368" r="2" fill="#d9b23c"/><circle cx="1800" cy="368" r="2" fill="#e0387f"/><circle cx="732" cy="376" r="1.800" fill="#6fd3d6"/>`;

const wires = `<g fill="none" stroke="#03060b"><path d="M-10 134Q200 214 372 152C480 108 640 92 760 106S1010 92 1100 108S1390 166 1500 150S1760 104 1930 128" stroke-width="5"/><path d="M-10 122Q160 170 330 200M384 268Q540 330 668 170M1150 128Q1330 236 1482 222M1536 226Q1650 250 1744 140" stroke-width="2.500"/><path d="M700 0Q712 70 700 156M376 0Q352 90 372 152" stroke-width="12"/></g><g fill="none" stroke="#4d8792" opacity=".5"><path d="M-10 132Q200 212 372 150C480 106 640 90 760 104S1010 90 1100 106S1390 164 1500 148S1760 102 1930 126"/><path d="M695 0Q707 70 695 156M371 0Q347 90 367 152"/></g>
<g fill="#03060b"><path d="M560 141h7v14h-7zM1240 128h6v12h-6zM150 176h7v12h-7z"/></g>`;

/** The whole of it, 1920 by 480. */
export const city = svg(1920, 480, `<rect width="1920" height="480" fill="url(#sk)"/><g filter="url(#cl)"><rect width="1920" height="330"/></g>
<rect width="1920" height="480" fill="url(#gm)"/><rect width="1920" height="480" fill="url(#gy)"/>
<g opacity=".72">${mega}</g><rect y="60" width="1920" height="340" fill="url(#h1)"/><g opacity=".85">${far}</g>${lane(206, 240, 0.62, 1, 5, "l1", 0.9)}<rect y="110" width="1920" height="300" fill="url(#h1)"/>${lane(262, 320, 0.8, -1, 8, "l2", 0.95)}${mid}${life}
<rect y="150" width="1920" height="260" fill="url(#h2)"/>${ship}${near}${ad}${lamp}${sign}${puff(376, 334, .8, "#8fb9b6", .3)}${puff(1436, 326, .9, "#a9829c", .32)}${lane(318, 960, 1.5, 1, 23, "l3", 1)}
<rect y="290" width="1920" height="100" fill="url(#h3)"/>${rain(190, 3, 12, 26, 1, .24, "r1")}${wires}${bench}${clutter}<rect width="1920" height="480" filter="url(#gr)" opacity=".5"/>${rain(40, 6, 30, 60, 1.4, .3, "r2")}
<rect width="1920" height="480" fill="url(#vg)"/>`, lg("sk", [[0, "#060a14"], [.3, "#0c1a28"], [.62, "#1f4552"], [.8, "#2a5560"], [1, "#0b141d"]]) + lg("h1", [[0, "#2b5a66", 0], [.75, "#2f616b", .62], [1, "#2f616b", .3]]) + lg("h2", [[0, "#23495a", 0], [1, "#2c5a66", .62]]) + lg("h3", [[0, "#1f4350", 0], [1, "#27505c", .55]]) + rg("gm", [[0, "#9c2a63", .5], [.5, "#6a2150", .22], [1, "#3a1434", 0]], 'gradientUnits="userSpaceOnUse" cx="1150" cy="330" r="420" gradientTransform="matrix(1 0 0 .7 0 99)"') + rg("gy", [[0, "#a8802e", .34], [1, "#5a4420", 0]], 'gradientUnits="userSpaceOnUse" cx="420" cy="340" r="340" gradientTransform="matrix(1 0 0 .7 0 102)"') + rg("mg", [[0, "#e0387f", .38], [1, "#e0387f", 0]]) + rg("cg", [[0, "#5fc6cb", .3], [1, "#5fc6cb", 0]]) + rg("yg", [[0, "#d9b23c", .36], [1, "#d9b23c", 0]]) + lg("yl", [[0, "#e6c258"], [.7, "#a8812b"], [1, "#4d3a14"]]) + lg("hu", [[0, "#3d6875"], [.45, "#1d3845"], [1, "#0b1720"]]) + lg("bm", [[0, "#e9e2bd", .42], [1, "#e9e2bd", 0]]) + rg("pf", [[0, "currentColor", 1], [1, "currentColor", 0]]).replace(/currentColor/g, "#9fc0c0") + lg("bt", [[0, "#0d1822"], [.3, "#1a2e39"], [.36, "#111c26"]]) + lg("bf", [[0, "#101b25"], [.25, "#0a121a"], [1, "#04070c"]]) + lg("vg", [[0, "#03050b", .55], [.3, "#03050b", 0], [.86, "#03050b", 0], [1, "#03050b", .75]]) + `<filter id="b6" x="-5%" y="-20%" width="110%" height="140%"><feGaussianBlur stdDeviation="3.5 .8"/></filter>` + `<filter id="cl" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency=".003 .011" numOctaves="5" seed="12"/><feColorMatrix values="0 0 0 0 .2 0 0 0 0 .36 0 0 0 0 .42 2.6 1 0 0 -1.55"/></filter><filter id="gr" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency=".7" numOctaves="2" seed="2"/><feColorMatrix values="0 0 0 0 .5 0 0 0 0 .6 0 0 0 0 .62 0 0 0 .55 -.2"/></filter>`, `.l1{animation:a 8s linear infinite}.l2{animation:b 8s linear infinite}.l3{animation:c 8s linear infinite}@keyframes a{to{transform:translateX(240px)}}@keyframes b{to{transform:translateX(-320px)}}@keyframes c{to{transform:translateX(960px)}}
.ship{animation:s 8s ease-in-out infinite}@keyframes s{50%{transform:translate(-74px,6px)}}.beam{transform-origin:58px 32px;animation:m 8s ease-in-out infinite}@keyframes m{0%,100%{transform:rotate(9deg)}50%{transform:rotate(-13deg)}}
.bk{animation:k 2s linear infinite}@keyframes k{0%,55%{opacity:1}62%,93%{opacity:.15}}
.r1{animation:r 1.600s linear infinite}.r2{animation:r .800s linear infinite}@keyframes r{to{transform:translateY(480px)}}
.sp{animation:p 8s linear infinite}@keyframes p{0%,30%{opacity:1}32%{opacity:.25}36%{opacity:.9}44%{opacity:1}46%,53%{opacity:.18}56%,100%{opacity:1}}
.pa{animation:q 8s linear infinite}.pb{animation:q 8s -4s linear infinite;opacity:0}@keyframes q{0%{transform:translate(0,22px);opacity:0}40%{opacity:1}100%{transform:translate(26px,-40px);opacity:0}}`);
