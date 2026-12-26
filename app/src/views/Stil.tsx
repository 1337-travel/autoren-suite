import { Check as Ok, ChevronLeft, ChevronRight, ListFilter } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api';
import { paint, views } from '../editor/SceneEditor';
import { komma, num, t } from '../i18n';
import { find, flushAll, get, parentOf, placeOf, put, run, scenes, set, setPrefs, useStore } from '../store';
import { Check, IB, Sel } from '../ui/kit';
import { CAT, GENRE, Rhythm, styleOpts, WARUM, type Finding } from './StylePanel';
import { Page } from './Write';

type Eine = { findings: Finding[]; metrics: any; blocks: [string, number][] };
type Treffer = Finding & { scene: string; b: number };
/** Ergebnisse je Szene. Geprüft wird nur neu, was sich geändert hat. */
const merk = new Map<string, { k: string; r: Eine }>();
/** Die ganze Stilprüfung mit Platz: links alle Stellen im Satz, rechts der Text zum Ändern. */
export function Stil() {
  const binder = useStore((s) => s.binder);
  const focus = useStore((s) => s.focus);
  const saving = useStore((s) => s.saving);
  const prefs = useStore((s) => s.prefs.stil) ?? {};
  const own = useStore((s) => s.settings.stil) ?? {};
  const wo = (useStore((s) => s.prefs.stilWo) as string) ?? 'szene';
  const all = useMemo(() => scenes(binder).filter((n) => n.words && !['note', 'file', 'web'].includes(n.kind)), [binder]);
  const pos = Math.max(0, all.findIndex((n) => n.id === focus));
  const n = all[pos];
  const list = useMemo(() => (!n ? [] : wo === 'buch' ? all : wo === 'kapitel' ? all.filter((x) => parentOf(x.id)?.id === parentOf(n.id)?.id) : [n]), [all, n, wo]);
  const opts = JSON.stringify(styleOpts());
  const [tick, setTick] = useState(0);
  const [cat, setCat] = useState('');
  const [show, setShow] = useState(80);
  const [cur, setCur] = useState<string>('');
  const box = useRef<HTMLDivElement>(null);
  const key = list.map((x) => `${x.id}:${x.updated}`).join();
  useEffect(() => { if (n && focus !== n.id) set({ sel: [n.id], focus: n.id }); }, [n?.id]); // eslint-disable-line
  useEffect(() => {
    if (saving || !list.length) return;
    let off = false;
    const h = setTimeout(() => void run(async () => {
      await flushAll();
      let i = 0;
      for (const x of list) {
        const k = `${x.updated}|${opts}`;
        if (merk.get(x.id)?.k === k) continue;
        const r = await api('style.analyze', { ids: [x.id], opts: JSON.parse(opts) });
        if (off) return;
        merk.set(x.id, { k, r });
        if (++i % 6 === 0) setTick((v) => v + 1);
      }
      if (!off) setTick((v) => v + 1);
    }), 250);
    return () => { off = true; clearTimeout(h); };
  }, [key, saving === 0, opts]); // eslint-disable-line
  const ready = list.filter((x) => merk.has(x.id));
  const hits = useMemo<Treffer[]>(() => ready.flatMap((x) => { const r = merk.get(x.id)!.r; return r.findings.map((f) => ({ ...f, scene: x.id, b: r.blocks[f.block][1] })); }), [tick, key]); // eslint-disable-line
  const counts = useMemo(() => { const c: Record<string, number> = {}; hits.forEach((x) => { c[x.cat] = (c[x.cat] ?? 0) + 1; }); return c; }, [hits]);
  const f = useMemo(() => hits.filter((x) => !cat || x.cat === cat), [hits, cat]);
  const id = (x: Treffer) => `${x.scene}|${x.b}|${x.from}|${x.cat}`;
  const at = f.findIndex((x) => id(x) === cur);
  // Im Text rechts alles Gezeigte unterstreichen
  useEffect(() => {
    if (!n) return;
    const go = () => paint(n.id, 'stil', f.filter((x) => x.scene === n.id).map((x) => ({ block: x.b, from: x.from, to: x.to, cls: `st s${x.sev}${id(x) === cur ? ' jetzt' : ''}`, attrs: { title: `${t(CAT[x.cat] ?? x.cat)}: ${x.hint}` } })));
    go();
    addEventListener('bereit', go);
    return () => removeEventListener('bereit', go);
  }, [f, n?.id, cur]); // eslint-disable-line
  useEffect(() => () => views.forEach((_v, i) => paint(i, 'stil', [])), []);
  const go = (x: Treffer) => { setCur(id(x)); set({ sel: [x.scene], focus: x.scene, jump: { scene: x.scene, block: x.b, from: x.from, to: x.to, n: Math.random() } }); };
  const step = (d: number) => { const x = f[Math.max(0, Math.min(f.length - 1, at < 0 ? 0 : at + d))]; if (!x) return; if (f.indexOf(x) >= show) setShow(f.indexOf(x) + 40); go(x); setTimeout(() => box.current?.querySelector('[aria-current=true]')?.scrollIntoView({ block: 'nearest' }), 60); };
  const allow = (w: string) => run(async () => { const o = get().settings.stil ?? {}; await put('settings', 'stil', { whitelist: [...new Set([...(o.whitelist ?? []), w.toLowerCase()])] }); });
  if (!n) return <div className="leer"><h2>{t('Noch kein Text')}</h2><p>{t('Sobald du etwas geschrieben hast, steht hier, was am Stil auffällt.')}</p><button className="btn haupt" onClick={() => set({ view: 'schreiben' })}>{t('Zum Schreiben')}</button></div>;
  // Kennzahlen über alle geprüften Szenen, nach Wörtern gewichtet
  const ms = ready.map((x) => merk.get(x.id)!.r.metrics);
  const words = ms.reduce((a, m) => a + m.words, 0);
  const w = (k: string) => ms.reduce((a, m) => a + (m[k] ?? 0) * m.words, 0) / Math.max(1, words);
  const sents = ms.reduce((a, m) => a + m.sentences, 0);
  const avg = words / Math.max(1, sents);
  const long = GENRE[own.genre ?? '']?.long;
  const lens: number[] = ms.flatMap((m) => m.sentence_lengths);
  const cats = Object.keys(CAT).filter((k) => counts[k]).sort((a, b) => counts[b] - counts[a]);
  const top = Math.max(1, ...cats.map((k) => counts[k]));
  let last = '';
  return <>
    <div className="ansicht-kopf"><h2>{t('Stilprüfung')}</h2>
      <nav className="reiter klein-reiter" role="tablist" aria-label={t('Was geprüft wird')}>{([['szene', t('Diese Szene')], ['kapitel', t('Dieses Kapitel')], ['buch', t('Ganzes Buch')]] as [string, string][]).map(([k, l]) => <button key={k} role="tab" aria-selected={wo === k} onClick={() => { setShow(80); void setPrefs({ stilWo: k }); }}>{l}</button>)}</nav>
      <span className="fuell" />
      <Sel v={own.genre ?? ''} aria-label={t('Genre')} style={{ width: 'auto' }} on={(v) => void put('settings', 'stil', { genre: v || null })} o={Object.entries(GENRE).map(([k, g]) => [k, k ? t(g.name) : t('Genre wählen')])} />
      <Sel v={String(prefs.level ?? 2)} aria-label={t('Strenge')} style={{ width: 'auto' }} on={(v) => setPrefs({ stil: { ...prefs, level: +v } })} o={[['1', t('Locker prüfen')], ['2', t('Normal prüfen')], ['3', t('Streng prüfen')]]} />
      <Check l={t('Dialoge auslassen')} v={prefs.skip_dialogue !== false} on={(v) => setPrefs({ stil: { ...prefs, skip_dialogue: v } })} />
    </div>
    <div className="stilseite">
      <section className="stilliste" aria-label={t('Hinweise')} ref={box}>
        {ready.length < list.length && <div className="stapel" style={{ gap: 6 }}><span className="klein leise" role="status">{t('Prüfe Szene {0} von {1}', num(ready.length + 1), num(list.length))}</span><span className="balken" style={{ width: '100%' }}><i style={{ width: `${(ready.length / list.length) * 100}%` }} /></span></div>}
        {words > 0 && <div className="stilzahlen">
          <div><b>{num(words)}</b><span>{t('Wörter')}</span></div>
          <div><b>{avg.toFixed(1).replace('.', komma())}</b><span>{t('Wörter je Satz')}</span></div>
          <div><b>{Math.round(w('dialogue') * (w('dialogue') <= 1 ? 100 : 1))} %</b><span>{t('Dialog')}</span></div>
          <div><b>{num(hits.length)}</b><span>{t('Hinweise')}</span></div>
        </div>}
        {wo === 'szene' && lens.length > 3 && <Rhythm l={lens} avg={avg} />}
        {own.genre && words > 200 && long && <p className="klein leise">{avg < long[0] ? t('Deine Sätze sind kürzer als der Richtwert für dieses Genre ({0} bis {1} Wörter).', ...long) : avg > long[1] ? t('Deine Sätze sind länger als der Richtwert für dieses Genre ({0} bis {1} Wörter).', ...long) : t('Die Satzlänge liegt im Richtwert für dieses Genre ({0} bis {1} Wörter).', ...long)}</p>}
        <div className="stilarten" role="group" aria-label={t('Nach Art filtern')}>{cats.map((k) => <button key={k} aria-pressed={cat === k} onClick={() => { setCat(cat === k ? '' : k); setShow(80); setCur(''); }}><span>{t(CAT[k])}</span><i aria-hidden><em style={{ width: `${(counts[k] / top) * 100}%` }} /></i><b>{num(counts[k])}</b></button>)}</div>
        {cat && <p className="stilwarum">{t(WARUM[cat] ?? '')} <a href="#" onClick={(e) => { e.preventDefault(); setCat(''); }}>{t('Alle zeigen')}</a></p>}
        <div className="zeile stilkopf"><h3 className="fuell">{cat ? t(CAT[cat]) : t('Alle Hinweise')}</h3><span className="klein leise zahl">{at >= 0 ? t('{0} von {1}', num(at + 1), num(f.length)) : num(f.length)}</span><IB title={t('Vorige Stelle')} disabled={at <= 0} onClick={() => step(-1)}><ChevronLeft size={17} /></IB><IB title={t('Nächste Stelle')} disabled={!f.length || at >= f.length - 1} onClick={() => step(1)}><ChevronRight size={17} /></IB></div>
        {!f.length && ready.length === list.length && <p className="leise">{hits.length ? t('In dieser Auswahl ist nichts.') : t('Hier fällt nichts auf.')}</p>}
        <div className="stilfunde">{f.slice(0, show).map((x) => { const neu = x.scene !== last; last = x.scene; return <div key={id(x)} style={{ display: 'contents' }}>{neu && list.length > 1 && <h4>{[placeOf(x.scene), find(x.scene)?.title].filter(Boolean).join(' › ')}</h4>}
          <div className="stilfund" aria-current={id(x) === cur} data-stufe={x.sev}><button onClick={() => go(x)}>{!cat && <small>{t(CAT[x.cat] ?? x.cat)}</small>}<span className="satz">{x.um?.[0]}<mark>{x.word.slice(0, 120)}</mark>{x.um?.[1]}</span><span className="leise">{x.hint}</span></button>
            {x.to - x.from < 40 && <button className="btn klein" title={t('Dieses Wort in diesem Buch nicht mehr melden')} onClick={() => void allow(x.word)}><Ok size={14} />{t('Erlauben')}</button>}</div></div>; })}</div>
        {f.length > show && <button className="btn" onClick={() => setShow(show + 200)}><ListFilter size={15} />{t('Weitere {0} zeigen', num(f.length - show))}</button>}
      </section>
      <Page key={n.id} list={[n]} />
    </div>
  </>;
}
