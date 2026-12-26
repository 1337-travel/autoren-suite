import { BookA, Camera, Check as CheckI, Eye, FileText, Flag, History, MessageSquare, StickyNote, Tag, Trash2, X } from 'lucide-react';
import { StoryDate } from './StoryDate';
import { useEffect, useMemo, useState } from 'react';
import { api } from '../api';
import { FieldCell, useFields } from './Fields';
import { passNames } from '../editor/passes';
import { Thesaurus } from './Thesaurus';
import { InScene, Notes, OpenSpots } from './Seite';
import { views } from '../editor/SceneEditor';
import { SceneDoc } from '../editor/doc';
import { author, newId } from '../editor/suggest';
import { dt, num, t } from '../i18n';
import { act, del, find, flushAll, get, guest, patch, put, refresh, reloadScenes, run, scenes, set, sumWords, toast, useStore, type BNode, placeOf } from '../store';
import { labels, statuses } from './Binder';
import { Check, confirm, Edit, F, IB, initials, Num, Sel, tone } from './kit';

/** Gefühlslage einer Szene von −5 (düster) bis +5 (hell). */
export const mood = (v?: number | null) => (v == null ? '–' : v < -2 ? t('düster') : v < 0 ? t('gedrückt') : v === 0 ? t('ausgeglichen') : v > 2 ? t('hell') : t('zuversichtlich'));
export const figures = () => Object.entries(get().codex).filter(([, e]) => (e.kind ?? 'figur') === 'figur');
export const places = () => Object.entries(get().codex).filter(([, e]) => e.kind === 'ort');
export const lines = () => Object.entries(get().plot).filter(([, e]) => e.kind === 'strang').sort((a, b) => (a[1].order ?? 0) - (b[1].order ?? 0));

