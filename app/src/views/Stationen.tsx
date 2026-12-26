import { Check as Ok, Plus, Search, X } from 'lucide-react';
import { useRef, useState } from 'react';
import { newId } from '../editor/suggest';
import { num, t } from '../i18n';
import { del, get, project, put, set, setPrefs, toast, useStore } from '../store';
import type { Model } from '../structures';
import { closeModal, Edit, IB, menuAt, Modal, Sel } from '../ui/kit';
import { applyModel, importModel, models, useScenes } from './Plot';

const GRUPPE: Record<string, string> = { Eigene: 'Eigene Modelle', Klassisch: 'Für jede Geschichte', Genre: 'Nach Genre', Kurz: 'Kurze Texte', Drehbuch: 'Film und Serie', Sachbuch: 'Sachbuch', Arbeitsweise: 'Arbeitsweisen' };
/** Bogen mit Stationen: steigt bis kurz vor Schluss und fällt dann. */
const hoch = (at: number) => { const x = at / 100; return x < 0.88 ? 0.12 + 0.88 * Math.pow(x / 0.88, 1.5) : 1 - ((x - 0.88) / 0.12) * 0.62; };
export function Bogen({ l, w = 640, h = 150, cur, on }: { l: { at: number; t: string; f?: string }[]; w?: number; h?: number; cur?: number; on?: (i: number) => void }) {
  const y = (at: number) => h - 14 - hoch(at) * (h - 40);
  const X = (at: number) => 12 + (at / 100) * (w - 24);
  const d = Array.from({ length: 61 }, (_, i) => `${i ? 'L' : 'M'}${X((i / 60) * 100).toFixed(1)} ${y((i / 60) * 100).toFixed(1)}`).join(' ');
  return <svg className="stationsbogen" viewBox={`0 0 ${w} ${h}`} style={{ aspectRatio: `${w} / ${h}` }} role="img" aria-label={t('Bogen der Geschichte mit {0} Stationen', l.length)}><path d={`${d} L${X(100)} ${h - 8} L${X(0)} ${h - 8}Z`} fill="var(--tinte)" opacity=".07" /><path d={d} fill="none" stroke="var(--tinte)" strokeWidth="2.5" strokeLinecap="round" />{l.map((s, i) => <g key={i} onClick={() => on?.(i)} style={{ cursor: on ? 'pointer' : undefined }}><title>{`${s.t}, ${s.at} %`}</title><circle cx={X(s.at)} cy={y(s.at)} r={cur === i ? 13 : 10} fill={s.f ?? 'var(--blatt)'} stroke="var(--tinte)" strokeWidth="2.2" /><text x={X(s.at)} y={y(s.at) + 4} fontSize="11.5" fontWeight="700" textAnchor="middle" fill={s.f ? '#fff' : 'var(--tinte)'}>{i + 1}</text></g>)}</svg>;
}
/** Alle Plotmodelle zum Vergleichen, mit Vorschau. */
export function ModellWahl() {
  const all = models();
  const cur = useStore((s) => s.settings.plot?.model) as string | undefined;
  const [id, setId] = useState(cur && all.some((m) => m.id === cur) ? cur : all[0].id);
  const [q, setQ] = useState('');
  const m = all.find((x) => x.id === id) ?? all[0];
  const list = all.filter((x) => !q || `${t(x.name)} ${x.beats.map((b) => t(b.t)).join(' ')}`.toLowerCase().includes(q.toLowerCase()));
  const take = async (x: Model) => { await applyModel(x.id); await setPrefs({ plotAnsicht: 'stationen' }); closeModal(); toast(t('„{0}“ übernommen. Schreib jetzt zu jeder Station, was in deinem Buch passiert.', t(x.name))); };
  const has = Object.values(get().plot).some((v) => v.kind === 'station');
  return <Modal title={t('Plotmodell wählen')} wide foot={<><label className="btn">{t('Modell aus Datei')}<input type="file" hidden accept=".json,application/json" onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ''; if (f) void importModel(f); }} /></label><span className="fuell" />{has && <span className="klein leise">{t('Stationen, zu denen du schon etwas geschrieben hast, bleiben erhalten.')}</span>}<button className="btn haupt" onClick={() => void take(m)}>{t('Dieses Modell nehmen')}</button></>}>
    <div className="modellwahl"><nav><label className="suchzeile"><Search size={15} aria-hidden /><input value={q} placeholder={t('Suchen')} aria-label={t('Plotmodell suchen')} onChange={(e) => setQ(e.target.value)} /></label>{Object.keys(GRUPPE).map((g) => { const l = list.filter((x) => x.group === g); return l.length > 0 && <section key={g}><h4>{t(GRUPPE[g])}</h4>{l.map((x) => <button key={x.id} aria-pressed={x.id === id} onClick={() => setId(x.id)} onDoubleClick={() => void take(x)}><span className="fuell">{t(x.name)}</span>{x.id === cur ? <Ok size={15} aria-label={t('benutzt du gerade')} /> : <small>{x.beats.length}</small>}</button>)}</section>; })}{!list.length && <p className="leise">{t('Nichts gefunden.')}</p>}</nav>
      <div className="modellschau" tabIndex={0} role="region" aria-label={t(m.name)}><h3>{t(m.name)}</h3><Bogen l={m.beats.map((b) => ({ at: b.at, t: t(b.t) }))} /><ol>{m.beats.map((b, i) => <li key={i}><span>{num(b.at)} %</span><div><b>{t(b.t)}</b>{b.d && <p>{t(b.d)}</p>}</div></li>)}</ol></div></div>
  </Modal>;
}
/** Stationen des eigenen Buchs: oben der Bogen, darunter jede Station mit ihrer Szene. */
export function Stationen() {
  const sc = useScenes();
  const plot = useStore((s) => s.plot);
  const model = useStore((s) => s.settings.plot?.model);
  const box = useRef<HTMLDivElement>(null);
  const [cur, setCur] = useState<number>();
  const st = Object.entries(plot).filter(([, v]) => v.kind === 'station').sort((a, b) => a[1].at - b[1].at);
  const near = (at: number) => sc.find((s) => at >= s.from && at < s.to) ?? sc.at(-1);
  const saveModel = async () => { const name = project().title || t('Eigenes Modell'); await setPrefs({ modelle: [...(get().prefs.modelle ?? []), { id: `eigen-${newId().slice(0, 8)}`, name, group: 'Eigene', beats: st.map(([, s]) => ({ at: s.at, t: s.title, d: s.hint ?? '' })) }] }); toast(t('Als Plotmodell „{0}“ für alle Bücher gemerkt', name)); };
  if (!st.length) return <div className="ansicht straengeleer"><Bogen l={models().find((m) => m.id === 'dreiakter')!.beats.map((b) => ({ at: b.at, t: t(b.t) }))} /><h2>{t('Was muss wann passieren?')}</h2><p>{t('Ein Plotmodell ist ein erprobter Fahrplan: Es sagt, ungefähr an welcher Stelle im Buch etwas kippen, eskalieren oder sich lösen sollte. Du schreibst zu jeder Station, was das in deiner Geschichte ist, und ordnest ihr eine Szene zu.')}</p>
    <div className="zeile"><button className="btn haupt gross" onClick={() => set({ modal: { name: 'modell' } })}>{t('Plotmodell wählen')}</button><button className="btn gross" onClick={() => put('plot', newId(), { kind: 'station', title: t('Neue Station'), hint: '', at: 50 })}>{t('Eigene Stationen anlegen')}</button></div></div>;
  const lage = (s: any): { f: string; x: string } => {
    const z = s.scene && sc.find((y) => y.n.id === s.scene);
    if (!z) return { f: '', x: t('Noch keine Szene') };
    const d = Math.round(z.from <= s.at && z.to >= s.at ? 0 : z.from > s.at ? z.from - s.at : z.to - s.at);
    return Math.abs(d) <= 6 ? { f: 'gut', x: t('Liegt richtig') } : { f: 'schief', x: d > 0 ? t('{0} % später als üblich', num(d)) : t('{0} % früher als üblich', num(-d)) };
  };
  const done = st.filter(([, s]) => s.note?.trim()).length;
  const name = models().find((m) => m.id === model)?.name;
  return <div className="ansicht stationsseite" ref={box}>
    <div className="stationskopf"><div><h3>{name ? t(name) : t('Eigene Stationen')}</h3><p className="klein leise">{t('{0} von {1} Stationen beschrieben', num(done), num(st.length))}</p></div><span className="fuell" /><button className="btn" onClick={() => set({ modal: { name: 'modell' } })}>{t('Anderes Plotmodell')}</button><button className="btn" onClick={(e) => menuAt(e.currentTarget, [{ label: t('Als eigenes Modell merken'), run: () => void saveModel() }])} aria-haspopup="menu">{t('Mehr')}</button></div>
    <Bogen w={1000} h={170} cur={cur} on={(i) => { setCur(i); box.current?.querySelectorAll('.station')[i]?.scrollIntoView({ block: 'center', behavior: 'smooth' }); }} l={st.map(([, s]) => ({ at: s.at, t: s.title, f: s.note?.trim() ? 'var(--tinte)' : undefined }))} />
    <div className="buchband" aria-hidden>{sc.map((s) => <i key={s.n.id} title={`${s.ch} › ${s.n.title}`} style={{ left: `${s.from}%`, width: `calc(${s.to - s.from}% - 2px)` }} data-an={st.some(([, x]) => x.scene === s.n.id) || undefined} />)}</div>
    <p className="klein leise" style={{ display: 'flex', justifyContent: 'space-between' }}><span>{t('Anfang des Buchs')}</span><span>{t('Jeder Balken ist eine Szene. Dunkel heißt: Sie trägt eine Station.')}</span><span>{t('Ende')}</span></p>
    <div className="stationen">{st.map(([i, s], k) => { const n = near(s.at); const g = lage(s); return <article key={i} className="station" data-cur={cur === k || undefined} onFocus={() => setCur(k)}>
      <div className="stationsnr"><b>{k + 1}</b><label title={t('Wo im Buch, in Prozent')}><Edit value={String(s.at)} aria-label={t('Position in Prozent')} onSave={(v) => put('plot', i, { at: Math.max(0, Math.min(100, +v || 0)) })} />%</label></div>
      <div className="stapel" style={{ gap: 6 }}><Edit value={s.title} className="stationstitel" aria-label={t('Station')} onSave={(v) => put('plot', i, { title: v })} />{s.hint && <p className="klein leise">{s.hint}</p>}<Edit area rows={2} value={s.note} placeholder={t('Was passiert in deinem Buch an dieser Stelle?')} aria-label={t('Notiz')} onSave={(v) => put('plot', i, { note: v })} /></div>
      <div className="stapel" style={{ gap: 6 }}><span className="klein leise">{t('Szene dazu')}</span><Sel v={s.scene ?? ''} aria-label={t('Szene')} on={(v) => put('plot', i, { scene: v || null })} o={[['', t('Szene wählen …')], ...sc.map((x) => [x.n.id, `${x.ch} › ${x.n.title}`] as [string, string])]} /><span className="stationslage" data-f={g.f}>{g.x}</span>{!s.scene && n && <button className="btn klein" onClick={() => void put('plot', i, { scene: n.n.id })}>{t('„{0}“ nehmen', n.n.title)}</button>}</div>
      <IB title={t('Station entfernen')} onClick={() => del('plot', [i])}><X size={15} /></IB></article>; })}</div>
    <button className="btn" style={{ justifySelf: 'start' }} onClick={() => put('plot', newId(), { kind: 'station', title: t('Neue Station'), hint: '', at: Math.min(100, (st.at(-1)?.[1].at ?? 40) + 5) })}><Plus size={16} />{t('Neue Station')}</button>
  </div>;
}
