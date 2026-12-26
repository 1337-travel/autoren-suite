import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { t } from '../i18n';
import { find, get, put, run, set, useStore, walk, type BNode } from '../store';
import { figures, places } from './Inspector';
import { labels, statuses } from './Binder';
import { Check, menu, Sel } from './kit';

/** `text`: auch im Szenentext suchen, `body` sind die Treffer dazu. `ids`: von Hand zusammengestellt. */
export type Filter = { q?: string; status?: string; label?: string; pov?: string; place?: string; keyword?: string; state?: string; text?: boolean; body?: string[]; ids?: string[] };
export type Saved = { name: string; f: Filter };
const STATE: Record<string, (n: BNode) => boolean> = {
  leer: (n) => !n.words, kurz: (n) => n.words > 0 && n.words < 300, lang: (n) => n.words > 3000, ohne: (n) => !n.synopsis?.trim(), datum: (n) => !n.date, neu: (n) => Date.now() - (n.updated ?? 0) < 7 * 864e5,
  kommentar: (n) => Object.values(get().comments).some((c: any) => c.scene === n.id && !c.parent && !c.resolved),
};
export const matches = (n: BNode, f: Filter) =>
  (!f.ids || f.ids.includes(n.id)) && (!f.q || `${n.title} ${n.synopsis ?? ''} ${n.notes ?? ''}`.toLowerCase().includes(f.q.toLowerCase()) || (!!f.text && !!f.body?.includes(n.id))) && (!f.status || n.status === f.status) && (!f.label || n.label === f.label) && (!f.pov || n.pov === f.pov) && (!f.place || n.place === f.place) && (!f.keyword || (n.keywords ?? []).includes(f.keyword)) && (!f.state || (n.kind === 'scene' && !!STATE[f.state]?.(n)));
