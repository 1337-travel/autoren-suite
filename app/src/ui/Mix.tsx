import { useEffect, useMemo, useState } from 'react';
import { api } from '../api';
import { SceneDoc } from '../editor/doc';
import { num, t } from '../i18n';
import { act, reloadScenes, run, toast, undoStructure } from '../store';
import { closeModal, F, Modal, Sel } from './kit';

type Zeile = { a: string | null; b: string | null; gleich: boolean; teile: { op: string; text: string }[] };
type Wahl = 'a' | 'b' | 'beide' | 'keins';
/** Two versions of a scene side by side. Each paragraph is chosen to the left, right or both, resulting in a new one. */
export function Mix({ scene, a, b, setA, setB, o, back }: { scene: string; a: string; b: string; setA: (v: string) => void; setB: (v: string) => void; o: [string, string][]; back: () => void }) {
  const [l, setL] = useState<Zeile[] | null>(null);
  const [w, setW] = useState<Record<number, Wahl>>({});
  const [only, setOnly] = useState(true);
  useEffect(() => { let off = false; setL(null); setW({}); void run(async () => { await SceneDoc.all.get(scene)?.flush(); const x = await api('werkbank.zeilen', { scene, a, b: b || undefined }); if (!off) setL(x); }); return () => { off = true; }; }, [scene, a, b]);
  const of = (i: number): Wahl => w[i] ?? (l![i].gleich ? 'b' : l![i].b === null ? 'keins' : 'b');
  const diff = l?.filter((x) => !x.gleich).length ?? 0;
  const text = useMemo(() => (l ?? []).map((x, i) => { const v = l![i].gleich ? 'b' : of(i); return [v === 'a' || v === 'beide' ? x.a : null, v === 'b' || v === 'beide' ? x.b : null].filter(Boolean).join('\n'); }).filter(Boolean).join('\n'), [l, w]); // eslint-disable-line
  const words = text.split(/\s+/).filter(Boolean).length;
  const all = (v: 'a' | 'b') => setW(Object.fromEntries((l ?? []).flatMap((x, i) => (x.gleich ? [] : [[i, x[v] === null ? 'keins' : v]]))));
  const go = () => run(async () => {
    await act('werkbank.mischen', { scene, a, b: b || undefined, wahl: l!.map((x, i) => (x.gleich ? 'b' : of(i))), name: t('Vor dem Zusammenstellen') });
    reloadScenes([scene]);
    closeModal();
    toast(t('Neue Fassung steht im Text. Die alte liegt als Stand bereit.'), 'ok', { label: t('Rückgängig'), run: () => void undoStructure() });
  });
  const show = (x: Zeile, s: 'a' | 'b') => (x.teile.length ? x.teile.filter((p) => p.op === '=' || p.op === (s === 'a' ? '-' : '+')).map((p, i) => <span key={i} className={p.op === '=' ? '' : 'anders'}>{p.text}</span>) : x[s]);
  return <Modal wide title={t('Stände vergleichen')} foot={<><span className="leise klein fuell">{l && t('Neue Fassung: {0} Wörter', num(words))}</span><button className="btn" onClick={closeModal}>{t('Abbrechen')}</button><button className="btn haupt" disabled={!diff} onClick={() => void go()}>{t('Diese Fassung übernehmen')}</button></>}>
    <div className="stapel mischen"><nav className="reiter" role="tablist" style={{ justifySelf: 'start' }}><button role="tab" aria-selected={false} onClick={back}>{t('Unterschiede')}</button><button role="tab" aria-selected>{t('Nebeneinander und auswählen')}</button></nav>
      <div className="paar kopf"><div><F l={t('Linke Fassung')}><Sel v={a} on={setA} o={o} /></F><button className="btn klein" disabled={!diff} onClick={() => all('a')}>{t('Alles von links')}</button></div><div><F l={t('Rechte Fassung')}><Sel v={b} on={setB} o={[['', t('Jetziger Text')], ...o]} /></F><button className="btn klein" disabled={!diff} onClick={() => all('b')}>{t('Alles von rechts')}</button></div></div>
      {!l ? <p className="leise">{t('Lade …')}</p> : !diff ? <p className="leise">{t('Kein Unterschied.')}</p> : <>
        <p className="klein leise">{diff === 1 ? t('Ein Absatz ist anders.') : t('{0} Absätze sind anders.', diff)} {t('Klick an, was in die neue Fassung soll. Beides geht auch.')} <button className="btn leicht" onClick={() => setOnly(!only)}>{only ? t('Gleiche Absätze zeigen') : t('Gleiche Absätze einklappen')}</button></p>
        {l.map((x, i) => {
          if (x.gleich) { if (!only) return <p key={i} className="gleich">{x.a}</p>; if (i && l[i - 1].gleich) return null; let k = i; while (l[k + 1]?.gleich) k++; return <p key={i} className="klein leise gleich">{k > i ? t('{0} gleiche Absätze', k - i + 1) : t('1 gleicher Absatz')}</p>; }
          const v = of(i);
          const tap = (s: 'a' | 'b') => { const on = v === s || v === 'beide'; const other = v === 'beide' || (v !== s && v !== 'keins'); setW({ ...w, [i]: on ? (v === 'beide' ? (s === 'a' ? 'b' : 'a') : 'keins') : other ? (s === 'a' ? 'a' : 'b') : s }); };
          return <div key={i} className="paar">{(['a', 'b'] as const).map((s) => (x[s] === null ? <div key={s} className="fehlt klein leise">{s === 'a' ? t('Links gibt es diesen Absatz nicht.') : t('Rechts gibt es diesen Absatz nicht.')}</div> : <button key={s} aria-pressed={v === s || v === 'beide'} onClick={() => tap(s)}>{show(x, s)}</button>))}{x.a !== null && x.b !== null && <label className="haken beides"><input type="checkbox" checked={v === 'beide'} onChange={(e) => setW({ ...w, [i]: e.target.checked ? 'beide' : 'b' })} /><span>{t('Beide behalten')}</span></label>}</div>;
        })}</>}
    </div></Modal>;
}
