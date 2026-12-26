import { ArrowDown, ArrowUp, Check as CheckI, FileText, Flag, Globe, MapPin, Paperclip, Plus, StickyNote, X } from 'lucide-react';
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { api } from '../api';
import { views } from '../editor/SceneEditor';
import { schema } from '../editor/schema';
import { author, newId } from '../editor/suggest';
import { num, t } from '../i18n';
import { age, dayNo, showDate } from '../kalender';
import { del, find, flushAll, get, guest, live, manuscript, parentOf, patch, put, set, setPrefs, toast, useStore, walk, type BNode } from '../store';
import { Pic } from '../views/Codex';
import { kinText } from '../views/Family';
import { stateAt } from './CodexCard';
import { Edit, IB, menuAt } from './kit';

const openScene = (id: string) => set({ view: 'schreiben', sel: [id], focus: id });
export const openCodex = (id: string) => { set({ view: 'codex' }); setTimeout(() => dispatchEvent(new CustomEvent('codex', { detail: id })), 40); };
export const aside = (id: string) => { set({ view: 'schreiben' }); void setPrefs({ geteilt: id }); };

// ---------- Notizen ----------
export type Aufgabe = { id: string; t: string; ok?: boolean };
export const tasks = (n: BNode | null) => ((n?.aufgaben as Aufgabe[] | undefined) ?? []);
function Tasks({ n, ro }: { n: BNode; ro: boolean }) {
  const [v, setV] = useState('');
  const l = tasks(n);
  const S = (x: Aufgabe[]) => patch(n.id, { aufgaben: x.length ? x : null });
  return <div className="aufgaben">{l.map((a) => <div key={a.id} data-ok={a.ok || undefined}><input type="checkbox" checked={!!a.ok} disabled={ro} aria-label={a.t} onChange={(e) => S(l.map((x) => (x.id === a.id ? { ...x, ok: e.target.checked } : x)))} /><Edit value={a.t} readOnly={ro} aria-label={t('Aufgabe')} onSave={(x) => S(x.trim() ? l.map((y) => (y.id === a.id ? { ...y, t: x } : y)) : l.filter((y) => y.id !== a.id))} />{!ro && <IB title={t('Aufgabe entfernen')} onClick={() => S(l.filter((x) => x.id !== a.id))}><X size={14} /></IB>}</div>)}
    {!ro && <form onSubmit={(e) => { e.preventDefault(); if (v.trim()) { void S([...l, { id: newId().slice(0, 10), t: v.trim() }]); setV(''); } }}><Plus size={15} aria-hidden /><input value={v} placeholder={t('Aufgabe hinzufügen')} aria-label={t('Aufgabe hinzufügen')} onChange={(e) => setV(e.target.value)} /></form>}</div>;
}
/** Kapitel, in dem eine Szene steht. */
const chapterOf = (n: BNode) => { let c: BNode | null = n; while (c && c.kind !== 'chapter') c = parentOf(c.id); return c; };
export function Notes({ n }: { n: BNode }) {
  const mode = useStore((s) => s.prefs.notizArt) ?? 'szene';
  const role = useStore((s) => s.role);
  const binder = useStore((s) => s.binder);
  const [open, setOpen] = useState(false);
  const ro = guest(role);
  const book = manuscript(binder);
  const ch = chapterOf(n);
  const at = mode === 'buch' ? book : mode === 'kapitel' ? ch : n;
  const all = useMemo(() => { const o: BNode[] = []; walk(binder, (x) => { if (x.trashed) return false; if (['file', 'web', 'note'].includes(x.kind)) return; if (x.notes?.trim() || tasks(x).length) o.push(x); }); return o; }, [binder]);
  const list = open ? all.filter((x) => tasks(x).some((a) => !a.ok)) : all;
  const left = all.reduce((a, x) => a + tasks(x).filter((y) => !y.ok).length, 0);
  const M: [string, string, boolean][] = [['szene', n.kind === 'chapter' ? t('Kapitel') : t('Szene'), true], ['kapitel', t('Kapitel'), !!ch && ch.id !== n.id], ['buch', t('Buch'), !!book], ['alle', left ? t('Alle ({0})', left) : t('Alle'), true]];
  return <div className="stapel" style={{ gap: 12 }}>
    <nav className="reiter klein-reiter" role="tablist" aria-label={t('Notizen zu')}>{M.filter((x) => x[2]).map(([k, l]) => <button key={k} role="tab" aria-selected={mode === k} onClick={() => setPrefs({ notizArt: k })}>{l}</button>)}</nav>
    {mode !== 'alle' ? !at ? <p className="leise">{t('Diese Szene steht in keinem Kapitel.')}</p> : <><span className="klein leise">{mode === 'buch' ? t('Gilt für das ganze Buch.') : at.title}</span><Tasks key={`a${at.id}`} n={at} ro={ro} />
      <Edit readOnly={ro} key={at.id} area rows={16} value={at.notes} onSave={(v) => patch(at.id, { notes: v })} placeholder={t('Schreib auf, was dir einfällt. Notizen erscheinen nie im Buch.')} aria-label={t('Notizen')} /></>
      : <><label className="haken"><input type="checkbox" checked={open} onChange={(e) => setOpen(e.target.checked)} /><span>{t('Nur mit offenen Aufgaben')}</span></label>
        {!list.length && <p className="leise">{open ? t('Alles erledigt.') : t('Noch keine Notizen im ganzen Buch.')}</p>}
        {list.map((x) => <section key={x.id} className="notizblock"><button onClick={() => { if (x.kind === 'manuscript') void setPrefs({ notizArt: 'buch' }); else { set({ sel: [x.id], focus: x.id }); void setPrefs({ notizArt: 'szene' }); } }}>{x.kind === 'manuscript' ? t('Ganzes Buch') : `${x.kind !== 'chapter' && parentOf(x.id)?.kind === 'chapter' ? `${parentOf(x.id)!.title} › ` : ''}${x.title}`}</button>{tasks(x).length > 0 && <Tasks n={x} ro={ro} />}{x.notes?.trim() && <p>{x.notes.trim().slice(0, 400)}{x.notes.trim().length > 400 ? ' …' : ''}</p>}</section>)}</>}
  </div>;
}
// ---------- In dieser Szene ----------
type Blick = { n: Record<string, number>; zuletzt: Record<string, { scene: string; ago: number }>; vor?: string; nach?: string };
export const matIcon = (n: BNode) => (n.kind === 'web' ? <Globe size={15} /> : n.kind === 'note' ? <StickyNote size={15} /> : <FileText size={15} />);
export function attach(scene: string, id: string, on = true) {
  const n = find(scene);
  if (!n) return;
  const l = ((n.material as string[] | undefined) ?? []).filter((x) => x !== id);
  void patch(scene, { material: on ? [...l, id] : l.length ? l : null });
}
export const research = (b: BNode[]) => { const o: BNode[] = []; walk(b, (x) => { if (x.trashed || x.kind === 'manuscript') return false; if (['file', 'web', 'note'].includes(x.kind)) o.push(x); }); return o; };
export function InScene({ n }: { n: BNode }) {
  const codex = useStore((s) => s.codex);
  const rel = useStore((s) => s.relations);
  const plot = useStore((s) => s.plot);
  const binder = useStore((s) => s.binder);
  const saving = useStore((s) => s.saving);
  const [b, setB] = useState<Blick | null>(null);
  useEffect(() => { if (saving) return; let off = false; const h = setTimeout(() => void api('werkbank.szene', { scene: n.id }).then((x) => !off && setB(x)).catch(() => {}), 250); return () => { off = true; clearTimeout(h); }; }, [n.id, saving, codex]);
  if (n.kind !== 'scene') return <p className="leise">{t('Wähle eine Szene, dann siehst du hier, wer und was darin vorkommt.')}</p>;
  if (!b) return <p className="leise">{t('Lade …')}</p>;
  const ids = [...new Set([...(n.pov ? [n.pov] : []), ...(n.place ? [n.place] : []), ...Object.entries(b.n).sort((x, y) => y[1] - x[1]).map(([i]) => i)])].filter((i) => codex[i]);
  const of = (k: string[]) => ids.filter((i) => k.includes(codex[i].kind ?? 'figur'));
  const figs = of(['figur']);
  const places = of(['ort']);
  const rest = of(['gegenstand', 'gruppe', 'begriff', 'ereignis']);
  const mat = ((n.material as string[] | undefined) ?? []).map((i) => find(i, binder)).filter((x): x is BNode => !!x && live(x));
  const res = research(binder).filter((x) => !mat.some((y) => y.id === x.id));
  const strands = (n.lines ?? []).map((i) => ({ i, s: plot[i], c: plot[`${n.id}:${i}`]?.text as string | undefined })).filter((x) => x.s);
  const ties = Object.values(rel).filter((r: any) => figs.includes(r.a ?? r.from) && figs.includes(r.b ?? r.to)) as any[];
  const Card = ({ id, icon }: { id: string; icon?: ReactNode }) => {
    const e = codex[id];
    const now = stateAt(e, n.id);
    const a = age(e.born, n.date);
    const l = b.zuletzt[id];
    const text = [e.look, e.sound].filter(Boolean).map((x: string) => x.trim().replace(/[.,;]+$/, '')).join('. ') || e.summary || e.meaning || '';
    return <button className="werda" onClick={() => aside(`codex:${id}`)} title={t('Daneben öffnen')}>{e.image ? <Pic sha={e.image} alt="" size={38} /> : <i aria-hidden>{icon ?? String(e.name ?? '?')[0]}</i>}<span><b>{e.name}{n.pov === id && <em>{t('Perspektive')}</em>}</b>
      <small>{[e.role, e.died && n.date && dayNo(n.date) > dayNo(e.died) ? t('lebt nicht mehr') : a !== null && a >= 0 ? t('{0} Jahre alt', a) : e.age, b.n[id] === 1 ? t('einmal genannt') : b.n[id] ? t('{0}-mal genannt', b.n[id]) : t('im Text nicht genannt')].filter(Boolean).join(', ')}</small>
      {now && <span className="jetzt">{now}</span>}{text && <span className="kurztext">{text.slice(0, 150)}{text.length > 150 ? ' …' : ''}</span>}
      <small className="leise">{l ? (l.ago === 1 ? t('auch in der Szene davor') : t('zuletzt vor {0} Szenen', l.ago)) : b.n[id] ? t('hier zum ersten Mal') : ''}</small></span></button>;
  };
  const vor = find(b.vor, binder);
  const nach = find(b.nach, binder);
  return <div className="stapel" style={{ gap: 18 }}>
    {(n.date || n.time) && <p className="klein leise">{[showDate(n.date), n.time].filter(Boolean).join(', ')}</p>}
    <section className="stapel" style={{ gap: 6 }}><h4>{t('Figuren')}</h4>{figs.length ? figs.map((i) => <Card key={i} id={i} />) : <p className="klein leise">{t('Noch niemand aus dem Codex.')} <button className="btn leicht" onClick={() => set({ view: 'codex' })}>{t('Figuren anlegen')}</button></p>}
      {ties.length > 0 && <p className="klein">{ties.map((r, k) => <span key={k} style={{ display: 'block' }}>{codex[r.a ?? r.from]?.name} – {codex[r.b ?? r.to]?.name}: {kinText(r)}</span>)}</p>}</section>
    {places.length > 0 && <section className="stapel" style={{ gap: 6 }}><h4>{t('Orte')}</h4>{places.map((i) => <Card key={i} id={i} icon={<MapPin size={17} />} />)}</section>}
    {rest.length > 0 && <section className="stapel" style={{ gap: 6 }}><h4>{t('Dinge und Begriffe')}</h4>{rest.map((i) => <Card key={i} id={i} />)}</section>}
    {strands.length > 0 && <section className="stapel" style={{ gap: 4 }}><h4>{t('Handlungsstränge')}</h4>{strands.map((x) => <p key={x.i} className="klein" style={{ borderLeft: `3px solid ${x.s.color}`, paddingLeft: 8 }}><b>{x.s.name}</b>{x.c ? `: ${x.c}` : ''}</p>)}</section>}
    <section className="stapel" style={{ gap: 6 }}><h4>{t('Material zu dieser Szene')}</h4>
      {mat.map((x) => <div key={x.id} className="material"><button onClick={() => aside(x.id)} title={t('Daneben öffnen')}>{String(x.mime ?? '').startsWith('image/') ? <Pic sha={x.media} alt="" size={34} /> : matIcon(x)}<span className="kurz">{x.title}</span></button><IB title={t('Von der Szene lösen')} onClick={() => attach(n.id, x.id, false)}><X size={14} /></IB></div>)}
      <button className="btn klein" style={{ justifySelf: 'start' }} disabled={!res.length && !mat.length && false} onClick={(e) => (res.length ? menuAt(e.currentTarget, res.slice(0, 40).map((x) => ({ label: x.title, icon: matIcon(x), run: () => attach(n.id, x.id) }))) : set({ view: 'recherche' }))}><Paperclip size={14} />{res.length || mat.length ? t('Material anheften') : t('Material in der Recherche ablegen')}</button></section>
    {(vor || nach) && <section className="stapel" style={{ gap: 6 }}><h4>{t('Davor und danach')}</h4>{[[vor, t('Davor')], [nach, t('Danach')]].map(([x, l]) => x && <button key={(x as BNode).id} className="nachbar" onClick={() => openScene((x as BNode).id)}><small className="leise">{l as string}</small><b>{(x as BNode).title}</b>{(x as BNode).synopsis && <span>{(x as BNode).synopsis}</span>}</button>)}</section>}
  </div>;
}
// ---------- Offene Stellen ----------
export type Stelle = { id?: string; scene: string; block: number; from: number; to: number; text: string; um: string };
export function useOpen(): Stelle[] | null {
  const [l, setL] = useState<Stelle[] | null>(null);
  const saving = useStore((s) => s.saving);
  const comments = useStore((s) => s.comments);
  useEffect(() => { if (saving) return; let off = false; const h = setTimeout(() => void (async () => { await flushAll(); const x = await api('werkbank.offen'); if (!off) setL(x); })().catch(() => {}), 200); return () => { off = true; clearTimeout(h); }; }, [saving, comments]);
  return l;
}
export const jumpTo = (x: { scene: string; block?: number; from?: number; to?: number }) => set({ view: 'schreiben', sel: [x.scene], focus: x.scene, ...(x.block !== undefined ? { jump: { scene: x.scene, block: x.block, from: x.from ?? 0, to: x.to ?? 0, n: Math.random() } } : {}) });
/** Auswahl oder Wort an der Schreibmarke als offene Stelle merken. */
export function markOpen() {
  const v = views.get(get().focus ?? '');
  if (!v) return void toast(t('Setz die Schreibmarke zuerst in den Text.'), 'fehler');
  let { from, to } = v.state.selection;
  if (from === to) {
    const p = v.state.selection.$from;
    const s = p.parent.isTextblock ? p.parent.textBetween(0, p.parent.content.size, '\n', '\uFFFC') : '';
    from -= /[\p{L}\d-]*$/u.exec(s.slice(0, p.parentOffset))![0].length;
    to += /^[\p{L}\d-]*/u.exec(s.slice(p.parentOffset))![0].length;
    if (from === to) { v.dispatch(v.state.tr.insertText('???', from)); to = from + 3; }
  }
  const id = newId();
  v.dispatch(v.state.tr.addMark(from, to, schema.marks.comment.create({ id })).setMeta('roh', true));
  void put('comments', id, { author: author(), date: new Date().toISOString(), text: '', scene: get().focus, offen: true });
  set({ inspector: 'offen' });
  setTimeout(() => dispatchEvent(new CustomEvent('stelle', { detail: id })), 60);
}
async function done(x: Stelle) {
  if (!x.id) return;
  await del('comments', [x.id]);
  const v = views.get(x.scene);
  if (v) v.dispatch(v.state.tr.removeMark(0, v.state.doc.content.size, v.state.schema.marks.comment.create({ id: x.id })).setMeta('roh', true));
}
export function OpenSpots() {
  const l = useOpen();
  const comments = useStore((s) => s.comments);
  const [cur, setCur] = useState(-1);
  const [want, setWant] = useState<string | null>(null);
  useEffect(() => { const f = (e: Event) => setWant((e as CustomEvent).detail); addEventListener('stelle', f); return () => removeEventListener('stelle', f); }, []);
  useEffect(() => { if (!want || !l) return; const i = l.findIndex((x) => x.id === want); if (i < 0) return; setCur(i); setWant(null); setTimeout(() => document.querySelector<HTMLInputElement>(`#o-${want} input`)?.focus(), 60); }, [want, l]);
  const go = (d: number) => { if (!l?.length) return; const i = (cur + d + l.length) % l.length; setCur(i); jumpTo(l[i]); };
  useEffect(() => { const k = (e: KeyboardEvent) => { if (e.key === 'F8') { e.preventDefault(); go(e.shiftKey ? -1 : 1); } }; addEventListener('keydown', k); return () => removeEventListener('keydown', k); });
  if (!l) return <p className="leise">{t('Suche …')}</p>;
  return <div className="stapel" style={{ gap: 12 }}>
    <button className="btn" onMouseDown={(e) => e.preventDefault()} onClick={markOpen}><Flag size={15} />{t('Stelle im Text merken')}</button>
    {l.length > 0 && <div className="zeile"><span className="fuell klein leise">{l.length === 1 ? t('1 offene Stelle im Buch') : t('{0} offene Stellen im Buch', num(l.length))}</span><IB title={t('Vorige Stelle (Umschalt+F8)')} onClick={() => go(-1)}><ArrowUp size={16} /></IB><IB title={t('Nächste Stelle (F8)')} onClick={() => go(1)}><ArrowDown size={16} /></IB></div>}
    {!l.length && <p className="leise">{t('Noch ein Straßenname zu suchen oder ein Datum zu prüfen? Markiere die Stelle und merk sie dir, dann stört sie nicht beim Schreiben. Auch ??? und TODO im Text findet das Programm.')}</p>}
    <div className="offenliste">{l.map((x, i) => <div key={x.id ?? `${x.scene}-${x.block}-${x.from}`} id={x.id ? `o-${x.id}` : undefined} data-an={cur === i || undefined}><button onClick={() => { setCur(i); jumpTo(x); }}><b>„{x.text}“</b><small className="leise">{parentOf(x.scene)?.title ? `${parentOf(x.scene)!.title} › ` : ''}{find(x.scene)?.title}</small></button>
      {x.id ? <div className="zeile"><Edit value={comments[x.id]?.text} placeholder={t('Was fehlt hier?')} aria-label={t('Was fehlt hier?')} onSave={(v) => put('comments', x.id!, { text: v })} /><IB title={t('Erledigt')} onClick={() => void done(x)}><CheckI size={16} /></IB></div> : <span className="klein leise">… {x.um} …</span>}</div>)}</div>
  </div>;
}
/** Offene Stellen sehen im Text anders aus als Kommentare. */
export function OpenStyle() {
  const c = useStore((s) => s.comments);
  const ids = Object.entries(c).filter(([, x]) => x.offen).map(([i]) => i);
  return ids.length ? <style>{`${ids.map((i) => `.ProseMirror .kom[data-comment="${i}"]`).join(',')}{background:color-mix(in srgb,var(--p2) 22%,transparent);border-bottom:2px dotted var(--p2)}`}</style> : null;
}
