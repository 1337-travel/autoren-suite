import { api } from './api';
import { t } from './i18n';
import { create, find, flushAll, get, manuscript, patch, refresh, reloadScenes, scenes, walk, type BNode } from './store';
/** Personenverzeichnis, Glossar und Ortsverzeichnis aus dem Codex. Der Abschnitt merkt sich, wie er entstanden ist, und lässt sich auffrischen. */
export type Rules = { kinds: string[]; order: 'abc' | 'auftritt' | 'haupt'; only: boolean; groups: boolean };
export const TEXT = (e: any): string => String(e.leser || e.summary || '').trim();
const txt = (s: string, ...m: string[]) => ({ type: 'text', text: s, ...(m.length ? { marks: m.map((type) => ({ type })) } : {}) });
const first = (n: string) => n.replace(/^(der|die|das|the|le|la) /i, '');
export async function build(r: Rules): Promise<{ doc: any; n: number; bare: string[] }> {
  await flushAll();
  const where = await api<Record<string, Record<string, number>>>('codex.where');
  const order = scenes(get().binder).filter((n) => n.kind === 'scene').map((n) => n.id);
  const at = (id: string) => { const i = order.findIndex((s) => where[s]?.[id]); return i < 0 ? 1e9 : i; };
  const all = Object.entries(get().codex).filter(([id, e]) => r.kinds.includes(e.kind ?? 'figur') && e.name && !e.verborgen && (!r.only || at(id) < 1e9));
  // Hauptfigur ist, wer angehakt ist oder so in der Rolle steht
  const star = (e: any) => !!e.main || /^\s*(haupt(figur|person|rolle)|held(in)?|protagonist(in)?|main character)\b/i.test(String(e.role ?? ''));
  const abc = (a: [string, any], b: [string, any]) => first(a[1].name).localeCompare(first(b[1].name), 'de');
  all.sort((a, b) => (r.order === 'auftritt' ? at(a[0]) - at(b[0]) || abc(a, b) : r.order === 'haupt' ? Number(star(b[1])) - Number(star(a[1])) || abc(a, b) : abc(a, b)));
  const line = ([, e]: [string, any]) => ({ type: 'paragraph', content: [txt(e.name, 'strong'), ...(TEXT(e) ? [txt(`${/^\p{Lu}/u.test(TEXT(e)) ? ': ' : ', '}${TEXT(e)}`)] : [])] });
  const out: any[] = [];
  if (r.groups && r.kinds.includes('figur')) {
    const g = new Map<string, [string, any][]>();
    for (const x of all) { const k = String(x[1].gruppe ?? '').trim() || (star(x[1]) ? t('Hauptfiguren') : t('Weitere Figuren')); g.set(k, [...(g.get(k) ?? []), x]); }
    const rank = (k: string) => (k === t('Hauptfiguren') ? 0 : k === t('Weitere Figuren') ? 2 : 1);
    for (const [k, l] of [...g].sort((a, b) => rank(a[0]) - rank(b[0]))) out.push(...(g.size > 1 ? [{ type: 'heading', attrs: { level: 2 }, content: [txt(k)] }] : []), ...l.map(line));
  } else out.push(...all.map(line));
  return { doc: { type: 'doc', content: out.length ? out : [{ type: 'paragraph' }] }, n: all.length, bare: all.filter((x) => !TEXT(x[1])).map((x) => x[1].name) };
}
export async function make(title: string, place: 'front' | 'back', r: Rules, id?: string): Promise<string | undefined> {
  const { doc } = await build(r);
  let to = id && find(id) ? id : undefined;
  if (!to) {
    const m = manuscript()!;
    // Vorne hinter anderen Vorspannseiten, hinten ans Ende
    const live = m.children.filter((n) => !n.trashed);
    const i = place === 'front' ? live.findIndex((n) => n.kind !== 'front') : -1;
    const before = i >= 0 ? m.children.findIndex((n) => n.id === live[i].id) : m.children.length;
    to = await create(place, m.id, title, before);
  }
  if (!to) return;
  await patch(to, { verzeichnis: r });
  await api('scene.set', { id: to, doc, label: t('Verzeichnis') });
  await refresh();
  reloadScenes([to]);
  return to;
}
export function lists(): BNode[] { const o: BNode[] = []; walk(get().binder, (n) => { if (n.trashed) return false; if (n.verzeichnis) o.push(n); }); return o; }
/** Verzeichnisse, die nicht mehr zum Codex passen. */
export async function stale(): Promise<BNode[]> {
  const o: BNode[] = [];
  const flat = (d: any) => { const l: string[] = []; const w = (n: any) => { if (n.text) l.push(n.text); (n.content ?? []).forEach(w); }; w(d); return l.join('').replace(/\s+/g, ' '); };
  for (const n of lists()) { const a = await build(n.verzeichnis as Rules); const b = await api('scene.node', { id: n.id }); if (flat(a.doc) !== flat(b)) o.push(n); }
  return o;
}
