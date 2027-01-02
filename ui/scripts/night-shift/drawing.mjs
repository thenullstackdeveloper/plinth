// The pictures of Night Shift, the drawing of the built-in `desktop/`: the cabin of a loading station at
// night, with a giant planet in its window, fat keys of old plastic, tubes of phosphor and tapes. Each
// is an SVG written here, all strokes: no text, no logo and nothing from elsewhere, and its letters are
// of nobody's alphabet.
//
// `render.mjs` draws them as the images of the template. Five of them move, each with a loop of its own
// in its style (`LOOPS`).

/** The stops of a gradient: each its place, its colour and, if it is not opaque, how much. */
const stops = (all) =>
  all.map(([at, colour, opacity]) => `<stop offset="${at}" stop-color="${colour}"${opacity === undefined ? "" : ` stop-opacity="${opacity}"`}/>`).join("");

/** A linear gradient, down (`v`), across (`h`) or from corner to corner (`d`). */
const lg = (id, all, direction = "v") => {
  const [x2, y2] = { v: [0, 1], h: [1, 0], d: [1, 1] }[direction];
  return `<linearGradient id="${id}" x1="0" y1="0" x2="${x2}" y2="${y2}">${stops(all)}</linearGradient>`;
};

/** A radial gradient; `at` places it. */
const rg = (id, all, at = "") => `<radialGradient id="${id}" ${at}>${stops(all)}</radialGradient>`;

