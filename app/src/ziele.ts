/** Ziele: fest am Tag oder aus der Frist neu berechnet, mit freien Tagen. */
export type Goal = { words?: number; date?: string; daily?: number; mode?: 'fest' | 'frist'; free?: number[]; off?: string[] };
export type Days = { total: number; days: { day: string; words: number; total: number }[] } | null;
export const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const add = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n, 12);
/** 0 = Montag bis 6 = Sonntag */
export const wd = (d: Date) => (d.getDay() + 6) % 7;
export const isFree = (g: Goal, d: Date) => !!g.free?.includes(wd(d)) || !!g.off?.includes(iso(d));
/** Schreibtage von heute bis zur Frist, beide eingeschlossen. */
export function writingDays(g: Goal, now = new Date()): number {
  if (!g.date) return 0;
  let n = 0;
  for (let i = 0; i < 3700; i++) { const d = add(now, i); if (iso(d) > g.date) break; if (!isFree(g, d)) n++; }
  return n;
}
/** Tagesziel. Im Fristmodus verteilt sich der Rest auf die Tage, an denen geschrieben wird. */
export function dayGoal(g: Goal, total: number, today: number, now = new Date()): number {
  if (g.mode !== 'frist' || !g.words || !g.date) return g.daily ?? 0;
  if (isFree(g, now)) return 0;
  const rest = g.words - (total - Math.max(0, today));
  const n = writingDays(g, now);
  return rest <= 0 || !n ? 0 : Math.ceil(rest / n / 10) * 10;
}
/** Durchschnitt der letzten Tage, an denen geschrieben wurde. */
export function pace(days: Days, last = 14): number {
  const l = (days?.days ?? []).slice(0, last).filter((d) => d.words > 0);
  return l.length ? Math.round(l.reduce((a, d) => a + d.words, 0) / l.length) : 0;
}
/** Voraussichtlich fertig, wenn es im bisherigen Tempo weitergeht. */
export function finish(g: Goal, total: number, days: Days, now = new Date()): Date | null {
  const l = (days?.days ?? []).slice(0, 28);
  if (!g.words || l.length < 3) return null;
  const span = Math.max(1, Math.min(28, Math.round((+now - Date.parse(`${l.at(-1)!.day}T12:00`)) / 864e5) + 1));
  const per = l.reduce((a, d) => a + Math.max(0, d.words), 0) / span;
  const rest = g.words - total;
  return rest <= 0 ? now : per < 1 ? null : add(now, Math.ceil(rest / per));
}
/** Tage in Folge, freie Tage unterbrechen nicht. */
export function streak(g: Goal, days: Days, now = new Date()): number {
  const m = new Map((days?.days ?? []).map((d) => [d.day, d.words]));
  let n = 0;
  for (let i = 0; i < 400; i++) { const d = add(now, -i); if ((m.get(iso(d)) ?? 0) > 0) n++; else if (i > 0 && !isFree(g, d)) break; }
  return n;
}