export const active = (f: Filter) => Object.entries(f).some(([k, v]) => !['text', 'body'].includes(k) && !!v);
export const hits = (f: Filter): BNode[] => { const o: BNode[] = []; walk(get().binder, (n) => { if (n.trashed) return false; if (n.kind !== 'manuscript' && matches(n, f) && (f.q || f.ids || n.kind === 'scene')) o.push(n); }); return o; };
export const collections = (): Saved[] => get().settings.filter?.list ?? [];
const store = (list: Saved[]) => put('settings', 'filter', { list }, true);
/** Szenen von Hand in eine Sammlung legen, eine neue oder eine vorhandene. */
export const collect = (ids: string[], name?: string) => {
  const l = collections();
  const go = (n: string) => { const i = l.findIndex((x) => x.name === n && x.f.ids); void store(i >= 0 ? l.map((x, k) => (k === i ? { ...x, f: { ids: [...new Set([...x.f.ids!, ...ids])] } } : x)) : [...l, { name: n, f: { ids } }]); };
  if (name) go(name); else set({ modal: { name: 'eingabe', data: { title: t('Neue Sammlung'), label: t('Name'), value: '', ok: t('Anlegen'), run: go } } });
};
const clean = ({ body: _b, ...f }: Filter): Filter => { void _b; return f; };
const same = (a: Filter, b: Filter) => JSON.stringify(clean(a)) === JSON.stringify(clean(b));
/** Gemerkte Suchen und Sammlungen über der Gliederung. */
export function Collections({ f, on }: { f: Filter | null; on: (f: Filter | null) => void }) {
  const list = useStore((s) => s.settings.filter?.list) as Saved[] | undefined;
  if (!list?.length) return null;
  return <div className="sammlungen" role="group" aria-label={t('Sammlungen')}>{list.map((x, i) => { const cur = !!f && same(x.f, f); return <button key={i} aria-pressed={cur} onClick={() => on(cur ? null : x.f)} onContextMenu={(e) => menu(e, [
    { label: t('Umbenennen …'), run: () => set({ modal: { name: 'eingabe', data: { title: t('Sammlung umbenennen'), label: t('Name'), value: x.name, ok: t('Umbenennen'), run: (n: string) => void store(list.map((y, k) => (k === i ? { ...y, name: n } : y))) } } }) },
    ...(x.f.ids ? [{ label: t('Auswahl herausnehmen'), run: () => void store(list.map((y, k) => (k === i ? { ...y, f: { ids: y.f.ids!.filter((z) => !get().sel.includes(z)) } } : y))) }] : []),
    { label: t('Sammlung löschen'), run: () => { if (cur) on(null); void store(list.filter((_, k) => k !== i)); } },
  ])}>{x.name}</button>; })}</div>;
}
/** Suche in der Gliederung nach Titel, Text und Eigenschaften, mit gemerkten Filtern. */
export function FilterBox({ f, on, close }: { f: Filter; on: (f: Filter) => void; close: () => void }) {
  const saved = (useStore((s) => s.settings.filter?.list) as Saved[] | undefined) ?? [];
  const binder = useStore((s) => s.binder);
  const [busy, setBusy] = useState(false);
  const cur = useRef(f);
  cur.current = f;
  const keys = new Set<string>();
  walk(binder, (n) => (n.keywords ?? []).forEach((k) => keys.add(k)));
  // Im Szenentext sucht der Kern, die Treffer hängen am Filter
  useEffect(() => {
    if (!f.text || !f.q || f.q.length < 2) return;
    let off = false;
    const h = setTimeout(() => { setBusy(true); void run(async () => { const r = await api('refactor', { find: f.q }); if (!off) on({ ...cur.current, body: [...new Set((r.hits as any[]).map((x) => x.scene as string))] }); }).then(() => setBusy(false)); }, 300);
    return () => { off = true; clearTimeout(h); };
  }, [f.text, f.q]); // eslint-disable-line
  const S = (k: keyof Filter, l: string, o: [string, string][]) => o.length ? <Sel v={(f[k] as string) ?? ''} aria-label={l} on={(v) => on({ ...f, [k]: v || undefined })} o={[['', l], ...o]} style={{ flex: '1 1 45%', color: f[k] ? 'var(--tinte)' : undefined }} /> : null;
  const n = active(f) ? hits(f) : [];
  const at = saved.findIndex((x) => same(x.f, f));
  return (
    <div className="stapel" style={{ padding: '0 9px 9px', gap: 6 }}>
      <input autoFocus value={f.q ?? ''} placeholder={t('Titel, Zusammenfassung, Notiz')} aria-label={t('Gliederung filtern')} onChange={(e) => on({ ...f, q: e.target.value || undefined })} onKeyDown={(e) => e.key === 'Escape' && close()} />
      <Check l={busy ? t('Suche im Text …') : t('Auch im Text der Szenen')} v={!!f.text} on={(v) => on({ ...f, text: v || undefined, body: undefined })} />
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 5 }}>{S('status', t('Status'), statuses().map((x) => [x, x]))}{S('label', t('Etikett'), labels().map((x) => [x.name, x.name]))}{S('pov', t('Perspektive'), figures().map(([i, e]) => [i, e.name]))}{S('place', t('Ort'), places().map(([i, e]) => [i, e.name]))}{S('keyword', t('Schlagwort'), [...keys].sort().map((x) => [x, x]))}{S('state', t('Zustand'), [['neu', t('In den letzten 7 Tagen geändert')], ['leer', t('Noch leer')], ['kurz', t('Kürzer als 300 Wörter')], ['lang', t('Länger als 3.000 Wörter')], ['ohne', t('Ohne Zusammenfassung')], ['datum', t('Ohne Datum')], ['kommentar', t('Mit offenem Kommentar')]])}</div>
      {active(f) && <div className="zeile"><button className="btn fuell klein" disabled={!n.length} onClick={() => set({ sel: n.map((x) => x.id), focus: n[0].id, view: 'schreiben' })}>{t('{0} Treffer am Stück lesen', n.length)}</button><button className="btn klein" onClick={() => (at >= 0 ? void store(saved.filter((_, i) => i !== at)) : set({ modal: { name: 'eingabe', data: { title: t('Als Sammlung merken'), label: t('Name'), value: name(f), ok: t('Merken'), run: (x: string) => void store([...saved, { name: x, f: clean(f) }]) } } }))}>{at >= 0 ? t('Vergessen') : t('Merken')}</button></div>}
    </div>
  );
}
const name = (f: Filter) => [f.q && `„${f.q}“`, f.status, f.label, f.pov && get().codex[f.pov]?.name, f.place && get().codex[f.place]?.name, f.keyword].filter(Boolean).join(' + ') || t('Sammlung');
export { find };
