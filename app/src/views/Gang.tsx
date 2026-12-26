import { Check as Done, ChevronLeft, ChevronRight, MessageSquarePlus, Pause, Play, Square } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { TextSelection } from 'prosemirror-state';
import { api } from '../api';
import { num, t, tempoWort } from '../i18n';
import { te } from '../meldungen';
import { faults, ruleOff, shown as wording } from '../editor/grammar';
import { respell, spelling, spellOn } from '../editor/spell';
import { at, blocks, blockText } from '../editor/pos';
import { paint, views } from '../editor/SceneEditor';
import { schema } from '../editor/schema';
import { author, newId } from '../editor/suggest';
import * as tts from '../editor/tts';
import { find, flushAll, get, project, put, run, scenes, set, setPrefs, toast, useStore, type BNode, placeOf } from '../store';
import { Check, IB, Sel } from '../ui/kit';
import { CAT, styleOpts } from './StylePanel';
import { SceneGoals } from './Vergleich';
import { Page, useShown } from './Write';

const M = schema.marks;
type Spot = { block: number; from: number; to: number; kind: string; title: string; text: string; word: string; rep: string[]; rule?: string; cut?: boolean; vor?: [number, number, number] };
/** Bei diesen Hinweisen hilft oft schon das Streichen. */
const CUT = ['fuellwort', 'adverb'];
/** Beim Durchgang ohne Auswahl aus: Diese Hinweise gelten der ganzen Szene, nicht einer Stelle. */
const WHOLE = ['dialoganteil', 'rhythmus', 'haeufigkeit', 'lesbarkeit'];

