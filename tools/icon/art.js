// The app icon, as SVG. A brass O in front of a green safety-paper check (2.2:1, like a real
// check), on the app's steel; a cream tick stands in front on the check's left end. The check
// keeps its real layout: address top left, $ top right, signature bottom right.
// Design notes: docs/design/app-icon.md. Rendered by tools/make_icons.py via render.html.
//
// art(finish, layer):
//   finish 'brass' (gradients, paper texture, shadows) for 128 pt and up,
//          'flat'  (one tone per part) for 16 and 32 pt.
//   layer  false: the macOS tile, 824 px body centred in 1024, transparent corners.
//          true:  full-bleed square for Icon Composer, which masks it itself (macOS 26).

const STEEL = '#2f3b36', GREEN = '#3f9a63', CREAM = '#f3e6bd';
const BAR = "font-family:'Barlow SC';font-weight:700";

const tick = (x, y, s, c, w) =>
  `<path d="M${x} ${y} l${0.42 * s} ${0.42 * s} l${0.68 * s} ${-0.84 * s}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round"/>`;
const sig = (x, y, c, w, k) =>
  `<path d="M${x} ${y} c${30 * k} ${-70 * k} ${62 * k} ${-70 * k} ${72 * k} ${-12 * k} s${44 * k} ${44 * k} ${74 * k} ${-12 * k} s${54 * k} ${-24 * k} ${96 * k} ${2 * k}" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round"/>`;
const FINISHES = {
  brass: {
    defs: `<linearGradient id="tile" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3d4d46"/><stop offset="1" stop-color="#1f2924"/></linearGradient>
      <linearGradient id="brass" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f6e3a4"/><stop offset=".45" stop-color="#c99b45"/><stop offset=".7" stop-color="#e9c977"/><stop offset="1" stop-color="#9c7330"/></linearGradient>
      <linearGradient id="paper" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#52ad75"/><stop offset="1" stop-color="#3a8f5c"/></linearGradient>
      <pattern id="wave" width="40" height="20" patternUnits="userSpaceOnUse"><path d="M0 10 q10-8 20 0 t20 0" fill="none" stroke="#2c6e45" stroke-width="2" opacity=".5"/></pattern>
      <filter id="shadow" filterUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024"><feDropShadow dx="0" dy="10" stdDeviation="12" flood-color="#000" flood-opacity=".4"/></filter>`,
    tile: 'url(#tile)', gap: '#2e3b35', ring: 'url(#brass)', paper: 'url(#paper)',
    shadow: 'filter="url(#shadow)"', texture: true,
  },
  flat: { defs: '', tile: STEEL, gap: STEEL, ring: '#e6c677', paper: GREEN, shadow: '', texture: false },
};

// Geometry on the 1024 canvas.
const CHECK = { x: 140, y: 342, w: 744, h: 340 };
const O = { cx: 512, cy: 512, r: 200, w: 100 };

function art(finish, layer) {
  const f = FINISHES[finish];
  const c = CHECK;
  const ground = layer
    ? `<rect x="0" y="0" width="1024" height="1024" fill="${f.tile}"/>`
    : `<rect x="100" y="100" width="824" height="824" rx="185" fill="${f.tile}"/>`;
  const texture = f.texture ? `<rect x="${c.x}" y="${c.y}" width="${c.w}" height="${c.h}" rx="26" fill="url(#wave)"/>` : '';
  const body = `${ground}
    <rect x="${c.x}" y="${c.y}" width="${c.w}" height="${c.h}" rx="26" fill="${f.paper}" ${f.shadow}/>${texture}
    <g fill="${CREAM}" opacity=".6"><rect x="170" y="370" width="124" height="12" rx="6"/><rect x="170" y="396" width="98" height="12" rx="6"/><rect x="170" y="422" width="112" height="12" rx="6"/></g>
    <text x="830" y="482" text-anchor="middle" font-size="128" style="${BAR}" fill="${CREAM}">$</text>
    <rect x="166" y="548" width="692" height="14" rx="7" fill="${CREAM}" opacity=".7"/>
    ${sig(688, 630, CREAM, 15, 0.7)}
    <rect x="660" y="648" width="198" height="6" rx="3" fill="${CREAM}" opacity=".5"/>
    <circle cx="${O.cx}" cy="${O.cy}" r="${O.r}" fill="none" stroke="${f.gap}" stroke-width="${O.w + 32}"/>
    <circle cx="${O.cx}" cy="${O.cy}" r="${O.r}" fill="none" stroke="${f.ring}" stroke-width="${O.w}" ${f.shadow}/>
    ${tick(150, 584, 118, f.gap, 118 * 0.3 + 34)}${tick(150, 584, 118, CREAM, 118 * 0.3)}`;
  // The layer shows the 824 body across the whole canvas.
  const viewBox = layer ? '100 100 824 824' : '0 0 1024 1024';
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${viewBox}" width="100%" height="100%"><defs>${f.defs}</defs>${body}</svg>`;
}

if (typeof window !== 'undefined') window.art = art;
