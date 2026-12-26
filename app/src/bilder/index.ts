import { DINGE as D1, WESEN as W1 } from './dinge';
import { DINGE2 } from './dinge2';
import { FIGUREN as F1, GRUND, HAARE, HAUT, type Bild, type Farben } from './figuren';
import { FIGUREN2 } from './figuren2';
import { BAUSTEINE as B1, WEITE as WE1 } from './karte';
import { BAUSTEINE2, WEITE2 } from './karte2';
import { ORTE as O1 } from './orte';
import { ORTE2 } from './orte2';
import { WESEN2 } from './wesen2';
export type { Bild, Farben };
export { GRUND, HAARE, HAUT };
/** Nach Gruppen zusammenstellen, damit alte und neue Bilder einer Gruppe beieinander stehen. */
const sammeln = (...l: Bild[][]) => { const a = l.flat(); return [...new Set(a.map((b) => b.g))].flatMap((g) => a.filter((b) => b.g === g)); };
export const FIGUREN = sammeln(F1, FIGUREN2);
export const WESEN = sammeln(W1, WESEN2);
export const ORTE = sammeln(O1, ORTE2);
export const DINGE = sammeln(D1, DINGE2);
export const BAUSTEINE = sammeln(B1, BAUSTEINE2);
/** Startbreite auf der Tafel. */
export const WEITE: Record<string, number> = { ...WE1, ...WEITE2 };
/** Alle Avatare, nach denen man im Codex wählen kann. */
export const AVATARE: Bild[] = [...FIGUREN, ...WESEN, ...ORTE, ...DINGE];
/** Ganze SVG-Datei zu einem Bild. */
export const svgText = (b: Bild, px = 512, c?: Farben, rund = false) => `<svg xmlns="http://www.w3.org/2000/svg" width="${px * (b.breit ?? 1)}" height="${px}" viewBox="0 0 ${200 * (b.breit ?? 1)} 200">${rund && !b.frei ? `<clipPath id="rund"><circle cx="100" cy="100" r="100"/></clipPath><g clip-path="url(#rund)">${b.svg(c)}</g>` : b.svg(c)}</svg>`;
const fertig = new Map<string, string>();
/** Dasselbe als Adresse für ein <img>, einmal gerechnet. */
export const svgUrl = (b: Bild, c?: Farben) => { const k = `${b.id}|${c?.bg ?? ''}|${c?.haut ?? ''}|${c?.haar ?? ''}`; let u = fertig.get(k); if (!u) fertig.set(k, (u = `data:image/svg+xml,${encodeURIComponent(svgText(b, 200, c))}`)); return u; };
