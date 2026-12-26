import { DINGE as D1, WESEN as W1 } from './objects';
import { DINGE2 } from './objects2';
import { FIGUREN as F1, GRUND, HAARE, HAUT, type Bild, type Farben } from './characters';
import { FIGUREN2 } from './characters2';
import { BAUSTEINE as B1, WEITE as WE1 } from './map';
import { BAUSTEINE2, WEITE2 } from './map2';
import { ORTE as O1 } from './places';
import { ORTE2 } from './places2';
import { WESEN2 } from './creatures2';
export type { Bild, Farben };
export { GRUND, HAARE, HAUT };
/** Put together by groups so that old and new images of a group stand together. */
const sammeln = (...l: Bild[][]) => { const a = l.flat(); return [...new Set(a.map((b) => b.g))].flatMap((g) => a.filter((b) => b.g === g)); };
export const FIGUREN = sammeln(F1, FIGUREN2);
export const WESEN = sammeln(W1, WESEN2);
export const ORTE = sammeln(O1, ORTE2);
export const DINGE = sammeln(D1, DINGE2);
export const BAUSTEINE = sammeln(B1, BAUSTEINE2);
/** Start width on the board. */
export const WEITE: Record<string, number> = { ...WE1, ...WEITE2 };
/** All avatars that you can choose from in the codex. */
export const AVATARE: Bild[] = [...FIGUREN, ...WESEN, ...ORTE, ...DINGE];
/** Whole SVG file to an image. */
export const svgText = (b: Bild, px = 512, c?: Farben, rund = false) => `<svg xmlns="http://www.w3.org/2000/svg" width="${px * (b.breit ?? 1)}" height="${px}" viewBox="0 0 ${200 * (b.breit ?? 1)} 200">${rund && !b.frei ? `<clipPath id="rund"><circle cx="100" cy="100" r="100"/></clipPath><g clip-path="url(#rund)">${b.svg(c)}</g>` : b.svg(c)}</svg>`;
const fertig = new Map<string, string>();
/** The same as an address for a <img>, once calculated. */
export const svgUrl = (b: Bild, c?: Farben) => { const k = `${b.id}|${c?.bg ?? ''}|${c?.haut ?? ''}|${c?.haar ?? ''}`; let u = fertig.get(k); if (!u) fertig.set(k, (u = `data:image/svg+xml,${encodeURIComponent(svgText(b, 200, c))}`)); return u; };