/** A whole picture, of `w` × `h` px. */
const svg = (w, h, body, defs = "", css = "") =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${css ? `<style>${css}</style>` : ""}<defs>${defs}</defs>${body}</svg>`;

/** Numbers from 0 to 1 that look random and are the same each time. */
const rng = (seed) => () => (seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296;

/** A number with one decimal at most. */
const f = (n) => +n.toFixed(1);

/** What `draw` gives `n` times, together. */
const rep = (n, draw) => Array.from({ length: n }, (_, i) => draw(i)).join("");

/** A material: soft bevel lit from the upper left, fine grain and big stains, all inside the silhouette. */
const material = (id, { b = 2, s = 3, fx = 0.7, fy = 0.7, k = 0.3, st = 1, sf = ".022 .05", so = 5, sp = 0.35, seed = 3 } = {}) => `<filter id="${id}" x="-4%" y="-4%" width="108%" height="108%" color-interpolation-filters="sRGB">
<feGaussianBlur in="SourceAlpha" stdDeviation="${b}" result="b"/>
<feDiffuseLighting in="b" surfaceScale="${s}" diffuseConstant="1.22" lighting-color="#fff" result="d">
<feDistantLight azimuth="232" elevation="55"/>
</feDiffuseLighting>
<feSpecularLighting in="b" surfaceScale="${s}" specularConstant="${sp}" specularExponent="16" lighting-color="#ffe9c4" result="h">
<feDistantLight azimuth="232" elevation="42"/>
</feSpecularLighting>
<feTurbulence type="fractalNoise" baseFrequency="${fx} ${fy}" numOctaves="2" seed="${seed}"/>
<feColorMatrix values="${k} 0 0 0 ${f(100 - k * 50) / 100} ${k} 0 0 0 ${f(100 - k * 50) / 100} ${k} 0 0 0 ${f(100 - k * 50) / 100} 0 0 0 0 1" result="n"/>
<feTurbulence type="fractalNoise" baseFrequency="${sf}" numOctaves="${so}" seed="${seed + 4}"/>
<feColorMatrix values="${0.7 * st} 0 0 0 ${1 - 0.38 * st} ${0.95 * st} 0 0 0 ${1 - 0.52 * st} ${1.2 * st} 0 0 0 ${1 - 0.68 * st} 0 0 0 0 1" result="g"/>
<feBlend in="SourceGraphic" in2="d" mode="multiply"/>
<feBlend in2="n" mode="multiply"/>
<feBlend in2="g" mode="multiply" result="m"/>
<feComposite in="m" in2="h" operator="arithmetic" k2="1" k3=".55"/>
<feComposite in2="SourceAlpha" operator="in"/>
</filter>`;

/** Light that spreads `d` around what is drawn. */
const glow = (id, d) => `<filter id="${id}" x="-20%" y="-20%" width="140%" height="140%" color-interpolation-filters="sRGB">
<feGaussianBlur stdDeviation="${d}" result="b"/>
<feMerge>
<feMergeNode in="b"/>
<feMergeNode in="b"/>
<feMergeNode in="SourceGraphic"/>
</feMerge>
</filter>`;

/** A blur, for the shadows. */
const soft = (id, d) => `<filter id="${id}" x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="${d}"/></filter>`;

/** Plastic, metal and rubber. */
const PL = material("pl", { b: 2.4, s: 4, k: 0.2, st: 0.34, sf: ".009 .012", so: 3 });
const MT = material("mt", { b: 1.1, s: 2.4, fx: 0.9, fy: 0.03, k: 0.5, st: 0.8, sp: 0.6 });
const RB = material("rb", { b: 3, s: 4, k: 0.35, st: 0.5, sp: 0.22 });

/** The colours of the plastics: bone, bone in the shade, orange, brown and dark. */
const BONE = lg("bo", [[0, "#f0e2c2"], [0.5, "#dac79f"], [1, "#a98f64"]]) +
  lg("bd", [[0, "#b59c70"], [1, "#6d5636"]]) +
  lg("or", [[0, "#f08340"], [0.55, "#d4602a"], [1, "#8e3714"]]) +
  lg("br", [[0, "#6b4428"], [1, "#2f1b0e"]]) +
  lg("dk", [[0, "#3a2818"], [1, "#150c06"]]);

/** A letter of nobody's alphabet, on a 3 × 3 grid. */
const glyph = (x, y, s, n) => {
  const q = rng(n * 977 + 13);
  q();
  const p = () => [0, 1, 2][Math.floor(q() * 3)] * s / 2;
  let d = "";
  for (let i = 0; i < 2; i++) {
    const a = p(), b = p(), h = q() < 0.5;
    d += `M${f(x + a)} ${f(y + b)}${h ? `H${f(x + (a > s / 2 ? 0 : s))}` : `V${f(y + (b > s / 2 ? 0 : s))}`}${q() < 0.6 ? `L${f(x + p())} ${f(y + p())}` : ""}`;
  }
  return `<path d="${d}M${f(x + s / 2)} ${f(y + s / 2)}h.1"/>`;
};

/** `n` letters of it in a line. */
const writing = (x, y, s, n, seed, gap = 1.5) => rep(n, (i) => glyph(x + i * s * gap, y, s, seed + i));

/** A screw, its slot turned `a` degrees. */
const screw = (x, y, r = 5, a = 30) => `<g transform="translate(${x} ${y}) rotate(${a})">
<circle r="${r + 1.6}" fill="#000" opacity=".45"/>
<circle r="${r}" fill="#8d7a58"/>
<path d="M${-r} 0a${r} ${r} 0 0 1 ${2 * r} 0z" fill="#d8c69c"/>
<path d="M${-r * 0.75} 0h${r * 1.5}" stroke="#2a1a0c" stroke-width="${f(r * 0.38)}"/>
</g>`;

/** A light that is on; `cls` makes it blink. */
const led = (x, y, c, r = 5, cls = "") => `<circle cx="${x}" cy="${y}" r="${r + 2.4}" fill="#120a05"/>
<circle cx="${x}" cy="${y}" r="${r}" fill="${c}" opacity=".35"/>
<g${cls ? ` class="${cls}"` : ""}>
<circle cx="${x}" cy="${y}" r="${r * 3.2}" fill="${c}" opacity=".16"/>
<circle cx="${x}" cy="${y}" r="${r}" fill="${c}"/>
<circle cx="${f(x - r * 0.3)}" cy="${f(y - r * 0.3)}" r="${f(r * 0.4)}" fill="#fff" opacity=".85"/>
</g>`;

/** The outline of a picture tube, `b` rounder than a rectangle. */
const tube = (x, y, w, h, b = 7, r = 16) => `M${x + r} ${y}Q${x + w / 2} ${y - b} ${x + w - r} ${y}Q${x + w} ${y} ${x + w} ${y + r}Q${x + w + b} ${y + h / 2} ${x + w} ${y + h - r}Q${x + w} ${y + h} ${x + w - r} ${y + h}Q${x + w / 2} ${y + h + b} ${x + r} ${y + h}Q${x} ${y + h} ${x} ${y + h - r}Q${x - b} ${y + h / 2} ${x} ${y + r}Q${x} ${y} ${x + r} ${y}Z`;

/** A picture tube: recess, glass, phosphor picture, scan lines, reflection. */
const crt = (id, x, y, w, h, body, [lo, mid]) => `<path d="${tube(x - 13, y - 13, w + 26, h + 26, 6, 20)}" fill="#0c0704"/>
<path d="${tube(x - 13, y - 13, w + 26, h + 26, 6, 20)}" fill="none" stroke="#fff0cc" stroke-width="2" opacity=".28"/>
<path d="${tube(x - 7, y - 7, w + 14, h + 14, 7, 18)}" fill="#24170d"/>
<clipPath id="${id}">
<path d="${tube(x, y, w, h)}"/>
</clipPath>
<g clip-path="url(#${id})">
<rect x="${x - 10}" y="${y - 10}" width="${w + 20}" height="${h + 20}" fill="${lo}"/>
<ellipse cx="${x + w / 2}" cy="${y + h / 2}" rx="${w * 0.62}" ry="${h * 0.62}" fill="url(#${id}g)"/>
<g filter="url(#gl)">${body}</g>
<path d="${rep(Math.ceil(h / 4) + 4, (i) => `M${x - 10} ${y - 8 + i * 4}h${w + 20}`)}" stroke="#000" stroke-width="1.500" opacity=".3"/>
<path d="M${x - 8} ${y - 8}H${x + w * 0.62}Q${x + w * 0.25} ${y + h * 0.18} ${x + w * 0.1} ${y + h * 0.75}L${x - 8} ${y + h}Z" fill="#fff" opacity=".07"/>
<path d="M${x + 12} ${y + h * 0.34}Q${x + 11} ${y + 12} ${x + w * 0.3} ${y + 9}" stroke="#fff" stroke-width="4" stroke-linecap="round" fill="none" opacity=".42"/>
<path d="${tube(x, y, w, h)}" fill="none" stroke="#000" stroke-width="12" opacity=".34"/>
</g>|${rg(id + "g", [[0, mid, 0.95], [1, mid, 0]])}`.split("|");

// The view and the cabin: 1920 × 480

const random = rng(41);
// The planet, a giant of gas: bands made of the same slow wave, streaks that follow it, and one great storm.

/** How much lower than at its middle a band is at `x`: it goes round the ball. */
const bow = (x) => 40 * (1 - Math.sqrt(Math.max(0.02, 1 - (x / 330) ** 2)));
const wave = (y, i) => (x) => y + bow(x) + Math.sin(x / 71 + i * 1.7) * 3.2 + Math.sin(x / 29 + i * 2.9) * 1.7 + Math.sin(x / 13 + i * 5.1) * 0.8;
const band = (y0, y1, i, c) => {
  const a = wave(y0, i), b = wave(y1, i + 1);
  let d = "M-390 " + f(a(-390));
  for (let x = -375; x <= 390; x += 15) d += `L${x} ${f(a(x))}`;
  for (let x = 390; x >= -390; x -= 15) d += `L${x} ${f(b(x))}`;
  return `<path d="${d}Z" fill="${c}"/>`;
};
const streak = (y, i, c, w, o) => {
  const a = wave(y, i), x0 = -370 + random() * 560, n = 7 + Math.floor(random() * 14);
  let d = `M${f(x0)} ${f(a(x0))}`;
  for (let k = 1; k < n; k++) d += `L${f(x0 + k * 14)} ${f(a(x0 + k * 14))}`;
  return `<path d="${d}" stroke="${c}" stroke-width="${w}" opacity="${o}"/>`;
};
const tones = ["#8a4a26", "#b9713d", "#dba869", "#ecd0a0", "#c98148", "#9c4b22", "#e2b67c", "#f3deb4", "#d08a50", "#a04a1f", "#7a3517", "#c4743c", "#e6bd86", "#f0d6a6", "#c67b41", "#8f4420", "#b4683a", "#e0b077", "#a9562b", "#70331a"];
const ys = [-304, -286, -270, -252, -240, -222, -206, -186, -170, -158, -138, -124, -108, -88, -72, -58, -40, -24, -6, 14, 60];
const jet = (m) => tones.map((c, i) => (i % 2 === m ? band(ys[i] - 3, ys[i + 1] + 3, i, c) : "")).join("") + `<g fill="none" stroke-linecap="round">${rep(150, () => { const y = -290 + random() * 300, i = ys.findIndex((v) => v > y) - 1; return i >= 0 && i % 2 === m ? streak(y, i, random() < 0.5 ? "#fff0cf" : "#5a2510", f(0.6 + random() * random() * 3.4), f(0.18 + random() * 0.34)) : ""; })}</g>`;
const eye = (x, y, s) => `<g transform="translate(${x} ${y}) scale(${s})">
<ellipse rx="62" ry="24" fill="#f3deb4"/>
<ellipse rx="54" ry="19" fill="#c9672f"/>
<ellipse cx="2" cy="1" rx="42" ry="14" fill="#9c3f18"/>
<ellipse cx="3" cy="1" rx="28" ry="8.500" fill="#d9783c"/>
<ellipse cx="5" cy="1" rx="13" ry="4" fill="#f0b071"/>
<g fill="none" stroke="#ffe6bd" stroke-width="1.600" opacity=".6">
<path d="M-50 -4Q-20 -22 30 -13M-40 10Q0 20 44 8M-26 -4Q0 -11 26 -5"/>
</g>
<path d="M-60 6Q-104 16 -150 6M58 -8Q96 -20 140 -10" stroke="#f3deb4" stroke-width="5" fill="none" opacity=".65" stroke-linecap="round"/>
</g>`;
const stars = rep(90, () => `<circle cx="${f(450 + random() * 900)}" cy="${f(random() * 150)}" r="${f(0.4 + random() * random() * 1.5)}" opacity="${f(0.3 + random() * 0.7)}"/>`);

/** The hills far away. */
const ridge = (y, a, s, step = 14) => {
  const q = rng(s);
  let d = `M440 236V${y}`, h = 0;
  for (let x = 440; x <= 1360; x += step) {
    h = h * 0.72 + (q() - 0.5) * a;
    d += `L${f(x + q() * 5)} ${f(y + h)}`;
  }
  return d + "V236Z";
};

/** A mast of crossed bars. */
const lattice = (x, y0, y1, w0, w1) => {
  const n = 9;
  let d = `M${x - w0} ${y0}L${x - w1} ${y1}M${x + w0} ${y0}L${x + w1} ${y1}`;
  for (let i = 0; i < n; i++) {
    const a = i / n, b = (i + 1) / n, ya = y0 + (y1 - y0) * a, yb = y0 + (y1 - y0) * b, wa = w0 + (w1 - w0) * a, wb = w0 + (w1 - w0) * b, k = i % 2 ? 1 : -1;
    d += `M${f(x - wa)} ${f(ya)}H${f(x + wa)}M${f(x + k * wa)} ${f(ya)}L${f(x - k * wb)} ${f(yb)}`;
  }
  return d;
};

/** The works outside: masts, tanks, pipes and a freighter on its pad. */
const works = `<g fill="url(#wk)">
<path d="${lattice(706, 74, 196, 1.5, 11)}" stroke="#2c150b" stroke-width="1.700" fill="none"/>
<path d="M698 98h16M701 86h10" stroke="#2c150b" stroke-width="3"/>
<path d="M726 196v-26h9v-9h16v9h20v-14h12v40z"/>
<path d="M760 156v-20M768 156v-13" stroke="#3a1d10" stroke-width="3"/>
<path d="M1010 198v-30h14v-20h7v20h12v30z"/>
<circle cx="1063" cy="176" r="17"/>
<circle cx="1099" cy="178" r="15"/>
<path d="M1052 188l-4 12M1074 188l4 12M1090 189l-3 11M1108 189l3 11M1046 176h70" stroke="#3a1d10" stroke-width="2.500"/>
<path d="M1160 198v-40q16-14 32 0v40zM1200 198v-28h40v28z"/>
<path d="M1216 170v-42M1210 140h12" stroke="#3a1d10" stroke-width="3"/>
<path d="M1246 152q-8 22 16 24q-14-6-16-24zM1252 166l8-10M1256 172v26" stroke="#3a1d10" stroke-width="2.500"/>
<path d="M560 200v-22h34v22zM600 200v-34l8-6h12l6 6v34z"/>
<path d="M613 160v-26" stroke="#3a1d10" stroke-width="2"/>
</g>
<g fill="#d27a40" opacity=".8">
<path d="M744 164h7v32h-7zM774 157h9v39h-9zM584 180h10v20h-10zM616 163h10v37h-10z"/>
<path d="M1010 168h7v30h-7zM1024 148h3v20h-3zM1160 158q4-4 8-6v46h-8zM1200 170h9v28h-9z"/>
</g>
<g fill="#0f0603" opacity=".55">
<path d="M726 170h9v26h-9zM751 176h12v20h-12zM560 178h12v22h-12zM600 166h7v34h-7zM1030 170h13v28h-13zM1180 154q6 0 12 5v39h-12zM1224 170h16v28h-16z"/>
</g>
<circle cx="1063" cy="176" r="17" fill="url(#sp)"/>
<circle cx="1099" cy="178" r="15" fill="url(#sp)"/>
<path d="M1047 172q16 6 32 0M1085 174q14 6 28 0M1063 159v34M1099 163v30" stroke="#1c0c05" stroke-width=".9" fill="none" opacity=".7"/>
<path d="M1010 176h33M1010 187h33M726 183h37M560 189h34M1160 176h32M1200 184h40" stroke="#1c0c05" stroke-width=".8" opacity=".7"/>
<g fill="none" stroke="#ffb66e" stroke-width="1.300" opacity=".75">
<path d="M1046 176a17 17 0 0 1 14-17M1084 177a15 15 0 0 1 12-14M1160 158q8-8 17-7M735 161h16M600 166l8-6h11M560 178h33M1200 170h40"/>
</g>
<g fill="#ffd98f">
<path d="M1129 0h0"/>
<path d="M740 172h3v4h-3zM748 172h3v4h-3zM764 172h3v4h-3zM774 178h3v4h-3zM1016 176h3v4h-3zM1024 184h3v4h-3zM1168 170h4v5h-4zM1178 170h4v5h-4zM1206 180h4v5h-4zM1216 180h4v5h-4zM1230 180h4v5h-4zM606 176h3v5h-3zM614 176h3v5h-3zM568 186h3v4h-3zM580 186h3v4h-3z"/>
</g>`;
const ship = `<ellipse cx="888" cy="199" rx="128" ry="7" fill="#120703" opacity=".75"/>
<path d="M852 172L818 202H884L866 172Z" fill="url(#rp)"/>
<g transform="translate(884 190)">
<g filter="url(#mt)">
<path d="M-76 8l10-26h11l-5 26zM-82 8h26v3h-26zM60 8l-7-26h11l12 26zM56 8h26v3h-26zM-14 8l-3-20h9l2 20zM-20 8h18v3h-18z" fill="#4a2a18"/>
</g>
<g filter="url(#hl)">
<path d="M-116-36h22v22h-22l-8-6v-10z" fill="#5a3722"/>
<path d="M-98-28l14-17h30l6-9h52l9-14h34l14 14 26 11 12 13-5 13-32 7H-83l-15-7z" fill="url(#hull)"/>
<path d="M-50-62h30v9h-34zM-12-60h16v7h-16z" fill="#7a4c2e"/>
</g>
<path d="M-98-20L-83-11H62L94-18 99-30 90-26-60-22Z" fill="#0c0502" opacity=".6"/>
<path d="M-82-45h28l6-9h52l9-14h34l14 14 26 11M-50-62h28M-114-36h16" fill="none" stroke="#ffd9a0" stroke-width="1.500"/>
<g stroke="#160a05" stroke-width=".9" fill="none" opacity=".85">
<path d="M-54-45v33M-26-54v42M6-54v43M34-67v55M60-54v42M-96-28H98M-54-38H34M-78-38h18M42-38h40M78-44v26"/>
</g>
<g fill="#160a05" opacity=".8">
<path d="M-74-34h3v2h-3zM-66-34h3v2h-3zM-48-18h16v2h-16zM-48-15h16v2h-16zM44-22h12v2h-12zM44-19h12v2h-12z"/>
</g>
<path d="M35-61h12l11 10h-23z" fill="#8fe8b0"/>
<path d="M37-59h5l-4 6h-3z" fill="#f0fff4"/>
<path d="M47-61v10" stroke="#1a0c06" stroke-width="1.500"/>
<path d="M-48-37h18v7h-18z" fill="#d4602a"/>
<path d="M-48-37h18" stroke="#ffb27a" stroke-width="1"/>
<path d="M-22-37h24v7h-24z" fill="#d9c7a0"/>
<path d="M-19-35h5v3h-5zM-11-35h3v3h-3zM-5-35h5v3h-5z" fill="#3a1d10"/>
<path d="M62-36l6 0-7 8h-6zM72-36h6l-7 8h-6z" fill="#e0a030"/>
<path d="M-32-24h14v13h-14z" fill="#ffdf9c"/>
<path d="M-32-24h14" stroke="#fff6de" stroke-width="1.500"/>
<path d="M-26-19q2-3 4 0v8h-4z" fill="#2a1208"/>
<g fill="#ffdf9c">
<path d="M12-34h4v3h-4zM19-34h4v3h-4zM12-24h4v3h-4z"/>
</g>
<path d="M-122-30v10" stroke="#ff8a3c" stroke-width="3"/>
<ellipse cx="-124" cy="-25" rx="9" ry="13" fill="url(#du)"/>
<path d="M-16-61v-15M-10-61v-30M-14-84h9M20-68l-5-10" stroke="#1c0e07" stroke-width="1.700"/>
<circle cx="97" cy="-30" r="1.800" fill="#fff2cc"/>
<circle cx="97" cy="-30" r="8" fill="url(#fl)" opacity=".7"/>
</g>
<g fill="#160905">
<path d="M786 197v-10h12v10zM800 197v-7h9v7zM789 187v-7h8v7z"/>
<path d="M1000 199v-9q0-3 3-3t3 3v9zM1001 185a2.200 2.200 0 1 0 4.400 0a2.200 2.200 0 1 0-4.400 0z"/>
</g>
<path d="M786 187h12M789 180h8M1000 190q0-3 3-3" stroke="#ff9b4f" stroke-width="1" fill="none"/>`;

/** A cloud of dust, and its grains. */
const dust = (y, w, h, o) => `<ellipse cx="0" cy="${y}" rx="${w}" ry="${h}" fill="url(#du)" opacity="${o}"/>`;
const motes = rep(46, () => `<path d="M${f(440 + random() * 480)} ${f(110 + random() * 110)}h${f(3 + random() * 11)}" opacity="${f(0.25 + random() * 0.6)}"/>`);

/** The three panes, and the frame that holds them. */
const panes = ["M486 16H632Q646 16 644 30L630 190Q628 204 614 204H486Q470 204 470 188V32Q470 16 486 16Z", "M686 16H1106Q1120 16 1121 30L1134 188Q1135 204 1119 204H674Q658 204 659 188L671 30Q672 16 686 16Z", "M1162 16H1308Q1324 16 1324 32V188Q1324 204 1308 204H1178Q1164 204 1163 190L1149 30Q1148 16 1162 16Z"].join("");

/** A reel of tape of radius `R`; `cls` makes it turn. */
const reel = (x, y, R, cls) => `<circle cx="${x + 5}" cy="${y + 8}" r="${R + 3}" fill="#000" opacity=".5"/>
<circle cx="${x}" cy="${y}" r="${R - 8}" fill="#2b1709"/>
<g fill="none" stroke="#5e3a1e">${rep(6, (i) => `<circle cx="${x}" cy="${y}" r="${f(R * 0.42 + i * R * 0.075)}" stroke-width="${i % 2 ? 1 : 2}" opacity=".7"/>`)}</g>
<g${cls ? ` class="${cls}" style="transform-origin:${x}px ${y}px"` : ""}>
<path fill-rule="evenodd" d="M${x - R} ${y}a${R} ${R} 0 1 0 ${2 * R} 0a${R} ${R} 0 1 0 ${-2 * R} 0z${rep(3, (i) => { const t = (a, q) => { const A = ((a + i * 120) * Math.PI) / 180; return f(x + Math.cos(A) * q * R) + " " + f(y + Math.sin(A) * q * R); }; return `M${t(-42, 0.86)}A${f(R * 0.86)} ${f(R * 0.86)} 0 0 1 ${t(42, 0.86)}L${t(26, 0.4)}A${f(R * 0.4)} ${f(R * 0.4)} 0 0 0 ${t(-26, 0.4)}Z`; })}" fill="url(#rl)" opacity=".94"/>
<circle cx="${x}" cy="${y}" r="${f(R * 0.27)}" fill="#d4602a"/>
<circle cx="${x}" cy="${y}" r="${f(R * 0.2)}" fill="#f0e2c2"/>${rep(3, (i) => `<rect x="${f(x - R * 0.035)}" y="${f(y - R * 0.19)}" width="${f(R * 0.07)}" height="${f(R * 0.11)}" fill="#1c0f07" transform="rotate(${i * 120} ${x} ${y})"/>`)}<path d="M${f(x + R * 0.6)} ${f(y - R * 0.13)}h${f(R * 0.26)}v${f(R * 0.14)}h${f(-R * 0.26)}z" fill="#f0e2c2" transform="rotate(60 ${x} ${y})"/>
</g>
<path d="M${f(x - R * 0.93)} ${f(y - R * 0.25)}A${R} ${R} 0 0 1 ${f(x - R * 0.1)} ${f(y - R * 0.97)}" stroke="#fff6de" stroke-width="2.400" fill="none" opacity=".75"/>`;
const RIM = "#ff9b4f";

/** The things on the sill have a face towards the planet, a dark one, and a shadow that runs away from it. */
const spines = (() => {
  const q = rng(9);
  return rep(34, () => {
    const x = 508 + q() * 32, y = 134 + q() * 46;
    return `M${f(x)} ${f(y)}l${f(-2 + q() * 4)} ${f(-2 - q() * 1.5)}`;
  });
})();
const sill = `<g fill="#050201" opacity=".55">
<path d="M503 213H545L520 224H466ZM1196 213H1330L1392 224H1226Z"/>
</g>
<path d="M513 182q-5-40 10-46q15 4 11 46z" fill="url(#ca)"/>
<path d="M514 166q-17 1-16-19q1-7 7-6q5 1 4 8q0 6 6 6zM532 160q14 0 13-17q-1-7-7-6q-5 1-4 8q0 5-4 5z" fill="url(#ca)"/>
<path d="M518 182q-4-26 2-44M524 182q0-28-1-45M530 182q3-26-2-43M501 160q-2-8 2-17M541 156q3-8-1-17" stroke="#120a05" stroke-width="1.300" fill="none" opacity=".75"/>
<path d="M534 180q4-30-6-42M545 145q0-7-5-8M509 155q-1-9-3-12" stroke="#ffb875" stroke-width="1.800" fill="none" stroke-linecap="round"/>
<path d="${spines}" stroke="#f6d9ab" stroke-width=".7" opacity=".8"/>
<path d="M521 135q3-5 6 0q-3 3-6 0z" fill="#ff8a5c"/>
<ellipse cx="523" cy="181" rx="18" ry="4" fill="#2a160b"/>
<path d="M509 180q6-3 12-1t14 0" stroke="#8a5a34" stroke-width="1.500" fill="none"/>
<path d="M503 180h40l-5 34h-30z" fill="url(#po)"/>
<path d="M501 178h44v8h-44z" fill="url(#po)"/>
<path d="M501 178h44M543 187l-4 26" stroke="#ffc08a" stroke-width="1.500"/>
<path d="M503 187h40" stroke="#1c0a04" stroke-width="2" opacity=".6"/>
<path d="M509 192l3 20M516 200q6 4 3 13" stroke="#f0d0a6" stroke-width="1" opacity=".35" fill="none"/>
<path d="M530 178l3 5 4-1 2-4z" fill="#3a1608"/>
<path d="M1198 199h64v15h-64z" fill="#5c3a22"/>
<path d="M1204 186h60v13h-60z" fill="#7e2f16"/>
<path d="M1195 173h62v13h-62z" fill="#3f4a38"/>
<path d="M1234 199h28v15h-28zM1236 186h28v13h-28zM1228 173h29v13h-29z" fill="#080403" opacity=".5"/>
<path d="M1198 199h7v15h-7zM1204 186h7v13h-7zM1195 173h7v13h-7z" fill="#ffa35c"/>
<path d="M1198 199.700h64M1204 186.700h60M1195 173.700h62" stroke="#ffcf9a" stroke-width="1.300"/>
<path d="M1212 203v8M1250 203v8M1216 189v7M1254 189v7M1207 176v7M1246 176v7" stroke="#d9b06e" stroke-width="1.600"/>
<path d="M1220 206h22M1222 192h14M1214 179h20" stroke="#e9d3a4" stroke-width="2.400" opacity=".75"/>
<path d="M1238 173l3 5 5-2 2-3zM1208 214l4-4 5 4z" fill="#c9a878"/>
<path d="M1226 199v-3l3 1 2 6-2 3z" fill="#d8b98a"/>
<path d="M1221 214v7l2-2 2 2v-7z" fill="#d4602a"/>
<path d="M1308 181q17-2 17 11t-17 12" fill="none" stroke="#2a160c" stroke-width="6"/>
<path d="M1309 180q15-1 15 11" fill="none" stroke="#a86a3c" stroke-width="1.300"/>
<path d="M1275 173h36v36q0 5-5 5h-26q-5 0-5-5z" fill="url(#mu)"/>
<ellipse cx="1293" cy="173" rx="18" ry="4.500" fill="#d9b685"/>
<ellipse cx="1293" cy="173.600" rx="15" ry="3.200" fill="#1a0a04"/>
<path d="M1280 174q12 3 25 0" stroke="#a85a2a" stroke-width="1.200" fill="none"/>
<path d="M1277 176v34" stroke="#ffd2a0" stroke-width="2.200"/>
<path d="M1284 188h16v3h-16zM1284 194h10v2h-10z" fill="#c8512a"/>
<path d="M1296 177q1 9-1 13q-1 5 1 7" stroke="#3a1a0a" stroke-width="1.600" fill="none" opacity=".75"/>
<path d="M1307 172l3 4 1-4z" fill="#1c0d06"/>
<g class="st" fill="none" stroke="#ffd9ae" stroke-width="2.500" stroke-linecap="round" opacity=".35">
<path d="M1288 166q-6-9 1-17t0-17M1299 165q6-8 0-15t1-14"/>
</g>`;

/** The cassette that hangs in the window. */
const charm = `<g class="sw" style="transform-origin:1090px 0px">
<path d="M1090 0V60" stroke="#150b06" stroke-width="2.200"/>
<path d="M1091 4V60" stroke="${RIM}" stroke-width=".8" opacity=".8"/>
<g transform="rotate(5 1090 60)">
<rect x="1067" y="60" width="46" height="30" rx="3" fill="#3a2414"/>
<path d="M1067 63v24q0 3 3 3" stroke="${RIM}" stroke-width="1.700" fill="none"/>
<path d="M1072 64h36v13h-36z" fill="#a8481f"/>
<path d="M1072 67h36" stroke="#f0d6a6" stroke-width="2"/>
<circle cx="1081" cy="80" r="3.600" fill="#e9b06f"/>
<circle cx="1099" cy="80" r="3.600" fill="#e9b06f"/>
</g>
</g>`;

/** The tape machine at the left, with its two large reels. */
const cabinet = `<g filter="url(#pl)">
<path d="M-20-20H452V240H-20Z" fill="url(#bo)"/>
</g>
<path d="M18 12H434V228H18Z" fill="#0d0703"/>
<g filter="url(#mt)">
<path d="M22 16H430V224H22Z" fill="url(#br)"/>
</g>${reel(128, 104, 76, "re")}${reel(328, 104, 76, "re")}
<path d="M58 134L172 200H284L398 134" stroke="#8a5a34" stroke-width="3" fill="none"/>
<g filter="url(#pl)">
<path d="M178 178h100v36H178z" fill="url(#bo)"/>
</g>
<path d="M190 186h34v18h-34z" fill="#190e07"/>
<g stroke="#5a3417" stroke-width="2" fill="none">${writing(234, 188, 7, 3, 4)}</g>${led(196, 40, "#7dffa0", 4, "p1")}${led(228, 40, "#ffb347", 4, "p2")}${led(260, 40, "#ff6a3a", 4)}`;

/** The rack under the window, which the keys of the page cover. */
const rack = `<path d="M0 236H1920V480H0Z" fill="url(#rk)"/>${rep(9, (i) => `<path d="M${438 + i * 222.5} 240v240h26v-240z" fill="#4a301c" opacity=".75"/><path d="M${438 + i * 222.5} 240v240" stroke="#8d6a42" stroke-width="1.500" opacity=".6"/>${rep(7, (j) => `<circle cx="${451 + i * 222.5}" cy="${262 + j * 33}" r="3.600" fill="#0b0603"/>`)}`)}<path d="M0 240H1920V250H0Z" fill="#6b4a2c"/>
<path d="M0 250H1920V262H0Z" fill="#050201" opacity=".6"/>
<path d="M0 240.700H1920" stroke="url(#sl)" stroke-width="2.400"/>
<path d="M0 240H1920V300H0Z" fill="url(#sr)"/>${rep(26, (i) => `<circle cx="${486 + i * 34}" cy="274" r="6.500" fill="#0a0502"/><circle cx="${486 + i * 34}" cy="274" r="5" fill="none" stroke="${i % 5 === 2 ? "#e07a3c" : "#8d744b"}" stroke-width="2"/>`)}${[[520, 656, "#b34c1e"], [792, 860, "#3f7a55"], [826, 1064, "#c9a466"], [1132, 1200, "#b34c1e"]].map(([a, b, c]) => `<path d="M${a} 274C${a + 8} ${f(290 + (b - a) * 0.1)} ${b - 8} ${f(290 + (b - a) * 0.1)} ${b} 274" stroke="#080402" stroke-width="7" fill="none"/><path d="M${a} 273C${a + 8} ${f(289 + (b - a) * 0.1)} ${b - 8} ${f(289 + (b - a) * 0.1)} ${b} 273" stroke="${c}" stroke-width="4" fill="none"/><circle cx="${a}" cy="274" r="5" fill="${c}"/><circle cx="${b}" cy="274" r="5" fill="${c}"/>`).join("")}<path d="M0 350H1920" stroke="#0a0502" stroke-width="8"/>`;

/** The planet is the lamp: the wall away from it and the top fall into a cold shade, the sill and the posts next to the glass catch the orange. */
const spill = `<path d="M0-16H452V240H0Z" fill="url(#cl)"/>
<path d="M1352-20H1920V480H1352Z" fill="url(#cw)"/>
<path d="M440-16H1354V96H440Z" fill="url(#ct)" clip-path="url(#fc)"/>
<g style="mix-blend-mode:screen">
<path d="M440 190H1354V244H440Z" fill="url(#so)" clip-path="url(#fc)"/>
<path d="M632 16H692L678 204H614ZM1100 16H1166L1180 204H1118Z" fill="url(#mo)" clip-path="url(#fc)"/>
</g>
<path d="M646 34L632 196M1146 34L1161 196" stroke="#ffb066" stroke-width="2.400" opacity=".85" fill="none"/>
<path d="M470 205.500H620M670 205.500H1124M1172 205.500H1318" stroke="#ffcf96" stroke-width="2.600" opacity=".9"/>`;

/** The wall at the right, with its postcard and its pipe. */
const wall = `<g filter="url(#pl)">
<path d="M1352-20H1940V240H1352Z" fill="url(#bd)"/>
<path d="M1470 60H1940V500H1470Z" fill="url(#wl)"/>
</g>
<path d="M1470 60H1920M1700-10V480M1790-10V480" stroke="#1a0f07" stroke-width="3" opacity=".8"/>
<path d="M1702-10V480M1792 60V480" stroke="#f6e6c0" stroke-width="1.200" opacity=".5"/>
<path d="M1388 214h150M1388 226h150M1388 238h150M1388 250h150M1388 262h150" stroke="#0e0704" stroke-width="6" stroke-linecap="round"/>
<path d="M1386 218h152M1386 230h152M1386 242h152M1386 254h152M1386 266h152" stroke="#d9bd8a" stroke-width="1.200" opacity=".45"/>
<g transform="rotate(-4 1610 238)">
<path d="M1574 196h72v84h-72z" fill="#0a0502" opacity=".5" transform="translate(-5 6)"/>
<path d="M1574 196h72v84h-72z" fill="#d8c69c"/>
<path d="M1580 202h60v56h-60z" fill="#23303a"/>
<circle cx="1622" cy="246" r="26" fill="#b0643a" clip-path="url(#po1)"/>
<path d="M1580 246q20-12 34-4t26-2v18h-60z" fill="#1a1410"/>
<path d="M1596 246v-12M1602 246v-9" stroke="#1a1410" stroke-width="4"/>
<path d="M1588 268h34" stroke="#6a4a2a" stroke-width="2"/>
<path d="M1594 190h30v12h-30z" fill="#e9d9a8" opacity=".8"/>
</g>
<path d="M1668 60v420" stroke="#1a0f07" stroke-width="15"/>
<path d="M1668 60v420" stroke="#8e4a24" stroke-width="10"/>
<path d="M1665 60v420" stroke="#f0a060" stroke-width="2" opacity=".7"/>
<path d="M1658 206h20v9h-20zM1658 272h20v9h-20z" fill="#59452a"/>
${[[1716, 78], [1776, 78], [1806, 78], [1806, 462], [1716, 462], [1776, 462]].map(([x, y], i) => screw(x, y, 5, i * 40)).join("")}
`;

/** The picture behind the panel. */
const cabin = svg(1920, 480, `<rect width="1920" height="480" fill="#1a0f08"/>
<clipPath id="win">
<path d="M455 6H1338V214H455Z"/>
</clipPath>
<g clip-path="url(#win)">
<rect x="440" width="920" height="240" fill="url(#sky)"/>
<g fill="#ffe9c8">${stars}</g>
<circle cx="560" cy="66" r="21" fill="#2a1a12"/>
<path d="M548 49a21 21 0 1 0 28 31a23 23 0 0 1-28-31z" fill="#d8b98a"/>
<circle cx="551" cy="66" r="2.600" fill="#a88557"/>
<circle cx="556" cy="77" r="1.800" fill="#a88557"/>
<circle cx="948" cy="322" r="352" fill="url(#air)"/>
<clipPath id="ball">
<circle cx="948" cy="322" r="298"/>
</clipPath>
<g clip-path="url(#ball)">
<g transform="translate(948 322) rotate(-13)">
<rect x="-400" y="-320" width="800" height="400" fill="#b9713d"/>
<g id="flow">
<g class="f1">
<g id="j0">${jet(0)}</g>
</g>
<g class="f2">
<g id="j1">${jet(1)}${eye(118, -152, 0.8)}${eye(-150, -178, 0.34)}${eye(-186, -172, 0.22)}</g>
</g>
</g>
<g class="g1">
<use href="#j0"/>
</g>
<g class="g2">
<use href="#j1"/>
</g>
</g>
<circle cx="948" cy="322" r="299" fill="url(#ball2)"/>
<g class="li">
<g transform="rotate(-13 975 84)"><ellipse cx="975" cy="84" rx="78" ry="30" fill="url(#fl)"/><ellipse cx="975" cy="84" rx="43" ry="16" fill="url(#fl)"/></g>
</g>
<g class="lj">
<g transform="rotate(-13 800 112)"><ellipse cx="800" cy="112" rx="64" ry="25" fill="url(#fl)"/><ellipse cx="800" cy="112" rx="35" ry="14" fill="url(#fl)"/></g>
</g>
</g>
<path d="M664 230A298 298 0 0 1 1040 38" fill="none" stroke="#ffeccb" stroke-width="2.600" opacity=".85"/>
<path d="${ridge(182, 22, 7, 17)}" fill="#8a4a2a"/>
<path d="${ridge(190, 14, 19, 12)}" fill="#673219"/>
<rect x="440" y="120" width="920" height="90" fill="url(#hz)"/>
<g class="d1">${dust(178, 430, 26, 0.75)}</g>${works}${ship}${led(706, 71, "#ff5a34", 2.2, "be")}${led(1216, 126, "#ff5a34", 2, "be")}
<path d="M440 236V200Q560 188 700 197T960 196T1200 199T1360 192V236Z" fill="url(#gr)"/>
<path d="M440 200Q560 188 700 197T960 196T1200 199T1360 192" stroke="#ffb06a" stroke-width="1.500" fill="none" opacity=".6"/>
<g fill="#1c0d06">
<path d="M596 206q8-10 20-6l12 8zM986 206l8-7 14 2 8 6zM1130 207q10-9 22-3l6 4z"/>
</g>
<g class="d2">${dust(196, 300, 20, 0.8)}</g>
<g class="mo" stroke="#ffd3a0" stroke-width="1.300" stroke-linecap="round">${motes}<g transform="translate(480 0)">${motes}</g>
<g transform="translate(-480 0)">${motes}</g>
</g>
<g fill="#fff">
<path d="M700 0h70L640 214h-70zM786 0h20L676 214h-20zM1240 0h54L1190 214h-54z" opacity=".05"/>
</g>
</g>
<path d="${panes}" fill="none" stroke="#0b0603" stroke-width="13"/>
<path d="${panes}" fill="none" stroke="${RIM}" stroke-width="1.600" opacity=".55" transform="translate(0 -3.500)" stroke-dasharray="180 90"/>
${cabinet}${wall}
<g filter="url(#pl)">
<path fill-rule="evenodd" d="M440-16H1354V244H440Z${panes}" fill="url(#fr)"/>
</g>
<path d="M440 214H1354V244H440Z" fill="#1a0f07" opacity=".5"/>
<path d="M440 214H1354" stroke="#ffd9a4" stroke-width="1.600" opacity=".6"/>
<path d="M438-10V244M1352-10V244" stroke="#0d0603" stroke-width="7" opacity=".85"/>
<path d="M443 0V236M1357 0V236" stroke="#fff0cc" stroke-width="1.200" opacity=".5"/>${[[461, 110], [651, 60], [647, 160], [1137, 60], [1147, 160], [1333, 110]].map(([x, y], i) => screw(x, y, 3.6, i * 50)).join("")}
${spill}${sill}${charm}
<g>${rep(9, (i) => `<rect x="${668 + i * 24}" y="220" width="17" height="12" rx="2" fill="${["#e8d8b4", "#d4602a", "#e8d8b4", "#6b4428"][i % 4]}"/><path d="M${669 + i * 24} 221h15" stroke="#fff" stroke-width="1" opacity=".5"/>`)}</g>${led(912, 226, "#7dffa0", 3.2, "p1")}${led(934, 226, "#7dffa0", 3.2)}${led(956, 226, "#ffb347", 3.2, "p2")}${led(978, 226, "#ff6a3a", 3.2, "p3")}
<path d="M1004 219h96v13h-96z" fill="#140b06"/>
<g stroke="#ffb347" stroke-width="1.600" fill="none">${writing(1010, 222, 7, 8, 60)}</g>
<path d="M1116 219h60v13h-60z" fill="#d99a2c"/>
<path d="M1122 219l-6 7v6h1l12-13zM1142 219l-13 13h7l13-13zM1162 219l-13 13h7l13-13zM1176 225l-7 7h7z" fill="#1a0f07"/>
<path d="M-10-6H1930V8Q900 14-10 8Z" fill="#120904"/>
<path d="M760 4Q800 34 850 12T930 6" stroke="#120904" stroke-width="5" fill="none"/>
<path d="M762 6Q800 36 850 14" stroke="${RIM}" stroke-width="1" fill="none" opacity=".6"/>
${rack}<rect width="1920" height="480" fill="url(#vg)"/>`,
  PL + MT + BONE + `<clipPath id="fc"><path clip-rule="evenodd" d="M440-16H1354V244H440Z${panes}"/></clipPath><clipPath id="po1"><path d="M1580 202h60v56h-60z"/></clipPath>` + lg("cl", [[0, "#0c1a1c", 0.7], [0.6, "#0c1a1c", 0.35], [1, "#0c1a1c", 0.05]], "h") +
  lg("cw", [[0, "#0b1a1c", 0.3], [0.3, "#0b1a1c", 0.55], [1, "#081416", 0.78]], "h") +
  lg("ct", [[0, "#0b1a1c", 0.75], [1, "#0b1a1c", 0]]) +
  rg("so", [[0, "#ff8a3c", 0.8], [0.6, "#e0682a", 0.35], [1, "#e0682a", 0]], 'gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate(930 206) scale(500 60)"') +
  lg("mo", [[0, "#ff8a3c", 0], [0.5, "#ff8a3c", 0.4], [1, "#ff8a3c", 0]], "h") +
  lg("sl", [[0.1, "#ffb066", 0], [0.48, "#ffcf96"], [0.85, "#ffb066", 0]], "h").replace('id="sl"', 'id="sl" gradientUnits="userSpaceOnUse"').replace('x2="1"', 'x2="1920"') +
  rg("sr", [[0, "#ff8a3c", 0.4], [1, "#ff8a3c", 0]], 'gradientUnits="userSpaceOnUse" cx="0" cy="0" r="1" gradientTransform="translate(930 240) scale(560 60)"') +
  lg("ca", [[0, "#0e1a10"], [0.5, "#33452a"], [0.85, "#8a7a3c"], [1, "#f0a45c"]], "h") +
  lg("po", [[0, "#2c1008"], [0.5, "#8c3d18"], [1, "#f08a4c"]], "h") +
  lg("mu", [[0, "#f2c08a"], [0.3, "#a8744a"], [1, "#2a160c"]], "h") +
  rg("sp", [[0, "#ffb06a"], [0.4, "#a0572e"], [1, "#1c0c06"]], 'cx=".2" cy=".25" r=".85"') +
  material("hl", { b: 1.6, s: 3, fx: 0.4, fy: 0.12, k: 0.55, st: 0.7, sp: 0.5 }) +
  lg("wk", [[0, "#24110a"], [0.6, "#4a2413"], [1, "#96502b"]]) +
  lg("rp", [[0, "#ffe2a6", 0.9], [1, "#ffb765", 0.15]]) +
  lg("fr", [[0, "#8d7650"], [0.35, "#cdb88c"], [0.84, "#b99f70"], [1, "#6a5234"]]) +
  lg("wl", [[0, "#9c8459"], [0.6, "#7a6340"], [1, "#4a3822"]]) +
  lg("rk", [[0, "#2e1c10"], [1, "#120a05"]]) +
  lg("sky", [[0, "#060608"], [0.45, "#1a0f0d"], [0.8, "#6d3118"], [1, "#b5602c"]]) +
  lg("rl", [[0, "#f6ecd2"], [0.5, "#bba67c"], [1, "#e0cfa6"]], "d") +
  lg("hull", [[0, "#d9a670"], [0.35, "#8f5c38"], [1, "#4a2a18"]]) +
  lg("gr", [[0, "#a04f24"], [0.5, "#4c230f"], [1, "#1e0d05"]]) +
  lg("hz", [[0, "#e08a4a", 0], [0.75, "#e08a4a", 0.42], [1, "#e08a4a", 0.2]]) +
  rg("air", [[0.8, "#ffb878", 0.6], [0.88, "#e8803c", 0.24], [1, "#e8803c", 0]]) +
  rg("ball2", [[0, "#fff3d6", 0.22], [0.3, "#5a2a10", 0.02], [0.52, "#2a1006", 0.5], [0.74, "#0a0402", 0.93], [1, "#040201", 0.99]], 'cx=".3" cy=".12" r=".92"') +
  rg("fl", [[0, "#fff4d8"], [0.4, "#ffc98a", 0.5], [1, "#ff9a50", 0]]) +
  rg("du", [[0, "#f0a565", 0.62], [0.5, "#d98548", 0.3], [1, "#c06a34", 0]]) +
  rg("vg", [[0.5, "#000", 0], [1, "#000", 0.5]], 'cx=".5" cy=".4" r=".7"'),
  `.f1{animation:fa 12s linear infinite}.f2{animation:fb 12s linear infinite}.g1{animation:fa 12s linear -6s infinite,op 12s linear infinite}.g2{animation:fb 12s linear -6s infinite,op 12s linear infinite}@keyframes fa{0%{transform:translateX(0)}50%{transform:translateX(20px)}50.01%{transform:translateX(-20px)}100%{transform:translateX(0)}}@keyframes fb{0%{transform:translateX(0)}50%{transform:translateX(-13px)}50.01%{transform:translateX(13px)}100%{transform:translateX(0)}}@keyframes op{0%,100%{opacity:0}50%{opacity:1}}
