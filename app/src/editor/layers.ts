import { api } from '../api';
import { flushAll, get, run } from '../store';
import { paint, views } from './SceneEditor';

/** Codex-Namen im Text unterstreichen, kurz nach dem Tippen aktualisieren. */
const timers = new Map<string, number>();
async function scan(ids: string[]) {
  const on = get().prefs.codexZeigen !== false && Object.keys(get().codex).length > 0;
  if (!on) return ids.forEach((i) => paint(i, 'codex', []));
  await flushAll();
  const r = await run(() => api<Record<string, [number, number, number, string][]>>('codex.scan', { ids }));
  for (const [i, h] of Object.entries(r ?? {})) paint(i, 'codex', h.map(([block, from, to, c]) => ({ block, from, to, cls: 'codex', attrs: { 'data-codex': c } })));
}
const later = (id: string, ms: number) => {
  clearTimeout(timers.get(id));
  timers.set(id, window.setTimeout(() => { timers.delete(id); if (views.has(id)) void scan([id]); }, ms));
};
addEventListener('bereit', (e) => later((e as CustomEvent).detail, 60));
addEventListener('getippt', (e) => later((e as CustomEvent).detail, 1500));
export const rescan = () => { if (views.size) void scan([...views.keys()]); };

/** Blick: nur Dialog, nur Verben … hervorheben, alles andere tritt zurück. */
export const VIEWS_ON: [string, string][] = [['', 'Alles gleich'], ['dialog', 'Nur wörtliche Rede'], ['erzaehlung', 'Nur Erzähltext'], ['verb', 'Verben'], ['adjektiv', 'Adjektive'], ['adverb', 'Adverbien'], ['nomen', 'Substantive'], ['satzlaenge', 'Satzlängen in Farbe']];
let was = '';
async function look(ids: string[]) {
  const kind: string = get().prefs.blick ?? '';
  if (!kind) return was ? ids.forEach((i) => paint(i, 'blick', [])) : undefined;
  await flushAll();
  const r = await run(() => api<Record<string, [number, number, number, number][]>>('style.focus', { ids, kind, lang: get().settings.project?.lang ?? 'de' }));
  for (const [i, h] of Object.entries(r ?? {})) paint(i, 'blick', h.filter((x) => kind !== 'satzlaenge' || x[3]).map(([block, from, to, lv]) => ({ block, from, to, cls: kind === 'satzlaenge' ? `laenge l${lv}` : 'blick' })));
}
export const relook = () => void look([...views.keys()]).then(() => { was = get().prefs.blick ?? ''; });
const lt = new Map<string, number>();
const soon = (id: string, ms: number) => { if (!get().prefs.blick) return; clearTimeout(lt.get(id)); lt.set(id, window.setTimeout(() => { if (views.has(id)) void look([id]); }, ms)); };
addEventListener('bereit', (e) => soon((e as CustomEvent).detail, 40));
addEventListener('getippt', (e) => soon((e as CustomEvent).detail, 700));