/** Mehrere Einträge auf einmal: nur was du änderst, wird überall gesetzt. */
function Many({ l }: { l: BNode[] }) {
  useStore((s) => s.codex);
  const own = useFields();
  const [word, setWord] = useState('');
  const ids = l.map((n) => n.id);
  const sc = l.filter((n) => ['scene', 'front', 'back'].includes(n.kind));
  const same = (k: keyof BNode) => { const v = new Set(l.map((n) => (n[k] ?? '') as string)); return v.size === 1 ? [...v][0] : '*'; };
  const pickAll = (k: string, o: [string, string][], to = ids) => { const v = same(k as keyof BNode); return <Sel v={v} on={(x) => x !== '*' && patch(to, { [k]: x || null })} o={[...(v === '*' ? [['*', t('verschieden')] as [string, string]] : []), ['', '–'], ...o]} />; };
  const words = [...new Set(l.flatMap((n) => n.keywords ?? []))].sort((a, b) => a.localeCompare(b));
  const setWords = async (w: string, on: boolean) => {
    // Jeder Eintrag behält seine übrigen Schlagwörter
    const groups = new Map<string, string[]>();
    for (const n of l) { const k = (n.keywords ?? []).filter((x) => x !== w); if (on) k.push(w); const key = JSON.stringify(k); groups.set(key, [...(groups.get(key) ?? []), n.id]); }
    for (const [k, i] of groups) await patch(i, { keywords: JSON.parse(k) });
  };
  const off = l.filter((n) => n.compile === false).length;
  return (
    <div className="stapel">
      <p><b>{t('{0} Einträge ausgewählt', l.length)}</b><br /><span className="leise">{num(l.reduce((a, n) => a + sumWords(n), 0))} {t('Wörter')}. {t('Änderungen gelten für alle.')}</span></p>
      <div className="zeile"><F l={t('Status')}>{pickAll('status', statuses().map((x) => [x, x]))}</F><F l={t('Etikett')}>{pickAll('label', labels().map((x) => [x.name, x.name]))}</F></div>
      {sc.length > 0 && <div className="zeile"><F l={t('Perspektive')}>{pickAll('pov', figures().map(([i, e]) => [i, e.name]), sc.map((n) => n.id))}</F><F l={t('Ort')}>{pickAll('place', places().map(([i, e]) => [i, e.name]), sc.map((n) => n.id))}</F></div>}
      <F l={t('Mit ausgeben')}><Sel v={off === 0 ? 'ja' : off === l.length ? 'nein' : '*'} on={(v) => v !== '*' && patch(ids, { compile: v === 'ja' ? null : false })} o={[...(off > 0 && off < l.length ? [['*', t('verschieden')] as [string, string]] : []), ['ja', t('Ja')], ['nein', t('Nein')]]} /></F>
      <F l={t('Schlagwörter')}><form className="zeile" onSubmit={(e) => { e.preventDefault(); const w = word.trim(); if (w) void setWords(w, true); setWord(''); }}><input value={word} onChange={(e) => setWord(e.target.value)} placeholder={t('allen hinzufügen')} aria-label={t('Schlagwort allen hinzufügen')} /><button className="btn" disabled={!word.trim()}>{t('Hinzufügen')}</button></form></F>
      {words.length > 0 && <div style={{ display: 'flex', flexWrap: 'wrap', gap: 5 }}>{words.map((w) => { const k = l.filter((n) => n.keywords?.includes(w)).length; return <button key={w} className="btn klein" title={k < l.length ? t('Allen geben') : t('Bei allen entfernen')} style={{ opacity: k < l.length ? 0.65 : 1 }} onClick={() => setWords(w, k < l.length)}>{w} <span className="leise zahl">{k}/{l.length}</span></button>; })}</div>}
      {own.length > 0 && <p className="klein leise">{t('Eigene Felder änderst du in der Gliederung.')}</p>}
    </div>
  );
}
function Card({ n }: { n: BNode }) {
  useStore((s) => s.codex);
  const own = useFields();
  const w = sumWords(n);
  const isScene = ['scene', 'front', 'back'].includes(n.kind);
  return (
    <div className="stapel">
      <F l={t('Titel')}><Edit value={n.title} onSave={(v) => patch(n.id, { title: v })} /></F>
      <F l={t('Zusammenfassung')}><Edit area rows={5} value={n.synopsis} onSave={(v) => patch(n.id, { synopsis: v })} placeholder={t('Was passiert hier?')} /></F>
      <div className="zeile">
        <F l={t('Status')}><Sel v={n.status ?? ''} on={(v) => patch(n.id, { status: v || null })} o={[['', '–'], ...statuses().map((x) => [x, x] as [string, string])]} /></F>
        <F l={t('Etikett')}><Sel v={n.label ?? ''} on={(v) => patch(n.id, { label: v || null })} o={[['', '–'], ...labels().map((x) => [x.name, x.name] as [string, string])]} /></F>
      </div>
      {isScene && <>
        <div className="zeile">
          <F l={t('Perspektive')}><Sel v={n.pov ?? ''} on={(v) => patch(n.id, { pov: v || null })} o={[['', '–'], ...figures().map(([i, e]) => [i, e.name] as [string, string])]} /></F>
          <F l={t('Ort')}><Sel v={n.place ?? ''} on={(v) => patch(n.id, { place: v || null })} o={[['', '–'], ...places().map(([i, e]) => [i, e.name] as [string, string])]} /></F>
        </div>
        <div className="zeile">
          <div className="feld"><span>{t('Spielt am')}</span><StoryDate value={n.date} label={t('Spielt am')} onSave={(v) => patch(n.id, { date: v || null })} /></div>
          <F l={t('Uhrzeit')}><Edit type="time" value={n.time} onSave={(v) => patch(n.id, { time: v || null })} /></F>
        </div>
        <F l={n.tension != null ? t('Spannung: {0} von 10', n.tension) : t('Spannung: noch nicht eingestellt')}><input type="range" className={n.tension == null ? 'unbestimmt' : undefined} min={0} max={10} value={n.tension ?? 5} onChange={(e) => patch(n.id, { tension: +e.target.value })} /></F>
        <F l={n.valence != null ? `${t('Gefühl')}: ${mood(n.valence)}` : t('Gefühl: noch nicht eingestellt')}><input type="range" className={n.valence == null ? 'unbestimmt' : undefined} min={-5} max={5} value={n.valence ?? 0} onChange={(e) => patch(n.id, { valence: +e.target.value })} /></F>
        {lines().length > 0 && <div><span className="etikett">{t('Handlungsstränge')}</span>{lines().map(([i, l]) => <Check key={i} l={l.name} v={!!n.lines?.includes(i)} on={(v) => patch(n.id, { lines: v ? [...(n.lines ?? []), i] : (n.lines ?? []).filter((x) => x !== i) })} />)}</div>}
      </>}
      {isScene && own.map((f) => f.type === 'haken' ? <label key={f.id} className="haken"><FieldCell f={f} n={n} />{f.name}</label> : <F key={f.id} l={f.name}><FieldCell f={f} n={n} /></F>)}
      <div className="zeile">
        <F l={t('Wortziel')}><Num v={n.target ?? 0} leer="" min={0} step={100} on={(v) => patch(n.id, { target: v || null })} /></F>
        <div className="feld fuell"><span>{t('Umfang')}</span><span className="zahl" style={{ padding: '5px 0' }}>{num(w)} {t('Wörter')}{n.target ? ` (${Math.round((w / n.target) * 100)} %)` : ''}</span></div>
      </div>
      <F l={t('Schlagwörter')}><Edit value={(n.keywords ?? []).join(', ')} onSave={(v) => patch(n.id, { keywords: v.split(',').map((x) => x.trim()).filter(Boolean) })} placeholder={t('mit Komma trennen')} /></F>
      <F l={t('Ausgeben')}><Sel v={n.compile === false ? 'nein' : String(n.only ?? '')} on={(v) => patch(n.id, { compile: v === 'nein' ? false : null, only: v === 'nein' || !v ? null : v })} o={[['', t('Immer')], ['druck', t('Nur im gedruckten Buch')], ['ebook', t('Nur im E-Book')], ['nein', t('Gar nicht')]]} /></F>
    </div>
  );
}
function Comments() {
  const all = useStore((s) => s.comments);
  const focus = useStore((s) => s.focus);
  const binder = useStore((s) => s.binder);
  const [here, setHere] = useState(true);
  const [done, setDone] = useState(false);
  const [cur, setCur] = useState<string | null>(null);
  useEffect(() => {
    const f = (e: Event) => {
      const id = (e as CustomEvent).detail;
      setCur(id);
      setTimeout(() => { const el = document.getElementById(`k-${id}`); el?.scrollIntoView({ block: 'nearest' }); const ta = el?.querySelector('textarea'); if (ta && !ta.value) ta.focus(); }, 30);
    };
    addEventListener('kommentar', f);
    return () => removeEventListener('kommentar', f);
  }, []);
  // Welche Kommentare stehen in welcher Szene?
  const [map, setMap] = useState<Record<string, { scene: string; block: number; from: number; to: number; text: string }>>({});
  useEffect(() => {
    let off = false;
    run(async () => {
      const ids = here && focus ? [focus] : scenes(binder).map((n) => n.id);
      const r = await api<Record<string, any>>('scene.nodes', { ids });
      const m: typeof map = {};
      for (const [scene, d] of Object.entries(r)) {
        let b = -1;
        const go = (n: any) => {
          if (['paragraph', 'heading', 'verse', 'message', 'code_block', 'screenplay'].includes(n.type)) {
            b++;
            let o = 0;
            for (const c of n.content ?? []) {
              const l = c.type === 'text' ? c.text.length : c.type === 'hard_break' ? 1 : 0;
              for (const k of c.marks ?? []) if (k.type === 'comment') { const x = m[k.attrs.id]; if (x && x.block === b) { x.to = o + l; x.text += c.text ?? ''; } else if (!x) m[k.attrs.id] = { scene, block: b, from: o, to: o + l, text: c.text ?? '' }; }
              o += l;
            }
          } else (n.content ?? []).forEach(go);
        };
        go(d);
      }
      if (!off) setMap(m);
    });
    return () => { off = true; };
  }, [all, focus, here, binder.length]); // eslint-disable-line
  const list = Object.entries(all).filter(([i, c]) => !c.parent && !c.offen && (map[i] || !here || c.scene === focus && i === cur) && (done || !c.resolved)).sort((a, b) => (map[a[0]]?.scene ?? 'z').localeCompare(map[b[0]]?.scene ?? 'z') || (map[a[0]]?.block ?? 0) - (map[b[0]]?.block ?? 0));
  const replies = (id: string) => Object.entries(all).filter(([, c]) => c.parent === id).sort((a, b) => (a[1].date ?? '').localeCompare(b[1].date ?? ''));
  const remove = async (id: string) => {
    await del('comments', [id, ...replies(id).map((x) => x[0])]);
    const s = map[id]?.scene;
    const v = s && views.get(s);
    if (v) v.dispatch(v.state.tr.removeMark(0, v.state.doc.content.size, v.state.schema.marks.comment.create({ id })).setMeta('roh', true));
  };
  const role = useStore((s) => s.role);
  const who = (c: any) => <span className="klein leise">{c.author || t('Unbekannt')}{c.date ? `, ${dt(Date.parse(c.date))}` : ''}</span>;
  return (
    <div className="stapel">
      <div className="zeile" style={{ flexWrap: 'wrap' }}><Check l={t('Nur diese Szene')} v={here} on={setHere} /><Check l={t('Erledigte zeigen')} v={done} on={setDone} /></div>
      {!list.length && <p className="leise">{t('Keine Kommentare. Markiere eine Stelle im Text und drücke Strg+Alt+K.')}</p>}
      {list.map(([id, c]) => (
        <div key={id} id={`k-${id}`} className={`kommentar${cur === id ? ' jetzt' : ''}${c.resolved ? ' fertig' : ''}`} onClick={() => { setCur(id); const m = map[id]; if (m) set({ view: 'schreiben', ...(get().focus !== m.scene ? { sel: [m.scene], focus: m.scene } : {}), jump: { ...m, n: Math.random() } }); }}>
          <div className="zeile">{who(c)}<span className="fuell" />
            <IB title={c.resolved ? t('Wieder öffnen') : t('Erledigt')} on={!!c.resolved} onClick={(e) => { e.stopPropagation(); void put('comments', id, { resolved: !c.resolved }); }}><CheckI size={15} /></IB>
            {(!guest(role) || c.author === author()) && <IB title={t('Löschen')} onClick={(e) => { e.stopPropagation(); void remove(id); }}><Trash2 size={15} /></IB>}</div>
          {map[id]?.text && <div className="klein kurz leise">„{map[id].text}“</div>}
          <div onClick={(e) => e.stopPropagation()}><Edit area rows={2} readOnly={guest(role) && c.author !== author()} value={c.text} aria-label={t('Kommentar')} onSave={(v) => put('comments', id, { text: v })} /></div>
          {replies(id).map(([ri, r]) => <div key={ri} className="antwort">{who(r)}<div style={{ whiteSpace: 'pre-wrap' }}>{r.text}</div></div>)}
          {cur === id && c.text && <div onClick={(e) => e.stopPropagation()}><Reply on={(v) => put('comments', newId(), { author: author(), date: new Date().toISOString(), text: v, parent: id })} /></div>}
        </div>
      ))}
    </div>
  );
}
function Reply({ on }: { on: (v: string) => void }) {
  const [v, setV] = useState('');
  return <div className="zeile"><input value={v} placeholder={t('Antworten')} aria-label={t('Antworten')} onChange={(e) => setV(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && v.trim()) { on(v.trim()); setV(''); } }} /></div>;
}
function Snaps({ n }: { n: BNode }) {
  const [l, setL] = useState<any[]>([]);
  const [name, setName] = useState('');
  const load = () => run(async () => setL(await api('snap.list', { scene: n.id })));
  useEffect(() => { void load(); }, [n.id]); // eslint-disable-line
  const make = async () => { await SceneDoc.all.get(n.id)?.flush(); await run(() => api('snap.create', { scene: n.id, name: name || t('Stand vom {0}', dt(Date.now())) })); setName(''); await load(); toast(t('Stand gespeichert')); };
  const K: Record<string, string> = { hand: '', auto: t('automatisch'), word: 'Word', refactor: t('vor Ersetzen') };
  return (
    <div className="stapel">
      <div className="zeile"><input value={name} placeholder={t('Name')} aria-label={t('Name des Stands')} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && make()} /><button className="btn haupt" onClick={make}><Camera size={16} />{t('Stand sichern')}</button></div>
      {!l.length && <p className="leise">{t('Ein Stand hält fest, wie die Szene jetzt aussieht. Du kannst ihn später vergleichen oder zurückholen.')}</p>}
      <div className="liste">{l.map((s) => (
        <div key={s.id} className="eintrag" style={{ cursor: 'default', flexWrap: 'wrap' }}>
          <div style={{ flex: '1 1 150px', minWidth: 0 }}><div className="kurz" title={s.name}>{s.name}</div><div className="klein leise">{dt(s.ts)}, {num(s.words)} {t('Wörter')}{K[s.kind] ? `, ${K[s.kind]}` : ''}</div></div>
          <button className="btn" title={t('Zwei Fassungen nebeneinander, Absatz für Absatz auswählen')} onClick={() => set({ modal: { name: 'vergleich', data: { scene: n.id, a: s.id, mix: true } } })}>{t('Vergleichen')}</button>
          <button className="btn" onClick={() => confirm(t('Diesen Stand zurückholen?'), t('Der jetzige Text wird vorher automatisch als eigener Stand gesichert.'), t('Zurückholen'), async () => { await act('snap.restore', { id: s.id, scene: n.id }); reloadScenes([n.id]); await load(); })}>{t('Zurückholen')}</button>
        </div>))}</div>
    </div>
  );
}
type Spot = { level: number; at: number; block: number; from: number; to: number; text: string };
/** Überarbeitungsdurchgänge: filtern, anspringen, einzeln oder gesammelt annehmen und verwerfen. */
function Passes() {
  const [l, setL] = useState<{ id: string; spots: Spot[] }[]>([]);
  const [lv, setLv] = useState(0);
  const [here, setHere] = useState(true);
  const focus = useStore((s) => s.focus);
  const saving = useStore((s) => s.saving);
  const load = () => run(async () => setL(await api('pass.list')));
  useEffect(() => { if (!saving) void load(); }, [focus, saving]); // eslint-disable-line
  const all = l.flatMap((x) => x.spots.map((s, index) => ({ ...s, id: x.id, index })));
  if (!all.length) return null;
  const COLOR = passNames();
  const levels = [...new Set(all.map((x) => x.level))].sort();
  const cur = levels.includes(lv) ? lv : 0;
  const show = all.filter((x) => (!cur || x.level === cur) && (!here || x.id === focus));
  const done = async (r: unknown) => { reloadScenes(r as string[]); await load(); await refresh(); };
  const one = async (x: (typeof all)[number], accept: boolean) => { await SceneDoc.all.get(x.id)?.flush(); await done(await act('pass.resolve', { ids: [x.id], accept, spots: [{ index: x.index, text: x.text }] })); };
  const every = async (accept: boolean) => { const ids = [...new Set(show.map((x) => x.id))]; await flushAll(); await done(await act('pass.resolve', { ids, level: cur, accept })); toast(accept ? t('Durchgang angenommen') : t('Durchgang verworfen'), 'ok', { label: t('Rückgängig'), run: async () => { const { undoStructure } = await import('../store'); await undoStructure(); } }); };
  return (
    <section className="stapel" style={{ gap: 9 }}>
      <h3>{t('Überarbeitungsdurchgänge')}</h3>
      <div className="stapel" style={{ gap: 6 }}><Sel v={String(cur)} on={(v) => setLv(+v)} aria-label={t('Durchgang')} o={[['0', t('Alle Durchgänge')], ...levels.map((x) => [String(x), `${COLOR[x]} (${all.filter((y) => y.level === x).length})`] as [string, string])]} /><Check l={t('Nur diese Szene')} v={here} on={setHere} /></div>
      {!show.length && <p className="leise klein">{t('In dieser Szene steht nichts aus diesem Durchgang.')}</p>}
      <div className="liste" style={{ maxHeight: 380, overflow: 'auto' }}>{show.slice(0, 200).map((x) => <div key={`${x.id}-${x.index}`} className="eintrag durchgang" style={{ borderLeft: `3px solid var(--p${x.level})` }} onClick={() => { set({ sel: [x.id], focus: x.id, view: 'schreiben', jump: { scene: x.id, block: x.block, from: x.from, to: x.to, n: Math.random() } }); }}>
        <span className="fuell"><span className="durchgang-text">{x.text.trim() || '␣'}</span><span className="klein leise">{!here && `${find(x.id)?.title ?? ''}, `}{x.at ? dt(x.at) : COLOR[x.level]}</span></span>
        <IB title={t('Stelle annehmen')} onClick={(e) => { e.stopPropagation(); void one(x, true); }}><CheckI size={15} /></IB><IB title={t('Stelle verwerfen')} onClick={(e) => { e.stopPropagation(); void one(x, false); }}><X size={15} /></IB></div>)}</div>
      {show.length > 1 && <div className="zeile"><button className="btn fuell" onClick={() => every(true)}>{t('{0} annehmen', show.length)}</button><button className="btn fuell" onClick={() => confirm(t('Stellen verwerfen?'), t('Der Text dieser {0} Stellen wird entfernt. Du kannst das rückgängig machen.', show.length), t('Verwerfen'), () => every(false))}>{t('{0} verwerfen', show.length)}</button></div>}
    </section>
  );
}
function Changes() {
  const [c, setC] = useState<Record<string, number>>({});
  const [by, setBy] = useState<{ name: string; count: number; scenes: string[] }[]>([]);
  const role = useStore((s) => s.role);
  const focus = useStore((s) => s.focus);
  const saving = useStore((s) => s.saving);
  const load = () => run(async () => { setC(await api('scene.changes')); setBy(await api('scene.authors')); });
  useEffect(() => { if (!saving) void load(); }, [focus, saving]); // eslint-disable-line
  const go = async (ids: string[], accept: boolean, who?: string) => { await flushAll(); const r = (await act('scene.resolve', { ids, accept, author: who })) as string[]; reloadScenes(r); await load(); await refresh(); toast(accept ? t('Änderungen angenommen') : t('Änderungen abgelehnt'), 'ok'); };
  // Einzelne Änderung an der Schreibmarke
  const one = async (accept: boolean) => {
    const v = views.get(focus ?? '');
    if (!v) return;
    const { from, to } = v.state.selection;
    const ids = new Set<string>();
    v.state.doc.nodesBetween(Math.max(0, from - 1), Math.min(v.state.doc.content.size, to + 1), (x) => { x.marks.forEach((m) => ['ins', 'del', 'fmt'].includes(m.type.name) && ids.add(m.attrs.id)); for (const k of ['mark_ins', 'mark_del', 'fmt_change', 'row_ins', 'row_del', 'm_ins', 'm_del']) if (x.attrs[k]?.id) ids.add(x.attrs[k].id); });
    if (!ids.size) return toast(t('An der Schreibmarke gibt es keine vorgeschlagene Änderung.'));
    await act('scene.resolve', { ids: [focus], accept, only: [...ids] });
    reloadScenes([focus!]);
    await load();
  };
  const l = Object.entries(c);
  return (
    <div className="stapel">
      {!l.length && <p className="leise">{t('Keine offenen Vorschläge. Sie entstehen, wenn du „Änderungen vorschlagen“ einschaltest oder eine Word-Datei aus dem Lektorat einliest.')}</p>}
      {l.length > 0 && guest(role) && <div className="liste">{l.map(([id, k]) => <div key={id} className="eintrag" onClick={() => set({ sel: [id], focus: id, view: 'schreiben' })}><span className="fuell kurz">{placeOf(id)} › {find(id)?.title}</span><span className="zahl leise">{k}</span></div>)}</div>}
      {l.length > 0 && !guest(role) && <>
        {by.length > 1 && <div className="feld"><span>{t('Nach Person')}</span><div className="liste">{by.map((x) => <div key={x.name} className="eintrag" style={{ cursor: 'default' }}><span className="dabei-hier" style={{ background: tone(x.name) }}>{initials(x.name)}</span><span className="fuell kurz">{x.name || t('Unbekannt')}</span><span className="zahl leise">{x.count}</span>
          <IB title={t('Alle Vorschläge von {0} annehmen', x.name || t('Unbekannt'))} onClick={() => go(x.scenes, true, x.name)}><CheckI size={15} /></IB><IB title={t('Alle Vorschläge von {0} ablehnen', x.name || t('Unbekannt'))} onClick={() => go(x.scenes, false, x.name)}><X size={15} /></IB></div>)}</div></div>}
        <div className="feld"><span>{t('An der Schreibmarke')}</span><div className="zeile"><button className="btn fuell" onMouseDown={(e) => e.preventDefault()} onClick={() => one(true)}><CheckI size={15} />{t('Annehmen')}</button><button className="btn fuell" onMouseDown={(e) => e.preventDefault()} onClick={() => one(false)}><X size={15} />{t('Ablehnen')}</button></div></div>
        <div className="liste">{l.map(([id, k]) => <div key={id} className={`eintrag${id === focus ? ' an' : ''}`} onClick={() => set({ sel: [id], focus: id, view: 'schreiben' })}><span className="fuell kurz">{placeOf(id)} › {find(id)?.title}</span><span className="zahl leise">{k}</span>
          <IB title={t('Alle in dieser Szene annehmen')} onClick={(e) => { e.stopPropagation(); void go([id], true); }}><CheckI size={15} /></IB><IB title={t('Alle in dieser Szene ablehnen')} onClick={(e) => { e.stopPropagation(); void go([id], false); }}><X size={15} /></IB></div>)}</div>
        <div className="zeile"><button className="btn fuell" onClick={() => confirm(t('Alles annehmen?'), t('Alle Vorschläge im ganzen Manuskript werden übernommen.'), t('Alles annehmen'), () => go(l.map((x) => x[0]), true))}>{t('Alles annehmen')}</button><button className="btn fuell" onClick={() => confirm(t('Alles ablehnen?'), t('Der ursprüngliche Text bleibt überall stehen.'), t('Alles ablehnen'), () => go(l.map((x) => x[0]), false))}>{t('Alles ablehnen')}</button></div>
      </>}
    </div>
  );
}
export function Inspector() {
  const tab = useStore((s) => s.inspector);
  const role = useStore((s) => s.role);
  const focus = useStore((s) => s.focus);
  const binder = useStore((s) => s.binder);
  const n = useMemo(() => find(focus, binder), [focus, binder]);
  const sel = useStore((s) => s.sel);
  const many = useMemo(() => sel.map((i) => find(i, binder)).filter((x): x is BNode => !!x && !x.trashed && x.kind !== 'manuscript'), [sel, binder]);
  const T: [string, string, any][] = [['karte', t('Karteikarte'), <Tag size={17} />], ['blick', t('In dieser Szene'), <Eye size={17} />], ['notizen', t('Notizen'), <StickyNote size={17} />], ['offen', t('Offene Stellen'), <Flag size={17} />], ['kommentare', t('Kommentare'), <MessageSquare size={17} />], ['aenderungen', t('Vorgeschlagene Änderungen'), <FileText size={17} />], ['staende', t('Stände'), <History size={17} />], ['synonyme', t('Synonyme'), <BookA size={17} />]];
  return (
    <>
      <div className="kopfzeile" role="toolbar" aria-label={t('Seitenleiste')}>{T.map(([k, l, i]) => <IB key={k} title={l} on={tab === k} onClick={() => set({ inspector: k })}>{i}</IB>)}<span className="fuell" /><IB title={t('Seitenleiste schließen')} onClick={() => set({ inspector: null })}><X size={16} /></IB></div>
      <div className="inhalt">
        <h3 style={{ marginBottom: 12 }}>{T.find((x) => x[0] === tab)?.[1]}</h3>
        {!n ? <p className="leise">{t('Wähle links einen Eintrag.')}</p>
          : tab === 'karte' ? many.length > 1 ? <Many l={many} /> : <fieldset disabled={guest(role)} style={{ all: 'unset', display: 'block' }}><Card key={n.id} n={n} /></fieldset>
          : tab === 'notizen' ? <Notes n={n} /> : tab === 'blick' ? <InScene key={n.id} n={n} /> : tab === 'offen' ? <OpenSpots />
          : tab === 'kommentare' ? <Comments /> : tab === 'aenderungen' ? <div className="stapel" style={{ gap: 22 }}><Changes /><Passes /></div> : tab === 'staende' ? <Snaps key={n.id} n={n} /> : tab === 'synonyme' ? <Thesaurus /> : null}
      </div>
    </>
  );
}
