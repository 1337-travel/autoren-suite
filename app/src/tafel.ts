/** Karten auf der Tafel, die mit dem Buch verbunden bleiben, und fertige Tafeln zum Anfangen. */
import { api, toB64 } from './api';
import { AVATARE, BAUSTEINE, svgText, WEITE } from './bilder';
import { t } from './i18n';
import { find, get, manuscript, parentOf, project, scenes } from './store';
import { MODELS } from './structures';

const NUNITO = 6;
const FARBE: Record<string, [string, string]> = { figur: ['#dbe4ff', '#3b5bdb'], ort: ['#d3f9d8', '#2f9e44'], gegenstand: ['#fff3bf', '#e67700'], gruppe: ['#e5dbff', '#7048e8'], begriff: ['#fff3bf', '#e67700'], ereignis: ['#ffe3e3', '#c92a2a'], scene: ['#ffffff', '#495057'], leer: ['#f8f9fa', '#868e96'] };
const cut = (s: string, n: number) => (s.length > n ? `${s.slice(0, n - 1).trimEnd()} …` : s);
export const refArt = (r: string) => (r.startsWith('codex:') ? String(get().codex[r.slice(6)]?.kind ?? 'figur') : 'scene');
/** Was heute auf der Karte stehen soll. Null heißt: Den Eintrag gibt es nicht mehr. */
export function refText(r: string): string | null {
  const id = r.slice(r.indexOf(':') + 1);
  if (r.startsWith('codex:')) { const e = get().codex[id]; return e ? [e.name || '?', cut(String(e.summary || e.role || ''), 72)].filter(Boolean).join('\n') : null; }
  const n = find(id);
  return n && !n.trashed ? [n.title || '?', cut(String(n.synopsis ?? ''), 84)].filter(Boolean).join('\n') : null;
}
type P = { x: number; y: number; w?: number; h?: number };
const uid = () => Math.random().toString(36).slice(2, 12);
const label = (text: string, o: any = {}) => ({ text, fontSize: 16, fontFamily: NUNITO, strokeColor: '#1e1e1e', ...o });
const base = { roughness: 0, strokeWidth: 1.5, fillStyle: 'solid', roundness: { type: 3 } };
/** Karte zu einer Szene oder einem Codex-Eintrag. */
export function refCard(ref: string, p: P, id = uid()) {
  const [bg, line] = FARBE[refArt(ref)] ?? FARBE.leer;
  const text = refText(ref) ?? '?';
  return { type: 'rectangle', id, x: p.x, y: p.y, width: p.w ?? 210, height: p.h ?? 104, backgroundColor: bg, strokeColor: line, ...base, link: `https://autoren-suite.invalid/${ref}`, customData: { ref, text }, label: label(text, { fontSize: 15 }) } as any;
}
const card = (text: string, p: P, art = 'leer', o: any = {}) => ({ type: 'rectangle', id: uid(), x: p.x, y: p.y, width: p.w ?? 210, height: p.h ?? 92, backgroundColor: FARBE[art][0], strokeColor: FARBE[art][1], ...base, label: label(text, { fontSize: 15 }), ...o } as any);
/** Gezeichneter Baustein als Bild. Die Zeichnung selbst kommt beim Anlegen dazu, siehe `dateien`. */
export const stein = (id: string, x: number, y: number, w = WEITE[id] ?? 130, o: any = {}) => { const h = w / (zeichnung(id)?.breit ?? 1); return { type: 'image', id: uid(), fileId: id, status: 'saved', x: x - w / 2, y: y - h / 2, width: w, height: h, ...o } as any; };
export const zeichnung = (id: string) => BAUSTEINE.find((b) => b.id === id) ?? AVATARE.find((b) => b.id === id);
/** Zeichnungen zu den Bildern einer Tafel im Projekt ablegen: Bausteine als SVG, Codex-Bilder liegen schon da. */
export async function dateien(el: readonly any[], da: Record<string, any> = {}) {
  const f: Record<string, { sha: string; mime: string }> = { ...da };
  for (const e of el) {
    if (e.type !== 'image' || !e.fileId || f[e.fileId]) continue;
    const b = zeichnung(e.fileId);
    if (b) { const m = await api('media.add', { name: `${b.id}.svg`, mime: 'image/svg+xml', data: toB64(new TextEncoder().encode(svgText(b, 512, undefined, true))) }); f[e.fileId] = { sha: m.sha, mime: 'image/svg+xml' }; }
    else if (e.customData?.media) f[e.fileId] = { sha: e.customData.media, mime: 'image/png' };
  }
  return f;
}
/** Karten von Figuren und Orten bekommen ihr Bild aus dem Codex an die Ecke. Karte und Bild bewegen sich zusammen. */
export function mitBildern(el: any[]) {
  const oben: any[] = [];
  const l = el.map((e) => {
    const r = e.customData?.ref as string | undefined;
    const sha = r?.startsWith('codex:') ? get().codex[r.slice(6)]?.image : null;
    if (!sha) return e;
    const g = [uid()];
    oben.push({ type: 'image', id: uid(), fileId: `bild-${sha}`, status: 'saved', x: e.x - 20, y: e.y - 22, width: 56, height: 56, roundness: { type: 3 }, groupIds: g, customData: { media: sha } });
    return { ...e, groupIds: g };
  });
  return [...l, ...oben];
}
/** Kurzschrift in richtige Zeichenelemente umwandeln. `m` ist das nachgeladene Zeichenprogramm. */
export function wandeln(m: any, roh: any[]) {
  const l = m.convertToExcalidrawElements(roh, { regenerateIds: false }) as any[];
  const by = new Map(l.map((e) => [e.id, e]));
  for (const e of l) {
    if (e.type !== 'text') continue;
    const c = by.get(e.containerId);
    if (c?.groupIds?.length) e.groupIds = [...c.groupIds];
    // Die Handschrift ist beim Anlegen oft noch nicht geladen: Platz selbst ausrechnen, sonst fehlt der letzte Buchstabe
    if (e.customData?.mitte != null) { e.width = e.text.length * e.fontSize * 0.66; e.x = e.customData.mitte - e.width / 2; e.textAlign = 'center'; }
  }
  return l;
}
type Pt = [number, number];
/** Straßen, Flüsse, Grenzen und Flächen sind Linien: Man kann sie nachher an ihren Punkten ziehen. */
export const LINIEN: { id: string; name: string; o: any; p: Pt[]; flaeche?: boolean }[] = [
  { id: 'land', name: 'Land', flaeche: true, o: { strokeColor: '#8a7a5a', backgroundColor: '#efe3bd', strokeWidth: 2 }, p: [[0, 70], [60, 10], [160, 0], [240, 40], [270, 110], [220, 180], [120, 200], [40, 160], [0, 70]] },
  { id: 'wasser', name: 'Wasser', flaeche: true, o: { strokeColor: '#5f9bb0', backgroundColor: '#b7d8e3', strokeWidth: 2 }, p: [[0, 60], [70, 5], [180, 15], [240, 70], [200, 140], [90, 150], [10, 120], [0, 60]] },
  { id: 'wiese', name: 'Wiese', flaeche: true, o: { strokeColor: 'transparent', backgroundColor: '#cbd9a2', strokeWidth: 1 }, p: [[0, 50], [80, 0], [190, 20], [220, 90], [130, 140], [30, 120], [0, 50]] },
  { id: 'fluss', name: 'Fluss', o: { strokeColor: '#7fb4c8', strokeWidth: 9 }, p: [[0, 0], [60, 40], [90, 110], [170, 130], [230, 200]] },
  { id: 'strasse', name: 'Straße', o: { strokeColor: '#a5835a', strokeWidth: 5 }, p: [[0, 60], [80, 20], [160, 60], [250, 30]] },
  { id: 'pfad', name: 'Pfad', o: { strokeColor: '#8a4a35', strokeWidth: 3.5, strokeStyle: 'dashed' }, p: [[0, 60], [70, 20], [150, 70], [240, 40]] },
  { id: 'grenze', name: 'Grenze', o: { strokeColor: '#b8403a', strokeWidth: 3, strokeStyle: 'dotted' }, p: [[0, 0], [80, 30], [150, 10], [240, 50]] },
];
export const linie = (id: string, x: number, y: number, pts?: Pt[], o: any = {}) => { const l = LINIEN.find((z) => z.id === id)!; const q = pts ?? l.p; const [x0, y0] = q[0]; const p = q.map(([a, b]) => [a - x0, b - y0]); const xs = p.map((z) => z[0]); const ys = p.map((z) => z[1]); return { type: 'line', id: uid(), x: x + x0, y: y + y0, width: Math.max(...xs) - Math.min(...xs), height: Math.max(...ys) - Math.min(...ys), points: p, roughness: 0, fillStyle: 'solid', roundness: { type: 2 }, ...l.o, ...o } as any; };
/** Eine zufällige Küste um den Nullpunkt: grobe Buchten, darüber feine Zacken. Dieselbe Zahl gibt immer dasselbe Land. */
export function kueste(zahl: number, rx: number, ry: number, n = 96, wild = 1): Pt[] {
  let a = (Math.floor(zahl) % 2147483646) + 1;
  const z = () => { a = (a * 16807) % 2147483647; return a / 2147483647; };
  for (let i = 0; i < 5; i++) z();
  const w = [2, 3, 4, 5, 7, 9, 13, 19].map((f, i) => ({ f, s: (0.15 * wild / (1 + i * 0.55)) * (0.6 + z() * 0.8), p: z() * 6.283 }));
  const o: Pt[] = Array.from({ length: n }, (_, i) => { const t = (i / n) * 6.2832; const r = 0.86 + w.reduce((s2, x) => s2 + x.s * Math.sin(t * x.f + x.p), 0) + (z() - 0.5) * 0.045; return [Math.round(rx * r * Math.cos(t) * 10) / 10, Math.round(ry * r * Math.sin(t) * 10) / 10]; });
  return [...o, o[0]];
}
/** Verkleinert eine Küste so weit, dass sie mit ihren Linien im Rahmen bleibt. */
const passend = (p: Pt[], x: number, y: number): Pt[] => { const k = Math.min(1, x / Math.max(...p.map((q) => Math.abs(q[0]))), y / Math.max(...p.map((q) => Math.abs(q[1])))); return p.map((q) => [q[0] * k, q[1] * k]); };
/** Land mit Küstenlinien im Wasser, wie auf alten Karten. Alles hängt zusammen und lässt sich gemeinsam verschieben. */
const land = (p: Pt[], x: number, y: number, o: any = {}) => {
  const g = [uid()];
  const aussen = (d: number): Pt[] => p.map((q, i) => { const a = p[(i - 2 + p.length - 1) % (p.length - 1)]; const b = p[(i + 2) % (p.length - 1)]; const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1; return [Math.round((q[0] + ((b[1] - a[1]) / l) * d) * 10) / 10, Math.round((q[1] - ((b[0] - a[0]) / l) * d) * 10) / 10]; });
  return [...[30, 20, 10].map((d, i) => linie('land', x, y, aussen(d), { roundness: { type: 2 }, backgroundColor: 'transparent', strokeColor: '#6f8f92', strokeWidth: [0.8, 1.1, 1.5][i], opacity: [45, 60, 80][i], groupIds: g })), linie('land', x, y, p, { roundness: null, strokeColor: '#4a3a30', strokeWidth: 3, groupIds: g, ...o })];
};
/** Pergament mit Rahmen und Ecken, das hinter allem liegt. */
const blatt = (w: number, art = 'karte-seekarte') => { const h = w / 1.6; return [stein(art, w / 2, h / 2, w, { locked: true }), stein('karte-rahmen', w / 2, h / 2, w, { locked: true })]; };
/** Ortsname in Handschrift, um den Punkt x zentriert. */
export const name = (text: string, x: number, y: number, size = 24, o: any = {}) => ({ type: 'text', id: uid(), x: x - text.length * size * 0.26, y, text, fontSize: size, fontFamily: 5, strokeColor: '#4a3a30', customData: { mitte: x }, ...o } as any);
export const meer = (w: number, h: number) => ({ type: 'rectangle', id: uid(), x: 0, y: 0, width: w, height: h, backgroundColor: '#c3dde6', strokeColor: '#8a7a5a', fillStyle: 'solid', strokeWidth: 4, roughness: 0, locked: true } as any);
const head = (text: string, x: number, y: number, size = 22) => ({ type: 'text', x, y, text, fontSize: size, fontFamily: NUNITO, strokeColor: '#1e1e1e' } as any);
const rect = (x: any) => ({ x: x.x, y: x.y, w: x.width, h: x.height, cx: x.x + x.width / 2, cy: x.y + x.height / 2 });
/** Freier Platz für eine neue Karte: so nah wie möglich an der Bildmitte, ohne Karten, Text oder Pfeile zu verdecken. */
export function free(el: readonly any[], w: number, h: number, view: { x: number; y: number; w: number; h: number }): { x: number; y: number } {
  const hit = (x: number, y: number) => el.some((e) => {
    if (e.isDeleted || e.type === 'frame') return false;
    if (!e.points) return x < e.x + e.width + 22 && x + w + 22 > e.x && y < e.y + e.height + 22 && y + h + 22 > e.y;
    return (e.points as number[][]).some(([ax, ay], i, l) => { const [bx, by] = l[i + 1] ?? [ax, ay]; for (let k = 0; k <= 16; k++) { const px = e.x + ax + ((bx - ax) * k) / 16; const py = e.y + ay + ((by - ay) * k) / 16; if (px > x - 8 && px < x + w + 8 && py > y - 8 && py < y + h + 8) return true; } return false; });
  });
  const [cx, cy] = [view.x + (view.w - w) / 2, view.y + (view.h - h) / 2];
  const inside = (x: number, y: number) => x >= view.x && y >= view.y && x + w <= view.x + view.w && y + h <= view.y + view.h;
  const l: { x: number; y: number; d: number }[] = [];
  for (let i = -40; i <= 40; i++) for (let j = -40; j <= 40; j++) { const [x, y] = [cx + i * 32, cy + j * 32]; l.push({ x, y, d: Math.hypot(i, j) + (inside(x, y) ? 0 : 1000) }); }
  l.sort((a, b) => a.d - b.d);
  return l.find((p) => !hit(p.x, p.y)) ?? { x: cx, y: cy };
}
/** Pfeil von Rand zu Rand, an beiden Karten befestigt. */
export function arrow(a: any, b: any, text = '', o: any = {}) {
  const [p, q] = [rect(a), rect(b)];
  const [dx, dy] = [q.cx - p.cx, q.cy - p.cy];
  const edge = (r: typeof p, s: number) => { const k = Math.min((r.w / 2 + 7) / Math.max(1, Math.abs(dx)), (r.h / 2 + 7) / Math.max(1, Math.abs(dy))); return [r.cx + s * dx * k, r.cy + s * dy * k]; };
  const [x1, y1] = edge(p, 1);
  const [x2, y2] = edge(q, -1);
  return { type: 'arrow', x: x1, y: y1, width: x2 - x1, height: y2 - y1, points: [[0, 0], [x2 - x1, y2 - y1]], strokeColor: '#495057', strokeWidth: 1.5, roughness: 0, start: { id: a.id }, end: { id: b.id }, ...(text ? { label: label(text, { fontSize: 14 }) } : {}), ...o } as any;
}
const ring = (n: number, r: number, i: number, cx = 0, cy = 0) => { const w = (i / n) * Math.PI * 2 - Math.PI / 2; return { x: cx + Math.cos(w) * r * 1.35, y: cy + Math.sin(w) * r }; };
const schnitt = (a: P, b: P, c: P, d: P) => { const o = (p: P, q: P, r: P) => Math.sign((q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)); return o(a, b, c) * o(a, b, d) < 0 && o(c, d, a) * o(c, d, b) < 0; };
/** Läuft die Linie von a nach b durch die Karte bei c? */
const trifft = (a: P, b: P, c: P) => { for (let k = 1; k < 24; k++) if (Math.abs(a.x + ((b.x - a.x) * k) / 24 - c.x) < 115 && Math.abs(a.y + ((b.y - a.y) * k) / 24 - c.y) < 62) return true; return false; };
/** Reihenfolge im Kreis, bei der sich die wenigsten Pfeile kreuzen und keiner durch eine Karte läuft. */
export function kreis(ids: string[], e: [string, string][]): Map<string, P> {
  const n = ids.length;
  if (n < 2) return new Map(ids.map((i) => [i, { x: 0, y: 0 }]));
  const r = Math.max(230, n * 48);
  const slots = Array.from({ length: n }, (_x, i) => { const p = ring(n, r, i); return { x: p.x * 1.55, y: p.y }; });
  const ix = new Map(ids.map((i, k) => [i, k]));
  const ed = e.map(([a, b]) => [ix.get(a)!, ix.get(b)!]);
  const cost = (o: number[]) => {
    const at = (k: number) => slots[o[k]];
    let c = 0;
    ed.forEach(([a, b], i) => {
      c += Math.hypot(at(a).x - at(b).x, at(a).y - at(b).y) / 4000;
      for (let k = 0; k < n; k++) if (k !== a && k !== b && trifft(at(a), at(b), at(k))) c += 20;
      for (let j = i + 1; j < ed.length; j++) { const [x, y] = ed[j]; if (x !== a && x !== b && y !== a && y !== b && schnitt(at(a), at(b), at(x), at(y))) c += 1; }
    });
    return c;
  };
  const o = ids.map((_i, k) => k);
  let best = cost(o);
  for (let runde = 0; runde < 20; runde++) {
    let besser = false;
    for (let i = 0; i < n; i++) for (let j = i + 1; j < n; j++) { [o[i], o[j]] = [o[j], o[i]]; const c = cost(o); if (c < best - 1e-9) { best = c; besser = true; } else [o[i], o[j]] = [o[j], o[i]]; }
    if (!besser) break;
  }
  return new Map(ids.map((i, k) => [i, slots[o[k]]]));
}
const kinWort = (x: any) => (x.kin ? t(({ eltern: 'Elternteil von', kind: 'Kind von', paar: 'Paar', geschwister: 'Geschwister' } as Record<string, string>)[x.kin] ?? '') : '');
export type Tafel = { id: string; name: string; text: string; g: 'karte' | 'denken' | 'buch'; make: () => any[] };
let LEER = Number((globalThis as any).__kueste) || Date.now() % 100000; // __kueste: feste Küste für Tests und Filme
/** Nächstes Mal eine andere Küste für die leere Karte. */
export const neueKueste = () => { LEER = Math.floor(Math.random() * 1e6); };
export const TAFELN: Tafel[] = [
  { id: 'reich', g: 'karte', name: 'Ein ganzes Reich', text: 'Alte Landkarte auf Pergament, mit Gebirge, Wäldern, Städten und Straßen. Schieb alles hin, wo du es brauchst.', make: () => [
    ...blatt(1600),
    ...land(kueste(45, 700, 440, 120, 0.8), 790, 515, { backgroundColor: '#ecdfb4' }),
    linie('wiese', 0, 0, [[430, 610], [560, 520], [760, 560], [800, 700], [640, 780], [470, 740], [430, 610]], { opacity: 70 }), linie('wiese', 0, 0, [[940, 560], [1100, 510], [1240, 600], [1160, 760], [980, 740], [940, 560]], { opacity: 70 }),
    linie('fluss', 0, 0, [[700, 330], [680, 430], [760, 520], [740, 640], [850, 740], [858, 846]]),
    stein('karte-kette', 660, 290, 330), stein('karte-zacke', 850, 270, 150), stein('karte-vulkan-aktiv', 1140, 300, 200), stein('karte-drache-flug', 985, 210, 170),
    stein('karte-nadelhain', 450, 460, 250), stein('karte-laubwald', 1130, 640, 190), stein('karte-laubwald', 1030, 700, 160), stein('karte-teich', 480, 720, 140),
    linie('strasse', 0, 0, [[590, 650], [680, 615], [752, 600], [830, 580], [900, 510]]), linie('strasse', 0, 0, [[900, 510], [1090, 470], [1240, 500], [1350, 470]]), linie('pfad', 0, 0, [[930, 480], [980, 400], [1090, 370]]), linie('pfad', 0, 0, [[590, 650], [545, 610], [500, 580]]), linie('pfad', 0, 0, [[620, 690], [660, 760], [700, 790]]),
    stein('karte-bruecke', 752, 602, 84), stein('karte-schloss', 900, 450, 170), stein('karte-grossstadt', 590, 640, 170), stein('karte-hafen', 1410, 455, 150), stein('karte-dorf', 1040, 780, 120), stein('karte-turm', 340, 420, 80), stein('karte-ruine', 710, 790, 95),
    stein('karte-schlange', 170, 830, 200), stein('karte-galeone', 1485, 680, 140), stein('karte-leuchtturm', 1290, 700, 100), stein('karte-windrose', 1435, 845, 190), stein('karte-wellen', 120, 560, 100), stein('karte-wellen', 1450, 240, 100),
    stein('karte-band', 250, 130, 360), name(t('Mein Reich'), 250, 96, 34),
    name(t('Königsburg'), 900, 535), name(t('Altstadt'), 590, 722), name(t('Hafen'), 1390, 530), name(t('Graues Gebirge'), 640, 402, 26), name(t('Finsterwald'), 450, 572, 22), name(t('Feuerberg'), 1160, 402, 22), name(t('Hinterdorf'), 1040, 836, 20),
  ] },
  { id: 'insel', g: 'karte', name: 'Schatzinsel', text: 'Eine kleine Insel mit Weg, Höhle und Schatz.', make: () => [
    ...blatt(1200),
    ...land(kueste(9, 420, 270, 100, 0.9), 590, 400, { backgroundColor: '#ecdfb4' }),
    linie('wiese', 0, 0, [[360, 380], [470, 270], [650, 280], [770, 340], [710, 480], [530, 500], [400, 480], [360, 380]], { opacity: 70 }),
    stein('karte-zacke', 620, 270, 160), stein('karte-palme', 370, 300, 120), stein('karte-palme', 740, 500, 110), stein('karte-dschungel', 480, 370, 150), stein('karte-hoehle', 790, 330, 110),
    linie('pfad', 0, 0, [[370, 520], [460, 500], [540, 450], [650, 450], [740, 400], [790, 370]]), stein('karte-zelt', 370, 490, 110), stein('karte-kreuz', 830, 410, 60), stein('karte-schatz', 870, 350, 70),
    stein('karte-galeone', 140, 590, 140), stein('karte-krake', 1040, 600, 150), stein('karte-windrose', 1060, 160, 150), stein('karte-totenkopf', 130, 330, 70), stein('karte-band', 230, 110, 300), name(t('Die Insel'), 230, 80, 30),
  ] },
  { id: 'ort', g: 'karte', name: 'Dorf oder Stadtviertel', text: 'Straßen, Häuser, Kirche und Fluss, für alles, was zu Fuß erreichbar ist.', make: () => [
    { ...meer(1200, 800), backgroundColor: '#e4ecc9' }, linie('fluss', 0, 0, [[0, 140], [220, 190], [380, 330], [620, 360], [840, 470], [1200, 480]], { strokeWidth: 26 }),
    linie('strasse', 0, 0, [[120, 800], [260, 620], [480, 520], [600, 365], [700, 200], [900, 100]], { strokeWidth: 12, strokeColor: '#d6c293' }), linie('strasse', 0, 0, [[480, 520], [700, 610], [960, 640], [1200, 620]], { strokeWidth: 12, strokeColor: '#d6c293' }),
    stein('karte-bruecke', 602, 362, 110), stein('karte-kirche', 420, 440, 150), ...[[250, 520], [330, 590], [560, 600], [650, 520], [780, 560], [860, 690], [980, 560], [640, 700]].map(([x, y]) => stein('karte-haus', x, y, 84)),
    ...[[620, 210], [760, 260], [820, 160]].map(([x, y]) => stein('karte-haus', x, y, 84)), stein('karte-muehle', 180, 330, 120), stein('karte-burg', 1010, 190, 170), stein('karte-laubwald', 330, 130, 160), stein('karte-laubwald', 1080, 350, 150), stein('karte-laubbaum', 480, 660, 70), stein('karte-laubbaum', 900, 570, 70), stein('karte-friedhof', 290, 420, 80), stein('karte-kompass', 1100, 720, 120),
    name(t('Marktplatz'), 540, 535, 22), name(t('Alte Mühle'), 180, 395, 20), name(t('Burgberg'), 1010, 270, 22),
  ] },
  { id: 'leerkarte', g: 'karte', name: 'Leere Landkarte', text: 'Pergament, Meer und eine Küste, jedes Mal eine andere. Alles andere setzt du selbst.', make: () => [...blatt(1600), ...land(passend(kueste(LEER, 620, 380, 120), 660, 385), 800, 500, { backgroundColor: '#ecdfb4' }), stein('karte-windrose', 1450, 840, 200)] },
  { id: 'netz', g: 'buch', name: 'Figurennetz', text: 'Wer steht zu wem? Nimmt deine Figuren und Beziehungen aus dem Codex.', make: () => {
    const f = Object.entries(get().codex).filter(([, e]) => (e.kind ?? 'figur') === 'figur').slice(0, 16);
    if (!f.length) {
      const m = card(t('Hauptfigur'), { x: -105, y: -46 }, 'figur');
      const o = [t('Wen sie liebt'), t('Wem sie misstraut'), t('Gegenspieler'), t('Wer ihr hilft'), t('Familie')].map((n, i) => { const p = ring(5, 270, i); return card(n, { x: p.x - 105, y: p.y - 46 }, 'figur'); });
      return [m, ...o, ...o.map((x) => arrow(m, x))];
    }
    const rel = Object.values(get().relations).filter((x: any) => x.a !== x.b && f.some(([i]) => i === x.a) && f.some(([i]) => i === x.b));
    // Verbundene Figuren stehen im Kreis, die übrigen in einer Reihe darunter
    const im = f.map(([i]) => i).filter((i) => rel.some((x: any) => x.a === i || x.b === i));
    const lone = f.map(([i]) => i).filter((i) => !im.includes(i));
    const p = kreis(im, rel.map((x: any) => [x.a, x.b]));
    const unten = Math.max(0, ...[...p.values()].map((q) => q.y)) + (im.length ? 190 : 0);
    lone.forEach((i, k) => { const z = Math.floor(k / 5); const l = Math.min(5, lone.length - z * 5); p.set(i, { x: ((k % 5) - (l - 1) / 2) * 250, y: unten + z * 140 }); });
    const c = Object.fromEntries(f.map(([i]) => [i, refCard(`codex:${i}`, { x: p.get(i)!.x - 105, y: p.get(i)!.y - 52 })]));
    return [...Object.values(c), ...rel.map((x: any) => arrow(c[x.a], c[x.b], x.label || kinWort(x), ['paar', 'geschwister'].includes(x.kin) ? { endArrowhead: null } : {}))];
  } },
  { id: 'szenen', g: 'buch', name: 'Szenenwand', text: 'Alle Szenen als Karten, Spalte für Spalte nach Kapiteln.', make: () => {
    const m = manuscript();
    const l = m ? scenes([m]).filter((n) => n.kind === 'scene').slice(0, 160) : [];
    if (!l.length) return [t('Idee'), t('Geplant'), t('Geschrieben'), t('Überarbeitet')].flatMap((n, i) => [head(n, i * 260, 0), card(t('Szene'), { x: i * 260, y: 46 }, 'scene')]);
    const o: any[] = [];
    let ch = '';
    let x = -260;
    let y = 0;
    for (const n of l) { let c = parentOf(n.id); while (c && c.kind !== 'chapter') c = parentOf(c.id); if (!o.length || (c?.id ?? '') !== ch) { ch = c?.id ?? ''; x += 260; y = 46; o.push(head(cut(c?.title ?? t('Ohne Kapitel'), 24), x, 0, 19)); } o.push(refCard(`scene:${n.id}`, { x, y, w: 230, h: 100 })); y += 116; }
    return o;
  } },
  { id: 'akte', g: 'buch', name: 'Drei Akte', text: 'Anfang, Mitte, Schluss mit den Wendepunkten dazwischen.', make: () => {
    const A: [string, string[]][] = [[t('Erster Akt'), [t('Ausgangslage'), t('Auslösendes Ereignis'), t('Erster Wendepunkt')]], [t('Zweiter Akt'), [t('Erste Zuspitzung'), t('Mittelpunkt'), t('Zweite Zuspitzung'), t('Zweiter Wendepunkt')]], [t('Dritter Akt'), [t('Letzter Anlauf'), t('Höhepunkt'), t('Neue Ordnung')]]];
    const o: any[] = [];
    let last: any = null;
    A.forEach(([n, l], i) => { o.push(head(n, i * 330, 0)); l.forEach((s, k) => { const c = card(s, { x: i * 330, y: 50 + k * 140, w: 240 }, i === 1 ? 'gruppe' : 'figur'); o.push(c); if (last) o.push(arrow(last, c)); last = c; }); });
    return o;
  } },
  { id: 'heldenreise', g: 'buch', name: 'Heldenreise', text: 'Die Stationen im Kreis, vom Aufbruch bis zur Rückkehr.', make: () => {
    const b = MODELS.find((m) => m.id === 'heldenreise')!.beats;
    const l = b.map((x, i) => { const p = ring(b.length, 430, i); return card(`${i + 1}. ${t(x.t)}`, { x: p.x - 105, y: p.y - 40, h: 80 }, i < b.length / 4 ? 'ort' : i < b.length * 0.75 ? 'gruppe' : 'figur'); });
    return [head(project().title || t('Dein Buch'), -90, -16, 28), ...l, ...l.map((c, i) => arrow(c, l[(i + 1) % l.length]))];
  } },
  { id: 'mindmap', g: 'denken', name: 'Mindmap', text: 'Dein Buch in der Mitte, Gedanken drumherum.', make: () => {
    const m = card(project().title || t('Dein Buch'), { x: -130, y: -50, w: 260, h: 100 }, 'ereignis');
    const l = [t('Figuren'), t('Orte'), t('Worum geht es wirklich?'), t('Bilder und Stimmungen'), t('Konflikte'), t('Offene Fragen')].map((n, i) => { const p = ring(6, 280, i); return card(n, { x: p.x - 105, y: p.y - 36, h: 72 }, (['figur', 'ort', 'gruppe', 'gegenstand', 'ereignis', 'leer'] as const)[i]); });
    const zeichen = ['karte-krone', 'karte-nadel', 'karte-herz', 'karte-idee', 'karte-blitz', 'karte-frage'];
    return [m, ...l, ...l.map((x) => arrow(m, x, '', { endArrowhead: null })), ...l.map((x, i) => stein(zeichen[i], x.x + 6, x.y + 4, 46))];
  } },
  { id: 'folge', g: 'denken', name: 'Ursache und Wirkung', text: 'Weil das geschieht, passiert jenes. So findest du Lücken in der Handlung.', make: () => {
    const l = [t('Was geschieht zuerst?'), t('Deshalb …'), t('Aber dann …'), t('Deshalb …'), t('Aber dann …'), t('Deshalb …')].map((n, i) => card(n, { x: (i % 3) * 370, y: Math.floor(i / 3) * 210, w: 230 }, i % 2 ? 'gegenstand' : 'figur'));
    return [...l, ...l.slice(1).map((c, i) => arrow(l[i], c, i % 2 ? t('aber') : t('deshalb')))];
  } },
];
/** Karten beim Öffnen auf den Stand des Buchs bringen. Selbst geänderte Texte bleiben. */
export function fresh(el: any[]): { el: any[]; changed: boolean } {
  let changed = false;
  const by = new Map(el.map((e) => [e.id, e]));
  for (const e of el) {
    const r = e.customData?.ref;
    if (!r || e.type !== 'rectangle') continue;
    const now = refText(r);
    const tx = (e.boundElements ?? []).map((b: any) => by.get(b.id)).find((x: any) => x?.type === 'text');
    if (!now || !tx || now === e.customData.text || (tx.originalText ?? tx.text) !== e.customData.text) continue;
    tx.originalText = now;
    tx.text = now;
    e.customData = { ...e.customData, text: now };
    changed = true;
  }
  return { el, changed };
}
/** Pfeile zwischen zwei Figurenkarten, zu denen es im Codex noch keine Beziehung gibt. */
export function newTies(el: readonly any[]): { a: string; b: string; label: string }[] {
  const by = new Map(el.filter((e) => !e.isDeleted).map((e) => [e.id, e]));
  const of = (b: any) => { const r = by.get(b?.elementId)?.customData?.ref as string | undefined; return r?.startsWith('codex:') ? r.slice(6) : null; };
  const rel = Object.values(get().relations);
  const o: { a: string; b: string; label: string }[] = [];
  for (const e of by.values()) {
    if (e.type !== 'arrow') continue;
    const [a, b] = [of(e.startBinding), of(e.endBinding)];
    if (!a || !b || a === b || !get().codex[a] || !get().codex[b] || rel.some((r: any) => (r.a === a && r.b === b) || (r.a === b && r.b === a)) || o.some((x) => (x.a === a && x.b === b) || (x.a === b && x.b === a))) continue;
    o.push({ a, b, label: (e.boundElements ?? []).map((x: any) => by.get(x.id)).find((x: any) => x?.type === 'text')?.originalText ?? '' });
  }
  return o;
}
