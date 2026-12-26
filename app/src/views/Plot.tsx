import { useMemo, useState } from 'react';
import { newId } from '../editor/suggest';
import { t } from '../i18n';
import { del, get, manuscript, patch, put, run, set, setPrefs, sumWords, toast, useStore, walk, type BNode } from '../store';
import { MODELS, type Model } from '../structures';
import { lines } from '../ui/Inspector';
import { Sel } from '../ui/kit';
import { api } from '../api';
import { Plus } from 'lucide-react';
import { Auftritte } from './Auftritte';
import { Stationen } from './Stationen';
import { Straenge } from './Straenge';

/** Mitgelieferte und eigene Modelle. Eigene liegen in den Einstellungen des Programms und gelten für alle Bücher. */
export const models = (): Model[] => [...((get().prefs.modelle as Model[]) ?? []), ...MODELS];
/** Plotmodell aus einer JSON-Datei: {"name": "...", "beats": [{"at": 25, "title": "...", "hint": "..."}]} */
export async function importModel(f: File) {
  await run(async () => {
    let j: any;
    try { j = JSON.parse(await f.text()); } catch { throw new Error(t('Die Datei ist kein gültiges JSON.')); }
    const l = Array.isArray(j) ? j : (j?.beats ?? j?.stationen);
    const beats = Array.isArray(l) ? l.slice(0, 200).map((x: any) => ({ at: Math.max(0, Math.min(100, Number(x?.at ?? x?.percent ?? x?.prozent) || 0)), t: String(x?.title ?? x?.t ?? x?.titel ?? '').slice(0, 200), d: String(x?.hint ?? x?.d ?? x?.description ?? x?.hinweis ?? '').slice(0, 2000) })).filter((x) => x.t) : [];
    if (!beats.length) throw new Error(t('In der Datei stehen keine Stationen. Erwartet wird eine Liste „beats“ mit „at“ (Prozent), „title“ und „hint“.'));
    const m: Model = { id: `eigen-${newId().slice(0, 8)}`, name: String(j?.name ?? f.name.replace(/\.json$/i, '')).slice(0, 80), group: 'Eigene', beats };
    await setPrefs({ modelle: [...(get().prefs.modelle ?? []), m] });
    toast(t('Plotmodell „{0}“ eingelesen', m.name));
  });
}
/** Stationen eines Plotmodells ins Projekt übernehmen. */
export async function applyModel(id: string) {
  const m = models().find((x) => x.id === id);
  if (!m) return;
  await run(async () => {
    const old = Object.entries((await api('coll.get', { name: 'plot' })) as Record<string, any>).filter(([, v]) => v.kind === 'station' && !v.scene && !v.note).map((x) => x[0]);
    if (old.length) await del('plot', old);
    for (const [i, b] of m.beats.entries()) await put('plot', newId(), { kind: 'station', title: t(b.t), hint: t(b.d), at: b.at, order: i });
    await put('settings', 'plot', { model: m.id });
  });
}
const wm = (s: { at: number }) => Math.max(0, Math.min(100, s.at));
export function useScenes(): { n: BNode; from: number; to: number; ch: string }[] {
  const binder = useStore((s) => s.binder);
  return useMemo(() => {
    const m = manuscript(binder);
    const o: { n: BNode; from: number; to: number; ch: string }[] = [];
    let ch = '';
    if (m) walk(m.children, (n) => { if (n.trashed) return false; if (n.kind === 'chapter') ch = n.title; if (n.kind === 'scene') o.push({ n, from: 0, to: 0, ch }); });
    // Szenen ohne Text zählen mit ihrem Ziel oder dem Durchschnitt
    const w = o.map((x) => sumWords(x.n) || x.n.target || 0);
    const avg = w.filter(Boolean).reduce((a, b) => a + b, 0) / Math.max(1, w.filter(Boolean).length) || 1000;
    const tot = w.reduce((a, b) => a + (b || avg), 0) || 1;
    let at = 0;
    o.forEach((x, i) => { x.from = (at / tot) * 100; at += w[i] || avg; x.to = (at / tot) * 100; });
    return o;
  }, [binder]);
}
function Curve({ sc }: { sc: ReturnType<typeof useScenes> }) {
  const plot = useStore((s) => s.plot);
  const st = Object.entries(plot).filter(([, v]) => v.kind === 'station');
  const [hov, setHov] = useState<number | null>(null);
  const W = 1000;
  const H = 190;
  const y = (v: number) => H - 24 - (v / 10) * (H - 44);
  const p = sc.map((s, i) => ({ x: ((s.from + s.to) / 2) * 10, y: y(s.n.tension ?? 0), s, i, set: s.n.tension != null })).filter((q) => q.set);
  const line = (v: { x: number; y: number }[]) => v.map((q, i) => { if (!i) return `M${q.x},${q.y}`; const a = v[i - 1]; const m = (a.x + q.x) / 2; return `C${m},${a.y} ${m},${q.y} ${q.x},${q.y}`; }).join(' ');
  const ml = sc.filter((s) => s.n.valence != null).map((s) => ({ x: ((s.from + s.to) / 2) * 10, y: y(5 + (s.n.valence as number)) }));
  const d = p.map((q, i) => { if (!i) return `M${q.x},${q.y}`; const a = p[i - 1]; const m = (a.x + q.x) / 2; return `C${m},${a.y} ${m},${q.y} ${q.x},${q.y}`; }).join(' ');
  return (
    <div className="kurvenfeld"><span aria-hidden>{[t('viel'), t('mittel'), t('wenig')].map((x) => <small key={x}>{x}</small>)}</span><div style={{ position: 'relative' }}>
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" style={{ width: '100%', height: H, display: 'block' }} role="img" aria-label={t('Spannungsverlauf über das Buch')}>
        {[0, 5, 10].map((v) => <line key={v} x1={0} x2={W} y1={y(v)} y2={y(v)} stroke="var(--linie)" vectorEffect="non-scaling-stroke" />)}
        {st.map(([i, s]) => <line key={i} x1={wm(s as any) * 10} x2={wm(s as any) * 10} y1={8} y2={H - 24} stroke="var(--tinte)" strokeDasharray="3 4" opacity=".45" vectorEffect="non-scaling-stroke" />)}
        {p.length > 1 && <path d={`${d} L${p.at(-1)!.x},${y(0)} L${p[0].x},${y(0)} Z`} fill="var(--tinte)" opacity=".09" />}
        <path d={line(ml)} fill="none" stroke="var(--p3)" strokeWidth="2" strokeDasharray="7 4" vectorEffect="non-scaling-stroke" />
        <path d={d} fill="none" stroke="var(--tinte)" strokeWidth="2.5" vectorEffect="non-scaling-stroke" />
      </svg>
      {sc.map((s, i) => s.n.tension != null && <button key={s.n.id} aria-label={`${s.n.title}: ${t('Spannung')} ${s.n.tension}`} onMouseEnter={() => setHov(i)} onMouseLeave={() => setHov(null)} onClick={() => set({ view: 'schreiben', sel: [s.n.id], focus: s.n.id })}
        style={{ position: 'absolute', left: `${(s.from + s.to) / 2}%`, top: y(s.n.tension), width: 12, height: 12, margin: '-6px 0 0 -6px', borderRadius: '50%', border: '2px solid var(--feld)', padding: 0, background: 'var(--tinte)', cursor: 'pointer' }} />)}
      {hov !== null && sc[hov] && <div className="menue" style={{ position: 'absolute', left: `${Math.min(75, sc[hov].from)}%`, top: 4, padding: '6px 10px', pointerEvents: 'none' }}><b>{sc[hov].n.title}</b><div className="klein leise">{sc[hov].ch}, {Math.round(sc[hov].from)} %, {t('Spannung')} {sc[hov].n.tension ?? '–'}</div></div>}
      <div className="zeile klein" style={{ gap: 18, marginTop: 6 }}><span className="zeile"><span style={{ width: 18, height: 3, background: 'var(--tinte)' }} />{t('Spannung, von dir gesetzt')}</span><span className="zeile"><span style={{ width: 18, borderTop: '3px dashed var(--p3)' }} />{t('Gefühl, von düster bis hell')}</span><span className="zeile"><span style={{ height: 14, borderLeft: '2px dashed var(--tinte)', opacity: .5 }} />{t('Station aus dem Plotmodell')}</span><span className="fuell" /><span className="leise">{t('Links beginnt das Buch, rechts endet es.')}</span></div>
    </div></div>
  );
}
/** Planen: Stränge und Stationen. Auswerten: Spannungskurve und Auftritte. */
export function Plot() {
  const sc = useScenes();
  useStore((s) => s.plot);
  const mode = useStore((s) => s.prefs.plotAnsicht) ?? 'matrix';
  const order = useStore((s) => s.prefs.matrixFolge) ?? 'buch';
  const some = lines().length > 0;
  const T = (l: [string, string][]) => l.map(([k, n]) => <button key={k} role="tab" aria-selected={mode === k} onClick={() => setPrefs({ plotAnsicht: k })}>{n}</button>);
  return (
    <>
      <div className="ansicht-kopf"><h2>{t('Plot')}</h2>
        <nav className="reiter gruppiert" role="tablist" aria-label={t('Plot')}><span>{t('Planen')}</span>{T([['matrix', t('Handlungsstränge')], ['stationen', t('Stationen')]])}<span>{t('Auswerten')}</span>{T([['kurve', t('Spannungskurve')], ['figuren', t('Wer kommt wo vor')]])}</nav>
        <span className="fuell" />
        {mode === 'matrix' && some && <Sel v={order} on={(v) => setPrefs({ matrixFolge: v })} aria-label={t('Reihenfolge')} style={{ width: 'auto', maxWidth: 150 }} o={[['buch', t('Wie im Buch')], ['zeit', t('Wie in der Geschichte')]]} />}
        {mode === 'matrix' && some && <button className="btn haupt" onClick={() => set({ modal: { name: 'strang' } })}><Plus size={16} />{t('Neuer Strang')}</button>}
      </div>
      {mode === 'matrix' ? <Straenge /> : mode === 'stationen' ? <Stationen /> : <div className="ansicht">
        {mode === 'kurve' && <div className="stapel" style={{ gap: 18 }}><p className="leise">{t('Wo wird es eng, wo atmet man durch? Schieb die Regler, die Kurve folgt sofort.')}</p><Curve sc={sc} />
          {[...new Set(sc.map((s) => s.ch))].map((c) => <section key={c} className="stapel" style={{ gap: 8 }}><h3>{c}</h3><div className="spannungsfelder">{sc.filter((s) => s.ch === c).map((s) => <label key={s.n.id} className="feld"><span className="kurz">{s.n.title}</span><input type="range" className={s.n.tension == null ? 'unbestimmt' : undefined} min={0} max={10} value={s.n.tension ?? 5} aria-label={t('Spannung in „{0}“', s.n.title)} onChange={(e) => patch(s.n.id, { tension: +e.target.value })} /><b className="zahl">{s.n.tension ?? '–'}</b></label>)}</div></section>)}</div>}
        {mode === 'figuren' && <Auftritte open={(i) => { set({ view: 'codex' }); void setPrefs({ codexAnsicht: 'liste' }); setTimeout(() => dispatchEvent(new CustomEvent('codex', { detail: i })), 40); }} />}
      </div>}
    </>
  );
}
