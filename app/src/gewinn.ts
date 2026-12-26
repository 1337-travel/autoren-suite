/** Was Amazon KDP für ein Buch auf Amazon.de zahlt. Nur Sätze, die Amazon selbst veröffentlicht, nichts Geschätztes.
 *  Geprüft auf den Hilfeseiten von KDP am 26.12.2026. */
export const STAND = '2026-12-26';
export const QUELLEN = {
  taschenbuch: 'https://kdp.amazon.com/de_DE/help/topic/G201834340',
  gebunden: 'https://kdp.amazon.com/de_DE/help/topic/GHT976ZKSKUXBB6H',
  schwelle: 'https://kdp.amazon.com/de_DE/help/topic/G201834330',
  lieferung: 'https://kdp.amazon.com/de_DE/help/topic/G200634500',
  ebook: 'https://kdp.amazon.com/de_DE/help/topic/G200634560',
};
export type Druckart = 'schwarz' | 'standard' | 'premium';
export type Satz = typeof SATZ;
export const SATZ = {
  mwst: 7,
  /** Ab diesem Listenpreis ohne Mehrwertsteuer gibt es beim gedruckten Buch den höheren Anteil */
  ab: 9.99, unten: 50, oben: 60,
  ebUnten: 35, ebOben: 70, ebVon: 2.69, ebBis: 12.99, mb: 0.12,
};
const cent = (v: number) => Math.round((v + 1e-9) * 100) / 100;
/** Breiter als 155,5 mm oder höher als 228,6 mm */
export const grossesFormat = (b: number, h: number) => b > 155.5 || h > 228.6;
type Zeile = { von: number; bis: number; fest: [number, number]; seite: [number, number] };
/** [normales, großes Format] in Euro */
const TB: Record<Druckart, Zeile[]> = {
  schwarz: [{ von: 24, bis: 110, fest: [2.05, 2.48], seite: [0, 0] }, { von: 111, bis: 828, fest: [0.75, 0.75], seite: [0.012, 0.016] }],
  standard: [{ von: 72, bis: 600, fest: [0.75, 0.75], seite: [0.024, 0.035] }],
  premium: [{ von: 24, bis: 41, fest: [2.85, 3.61], seite: [0, 0] }, { von: 42, bis: 828, fest: [0.75, 0.75], seite: [0.0525, 0.0715] }],
};
const HC: Record<Druckart, Zeile[]> = {
  schwarz: [{ von: 75, bis: 109, fest: [5.95, 6.35], seite: [0, 0] }, { von: 110, bis: 550, fest: [4.65, 4.65], seite: [0.012, 0.016] }],
  standard: [],
  premium: [{ von: 75, bis: 550, fest: [4.65, 4.65], seite: [0.057, 0.072] }],
};
export const grenzen = (art: 'taschenbuch' | 'gebunden', d: Druckart) => { const l = (art === 'gebunden' ? HC : TB)[d]; return l.length ? [l[0].von, l.at(-1)!.bis] as const : null; };
/** Druckkosten je Stück oder null, wenn Amazon das Buch so nicht druckt. */
export function druck(art: 'taschenbuch' | 'gebunden', d: Druckart, seiten: number, gross: boolean): number | null {
  const z = (art === 'gebunden' ? HC : TB)[d].find((x) => seiten >= x.von && seiten <= x.bis);
  const i = gross ? 1 : 0;
  return z ? cent(z.fest[i] + seiten * z.seite[i]) : null;
}
export const netto = (p: number, mwst: number) => cent(p / (1 + mwst / 100));
export type Rechnung = { netto: number; prozent: number; anteil: number; ab: number; bleibt: number };
/** Gedrucktes Buch: Anteil vom Preis ohne Mehrwertsteuer, danach gehen die Druckkosten ab. */
export function gedruckt(preis: number, kosten: number, s: Satz): Rechnung {
  const n = netto(preis, s.mwst);
  const prozent = n >= s.ab ? s.oben : s.unten;
  const anteil = cent((n * prozent) / 100);
  return { netto: n, prozent, anteil, ab: kosten, bleibt: cent(anteil - kosten) };
}
/** E-Book: Bei 70 % geht die Lieferung vor dem Teilen ab, bei 35 % kostet sie nichts. */
export function ebook(preis: number, mb: number, s: Satz): Rechnung {
  const n = netto(preis, s.mwst);
  const oben = preis >= s.ebVon && preis <= s.ebBis;
  const lief = oben ? Math.max(0.01, cent(mb * s.mb)) : 0;
  const prozent = oben ? s.ebOben : s.ebUnten;
  const bleibt = cent(((n - lief) * prozent) / 100);
  return { netto: n, prozent, anteil: bleibt, ab: lief, bleibt };
}
/** Niedrigster Ladenpreis, bei dem der Anteil die Druckkosten deckt. */
export function mindest(kosten: number, s: Satz): number {
  const a = kosten / (s.unten / 100);
  let p = Math.floor((a < s.ab ? a : Math.max(s.ab, kosten / (s.oben / 100))) * (1 + s.mwst / 100) * 100) / 100;
  while (gedruckt(p, kosten, s).bleibt < 0) p = cent(p + 0.01);
  return p;
}
/** Ab diesem Ladenpreis gibt es den höheren Anteil. */
export const sprung = (s: Satz) => Math.round(s.ab * (1 + s.mwst / 100) * 100) / 100;
