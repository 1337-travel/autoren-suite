import { Dices, Plus, RotateCw } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { newId } from '../editor/suggest';
import { SHEETS, type Sheet } from '../fragen';
import { t } from '../i18n';
import { age, showDate, useCal } from '../kalender';
import { confusing, invent, KLANG, person, place, SETS, type Klang } from '../namen';
import { find, get, put, run, scenes, set, toast, useStore } from '../store';
import { build, lists, make, type Rules } from '../verzeichnis';
import { Check, closeModal, Edit, F, menuAt, Modal, Sel } from './kit';
import { StoryDate } from './StoryDate';

/** Fragebögen an einem Eintrag. Es stehen nur die da, die man geöffnet oder beantwortet hat. */
export function Sheets({ e, save }: { e: any; save: (k: string, v: unknown) => void }) {
  const kind = e.kind ?? 'figur';
  const q: Record<string, string> = e.q ?? {};
  const own: string[] = e.sets ?? [];
  const on = SHEETS.filter((s) => own.includes(s.id) || s.q.some(([k]) => q[k]));
  const rest = SHEETS.filter((s) => s.kind.includes(kind) && !on.includes(s));
  const A = (s: Sheet) => <details key={s.id} open className="bogen-q"><summary><b>{t(s.name)}</b> <span className="klein">{t('{0} von {1} beantwortet', s.q.filter(([k]) => q[k]).length, s.q.length)}</span></summary><div className="stapel" style={{ paddingTop: 10 }}>{s.q.map(([k, l, o]) => <F key={k} l={t(l)}>{o ? <Sel v={q[k] ?? ''} on={(v) => save('q', { ...q, [k]: v })} o={[['', '–'], ...o.map(([a, b]) => [a, t(b)] as [string, string])]} /> : <Edit area rows={2} value={q[k]} onSave={(v) => save('q', { ...(get().codex[e.__id]?.q ?? q), [k]: v })} />}</F>)}{!s.q.some(([k]) => q[k]) && <button className="btn leicht" style={{ justifySelf: 'start' }} onClick={() => save('sets', own.filter((x) => x !== s.id))}>{t('Fragebogen wieder ausblenden')}</button>}</div></details>;
  return <>{on.map(A)}{rest.length > 0 && <button className="btn" style={{ justifySelf: 'start' }} onClick={(x) => menuAt(x.currentTarget, rest.map((s) => ({ label: `${t(s.name)}: ${t(s.hint)}`, run: () => save('sets', [...own, s.id]) })))}><Plus size={15} />{t('Fragebogen hinzufügen')}</button>}</>;
}
/** Geburt und Tod mit dem Alter in den Szenen, in denen die Figur vorkommt. */
export function Life({ id, e, at, save }: { id: string; e: any; at: string[]; save: (k: string, v: unknown) => void }) {
  useCal();
  const binder = useStore((s) => s.binder);
  const seen = useMemo(() => at.map((i) => find(i, binder)).filter((n) => n?.date) as any[], [at.join(), binder]); // eslint-disable-line
  const old = seen.filter((n) => !e.died || n.date <= e.died).map((n) => ({ n, a: age(e.born, n.date) })).filter((x) => x.a !== null) as { n: any; a: number }[];
  const bad = seen.filter((n) => (e.born && (age(e.born, n.date) ?? 0) < 0) || (e.died && n.pov === id && (age(e.died, n.date) ?? -1) >= 0 && n.date > e.died));
  const by = [...old].sort((a, b) => a.a - b.a);
  return <div className="stapel" style={{ gap: 6 }} key={id}><div className="zeile"><div className="feld fuell"><span>{t('Geboren am')}</span><StoryDate value={e.born} label={t('Geboren am')} onSave={(v) => save('born', v || null)} /></div><div className="feld fuell"><span>{t('Gestorben am')}</span><StoryDate value={e.died} label={t('Gestorben am')} onSave={(v) => save('died', v || null)} /></div></div>
    {by.length > 0 && <p className="klein leise">{by[0].a === by.at(-1)!.a ? t('In allen Szenen mit Datum {0} Jahre alt.', by[0].a) : t('In der Geschichte {0} bis {1} Jahre alt.', by[0].a, by.at(-1)!.a)}</p>}
    {bad.length > 0 && <p className="klein" style={{ color: 'var(--rot)' }}>{t('Kommt vor der Geburt vor oder erzählt nach dem Tod in')}: {bad.map((n) => `${n.title} (${showDate(n.date)})`).join(', ')}</p>}</div>;
}
/** Namen suchen: gewöhnliche nach Zeit und Herkunft, erfundene nach Klang, Orte. */
export function Names({ data }: { data?: { id?: string } }) {
  const [what, setWhat] = useState<'person' | 'erfunden' | 'ort'>('person');
  const [from, setFrom] = useState('de1985');
  const [snd, setSnd] = useState<Klang>('weich');
  const [g, setG] = useState<'' | 'f' | 'm'>('');
  const [last, setLast] = useState(true);
  const [n, setN] = useState(0);
  const codex = useStore((s) => s.codex);
  const have = Object.values(codex).filter((e: any) => (e.kind ?? 'figur') === 'figur').map((e: any) => e.name as string).filter(Boolean);
  const list = useMemo(() => { const o = new Set<string>(); for (let i = 0; i < 400 && o.size < 18; i++) o.add(what === 'ort' ? place() : what === 'erfunden' ? invent(snd, g) : person(from, g, last)); return [...o]; }, [what, from, snd, g, last, n]);
  const take = (name: string) => run(async () => {
    const id = data?.id ?? newId();
    await put('codex', id, data?.id ? { name, vorlage: null } : { kind: what === 'ort' ? 'ort' : 'figur', name });
    closeModal();
    set({ view: 'codex' });
    setTimeout(() => dispatchEvent(new CustomEvent('codex', { detail: id })), 60);
    toast(data?.id ? t('Heißt jetzt {0}', name) : t('{0} steht im Codex', name));
  });
  return <Modal title={t('Namen finden')} foot={<button className="btn haupt" onClick={() => setN(n + 1)}><Dices size={17} />{t('Andere Namen')}</button>}><div className="stapel">
    <nav className="reiter" role="tablist">{([['person', t('Gewöhnlich')], ['erfunden', t('Erfunden')], ['ort', t('Orte')]] as [any, string][]).map(([k, l]) => <button key={k} role="tab" aria-selected={what === k} onClick={() => setWhat(k)}>{l}</button>)}</nav>
    {what !== 'ort' && <div className="zeile">{what === 'person' ? <F l={t('Herkunft und Zeit')}><Sel v={from} on={setFrom} o={Object.entries(SETS).map(([k, v]) => [k, t(v.name)])} /></F> : <F l={t('Klang')}><Sel v={snd} on={(v) => setSnd(v as Klang)} o={Object.entries(KLANG).map(([k, v]) => [k, t(v)])} /></F>}<F l={t('Für')}><Sel v={g} on={(v) => setG(v as any)} o={[['', t('alle')], ['f', t('eine Frau')], ['m', t('einen Mann')]]} /></F></div>}
    {what === 'person' && <Check l={t('Mit Nachnamen')} v={last} on={setLast} />}
    <div className="namen">{list.map((x) => { const c = what === 'ort' ? null : confusing(x, have); return <button key={x} onClick={() => void take(x)} title={c ? t('Klingt ähnlich wie {0}. Leser verwechseln so etwas leicht.', c) : undefined}>{x}{c && <span className="klein" style={{ color: 'var(--p3)' }}>{t('wie {0}', c.split(' ')[0])}</span>}</button>; })}</div>
    <p className="klein leise">{t('Ein Klick übernimmt den Namen. Steht „wie …“ dabei, gibt es schon eine Figur, die ähnlich heißt.')}</p>
  </div></Modal>;
}
/** Personenverzeichnis oder Glossar anlegen. */
export function Directory() {
  const [what, setWhat] = useState<'personen' | 'glossar' | 'orte' | 'alles'>('personen');
  const K = { personen: ['figur'], glossar: ['begriff', 'gegenstand', 'gruppe'], orte: ['ort'], alles: ['figur', 'ort', 'gruppe', 'begriff', 'gegenstand', 'ereignis'] };
  const T = { personen: t('Personen'), glossar: t('Glossar'), orte: t('Orte'), alles: t('Wer und was') };
  const [r, setR] = useState<Rules>({ kinds: K.personen, order: 'haupt', only: true, groups: true });
  const [title, setTitle] = useState(T.personen);
  const [place_, setPlace] = useState<'front' | 'back'>('front');
  const [see, setSee] = useState<Awaited<ReturnType<typeof build>> | null>(null);
  const have = lists();
  useEffect(() => { let off = false; void run(async () => { const x = await build(r); if (!off) setSee(x); }); return () => { off = true; }; }, [JSON.stringify(r)]); // eslint-disable-line
  const go = () => run(async () => { const id = await make(title, place_, r); closeModal(); if (id) set({ view: 'schreiben', sel: [id], focus: id }); toast(t('{0} Einträge übernommen', see?.n ?? 0)); });
  const again = (id: string) => run(async () => { const n = find(id)!; await make(n.title, 'back', n.verzeichnis as Rules, id); toast(t('„{0}“ ist wieder aktuell', n.title)); });
  const pick = (k: typeof what) => { setWhat(k); setTitle(T[k]); setPlace(k === 'personen' ? 'front' : 'back'); setR({ ...r, kinds: K[k], order: k === 'personen' ? 'haupt' : 'abc', groups: k === 'personen' }); };
  return <Modal wide title={t('Verzeichnis für die Leser')} foot={<><button className="btn" onClick={closeModal}>{t('Abbrechen')}</button><button className="btn haupt" disabled={!see?.n || !title.trim()} onClick={() => void go()}>{t('Verzeichnis anlegen')}</button></>}><div style={{ display: 'grid', gridTemplateColumns: '320px minmax(0,1fr)', gap: 28 }}>
    <div className="stapel">
      {have.length > 0 && <div className="stapel" style={{ gap: 6 }}><h3>{t('Schon im Buch')}</h3>{have.map((n) => <div key={n.id} className="zeile"><span className="fuell kurz">{n.title}</span><button className="btn" onClick={() => void again(n.id)}><RotateCw size={14} />{t('Auffrischen')}</button></div>)}</div>}
      <F l={t('Was soll hinein?')}><Sel v={what} on={(v) => pick(v as any)} o={[['personen', t('Die Figuren')], ['glossar', t('Begriffe, Gruppen, Gegenstände')], ['orte', t('Die Orte')], ['alles', t('Alles aus dem Codex')]]} /></F>
      <F l={t('Überschrift')}><input value={title} onChange={(e) => setTitle(e.target.value)} /></F>
      <F l={t('Reihenfolge')}><Sel v={r.order} on={(v) => setR({ ...r, order: v as any })} o={[['haupt', t('Hauptfiguren zuerst')], ['abc', t('Nach dem Alphabet')], ['auftritt', t('Wie sie auftreten')]]} /></F>
      <F l={t('Platz im Buch')}><Sel v={place_} on={(v) => setPlace(v as any)} o={[['front', t('Vorn, vor dem ersten Kapitel')], ['back', t('Hinten')]]} /></F>
      <Check l={t('Nur, was im Text vorkommt')} v={r.only} on={(v) => setR({ ...r, only: v })} />
      {r.kinds.includes('figur') && <Check l={t('Mit Zwischenüberschriften')} v={r.groups} on={(v) => setR({ ...r, groups: v })} />}
      <p className="klein leise">{t('Der Text kommt aus „In einem Satz“. Soll das Verzeichnis nichts verraten, füll am Eintrag „Text für die Leser“ aus.')}</p>
    </div>
    <div className="probeseite">{!see ? <p className="leise">{t('Lade …')}</p> : !see.n ? <p className="leise">{t('Dafür steht noch nichts im Codex.')}</p> : <><h2 style={{ fontFamily: 'var(--buch)' }}>{title}</h2>{see.doc.content.map((p: any, i: number) => (p.type === 'heading' ? <h3 key={i} style={{ fontFamily: 'var(--buch)', marginTop: 14 }}>{p.content[0].text}</h3> : <p key={i}>{(p.content ?? []).map((x: any, k: number) => (x.marks ? <b key={k}>{x.text}</b> : <span key={k}>{x.text}</span>))}</p>))}{see.bare.length > 0 && <p className="klein" style={{ color: 'var(--p3)', fontFamily: 'var(--ui)', marginTop: 14 }}>{t('Ohne Beschreibung: {0}', see.bare.slice(0, 12).join(', '))}</p>}</>}</div>
  </div></Modal>;
}
export const sceneIds = () => scenes(get().binder).map((n) => n.id);
