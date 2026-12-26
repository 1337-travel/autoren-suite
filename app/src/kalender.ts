import { getLang, t } from './i18n';
import { get, useStore } from './store';
/** Eigene Zeitrechnung für erfundene Welten. Daten stehen überall als „Jahr-Monat-Tag“, nur die Bedeutung der Zahlen wechselt. */
export type Cal = { on?: boolean; name?: string; months: { name: string; days: number }[]; week?: string[]; era?: string; leapEvery?: number; leapMonth?: number; leapDays?: number };
export const PRESETS: [string, () => Cal][] = [
  ['Zwölf Monde zu dreißig Tagen', () => ({ on: true, months: ['Erster Mond', 'Zweiter Mond', 'Dritter Mond', 'Vierter Mond', 'Fünfter Mond', 'Sechster Mond', 'Siebter Mond', 'Achter Mond', 'Neunter Mond', 'Zehnter Mond', 'Elfter Mond', 'Zwölfter Mond'].map((n) => ({ name: t(n), days: 30 })), week: [] })],
  ['Dreizehn Monde zu achtundzwanzig Tagen', () => ({ on: true, months: Array.from({ length: 13 }, (_, i) => ({ name: t('{0}. Mond', i + 1), days: 28 })), week: [] })],
  ['Vier Jahreszeiten zu neunzig Tagen', () => ({ on: true, months: ['Frühling', 'Sommer', 'Herbst', 'Winter'].map((n) => ({ name: t(n), days: 90 })), week: [] })],
];
export const cal = (): Cal | null => { const c = get().settings.kalender as Cal | undefined; return c?.on && c.months?.length ? c : null; };
export const useCal = (): Cal | null => { const c = useStore((s) => s.settings.kalender) as Cal | undefined; return c?.on && c.months?.length ? c : null; };
const parts = (d?: string | null): [number, number, number] | null => { const m = /^(-?\d+)-(\d+)-(\d+)/.exec(d ?? ''); return m ? [+m[1], +m[2], +m[3]] : null; };
const leaps = (c: Cal, y: number) => (c.leapEvery && c.leapEvery > 0 ? Math.floor((y - 1) / c.leapEvery) : 0);
const isLeap = (c: Cal, y: number) => !!c.leapEvery && c.leapEvery > 0 && ((y % c.leapEvery) + c.leapEvery) % c.leapEvery === 0;
export const daysIn = (c: Cal, y: number, m: number) => (c.months[m - 1]?.days ?? 0) + (isLeap(c, y) && (c.leapMonth ?? c.months.length) === m ? c.leapDays ?? 1 : 0);
export const yearLength = (c: Cal) => c.months.reduce((a, m) => a + m.days, 0);
/** Fortlaufende Tageszahl mit Uhrzeit als Bruchteil. NaN, wenn das Datum nicht passt. */
export function dayNo(d?: string | null, time?: string | null, c = cal()): number {
  const p = parts(d);
  if (!p) return NaN;
  const [h, mi] = time ? time.split(':').map(Number) : [12, 0];
  const f = ((h || 0) * 60 + (mi || 0)) / 1440;
  const [y, m, day] = p;
  if (!c) { const x = new Date(Date.UTC(2000, m - 1, day)); x.setUTCFullYear(y); return Math.floor(+x / 864e5) + f; }
  if (m < 1 || m > c.months.length) return NaN;
  let n = (y - 1) * yearLength(c) + leaps(c, y) * (c.leapDays ?? 1);
  for (let i = 1; i < m; i++) n += daysIn(c, y, i);
  return n + day - 1 + f;
}
export function weekday(d?: string | null, c = cal()): string {
  const n = dayNo(d, '00:00', c);
  if (!Number.isFinite(n)) return '';
  if (c) return c.week?.length ? c.week[((Math.floor(n) % c.week.length) + c.week.length) % c.week.length] : '';
  return new Date(n * 864e5).toLocaleDateString(getLang() === 'en' ? 'en-GB' : 'de-DE', { timeZone: 'UTC', weekday: 'long' });
}
export function showDate(d?: string | null, c = cal(), short = false): string {
  const p = parts(d);
  if (!p) return '';
  if (c) return `${p[2]}. ${c.months[p[1] - 1]?.name ?? p[1]} ${p[0]}${c.era ? ` ${c.era}` : ''}`;
  const x = new Date(Date.UTC(2000, p[1] - 1, p[2]));
  x.setUTCFullYear(p[0]);
  return x.toLocaleDateString(getLang() === 'en' ? 'en-GB' : 'de-DE', { timeZone: 'UTC', day: 'numeric', month: short ? 'short' : 'long', year: 'numeric' });
}
/** Alter in ganzen Jahren an einem Tag der Geschichte. */
export function age(born?: string | null, on?: string | null): number | null {
  const [a, b] = [parts(born), parts(on)];
  if (!a || !b) return null;
  return b[0] - a[0] - (b[1] < a[1] || (b[1] === a[1] && b[2] < a[2]) ? 1 : 0);
}
export const today = () => { const c = cal(); return c ? '1-1-1' : new Date().toISOString().slice(0, 10); };
/** Datum um einige Tage verschieben, auch in eigener Zeitrechnung. */
export function addDays(d: string, n: number, c = cal()): string {
  const p = parts(d);
  if (!p) return d;
  const S = (y: number, m: number, t0: number) => `${y}-${String(m).padStart(2, '0')}-${String(t0).padStart(2, '0')}`;
  if (!c) { const x = new Date(Date.UTC(2000, p[1] - 1, p[2])); x.setUTCFullYear(p[0]); x.setUTCDate(x.getUTCDate() + n); return S(x.getUTCFullYear(), x.getUTCMonth() + 1, x.getUTCDate()); }
  let [y, m, t0] = p;
  for (let i = 0; i < Math.min(Math.abs(n), 100000); i++) {
    if (n > 0) { t0++; if (t0 > daysIn(c, y, m)) { t0 = 1; m++; if (m > c.months.length) { m = 1; y++; } } }
    else { t0--; if (t0 < 1) { m--; if (m < 1) { m = c.months.length; y--; } t0 = daysIn(c, y, m); } }
  }
  return S(y, m, t0);
}
export const yearOf = (d?: string | null) => parts(d)?.[0] ?? null;
/** Nur Tag und Monat, das Jahr steht in der Zeitleiste darüber. */
export function dayMonth(d?: string | null, c = cal()): string {
  const p = parts(d);
  if (!p) return '';
  if (c) return `${p[2]}. ${c.months[p[1] - 1]?.name ?? p[1]}`;
  return new Date(Date.UTC(2000, p[1] - 1, p[2])).toLocaleDateString(getLang() === 'en' ? 'en-GB' : 'de-DE', { timeZone: 'UTC', day: 'numeric', month: 'long' });
}