.d1{animation:d1 12s linear infinite}@keyframes d1{0%{transform:translateX(100px);opacity:0}30%,70%{opacity:1}100%{transform:translateX(1500px);opacity:0}}.d2{animation:d2 6s linear infinite}@keyframes d2{0%{transform:translateX(200px);opacity:0}35%,70%{opacity:1}100%{transform:translateX(1500px);opacity:0}}.mo{animation:mo 4s linear infinite}@keyframes mo{to{transform:translateX(480px)}}
.li,.lj{opacity:0;animation:li 12s linear infinite}.lj{animation-delay:-5s}@keyframes li{0%,61%{opacity:0}62.500%{opacity:.8}65%{opacity:.25}67%{opacity:.6}72%,100%{opacity:0}}.be{animation:be 3s linear infinite}@keyframes be{0%,100%{opacity:.1}12%,34%{opacity:1}55%{opacity:.1}}
.re{animation:re 6s linear infinite}@keyframes re{to{transform:rotate(360deg)}}.sw{animation:sw 4s ease-in-out infinite}@keyframes sw{0%,100%{transform:rotate(-2.500deg)}50%{transform:rotate(2.500deg)}}.st{animation:st 4s ease-in-out infinite}@keyframes st{0%,100%{opacity:.12;transform:translateY(3px)}50%{opacity:.42;transform:translateY(-3px)}}
.p1{animation:pi 3s steps(1) infinite}.p2{animation:pi 4s steps(1) -1s infinite}.p3{animation:pi 6s steps(1) -2s infinite}@keyframes pi{0%{opacity:1}60%{opacity:.15}}`);

// The modules: 420 × 444, the thing inside the middle 280

/** A module of the start page in its bay, lit from above in `tint`. */
const bay = (body, { defs = "", css = "", tint = "#ffb765", back = "", seed = 5 } = {}) => svg(420, 444, `<rect width="420" height="444" fill="#0f0804"/>
<g filter="url(#mt)">
<path d="M34 26H386V340H34Z" fill="url(#bk)"/>
</g>${back}
<path d="M0 0L34 26V340L0 392Z" fill="url(#sd)"/>
<path d="M420 0L386 26V340L420 392Z" fill="#160c06"/>
<path d="M0 0H420L386 26H34Z" fill="#0a0502"/>
<path d="M34 340H386L420 392H0Z" fill="url(#fo)"/>
<path d="M120 12h180l-8 9H128z" fill="${tint}"/>
<path d="M128 20H292L372 340H48Z" fill="url(#cn)"/>
${body}
<path d="M34 0H386V340H34Z" fill="url(#shd)"/>
<path d="M0 0H420V40H0Z" fill="url(#spl)"/>
<path d="M0 1.500H420" stroke="#ffc58a" stroke-width="3"/>
<g filter="url(#mt)">
<path d="M-6 366H426V452H-6Z" fill="url(#lp)"/>
</g>
<path d="M0 367H420" stroke="#f3dcae" stroke-width="2" opacity=".55"/>
<path d="M0 362H420" stroke="#000" stroke-width="7" opacity=".5"/>${screw(20, 386, 6, 20)}${screw(400, 386, 6, 75)}`,
  PL + MT + BONE + glow("gl", 2.6) +
  soft("sf", 7) +
  lg("bk", [[0, "#5a3b24"], [1, "#24150b"]]) +
  lg("sd", [[0, "#4a2f1b"], [1, "#1c1007"]], "h") +
  lg("fo", [[0, "#1d1108"], [1, "#4d3320"]]) +
  lg("lp", [[0, "#46301d"], [0.25, "#2a1b0f"], [1, "#160d06"]]) +
  lg("cn", [[0, tint, 0.34], [1, tint, 0]]) +
  lg("spl", [[0, "#ff8a3c", 0.75], [1, "#ff8a3c", 0]]) +
  lg("shd", [[0, "#0b1a1c", 0], [0.55, "#0b1a1c", 0.06], [1, "#0b1a1c", 0.42]]) + defs, css);

/** The vents of the back of a bay. */
const holes = (x, y, n, m) => `<path d="${rep(m, (j) => `M${x} ${y + j * 13}h${n}`)}" stroke="#0c0603" stroke-width="6" stroke-linecap="round"/>`;

/** A fat key seen from above and in front: skirt, dished top, wear. */
const keycap = (x, y, w, h, c, g, seed, lit) => `<rect x="${x - 4}" y="${y - 2}" width="${w + 8}" height="${h + 17}" rx="9" fill="#080402"/>
<g filter="url(#pl)">
<path d="M${x} ${y + 8}q0-8 8-8h${w - 16}q8 0 8 8l3 ${h - 6}q0 8-8 8h${-(w - 10)}q-8 0-8-8z" fill="url(#${c}s)"/>
</g>
<rect x="${x + 5}" y="${y + 1}" width="${w - 10}" height="${h - 12}" rx="8" fill="url(#${c})"/>
<path d="M${x + 10} ${y + h - 17}q${w / 2 - 10} 7 ${w - 20} 0" stroke="#fff" stroke-width="2" opacity=".32" fill="none"/>
<path d="M${x + 11} ${y + 4}h${w - 26}" stroke="#fff" stroke-width="2.400" stroke-linecap="round" opacity=".7"/>${lit ? `<g filter="url(#gl)" stroke="${lit}" stroke-width="4.500" fill="none" stroke-linecap="square">${glyph(x + w / 2 - 11, y + h / 2 - 17, 22, g)}</g>` : `<g stroke="#3a1d0c" stroke-width="4.500" fill="none" stroke-linecap="square">${glyph(x + w / 2 - 11, y + h / 2 - 17, 22, g)}</g>`}`;

/** The colours of the keys drawn in a module. */
const CAPS = lg("cb", [[0, "#cdb98d"], [0.3, "#e6d5ae"], [1, "#f4e8cb"]]) +
  lg("cbs", [[0, "#c2ab7c"], [1, "#7e6540"]]) +
  lg("co", [[0, "#c5531f"], [1, "#f38a4a"]]) +
  lg("cos", [[0, "#b04a1c"], [1, "#6d280c"]]) +
  lg("cd", [[0, "#2a1a0f"], [1, "#51361f"]]) +
  lg("cds", [[0, "#3b2616"], [1, "#160c06"]]);
const apps = bay(`<path d="M70 356L86 70H334L350 356Z" fill="#000" opacity=".6" filter="url(#sf)"/>
<g filter="url(#pl)">
<path d="M92 56Q94 44 106 44H314Q326 44 328 56L350 350Q350 360 340 360H80Q70 360 70 350Z" fill="url(#bo)"/>
</g>
<path d="M107 82H313L330 340H90Z" fill="#120a05"/>
<path d="M107 82H313" stroke="#000" stroke-width="5"/>
<path d="M90 340H330" stroke="#fff3d2" stroke-width="2" opacity=".6"/>
${rep(3, (i) => keycap(113 + i * 67, 92, 58, 66, ["cb", "cd", "cb"][i], 3 + i, 0, i === 1 ? "#8dffae" : 0))}${rep(3, (i) => keycap(107 + i * 70, 172, 63, 70, ["co", "cb", "cb"][i], 14 + i, 0))}${rep(3, (i) => keycap(101 + i * 74, 256, 68, 74, ["cb", "cb", "cd"][i], 23 + i, 0, i === 2 ? "#ffc163" : 0))}
<g stroke="#5a3417" stroke-width="2.600" fill="none">${writing(122, 56, 10, 5, 80)}</g>${led(296, 62, "#7dffa0", 5)}${led(274, 62, "#ff6a3a", 5)}
<path d="M352 60q28 20 14 70t10 90t-14 120" stroke="#0b0502" stroke-width="13" fill="none"/>
<path d="M350 60q28 20 14 70t10 90t-14 120" stroke="#a8431a" stroke-width="7" fill="none"/>
<path d="M349 62q26 20 12 68t10 90" stroke="#ffb27a" stroke-width="1.600" fill="none" opacity=".7"/>`, { defs: CAPS, back: holes(46, 60, 26, 8) });

/** A flight stick in front of a vector screen. */
const [gs, gd] = crt("gc", 82, 52, 256, 168, `<g fill="none" stroke="#6fe39a" stroke-width="3" stroke-linejoin="round">
<path d="M82 170L104 122 122 146 134 112 152 168M338 168L318 128 304 150 296 132" opacity=".7"/>
<path d="M110 84L138 66 166 84 146 82 138 92 130 82Z" fill="#0f5a34"/>
<path d="M138 66V92"/>
<path d="M184 74L200 64 216 74 204 73 200 79 196 73Z" stroke-width="2.200"/>
</g>
<g class="al">
<path d="M124 122h10M150 122h-10M137 109v9M137 126v9" stroke="#e2ffe9" stroke-width="3"/>
<circle cx="137" cy="122" r="17" stroke="#ff8a3c" stroke-width="2.600" fill="none"/>
</g>
<g stroke="#6fe39a" stroke-width="2" fill="none" opacity=".75">
<path d="M82 200L150 168M82 184L132 168M118 224L170 168M338 200L280 168M192 224V168M84 168H336M82 180H338M82 197H338"/>
</g>
<path d="M126 206l15-24 15 24-15-7z" fill="none" stroke="#e2ffe9" stroke-width="3" stroke-linejoin="round"/>
<path d="M141 172v-16M141 148v-10" stroke="#e2ffe9" stroke-width="3"/>`, ["#03130c", "#0f5a34"]);
const games = bay(`<path d="M64 356V60H356V356Z" fill="#000" opacity=".55" filter="url(#sf)"/>
<g filter="url(#pl)">
<path d="M58 38Q58 26 70 26H350Q362 26 362 38V246H58Z" fill="url(#br)"/>
<path d="M58 246H362L384 362H36Z" fill="url(#bo)"/>
</g>${gs}
<path d="M58 246H362" stroke="#fff3d2" stroke-width="2.400" opacity=".7"/>
<path d="M58 243H362" stroke="#000" stroke-width="5" opacity=".6"/>
${[[92, 282, "cor"], [134, 282, "#e6d5ae"], [84, 322, "#e6d5ae"], [126, 322, "cor"]].map(([x, y, c]) => `<ellipse cx="${x}" cy="${y + 5}" rx="18" ry="14" fill="#1a0e06"/><ellipse cx="${x}" cy="${y}" rx="15" ry="11" fill="${c === "cor" ? "#d4602a" : c}"/><path d="M${x - 11} ${y - 3}q11-8 22 0" stroke="#fff" stroke-width="2.600" fill="none" opacity=".65" stroke-linecap="round"/>`).join("")}
<g transform="translate(262 342) scale(1.2) translate(-256 -340)">
<path d="M214 238L196 96 236 60 226 240Z" fill="#000" opacity=".45" filter="url(#sf)"/>
<ellipse cx="258" cy="336" rx="86" ry="24" fill="#000" opacity=".55" filter="url(#sf)"/>
<g filter="url(#mt)">
<ellipse cx="252" cy="326" rx="76" ry="25" fill="#7a6644"/>
</g>
<ellipse cx="252" cy="322" rx="64" ry="19" fill="#1a0f08"/>
<g filter="url(#rb)">
<path d="M196 322Q204 282 232 272H272Q300 282 308 322Q252 346 196 322Z" fill="#3b2a1f"/>
</g>
<path d="M203 312q49 18 98 0M211 298q41 15 82 0M221 285q31 11 62 0" stroke="#0a0502" stroke-width="4" fill="none" opacity=".75"/>
<path d="M205 308q20 9 45 10M213 294q16 7 36 8" stroke="#ffb27a" stroke-width="1.600" fill="none" opacity=".6"/>
<g filter="url(#mt)">
<path d="M242 240h20v42h-20z" fill="#a89468"/>
</g>
<g filter="url(#rb)">
<path d="M224 250Q220 262 234 264H282Q292 262 288 250Q276 216 282 180Q288 150 304 128Q312 112 300 104L262 84Q242 78 234 96Q222 132 226 170Q230 210 224 250Z" fill="url(#gp)"/>
</g>
<path d="M232 240Q236 208 232 170Q229 132 241 100" stroke="#ffc08a" stroke-width="3.400" fill="none" opacity=".85" stroke-linecap="round"/>
<path d="M285 246Q276 212 285 176Q291 150 305 130" stroke="#ff9c50" stroke-width="2" fill="none" opacity=".6"/>
<g stroke="#120804" stroke-width="4" opacity=".7" fill="none">
<path d="M238 196q22 8 42 0M237 212q22 8 41 0M236 228q22 8 43 0"/>
</g>
<path d="M228 150q-16 4-13 22q3 14 14 12z" fill="#e8521f"/>
<path d="M225 155q-8 4-6 16" stroke="#ffd0a8" stroke-width="2.400" fill="none"/>
<path d="M256 98l26 13-8 14-26-12z" fill="#120804"/>
<circle cx="266" cy="108" r="11" fill="#e8521f"/>
<path d="M258 104q6-8 14-3" stroke="#ffe2c4" stroke-width="3" fill="none" stroke-linecap="round"/>
<circle cx="292" cy="116" r="5" fill="#e6d5ae"/>
<path d="M250 140h26v18h-28z" fill="#e6d5ae" opacity=".92"/>
<g stroke="#5a1f0a" stroke-width="2" fill="none">${writing(252, 144, 7, 2, 7, 1.6)}</g>
</g>`,
  { defs: gd + RB + lg("gp", [[0, "#6a4a34"], [0.5, "#3f2a1c"], [1, "#22140b"]], "h"), css: `.al{animation:al 2s steps(1) infinite}@keyframes al{0%{transform:translateX(0)}50%{transform:translate(62px,-46px)}}`, tint: "#ff9b4f" });

/** The desk terminal: windows on an amber tube, keyboard, mug and note. */

/** A window of the desk terminal, `on` when it is the one in front. */
const screenWindow = (x, y, w, h, on) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${on ? "#4a2a06" : "#2a1704"}" stroke="#ffb347" stroke-width="2.600"/>
<path d="M${x} ${y}h${w}v13h${-w}z" fill="#ffb347" opacity="${on ? 1 : 0.55}"/>
<path d="M${x + w - 10} ${y + 4}h5v5h-5z" fill="#2a1704"/>`;
const [ws, wd] = crt("wc", 104, 50, 212, 150, `${screenWindow(116, 62, 104, 76, 0)}<path d="M124 86h60M124 96h44M124 106h66M124 116h30" stroke="#ffb347" stroke-width="3.400" opacity=".7"/>${screenWindow(206, 72, 96, 58, 0)}<path d="M214 120l16-16 14 8 22-20 24 16" stroke="#ffb347" stroke-width="3" fill="none"/>${screenWindow(158, 108, 112, 76, 1)}<g fill="#ffd998">
<path d="M168 130h22v18h-22zM198 130h22v18h-22zM228 130h22v18h-22zM168 156h52v6h-52zM168 168h34v6h-34z"/>
</g>
<rect class="cu" x="208" y="166" width="9" height="11" fill="#fff0c8"/>`, ["#190d03", "#5c3208"]);

