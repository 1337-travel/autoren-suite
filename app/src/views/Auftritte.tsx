import { useEffect, useState } from 'react';
import { api } from '../api';
import { num, t } from '../i18n';
import { flushAll, run, set, setPrefs, useStore } from '../store';
import { Sel } from '../ui/kit';
import { KIND } from './Codex';
import { useScenes } from './Plot';

/** Wie lange fehlt jemand am Stück zwischen dem ersten und dem letzten Auftritt? */
function pause(at: boolean[]): string {
  const on = at.map((x, i) => (x ? i : -1)).filter((i) => i >= 0);
  if (!on.length) return '';
  if (on.length === 1) return t('nur in dieser Szene');
  const gap = Math.max(...on.slice(1).map((x, i) => x - on[i] - 1));
  return gap === 0 ? t('ohne Pause dabei') : gap === 1 ? t('fehlt bis zu 1 Szene') : t('fehlt bis zu {0} Szenen', num(gap));
}
/** Raster: Einträge aus dem Codex gegen Szenen. Dunkler heißt öfter genannt, der Punkt markiert die Perspektive. */
export function Auftritte({ open }: { open: (id: string) => void }) {
  const sc = useScenes();
  const codex = useStore((s) => s.codex);
  const art = useStore((s) => s.prefs.auftritteArt) ?? 'figur';
  const [w, setW] = useState<Record<string, Record<string, number>> | null>(null);
  useEffect(() => { void run(async () => { await flushAll(); setW(await api('codex.where')); }); }, [codex]);
  if (!w) return <p className="leise">{t('Zähle …')}</p>;
  const all = Object.entries(codex).map(([i, e]) => ({ i, e, k: e.kind ?? 'figur', n: sc.reduce((a, s) => a + (w[s.n.id]?.[i] ?? 0), 0), pov: sc.some((s) => s.n.pov === i) })).filter((r) => r.n || r.pov).sort((a, b) => b.n - a.n);
  if (!all.length) return <div className="leer"><h2>{t('Wer kommt wo vor?')}</h2><p>{t('Sobald Namen aus dem Codex im Text stehen, zeigt dieses Raster, wer in welcher Szene vorkommt und wer zu lange fehlt.')}</p><button className="btn haupt" onClick={() => { set({ view: 'codex' }); void setPrefs({ codexAnsicht: 'liste' }); }}>{t('Figuren anlegen')}</button></div>;
  const have = Object.entries(KIND).filter(([k]) => all.some((r) => r.k === k));
  const rows = all.filter((r) => art === 'alle' || r.k === art || !have.some(([k]) => k === art)).slice(0, 80);
  const max = Math.max(1, ...sc.flatMap((s) => rows.map((r) => w[s.n.id]?.[r.i] ?? 0)));
  const ch: { t: string; n: number }[] = [];
  for (const s of sc) { if (ch.length && ch.at(-1)!.t === s.ch) ch.at(-1)!.n++; else ch.push({ t: s.ch, n: 1 }); }
  const go = (id: string) => set({ view: 'schreiben', sel: [id], focus: id });
  return <div className="stapel" style={{ gap: 14 }}>
    <div className="zeile" style={{ flexWrap: 'wrap' }}><Sel v={have.some(([k]) => k === art) ? art : 'alle'} on={(v) => setPrefs({ auftritteArt: v })} aria-label={t('Art')} style={{ width: 'auto' }} o={[...have.map(([k, v]) => [k, t(v.many)] as [string, string]), ['alle', t('Alles aus dem Codex')]]} /><span className="klein leise">{t('Jede Spalte ist eine Szene. Je kräftiger die Farbe, desto öfter genannt. Der Punkt zeigt, aus wessen Sicht erzählt wird.')}</span></div>
    <div className="raster"><table><thead>
      <tr><td />{ch.map((c, i) => <th key={i} colSpan={c.n} scope="colgroup" title={c.t}><span style={{ width: Math.max(26, c.n * 32 - 8) }}>{c.n > 1 || ch.length < 14 ? c.t : ''}</span></th>)}<td /><td /></tr>
      <tr><td />{sc.map((s, i) => <th key={s.n.id} scope="col"><button title={`${s.ch} › ${s.n.title}`} onClick={() => go(s.n.id)}>{i + 1}</button></th>)}<th scope="col" className="zahl">{t('Nennungen')}</th><td /></tr>
    </thead><tbody>{rows.map((r) => <tr key={r.i}><th scope="row"><button onClick={() => open(r.i)}>{r.e.name}</button></th>
      {sc.map((s) => { const n = w[s.n.id]?.[r.i] ?? 0; const pov = s.n.pov === r.i; const l = `${r.e.name}, ${s.ch} › ${s.n.title}: ${t('{0}-mal genannt', n)}${pov ? `, ${t('Perspektive')}` : ''}`; return <td key={s.n.id}><button className="kachel" title={l} aria-label={l} onClick={() => go(s.n.id)} style={{ background: n ? `color-mix(in srgb, var(--tinte) ${Math.round(18 + 72 * Math.sqrt(n / max))}%, var(--blatt))` : pov ? 'color-mix(in srgb, var(--tinte) 18%, var(--blatt))' : undefined }}>{pov && <i />}</button></td>; })}
      <td className="zahl">{num(r.n)}</td><td className="klein leise">{pause(sc.map((s) => !!w[s.n.id]?.[r.i] || s.n.pov === r.i))}</td></tr>)}</tbody></table></div>
  </div>;
}