async function look(id: string, kind: 'stilgang' | 'fehler', skip: string[]): Promise<Spot[]> {
  if (kind === 'stilgang') {
    const r = await api('style.analyze', { ids: [id], opts: styleOpts() });
    return r.findings.filter((f: any) => !WHOLE.includes(f.cat) && !skip.includes(f.cat)).map((f: any): Spot => ({ block: r.blocks[f.block][1], from: f.from, to: f.to, kind: f.cat, title: t(CAT[f.cat] ?? f.cat), text: f.hint, word: f.word, vor: f.vor && [r.blocks[f.vor[0]][1], f.vor[1], f.vor[2]],
      // „sehr hübsch“: das zweite Wort allein; gestrichen wird nur ein einzelnes Wort
      rep: f.cat === 'adverb' && /^\S+ \S+$/.test(f.word) ? [f.word.split(' ')[1]] : [], cut: CUT.includes(f.cat) && !/\s/.test(f.word) }));
  }
  const d = await api('scene.node', { id });
  const bl: string[] = [];
  // Was gelöscht werden soll, wird nicht mehr geprüft
  const gone: [number, number][][] = [];
  const w = (n: any) => { if (['paragraph', 'heading', 'verse', 'message', 'screenplay', 'code_block'].includes(n.type)) { let o = 0; gone.push([]); for (const c of n.content ?? []) { const k = c.type === 'text' ? c.text.length : c.type === 'hard_break' ? 1 : 0; if ((c.marks ?? []).some((m: any) => m.type === 'del')) gone[gone.length - 1].push([o, o + k]); o += k; } } if (['paragraph', 'heading', 'verse', 'message', 'screenplay', 'code_block'].includes(n.type)) bl.push((n.content ?? []).map((c: any) => (c.type === 'text' ? c.text : c.type === 'hard_break' ? '\n' : '')).join('')); else (n.content ?? []).forEach(w); };
  w(d);
  const lang = String(project().lang ?? 'de');
  const [g, sp] = await Promise.all([/^(de|en)/.test(lang) ? faults(bl) : [], spelling() ? api<{ hits?: [number, number][][] }>('spell.check', { lang, blocks: bl }) : { hits: [] }]);
  const free = (b: number, from: number, to: number) => !gone[b].some(([x, y]) => from < y && to > x);
  return bl.flatMap((x, b) => [
    ...(g[b] ?? []).filter(([from, to]) => free(b, from, to)).map(([from, to, msg, rep, rule]): Spot => ({ block: b, from, to, kind: 'G', title: rule === 'TIPPFEHLER' ? t('Rechtschreibung') : t('Grammatik und Zeichen'), text: te(msg), word: x.slice(from, to), rep, rule })),
    ...(sp.hits?.[b] ?? []).filter(([from, to]) => free(b, from, to) && !(g[b] ?? []).some(([x, y]) => from < y && to > x)).map(([from, to]): Spot => ({ block: b, from, to, kind: 'WORT', title: t('Unbekanntes Wort'), text: t('Dieses Wort steht nicht im Wörterbuch. Ist es richtig geschrieben, nimm es auf.'), word: x.slice(from, to), rep: [] })),
  ].sort((a, c) => a.from - c.from));
}
/** Stelle für Stelle durch das Buch: links der Text zum Ändern, rechts genau ein Hinweis. */
export function Gang({ kind }: { kind: 'stilgang' | 'fehler' }) {
  const binder = useStore((s) => s.binder);
  const focus = useStore((s) => s.focus);
  const all = useMemo(() => scenes(binder).filter((n) => n.words && !['note', 'file', 'web'].includes(n.kind)), [binder]);
  const state = useStore((s) => s.settings.gang) ?? {};
  const key = kind === 'stilgang' ? 'stil' : 'fehler';
  const done: Record<string, number> = state[key] ?? {};
  const skip: string[] = useStore((s) => s.prefs.gangAus) ?? [];
  const lang = useStore((s) => String(s.settings.project?.lang ?? 'de'));
  const pos = Math.max(0, all.findIndex((n) => n.id === focus));
  const n: BNode | undefined = all[pos];
  const [l, setL] = useState<Spot[] | null>(null);
  const [i, setI] = useState(0);
  const [kept, setKept] = useState<Set<string>>(new Set());
  const saving = useStore((s) => s.saving);
  const hits = useMemo(() => (l ?? []).filter((x) => !kept.has(`${n?.id}|${x.kind}|${x.word}|${x.block}|${x.from}`)), [l, kept, n?.id]);
  const cur = hits[Math.min(i, hits.length - 1)];
  const goto = (id: string) => { setI(0); setL(null); set({ sel: [id], focus: id }); };
  useEffect(() => { if (n && (focus !== n.id || get().sel.length !== 1)) set({ sel: [n.id], focus: n.id }); }, [n?.id]); // eslint-disable-line
  // Nach jeder Änderung am Text neu prüfen
  useEffect(() => {
    if (!n || saving) return;
    let off = false;
    const h = setTimeout(() => void run(async () => { await flushAll(); const r = await look(n.id, kind, skip); if (!off) setL(r); }), l ? 350 : 0);
    return () => { off = true; clearTimeout(h); };
  }, [n?.id, n?.updated, saving === 0, skip.join(), lang]); // eslint-disable-line
  // Vorschläge für ein unbekanntes Wort erst holen, wenn es dran ist
  const [tip, setTip] = useState<{ w: string; l: string[] }>({ w: '', l: [] });
  useEffect(() => { if (cur?.kind !== 'WORT' || cur.rep.length) return; let off = false; void api<string[]>('spell.suggest', { word: cur.word, lang }).then((x) => !off && setTip({ w: cur.word, l: x.slice(0, 4) })).catch(() => {}); return () => { off = true; }; }, [cur?.word, cur?.kind]); // eslint-disable-line
  // Die Stelle hervorheben und ins Bild holen
  useEffect(() => {
    if (!n) return;
    let k = 0;
    let off = false;
    const show = () => {
      if (off) return;
      const v = views.get(n.id);
      if (!v) { if (k++ < 60) setTimeout(show, 50); return; }
      paint(n.id, 'gang', cur ? [...(cur.vor ? [{ block: cur.vor[0], from: cur.vor[1], to: cur.vor[2], cls: 'such' }] : []), { block: cur.block, from: cur.from, to: cur.to, cls: 'such jetzt' }] : []);
      const b = cur && blocks(v.state.doc)[cur.block];
      const box = v.dom.closest('.rolle');
      if (!b || !box || cur.from > blockText(b.node).length) return;
      const y = v.coordsAtPos(at(b, cur.from)).top - box.getBoundingClientRect().top;
      if (y < 90 || y > box.clientHeight - 140) box.scrollBy({ top: y - box.clientHeight * 0.38, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
    };
    show();
    return () => { off = true; };
  }, [n?.id, cur?.block, cur?.from, cur?.to, l]); // eslint-disable-line
  useEffect(() => () => views.forEach((_v, id) => paint(id, 'gang', [])), []);
  const swap = (x: Spot, r: string) => {
    const v = views.get(n!.id);
    const b = v && blocks(v.state.doc)[x.block];
    if (!v || !b) return;
    const tx = blockText(b.node);
    let [f, e] = [x.from, x.to];
    // Beim Streichen bleibt genau ein Leerzeichen und ein großer Satzanfang stehen
    let big: string | null = null;
    if (!r) {
      if (tx[e] === ' ') e++; else if (tx[f - 1] === ' ') f--;
      if ((f === 0 || /[.!?…:„“"]\s?$/.test(tx.slice(0, f))) && /^\p{Lu}/u.test(tx.slice(x.from)) && tx[e]) { big = tx[e].toUpperCase(); e++; }
    }
    const [a, z] = [at(b, f), at(b, e, true)];
    v.dispatch(big ?? r ? v.state.tr.insertText(big ?? r, a, z) : v.state.tr.delete(a, z));
    setL((o) => (o ?? []).filter((y) => y !== x));
  };
  const keep = (x: Spot) => { setKept((s) => new Set(s).add(`${n!.id}|${x.kind}|${x.word}|${x.block}|${x.from}`)); };
  const finish = async () => {
    await put('settings', 'gang', { [key]: { ...done, [n!.id]: Date.now() } });
    const next = [...all.slice(pos + 1), ...all.slice(0, pos)].find((x) => !done[x.id]);
    if (next) goto(next.id); else toast(t('Geschafft. Du bist das ganze Buch durchgegangen.'));
  };
  const allow = (w: string) => run(async () => { const o = get().settings.stil ?? {}; const whitelist = [...new Set([...(o.whitelist ?? []), w.toLowerCase()])]; await put('settings', 'stil', { whitelist }); setL((q) => (q ?? []).filter((y) => y.word.toLowerCase() !== w.toLowerCase())); });
  const move = (d: number) => setI((v) => Math.max(0, Math.min(hits.length - 1, Math.min(v, hits.length - 1) + d)));
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if (!e.altKey || e.ctrlKey || get().modal) return; if (e.key === 'ArrowDown') move(1); else if (e.key === 'ArrowUp') move(-1); else return; e.preventDefault(); };
    addEventListener('keydown', k);
    return () => removeEventListener('keydown', k);
  });
  const list = useShown();
  if (!n) return <div className="leer"><h2>{t('Noch kein Text')}</h2><p>{t('Sobald du etwas geschrieben hast, gehst du hier Stelle für Stelle durch dein Buch.')}</p><button className="btn haupt" onClick={() => set({ view: 'schreiben' })}>{t('Zum Schreiben')}</button></div>;
  const ready = all.filter((x) => done[x.id]).length;
  return (
    <div className="gang">
      <Page key={n.id} list={list.length === 1 ? list : [n]} />
      <aside className="fund" aria-label={t('Hinweis')}>
        {kind === 'stilgang' && n && <SceneGoals id={n.id} />}
        <div className="stapel" style={{ gap: 7 }}>
          <div className="zeile"><b className="fuell kurz" title={n.title}>{n.title}</b><IB title={t('Vorige Szene')} disabled={!pos} onClick={() => goto(all[pos - 1].id)}><ChevronLeft size={17} /></IB><IB title={t('Nächste Szene')} disabled={pos >= all.length - 1} onClick={() => goto(all[pos + 1].id)}><ChevronRight size={17} /></IB></div>
          <span className="balken" style={{ width: '100%' }}><i style={{ width: `${(ready / all.length) * 100}%`, background: 'var(--gruen)' }} /></span>
          <span className="klein leise">{t('{0} von {1} Szenen durchgesehen', num(ready), num(all.length))}</span>
        </div>
        {!l ? <p className="leise">{t('Prüfe …')}</p> : cur ? <div className="hinweis" aria-live="polite">
          <div className="zeile klein leise"><span className="fuell">{t('Stelle {0} von {1}', Math.min(i, hits.length - 1) + 1, hits.length)}</span><IB title={t('Vorige Stelle (Alt+Pfeil hoch)')} disabled={i <= 0} onClick={() => move(-1)}><ChevronLeft size={16} /></IB><IB title={t('Nächste Stelle (Alt+Pfeil runter)')} disabled={i >= hits.length - 1} onClick={() => move(1)}><ChevronRight size={16} /></IB></div>
          <h3>{cur.title}</h3>
          <p className="wort">{cur.word.length > 160 ? `${cur.word.slice(0, 160)} …` : cur.word}</p>
          <p>{cur.text}</p>
          {(cur.rep.length > 0 || (cur.kind === 'WORT' && tip.w === cur.word && tip.l.length > 0)) && <div className="ersetzen"><span className="klein leise">{t('Ersetzen durch')}</span><div>{(cur.rep.length ? cur.rep : tip.l).slice(0, 5).map((r) => <button key={r} className="btn" onClick={() => swap(cur, r)}>{wording(r, cur.word)}</button>)}</div></div>}
          {cur.cut && <button className="btn haupt" onClick={() => swap(cur, '')}>{t('Streichen')}</button>}
          <button className="btn" onClick={() => keep(cur)}>{t('So lassen')}</button>
          {cur.kind === 'WORT' && <button className="btn" onClick={() => run(async () => { await api('spell.learn', { word: cur.word }); respell(); setL((q) => (q ?? []).filter((y) => y.word !== cur.word)); })}>{t('Ins eigene Wörterbuch')}</button>}
          {cur.rule && <button className="btn leicht" onClick={() => { void ruleOff(cur.rule!); setL((q) => (q ?? []).filter((y) => y.rule !== cur.rule)); }}>{t('Diese Regel nicht mehr prüfen')}</button>}
          {kind === 'stilgang' && cur.to - cur.from < 40 && <button className="btn leicht" onClick={() => void allow(cur.word)}>{t('Im ganzen Buch erlauben')}</button>}
          <p className="klein leise">{t('Du kannst auch direkt links im Text ändern.')}</p>
        </div> : <div className="hinweis"><h3>{l.length ? t('Alles angesehen') : t('Hier ist nichts zu tun')}</h3><p>{l.length ? t('Du hast in dieser Szene jede Stelle entschieden.') : t('In dieser Szene gibt es keinen Hinweis.')}</p><button className="btn haupt" onClick={() => void finish()}><Done size={17} />{ready + (done[n.id] ? 0 : 1) >= all.length ? t('Szene fertig') : t('Fertig, nächste Szene')}</button></div>}
        {cur && <button className="btn leicht" onClick={() => void finish()}>{t('Szene abhaken und weiter')}</button>}
        {kind === 'stilgang' && <details><summary>{t('Worauf achten?')}</summary><div className="stapel" style={{ gap: 0, marginTop: 6 }}>{Object.entries(CAT).filter(([k]) => !WHOLE.includes(k)).map(([k, v]) => <Check key={k} l={t(v)} v={!skip.includes(k)} on={(on) => setPrefs({ gangAus: on ? skip.filter((x) => x !== k) : [...skip, k] })} />)}</div></details>}
        {kind === 'fehler' && !spelling() && <div className="stapel" style={{ gap: 8 }}><p className="klein leise">{t('Ohne Wörterbuch findet die Prüfung nur die häufigsten Tippfehler. Es wird einmal geladen, rund 5 MB, danach prüft dein Rechner allein.')}</p><button className="btn" onClick={() => void spellOn().then((ok) => ok && toast(t('Rechtschreibung ist eingeschaltet')))}>{t('Wörterbuch laden')}</button></div>}
        {ready > 0 && <button className="btn leicht klein" onClick={() => void put('settings', 'gang', { [key]: null })}>{t('Von vorn beginnen')}</button>}
      </aside>
    </div>
  );
}
/** Das Buch hören und dabei Stellen merken. */
export function Hear() {
  const list = useShown();
  const binder = useStore((s) => s.binder);
  const all = useMemo(() => scenes(binder).filter((n) => n.words && !['note', 'file', 'web'].includes(n.kind)), [binder]);
  const state = tts.useTts();
  const now = tts.useNow();
  const comments = useStore((s) => s.comments);
  const rate = useStore((s) => s.prefs.tempo) ?? 1;
  const [note, setNote] = useState('');
  const box = useRef<HTMLTextAreaElement>(null);
  const [spot, setSpot] = useState<tts.Spoken | null>(null);
  useEffect(() => () => tts.stop(), []);
  const cur = list[0] ?? all[0];
  const pos = all.findIndex((n) => n.id === cur?.id);
  const go = (id: string) => { tts.stop(); set({ sel: [id], focus: id }); };
  const start = () => {
    const v = views.get(cur.id);
    if (!v) return;
    v.dispatch(v.state.tr.setSelection(TextSelection.atStart(v.state.doc)));
    v.focus();
    void tts.speak();
  };
  const mark = () => { const x = now; if (!x) return; if (state === 'an') tts.pause(); setSpot(x); setNote(''); setTimeout(() => box.current?.focus(), 30); };
  const save = async () => {
    const x = spot!;
    const v = views.get(x.id);
    const b = v && blocks(v.state.doc)[x.block];
    if (v && b) {
      const id = newId();
      v.dispatch(v.state.tr.addMark(at(b, x.from), at(b, x.to, true), M.comment.create({ id })).setMeta('roh', true));
      await put('comments', id, { author: author() || t('Ich'), date: new Date().toISOString(), text: note.trim() || t('Beim Hören gestolpert'), scene: x.id });
    }
    setSpot(null);
    if (state === 'pause') tts.pause();
  };
  if (!cur || !all.length) return <div className="leer"><h2>{t('Noch kein Text')}</h2><p>{t('Beim Zuhören fallen holprige Sätze auf, die das Auge überliest.')}</p></div>;
  const mine = Object.values(comments).filter((c: any) => c.scene === cur.id && !c.parent && !c.resolved);
  return (
    <div className="gang">
      <Page key={cur.id} list={[cur]} />
      <aside className="fund" aria-label={t('Anhören')}>
        <div className="zeile"><b className="fuell kurz">{cur.title}</b><IB title={t('Vorige Szene')} disabled={pos <= 0} onClick={() => go(all[pos - 1].id)}><ChevronLeft size={17} /></IB><IB title={t('Nächste Szene')} disabled={pos < 0 || pos >= all.length - 1} onClick={() => go(all[pos + 1].id)}><ChevronRight size={17} /></IB></div>
        <div className="hinweis">
          <div className="zeile">{state === 'aus' ? <button className="btn haupt gross fuell" onClick={start}><Play size={19} />{t('Szene vorlesen')}</button> : <><button className="btn haupt gross fuell" onClick={tts.pause}>{state === 'pause' ? <Play size={19} /> : <Pause size={19} />}{state === 'pause' ? t('Weiter') : t('Pause')}</button><IB title={t('Vorlesen beenden')} onClick={tts.stop}><Square size={17} /></IB></>}</div>
          <label className="feld"><span>{t('Tempo')}: {tempoWort(rate)}</span><input type="range" min={0.6} max={1.8} step={0.1} value={rate} onChange={(e) => { tts.setRate(+e.target.value); void setPrefs({ tempo: +e.target.value }); }} /></label>
          <button className="btn" disabled={!now} onClick={mark}><MessageSquarePlus size={17} />{t('Diesen Satz merken')}</button>
          {spot && <div className="stapel" style={{ gap: 7 }}><p className="wort">{spot.text.trim()}</p><textarea ref={box} rows={3} value={note} aria-label={t('Was stört dich?')} placeholder={t('Was stört dich? Du kannst das Feld auch leer lassen.')} onChange={(e) => setNote(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); void save(); } }} /><div className="zeile"><button className="btn haupt fuell" onClick={() => void save()}>{t('Merken und weiter')}</button><button className="btn" onClick={() => setSpot(null)}>{t('Abbrechen')}</button></div></div>}
          <p className="klein leise">{t('Hör zu und lies nicht mit. Wo du stolperst, stolpern auch deine Leser. Der gemerkte Satz bekommt einen Kommentar.')}</p>
        </div>
        {mine.length > 0 && <div className="stapel" style={{ gap: 8 }}><h3>{t('Gemerkt in dieser Szene')}</h3>{mine.map((c: any, i) => <p key={i} className="klein">{c.text}</p>)}<button className="btn" onClick={() => set({ view: 'schreiben', inspector: 'kommentare' })}>{t('Beim Schreiben ansehen')}</button></div>}
      </aside>
    </div>
  );
}
export const chapterOf = (id: string) => placeOf(id) || (find(id)?.title ?? '');
export { Sel };