/** A row of `n` keys of its keyboard, with an orange one. */
const keyRow = (y, x, n, w, h, hot) => rep(n, (i) => {
  const c = i === hot ? ["#8e3714", "#f08340"] : i === 0 || i === n - 1 ? ["#4a301c", "#7d5a3a"] : ["#8d744b", "#efe0bd"];
  return `<path d="M${f(x + i * w)} ${y}h${w - 3.5}v${h}h${-(w - 3.5)}z" fill="${c[0]}"/><path d="M${f(x + i * w + 1.5)} ${y}h${w - 6.5}v${h - 5}h${-(w - 6.5)}z" fill="${c[1]}"/>`;
});
const windows = bay(`<path d="M70 300V40H350V300Z" fill="#000" opacity=".6" filter="url(#sf)"/>
<g filter="url(#pl)">
<path d="M78 34Q80 24 92 24H328Q340 24 342 34L350 246Q350 256 340 256H80Q70 256 70 246Z" fill="url(#bo)"/>
<path d="M96 254H324L334 282H86Z" fill="url(#bd)"/>
</g>${ws}
<path d="M96 226h76" stroke="#5e4729" stroke-width="7"/>
<path d="M96 224h76" stroke="#150b05" stroke-width="4"/>
<path d="M150 230h16v7h-16z" fill="#d4602a"/>
<g stroke="#5e4729" stroke-width="2.200" fill="none">${writing(188, 224, 9, 4, 44)}</g>${led(268, 230, "#7dffa0", 4.5)}<circle cx="296" cy="230" r="9" fill="#2a1a0e"/>
<circle cx="296" cy="229" r="7" fill="#8d744b"/>
<path d="M296 229v-6" stroke="#1a0e06" stroke-width="2.400"/>
<circle cx="318" cy="230" r="9" fill="#2a1a0e"/>
<circle cx="318" cy="229" r="7" fill="#8d744b"/>
<path d="M318 229l4-5" stroke="#1a0e06" stroke-width="2.400"/>
<path d="M292 176l34-5 4 32-34 5z" fill="#e9b04a"/>
<path d="M299 184l22-3M300 191l20-3M301 198l12-2" stroke="#7a4513" stroke-width="2.400"/>
<path d="M66 370L88 290H332L354 370Z" fill="#000" opacity=".55" filter="url(#sf)"/>
<g filter="url(#pl)">
<path d="M90 284H330Q336 284 337 289L352 356Q353 364 345 364H75Q67 364 68 356L83 289Q84 284 90 284Z" fill="url(#bo)"/>
</g>
<path d="M96 292H324L336 350H84Z" fill="#120a05"/>
${keyRow(295, 99, 11, 20.3, 14, 10)}${keyRow(312, 95, 11, 21, 15, 99)}${keyRow(330, 91, 5, 21.6, 16, 0)}<path d="M200 330h86v16h-86z" fill="#8d744b"/>
<path d="M202 330h82v11h-82z" fill="#efe0bd"/>${keyRow(330, 290, 2, 21, 16, 1)}`,
  { defs: wd, css: `.cu{animation:cu 2s steps(1) infinite}@keyframes cu{0%{opacity:1}50%{opacity:0}}`, tint: "#ffe2ae", back: holes(348, 60, 26, 8) });

/** The tape deck, with its cassette in. */

/** One of the wheels of the cassette. */
const hub = (x, y) => `<circle cx="${x}" cy="${y}" r="21" fill="#0d0603"/>
<g class="hu" style="transform-origin:${x}px ${y}px">
<circle cx="${x}" cy="${y}" r="17" fill="#f4e8cb"/>
<circle cx="${x}" cy="${y}" r="10.500" fill="#1a0e06"/>${rep(6, (i) => `<rect x="${x - 2.2}" y="${y - 12}" width="4.400" height="6" fill="#f4e8cb" transform="rotate(${i * 60} ${x} ${y})"/>`)}</g>`;

/** A needle that follows the sound, `a` degrees at rest. */
const needle = (x, a, cls) => `<rect x="${x - 4}" y="258" width="124" height="54" rx="5" fill="#0c0603"/>
<rect x="${x}" y="262" width="116" height="46" rx="3" fill="url(#vu)"/>
<path d="M${x + 12} 288Q${x + 58} 262 ${x + 104} 288" stroke="#4a2208" stroke-width="2.400" fill="none"/>
<path d="M${x + 78} 273Q${x + 92} 278 ${x + 104} 288" stroke="#c02f12" stroke-width="5" fill="none"/>${rep(7, (i) => { const t = (-48 + i * 16) * Math.PI / 180; return `<path d="M${f(x + 58 + Math.sin(t) * 46)} ${f(318 - Math.cos(t) * 46)}l${f(Math.sin(t) * 6)} ${f(-Math.cos(t) * 6)}" stroke="#4a2208" stroke-width="2"/>`; })}<g class="${cls}" style="transform-origin:${x + 58}px 320px">
<path d="M${x + 58} 306V268" stroke="#1c0b04" stroke-width="2.800" transform="rotate(${a} ${x + 58} 320)"/>
</g>
<path d="M${x} 262h70l-20 46h-50z" fill="#fff" opacity=".16"/>`;
const media = bay(`<path d="M60 350V30H360V350Z" fill="#000" opacity=".6" filter="url(#sf)"/>
<g filter="url(#pl)">
<path d="M58 40Q58 28 70 28H350Q362 28 362 40V362H58Z" fill="url(#bo)"/>
</g>
<path d="M70 44H350V246H70Z" fill="#0c0603"/>
<g filter="url(#mt)">
<path d="M75 49H345V241H75Z" fill="#3a2516"/>
</g>
<path d="M84 66H340V236H84Z" fill="#000" opacity=".6" filter="url(#sf)"/>
<g filter="url(#pl)">
<path d="M82 66Q82 58 90 58H330Q338 58 338 66V220Q338 228 330 228H90Q82 228 82 220Z" fill="url(#cs)"/>
</g>
<path d="M96 70H324V182H96Z" fill="#f2e4c2"/>
<path d="M96 104H324V124H96Z" fill="#a8431a"/>
<path d="M96 124H324V144H96Z" fill="#d4602a"/>
<path d="M96 144H324V164H96Z" fill="#eda04a"/>
<path d="M108 97H312" stroke="#b39c72" stroke-width="2"/>
<g stroke="#4a2208" stroke-width="3.600" fill="none">${writing(112, 78, 13, 7, 91)}</g>
<path d="M292 76h22v16h-22z" fill="#4a2208"/>
<path d="M122 134Q122 112 144 112H276Q298 112 298 134Q298 156 276 156H144Q122 156 122 134Z" fill="#1a0e06"/>
<path d="M178 118H242V150H178Z" fill="#6e4324"/>
<path d="M178 118h30q8 16 0 32h-30z" fill="#2a1408"/>${hub(152, 134)}${hub(268, 134)}
<path d="M138 228L148 194H272L282 228Z" fill="#1c1008"/>
<path d="M148 194H272" stroke="#e8c894" stroke-width="2" opacity=".6"/>
<circle cx="168" cy="213" r="5" fill="#0a0502"/>
<circle cx="252" cy="213" r="5" fill="#0a0502"/>${screw(98, 212, 5, 10)}${screw(322, 212, 5, 60)}
<path d="M75 49H250L150 241H75Z" fill="#fff" opacity=".09"/>
<path d="M270 49H290L190 241H170Z" fill="#fff" opacity=".07"/>
<path d="M77 51H343" stroke="#fff" stroke-width="2" opacity=".4"/>
${needle(78, -20, "v1")}${needle(226, 8, "v2")}${rep(6, (i) => `<path d="M${76 + i * 45} 322h42v40h-42z" fill="#080402"/><path d="M${78 + i * 45} 323h38v36h-38z" fill="${i === 1 ? "#8e3714" : "#8d744b"}"/><path d="M${78 + i * 45} ${i === 1 ? 328 : 323}h38v24h-38z" fill="${i === 1 ? "#f08340" : "#f0e2c2"}"/>`)}`,
  { defs: CAPS + lg("cs", [[0, "#5b3d28"], [1, "#22130a"]]) +
  rg("vu", [[0, "#fff0b8"], [0.6, "#ffc45c"], [1, "#d5862a"]], 'cx=".5" cy="1" r=".9"'), css: `.hu{animation:hu 4s linear infinite}@keyframes hu{to{transform:rotate(360deg)}}.v1{animation:v1 4s ease-in-out infinite}@keyframes v1{0%,100%{transform:rotate(0)}22%{transform:rotate(26deg)}40%{transform:rotate(9deg)}68%{transform:rotate(38deg)}84%{transform:rotate(12deg)}}.v2{animation:v2 4s ease-in-out infinite}@keyframes v2{0%,100%{transform:rotate(0)}26%{transform:rotate(-24deg)}48%{transform:rotate(14deg)}74%{transform:rotate(-14deg)}}`, tint: "#ffc98a" });

// The great scope: a world turning in green phosphor, 432 × 456

const PHOSPHOR = "#7dffa0";
const [CX, CY] = [216, 166];
const lands = rng(77);
const land = rep(9, (i) => {
  const x = -138 + i * 31 + lands() * 14, y = -58 + lands() * 112, a = 13 + lands() * 21, n = 9;
  const P = Array.from({ length: 13 }, (_, k) => {
    const t = (k / 13) * 6.283, m = a * (0.6 + lands() * 0.75);
    return [x + Math.cos(t) * m * 1.2, y + Math.sin(t) * m * 0.85];
  }), M = (k) => {
    const u = P[k % 13], v = P[(k + 1) % 13];
    return f((u[0] + v[0]) / 2) + " " + f((u[1] + v[1]) / 2);
  };
  return `<path d="M${M(12)}${rep(13, (k) => `Q${f(P[k][0])} ${f(P[k][1])} ${M(k)}`)}Z"/>`;
});
const scope = svg(432, 456, `<rect width="432" height="456" fill="#0f0804"/>
<g filter="url(#pl)">
<path d="M-10-10H442V352H-10Z" fill="url(#bo)"/>
</g>
<path d="M30-6V352M402-6V352" stroke="#5e4729" stroke-width="3"/>
<path d="M32-6V352M404-6V352" stroke="#fff3d2" stroke-width="1.400" opacity=".6"/>
${rep(6, (i) => `<rect x="7" y="${34 + i * 44}" width="16" height="30" rx="3" fill="#120a05"/><rect x="9" y="${35 + i * 44}" width="12" height="22" rx="2" fill="${i % 3 === 1 ? "#d4602a" : "#6b4428"}"/><path d="M10 ${37 + i * 44}h10" stroke="#fff" stroke-width="1.400" opacity=".5"/><rect x="409" y="${34 + i * 44}" width="16" height="30" rx="3" fill="#120a05"/><rect x="411" y="${35 + i * 44}" width="12" height="22" rx="2" fill="${i % 4 === 2 ? "#eda04a" : "#6b4428"}"/>`)}
<path d="M-10-10H442V352H-10Z" fill="url(#cs1)"/>
<path d="M429 0V342" stroke="#ffb066" stroke-width="4" opacity=".8"/>
<g transform="translate(15 12) scale(.93)">
<circle cx="${CX + 5}" cy="${CY + 12}" r="158" fill="#2a1808" opacity=".6" filter="url(#sf)"/>
<g filter="url(#pl)">
<path d="M${rep(8, (i) => { const t = ((i + 0.5) * Math.PI) / 4; return `${i ? "L" : ""}${f(CX + Math.cos(t) * 169)} ${f(CY + Math.sin(t) * 169)}`; })}Z" fill="url(#or)"/>
</g>
<g filter="url(#pl)">
<circle cx="${CX}" cy="${CY}" r="150" fill="url(#rb2)"/>
</g>
${rep(8, (i) => { const t = ((i + 0.5) * Math.PI) / 4; return screw(f(CX + Math.cos(t) * 158), f(CY + Math.sin(t) * 158), 4.4, i * 37); })}
<circle cx="${CX}" cy="${CY}" r="205" fill="url(#gcase)" style="mix-blend-mode:screen"/>
<circle cx="${CX}" cy="${CY}" r="143" fill="none" stroke="#7dffa0" stroke-width="3" opacity=".45"/>
<circle cx="${CX}" cy="${CY}" r="139" fill="#070402"/>
<g stroke="#f0e2c2" stroke-width="1.600" opacity=".75">${rep(72, (i) => `<path d="M${CX} ${CY - 138}v${i % 6 ? 4 : 8}" transform="rotate(${i * 5} ${CX} ${CY})"/>`)}</g>
<clipPath id="sc">
<circle cx="${CX}" cy="${CY}" r="127"/>
</clipPath>
<g clip-path="url(#sc)">
<circle cx="${CX}" cy="${CY}" r="128" fill="#04140b"/>
<circle cx="${CX}" cy="${CY}" r="128" fill="url(#ph)"/>
<g transform="translate(${CX} ${CY})">
<g fill="none" stroke="${PHOSPHOR}" stroke-width=".9" opacity=".3">
<circle r="118"/>
<circle r="104"/>
<path d="M-128 0H128M0-128V128"/>
</g>
<g transform="rotate(-22) scale(1 .3)" fill="none">
<path d="M-117 0A117 117 0 0 1 117 0" stroke="${PHOSPHOR}" stroke-width="2.600" opacity=".45" stroke-dasharray="7 6"/>
</g>
<circle r="84" fill="#062314"/>
<circle r="84" fill="url(#gb)"/>
<clipPath id="gc2">
<circle r="83"/>
</clipPath>
<g clip-path="url(#gc2)">
<g transform="rotate(-14)">
<g class="tu">
<g fill="url(#ht)" stroke="${PHOSPHOR}" stroke-width="2" stroke-linejoin="round" filter="url(#gl)">${land}<g transform="translate(279 0)">${land}</g>
</g>
</g>
</g>
</g>
<g transform="rotate(-14)" fill="none" stroke="${PHOSPHOR}" stroke-width="1.100" opacity=".55">
<ellipse rx="24" ry="84"/>
<ellipse rx="60" ry="84"/>
<path d="M0-84V84M-84 0H84M-73-41Q0-27 73-41M-73 41Q0 55 73 41M-46-70Q0-62 46-70M-46 70Q0 78 46 70"/>
</g>
<circle r="84" fill="url(#sh)"/>
<circle r="84" fill="none" stroke="${PHOSPHOR}" stroke-width="2.600" filter="url(#gl)"/>
<g transform="rotate(-22) scale(1 .3)">
<path d="M-117 0A117 117 0 0 0 117 0" stroke="#d6ffe0" stroke-width="3.400" fill="none"/>
<g class="ob">
<g transform="translate(83 83)">
<g class="oc">
<ellipse rx="5" ry="17" fill="#eafff0"/>
<ellipse rx="11" ry="37" fill="${PHOSPHOR}" opacity=".3"/>
</g>
</g>
</g>
</g>
<g stroke="${PHOSPHOR}" stroke-width="1.900" fill="none" opacity=".9">${writing(-36, -112, 7, 6, 15)}${writing(-30, 104, 7, 5, 25)}</g>
<path d="M34-46l22-22h30" stroke="#d6ffe0" stroke-width="1.600" fill="none"/>
<path d="M28-52h12v12h-12z" stroke="#d6ffe0" stroke-width="1.800" fill="none"/>
</g>
<path d="${rep(66, (i) => `M80 ${CY - 130 + i * 4}h272`)}" stroke="#000" stroke-width="1.400" opacity=".28"/>
<circle cx="${CX}" cy="${CY}" r="124" fill="none" stroke="#000" stroke-width="12" opacity=".35"/>
<path d="M112 120Q134 54 206 46Q160 84 146 150Q138 190 118 196Q100 160 112 120Z" fill="#fff" opacity=".07"/>
<path d="M106 138Q120 76 172 56" stroke="#fff" stroke-width="4.500" fill="none" stroke-linecap="round" opacity=".45"/>
<path d="M320 214Q300 256 260 276" stroke="#ffb27a" stroke-width="3" fill="none" stroke-linecap="round" opacity=".45"/>
</g>
</g>
${led(88, 34, "#7dffa0", 5, "pl1")}${led(346, 34, "#ff6a3a", 5)}<g stroke="#5a3417" stroke-width="2.200" fill="none">${writing(74, 312, 9, 3, 51)}${writing(322, 312, 9, 3, 61)}</g>
<g filter="url(#mt)">
<path d="M-6 344H438V462H-6Z" fill="url(#lp)"/>
</g>
<path d="M0 345H432" stroke="#f3dcae" stroke-width="2" opacity=".6"/>
<path d="M0 340H432" stroke="#000" stroke-width="7" opacity=".4"/>
${screw(48, 398, 6, 20)}${screw(384, 398, 6, 70)}`,
  PL + MT + BONE + glow("gl", 1.8) +
  soft("sf", 9) +
  rg("gcase", [[0.6, "#2fd873", 0.75], [0.78, "#1c8a4a", 0.42], [1, "#1c8a4a", 0]]) +
  lg("cs1", [[0, "#0b1a1c", 0.62], [0.55, "#0b1a1c", 0.3], [0.85, "#5a2a10", 0.12], [1, "#ff8a3c", 0.4]], "h") +
  lg("lp", [[0, "#46301d"], [0.25, "#2a1b0f"], [1, "#160d06"]]) +
  lg("rb2", [[0, "#4b3422"], [1, "#1c1009"]]) +
  rg("ph", [[0, "#1f7a45", 0.75], [1, "#0b3a20", 0.1]]) +
  rg("gb", [[0, "#2fa35f", 0.55], [1, "#0d4a28", 0.2]], 'cx=".35" cy=".3" r=".8"') +
  rg("sh", [[0.4, "#000", 0], [1, "#010a05", 0.8]], 'cx=".32" cy=".28" r=".85"') + `<pattern id="ht" width="4" height="4" patternUnits="userSpaceOnUse"><rect width="4" height="4" fill="#1d7a45"/><rect width="2.400" height="2.400" fill="#74f59a"/></pattern>`,
  `.tu{animation:tu 12s linear infinite}@keyframes tu{to{transform:translateX(-279px)}}.ob{animation:ob 6s linear infinite}@keyframes ob{to{transform:rotate(360deg)}}.oc{animation:oc 6s linear infinite}@keyframes oc{to{transform:rotate(-360deg)}}.pl1{animation:p 3s steps(1) infinite}@keyframes p{0%{opacity:1}60%{opacity:.15}}`);

// Key faces

/** The chips on the edge of a key of `w` × `h` and its scratches. */
const chips = (seed, c, w, h) => {
  const q = rng(seed * 7919);
  return rep(11, () => {
    const side = q() < 0.5, x = side ? (q() < 0.5 ? 10 : w - 12) : 40 + q() * (w - 80), y = side ? 30 + q() * (h - 110) : 13, l = 2 + q() * 7;
    return `<path d="M${f(x - l)} ${f(y)}l${f(l * 0.7)} ${f(-1 - q() * 3)} ${f(l)} ${f(q() * 2)} ${f(l * 0.3)} ${f(2 + q() * 2)} ${f(-l * 1.2)} ${f(1 + q())}z" fill="${c}"/>`;
  }) + rep(5, () => {
    const x = 50 + q() * (w - 140), y = 34 + q() * (h - 130), a = q() * 3;
    return `<path d="M${f(x)} ${f(y)}l${f(Math.cos(a) * (14 + q() * 34))} ${f(-6 - q() * 16)}" stroke="${c}" stroke-width="${f(0.8 + q())}" opacity=".5"/>`;
  });
};

/**
 * A key of plastic, `w` × `h`: 420 × 316 for the keys of a folder, 852 × 300 for those two columns wide
 * and 420 × 444 for the tall ones of the start page. Its dished top reaches almost to the sides, and `lip`
 * is what is seen of its front.
 */
const face = (hi, mid, lo, edge, chip, { w = 420, h = 316, lip = 28, seed = 1, wear = "", mark, st = 0.34, grad = "" } = {}) => {
  const b = h - lip, k = `M6 30Q6 9 28 9H${w - 28}Q${w - 6} 9 ${w - 6} 30V${b - 22}Q${w - 6} ${b} ${w - 28} ${b}H28Q6 ${b} 6 ${b - 22}Z`;
  return svg(w, h, `<rect width="${w}" height="${h}" fill="${edge}"/>
<path d="M0 0H${w}L${w - 8} 13H8Z" fill="#fff" opacity=".22"/>
<path d="M0 ${h}L8 ${b - 8}H${w - 8}L${w} ${h}Z" fill="#000" opacity=".16"/>
<path d="${k}" fill="#000" opacity=".32" transform="translate(0 7)"/>
<g filter="url(#pl)">
<path d="${k}" fill="url(#a)"/>
</g>
<path d="${k}" fill="url(#di)"/>${grad ? `<path d="${k}" fill="url(#gx)"/>` : ""}
<path d="M40 ${b - 12}Q${w / 2} ${b + 4} ${w - 40} ${b - 12}" stroke="#fff" stroke-width="4" fill="none" opacity=".38" stroke-linecap="round"/>
<path d="M44 14H${w - 74}" stroke="#fff" stroke-width="3.500" opacity=".6" stroke-linecap="round"/>${chips(seed, chip, w, h)}${wear}${mark === undefined ? "" : `<g stroke="#2a1206" stroke-width="3" fill="none" opacity=".6">${writing(152, h - 31, 13, 6, mark)}</g>`}`, material("pl", { b: 2.4, s: 4, k: 0.2, st, sf: ".009 .012", so: 3, seed: seed * 7 }) +
  lg("a", [[0, mid], [0.25, mid], [1, hi]]) +
  rg("di", [[0, "#fff", 0.2], [0.5, "#fff", 0.03], [0.64, lo, 0.05], [1, lo, 0.34]], 'cx=".5" cy=".54" r=".8"') + grad);
};

/** The bone plastic, aged in three ways: hardly used; yellowed by the sun on one side; a broken corner and somebody's sticker. */
const SUN = lg("gx", [[0, "#b8741a", 0.5], [0.42, "#c98a2a", 0.24], [0.7, "#c98a2a", 0]], "d");
const BROKEN = `<path d="M414 92l-17-6-7-17-20-8-5-19-12-9 2-24h37q22 0 22 21z" fill="#3a2413"/>
<path d="M414 92l-17-6-7-17-20-8-5-19-12-9 2-24" stroke="#7a5e38" stroke-width="3" fill="none"/>
<path d="M414 66l-10-4-6-15-14-6-4-13" stroke="#8d6a42" stroke-width="2.500" fill="none"/>
<path d="M390 69l-24 17M365 42l-20 6" stroke="#7a5e38" stroke-width="1.800"/>
<g transform="rotate(-9 62 56)">
<path d="M34 30h54q6 0 6 6v38q0 6-6 6H34q-6 0-6-6V36q0-6 6-6z" fill="#d9602c"/>
<path d="M28 60h66v14q0 6-6 6H34q-6 0-6-6z" fill="#23554a"/>
<circle cx="61" cy="55" r="13" fill="#f6d9a0"/>
<path d="M40 60q20-9 42-1" stroke="#8a3a16" stroke-width="3" fill="none"/>
<path d="M94 66v8q0 6-6 6h-9z" fill="#efe0bd"/>
</g>`;
const SCUFF = `<path d="M60 252q40-14 92-9M74 262q30-9 58-7" stroke="#8a6e44" stroke-width="3" opacity=".4" fill="none"/>
<path d="M300 40q26 8 60 6" stroke="#8a6e44" stroke-width="2.400" opacity=".45" fill="none"/>`;

/** Each plastic: where it is lit, itself, in the shade, its edge and its chips. */
const B5 = ["#f0e2c2", "#d8c598", "#6d5636", "#a68c5e", "#8a6e44"];
const O5 = ["#f08c4d", "#d9682f", "#6d280c", "#c65a22", "#f6c79a"];
const U5 = ["#5a3c25", "#412a19", "#0c0603", "#2c1a0e", "#7d5a3a"];
const bone = face(...B5, { seed: 3, wear: SCUFF });
const boneSun = face(...B5, { seed: 11, grad: SUN, st: 0.5 });
const boneOld = face(...B5, { seed: 23, wear: BROKEN });
const orange = face(...O5, { seed: 31 });
const umber = face(...U5, { seed: 41 });
const boneTall = face(...B5, { h: 444, lip: 48, seed: 17, mark: 90, grad: SUN });
const orangeTall = face(...O5, { h: 444, lip: 48, seed: 53, mark: 43 });
/** Two columns wide. The panel crops a picture to its key, and these keep all their edges on one. */
const WIDE = { w: 852, h: 300, lip: 24 };
const boneWide = face(...B5, { ...WIDE, seed: 3, wear: SCUFF });
const orangeWide = face(...O5, { ...WIDE, seed: 31 });

/** The glass of a reading: what is behind it, its glow and its grid. */
const glass = (lo, mid, line2) => svg(420, 222, `<rect width="420" height="222" fill="${lo}"/>
<ellipse cx="210" cy="120" rx="270" ry="160" fill="url(#c)"/>
<path d="${rep(14, (i) => `M${i * 32 + 2} 0V222`)}${rep(8, (i) => `M0 ${i * 32 - 2}H420`)}" stroke="${line2}" stroke-width="1.200" opacity=".22"/>
<path d="${rep(56, (i) => `M0 ${i * 4}H420`)}" stroke="#000" stroke-width="1.400" opacity=".28"/>
<path d="M0 0H250Q120 40 60 222H0Z" fill="#fff" opacity=".045"/>
<path d="M0 3H420" stroke="#000" stroke-width="10" opacity=".5"/>`, rg("c", [[0, mid, 0.9], [1, mid, 0]]));
const green = glass("#04120a", "#124a2a", "#7dffa0");
const red = glass("#3a0b05", "#8a1f10", "#ff9a7a");

/** The glass of the clock. Its dial is drawn and tells no time. */
const timer = svg(420, 444, `<rect width="420" height="444" fill="#170c03"/>
<ellipse cx="210" cy="222" rx="270" ry="270" fill="url(#c)"/>
<g transform="translate(210 188)" stroke="#ffb347" fill="none">
<circle r="137" stroke-width="2" opacity=".3"/>${rep(48, (i) => `<path d="M0-${i % 4 ? 122 : 114}V-131" stroke-width="${i % 4 ? 2 : 5}" opacity="${i % 4 ? 0.45 : 0.9}" transform="rotate(${i * 7.5})"/>`)}<path d="M-98 26A101 101 0 1 1 98 26" stroke-width="4" opacity=".85"/>
<path d="M-90 46A101 101 0 0 0 90 46" stroke-width="4" stroke-dasharray="3 8" opacity=".6"/>
<circle r="56" fill="#3a1f06" stroke-width="3"/>
<clipPath id="wd">
<circle r="55"/>
</clipPath>
<g clip-path="url(#wd)">
<path d="M-60-28q30 14 60 4t60 2v16q-30-8-60 0t-60-6zM-60 12q40 12 70 2t60 4v12q-40-6-66 2t-64-6z" fill="#ffb347" stroke="none" opacity=".75"/>
<path d="M-60-60H4Q40 0 4 60H-60Z" fill="#170c03" stroke="none" opacity=".78"/>
</g>
<path d="M4-56Q40 0 4 56" stroke-width="2.400"/>
<ellipse rx="86" ry="17" transform="rotate(-18)" stroke-width="1.600" stroke-dasharray="5 6" opacity=".7"/>
<circle cx="72" cy="-38" r="5" fill="#fff0c8" stroke="none"/>
</g>
<path d="${rep(111, (i) => `M0 ${i * 4}H420`)}" stroke="#000" stroke-width="1.400" opacity=".26"/>
<path d="M0 0H260Q110 90 60 444H0Z" fill="#fff" opacity=".045"/>
<path d="M0 3H420" stroke="#000" stroke-width="12" opacity=".5"/>`, rg("c", [[0, "#7a430c", 0.9], [1, "#7a430c", 0]]));

// The controls of the sidebar: 246 × 297, three times what is seen on a key of a panel of 1920 × 480

const CONTROL = { w: 246, h: 297 };
/** The metal of the wall they are on. */
const PLATE = material("mt", { b: 1.6, s: 3, k: 0.22, st: 0.6, sf: ".012 .02", so: 4, sp: 0.3, seed: 8 });

/**
 * What each does, as a sign around (0, 0) of some 80 px, all of one colour: `INK` is where it fills. The
 * lock and the mouse button have another one while they are `on`. In the 900 × 300 window a key shows only
 * from y = 68 to y = 229 of its picture, so they go in the middle.
 */
const SIGNS = {
  back: () => `<path d="M37 0H-34M-6-31L-37 0L-6 31"/>`,
  lock: (on) => on
    ? `<path d="M-20-6V-20a20 20 0 0 1 40 0V-6"/><path fill="INK" d="M-31-5h62v42h-62z"/>`
    : `<path d="M-20-6V-24a20 20 0 0 1 38-9"/><path d="M-31-5h62v42h-62z"/><path d="M0 12v8"/>`,
  mouse: (on) => on
    ? `<path fill="INK" stroke-width="6" d="M-36-37L-19 10L-11-10L9-19Z"/><circle cx="17" cy="17" r="21"/><path d="M2 2L32 32"/>`
    : `<path fill="INK" stroke-width="7" d="M-25-34L-3 30L8 3L34-9Z"/>`,
  quit: () => `<path d="M11-20V-37H-33V37H11V20"/><path fill="INK" stroke-width="5" d="M-33-37L-10-26V46L-33 37Z"/><path d="M6 0H42M27-16L43 0L27 16"/>`,
};
/** The sign of `name` in the colour `c`, its middle at (`x`, `y`). */
const sign = (name, on, x, y, c, s = 1) => `<g class="sign" transform="translate(${x} ${y}) scale(${s})" fill="none" stroke="${c}" stroke-width="9.5" stroke-linecap="round" stroke-linejoin="round">${SIGNS[name](on).replaceAll("INK", c)}</g>`;
/** The sign cut into what it is on: its shadow is under it. */
const cut = (name, on, x, y, c, s = 1) => `<g opacity=".7">${sign(name, on, x - 1.5, y - 2.5, "#000", s)}</g>${sign(name, on, x, y, c, s)}`;
/** The sign with a light behind. */
const lit = (name, on, x, y, c, s = 1) => `<g opacity=".38" filter="url(#gl)">${sign(name, on, x, y, "#ff8a1f", s)}</g>${sign(name, on, x, y, c, s)}`;

/** A strip of slanted stripes, for what is not to be pressed by mistake. */
const hazard = (x, y, w, h, id) => `<clipPath id="${id}"><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="2"/></clipPath>
<g clip-path="url(#${id})"><rect x="${x}" y="${y}" width="${w}" height="${h}" fill="#130a05"/><path d="${rep(Math.ceil(w / 22) + 2, (i) => `M${x - 14 + i * 22} ${y + h}l${h} ${-h}h11l${-h} ${h}z`)}" fill="#b98a32"/></g>`;

/** The small window beside a key or a lever, with its sign: dark, or with its light on. */
const lamp = (name, on) => `<rect x="131" y="101" width="100" height="95" rx="13" fill="#0a0502"/><path d="M144 197.500H219" stroke="#fff3d0" stroke-width="2" opacity=".5"/>
<rect x="136" y="106" width="90" height="85" rx="9" fill="${on ? "url(#wo)" : "#1d1209"}"/>${on ? lit(name, on, 181, 148, "#ffcb74", 0.8) : sign(name, on, 181, 148, "#b09a74", 0.8)}
<path d="M141 111H196Q160 124 148 172L141 184Z" fill="#fff" opacity=".07"/>`;

/** What is on the plate of each. */
const CONTROLS = {
  /** A wide push button, with its light in it. */
  back: () => `<rect x="22" y="88" width="202" height="126" rx="22" fill="#000" opacity=".5" filter="url(#s2)"/>
<rect x="24" y="84" width="198" height="126" rx="20" fill="url(#ch)" stroke="#1a0f07" stroke-width="2.500"/>
<rect x="35" y="95" width="176" height="104" rx="12" fill="#0a0502"/><rect x="40" y="100" width="166" height="94" rx="9" fill="url(#wo)"/>
${lit("back", true, 123, 147, "#ffcb74", 1.02)}
<path d="M46 105H150Q90 120 66 168L46 186Z" fill="#fff" opacity=".07"/>`,
  /** A key in its lock, upright or turned. */
  lock: (on) => `<circle cx="73" cy="153" r="52" fill="#000" opacity=".45" filter="url(#s2)"/>
<circle cx="71" cy="148" r="49" fill="url(#ch)"/><circle cx="71" cy="148" r="49" fill="none" stroke="#1a0f07" stroke-width="2.500"/>
<circle cx="71" cy="148" r="38" fill="#2b1c10"/><circle cx="71" cy="148" r="34" fill="url(#br)"/>
<path d="M71 99v9M120 148h-9" stroke="#1a0f07" stroke-width="5"/>
<g transform="rotate(${on ? 90 : 0} 71 148)"><rect x="60" y="107" width="27" height="86" rx="11" fill="#000" opacity=".5"/><rect x="58" y="103" width="26" height="88" rx="11" fill="url(#ky)" stroke="#3a2208" stroke-width="2"/>
<path d="M64 112V180" stroke="#fff3c8" stroke-width="3.500" stroke-linecap="round" opacity=".75"/><circle cx="72" cy="118" r="5.500" fill="#2a1806"/></g>${lamp("lock", on)}`,
  /** A lever on its nut, up or down. */
  mouse: (on) => `<circle cx="73" cy="152" r="37" fill="#000" opacity=".45" filter="url(#s2)"/>
<path d="M71 111L103 129.500V166.500L71 185L39 166.500V129.500Z" fill="url(#ch)" stroke="#1a0f07" stroke-width="2.500"/>
<circle cx="71" cy="148" r="22" fill="#120a05"/><circle cx="71" cy="148" r="22" fill="none" stroke="#fff3d0" stroke-width="2" opacity=".45"/>
<g transform="translate(71 148) scale(1 ${on ? 1 : -1})"><path d="M-3 6L8-60L26-56L14 8Z" fill="#000" opacity=".4" filter="url(#s2)"/>
<path d="M-9 4L-14-52Q-14-68 0-68T14-52L9 4Q0 12-9 4Z" fill="url(#lv)" stroke="#1a0f07" stroke-width="2.500"/><path d="M-6-4L-8-52" stroke="#fff" stroke-width="3.500" stroke-linecap="round" opacity=".8"/></g>${lamp("mouse", on)}`,
  /** A red lid on its hinges. */
  quit: () => `<rect x="24" y="82" width="202" height="142" rx="14" fill="#000" opacity=".55" filter="url(#s2)"/>
<path d="M44 78h38v18H44zM164 78h38v18h-38z" fill="url(#ch)" stroke="#1a0f07" stroke-width="2"/><path d="M36 87H210" stroke="#1a0f07" stroke-width="5"/>
<g filter="url(#pl)"><path d="M35 91H211Q221 91 221 101V203Q221 215 209 215H37Q25 215 25 203V101Q25 91 35 91Z" fill="url(#rd)"/></g>
<path d="M42 98H190" stroke="#ffd9b8" stroke-width="3" stroke-linecap="round" opacity=".55"/><path d="M92 214Q123 200 154 214" fill="#3a0f07"/><path d="M40 205H84M162 205H206" stroke="#2a0a04" stroke-width="3" opacity=".5"/>
${cut("quit", false, 119, 149, "#f6dcb4", 0.98)}`,
};

/** A control on its plate of the wall, with its light if it is `on`; the plate says something in `letters`, or warns. */
const control = (name, on, letters) => svg(CONTROL.w, CONTROL.h, `<rect width="246" height="297" fill="#0b0603"/>
<g filter="url(#mt)"><rect x="4" y="4" width="238" height="289" rx="18" fill="url(#p)"/></g>
<rect x="4" y="4" width="238" height="289" rx="18" fill="none" stroke="#f6e6c0" stroke-width="1.800" opacity=".35"/>
${screw(26, 28, 7, 20)}${screw(220, 28, 7, 100)}${screw(26, 269, 7, 65)}${screw(220, 269, 7, 5)}
${letters === undefined
  ? hazard(52, 20, 142, 17, "h1") + hazard(52, 260, 142, 17, "h2")
  : `<g stroke="#2a1a0c" stroke-width="3" fill="none" opacity=".75">${writing(80, 262, 13, 5, letters)}</g><path d="M52 29H194" stroke="#1a0f07" stroke-width="4" stroke-dasharray="14 8" stroke-linecap="round" opacity=".55"/>`}
${on ? `<rect width="246" height="297" fill="url(#w)"/>` : ""}${CONTROLS[name](on)}`,
  lg("p", [[0, "#77745d"], [0.5, "#66614b"], [1, "#4d4633"]]) + PLATE + PL + glow("gl", 7) + soft("s2", 5) +
  lg("ch", [[0, "#efe3c6"], [0.45, "#a8977a"], [0.55, "#6b5a42"], [1, "#b8a583"]], "d") + lg("lv", [[0, "#f3e8cd"], [0.5, "#a08e70"], [1, "#4a3a28"]], "h") +
  lg("br", [[0, "#8a6a35"], [1, "#4a3212"]], "d") + lg("ky", [[0, "#f0c870"], [1, "#a8742a"]], "h") + lg("rd", [[0, "#a8402a"], [0.6, "#8f3220"], [1, "#6d2214"]]) +
  rg("wo", [[0, "#5a2c08"], [1, "#2a1405"]]) + rg("w", [[0, "#ff9a2e", 0.32], [1, "#ff9a2e", 0]], `gradientUnits="userSpaceOnUse" cx="${name === "back" ? 123 : 181}" cy="148" r="110"`));

/** Each picture by the name of its file. */
export const PICTURES = {
  cabin,
  scope,
  apps,
  games,
  windows,
  media,
  bone,
  "bone-sun": boneSun,
  "bone-old": boneOld,
  "bone-tall": boneTall,
  "bone-wide": boneWide,
  orange,
  "orange-tall": orangeTall,
  "orange-wide": orangeWide,
  umber,
  green,
  red,
  timer,
  "bar-back": control("back", true, 15),
  "bar-lock-off": control("lock", false, 27),
  "bar-lock-on": control("lock", true, 27),
  "bar-mouse-off": control("mouse", false, 63),
  "bar-mouse-on": control("mouse", true, 63),
  "bar-quit": control("quit", false),
};

/** How many seconds the loop of each picture that moves lasts. */
export const LOOPS = { cabin: 12, scope: 12, games: 2, windows: 2, media: 4 };

/** The folder of the template the picture `name` is in: `images`, but for the two glasses of the meters, which are of their widget. */
export const folderOf = (name) => (["green", "red"].includes(name) ? "widgets/performance-meter" : "images");
