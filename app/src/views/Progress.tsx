import { seitenEtwa } from '../buchseiten';
import { FileDown } from 'lucide-react';
import { useMemo, useState } from 'react';
import { api } from '../api';
import { dt, getLang, num, t } from '../i18n';
import { get, manuscript, project, put, run, sumWords, toast, useStore } from '../store';
import { target } from '../target';
import { Edit, F, Num, Sel, Weekdays } from '../ui/kit';
import { dayGoal, finish, iso, isFree, pace, streak, writingDays, type Goal } from '../ziele';

/** Heute geschriebene Wörter, gerechnet ab dem Stand beim Öffnen. */
export const todayWords = (total: number) => { const d = get().days; const h = d?.days?.[0]; return h && h.day === iso(new Date()) ? Math.max(0, total - (h.total - h.words)) : 0; };
export function Curve({ days, goal }: { days: { day: string; total: number; words: number }[]; goal: number }) {
  const [hit, setHit] = useState<number | null>(null);
  const v = [...days].reverse();
  if (v.length < 2) return <p className="leise">{t('Die Kurve erscheint, sobald du an zwei Tagen geschrieben hast.')}</p>;
  const W = 720, H = 210, L = 58, B = 22;
  const x0 = Date.parse(v[0].day);
  const x1 = Date.parse(v[v.length - 1].day);
  const top = Math.max(...v.map((d) => d.total), 1);
  const step = [100, 250, 500, 1000, 2500, 5000, 1e4, 25e3, 5e4, 1e5, 25e4, 5e5, 1e6].find((s) => top / s <= 4) ?? 1e6;
  const max = Math.ceil(top / step) * step;
  const X = (d: string) => L + ((Date.parse(d) - x0) / Math.max(1, x1 - x0)) * (W - L - 12);
  const Y = (n: number) => 8 + (1 - n / max) * (H - B - 8);
  const h = hit === null ? null : v[hit];
  const line = v.map((d) => `${X(d.day).toFixed(1)},${Y(d.total).toFixed(1)}`).join(' ');
  const near = (e: React.MouseEvent<SVGSVGElement>) => { const r = e.currentTarget.getBoundingClientRect(); const x = ((e.clientX - r.left) / r.width) * W; let b = 0; v.forEach((d, i) => { if (Math.abs(X(d.day) - x) < Math.abs(X(v[b].day) - x)) b = i; }); setHit(b); };
  return <div><svg viewBox={`0 0 ${W} ${H}`} style={{ width: '100%', display: 'block' }} role="img" aria-label={t('Umfang des Buchs im Verlauf, zuletzt {0} Wörter', num(v[v.length - 1].total))} onMouseMove={near} onMouseLeave={() => setHit(null)}>
    {Array.from({ length: Math.round(max / step) + 1 }, (_, i) => i * step).map((n) => <g key={n}><line x1={L} x2={W} y1={Y(n)} y2={Y(n)} stroke="var(--linie)" /><text x={L - 8} y={Y(n) + 4} textAnchor="end" fontSize={12} fill="var(--leise)">{num(n)}</text></g>)}
    {goal > 0 && goal <= max && <line x1={L} x2={W} y1={Y(goal)} y2={Y(goal)} stroke="var(--gruen)" strokeDasharray="6 5" strokeWidth={1.5} />}
    <polygon points={`${L},${Y(0)} ${line} ${X(v[v.length - 1].day)},${Y(0)}`} fill="var(--tinte)" opacity={0.1} /><polyline points={line} fill="none" stroke="var(--tinte)" strokeWidth={2.2} strokeLinejoin="round" />
    <text x={L} y={H - 5} fontSize={12} fill="var(--leise)">{dt(x0, false)}</text><text x={W - 12} y={H - 5} fontSize={12} textAnchor="end" fill="var(--leise)">{dt(x1, false)}</text>
    {h && <g pointerEvents="none"><line x1={X(h.day)} x2={X(h.day)} y1={8} y2={H - B} stroke="var(--leise)" strokeDasharray="2 3" /><circle cx={X(h.day)} cy={Y(h.total)} r={4.5} fill="var(--tinte)" stroke="var(--blatt)" strokeWidth={2} /></g>}
  </svg><p className="klein leise" style={{ minHeight: 20 }}>{h ? t('{0}: {1} Wörter, {2} an diesem Tag', dt(Date.parse(h.day), false), num(h.total), `${h.words >= 0 ? '+' : ''}${num(h.words)}`) : t('Zeige auf die Kurve, um einen Tag zu sehen.')}</p></div>;
}
/** Ein Kästchen je Tag im letzten halben Jahr. */
export function Heatmap({ goal }: { goal: number }) {
  const days = useStore((s) => s.days);
  const map = new Map<string, number>((days?.days ?? []).map((d: any) => [d.day, d.words]));
  const now = new Date();
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 181, 12);
  start.setDate(start.getDate() - ((start.getDay() + 6) % 7));
  const cells = Array.from({ length: 189 }, (_, i) => { const d = new Date(start.getFullYear(), start.getMonth(), start.getDate() + i, 12); const k = iso(d); return { k, w: map.get(k) ?? 0, f: k > iso(now) }; });
  const max = Math.max(goal || 500, 1);
  // Monatsnamen über der Woche, in der ein Monat beginnt
  const wochen = Array.from({ length: 27 }, (_, i) => { const c = cells.slice(i * 7, i * 7 + 7).find((x) => x.k.endsWith('-01') && !x.f); return c ? new Date(`${c.k}T12:00`).toLocaleString(getLang() === 'en' ? 'en-GB' : 'de-DE', { month: 'short' }) : ''; });
  return <div className="schreibtage"><div aria-hidden className="monate">{wochen.map((m, i) => <small key={i}>{m}</small>)}</div><div aria-hidden className="wochentage">{[t('Mo'), '', t('Mi'), '', t('Fr'), '', t('So')].map((x, i) => <small key={i}>{x}</small>)}</div><div role="img" aria-label={t('Geschriebene Wörter je Tag im letzten halben Jahr')} style={{ display: 'grid', gridAutoFlow: 'column', gridTemplateRows: 'repeat(7, 14px)', gridAutoColumns: '14px', gap: 3 }}>{cells.map((c) => <span key={c.k} title={`${dt(Date.parse(`${c.k}T12:00`), false)}: ${num(c.w)} ${t('Wörter')}`} style={{ borderRadius: 4, visibility: c.f ? 'hidden' : undefined, background: c.w > 0 ? `color-mix(in srgb, var(--tinte) ${Math.round(25 + 75 * Math.min(1, c.w / max))}%, transparent)` : 'var(--mulde)' }} />)}</div></div>;
}
/** Zielvorgaben, in der Ansicht und in den Einstellungen gleich. */
export function GoalForm() {
  const g: Goal = useStore((s) => s.settings.ziele) ?? {};
  const save = (p: Partial<Goal>) => put('settings', 'ziele', p);
  const frist = g.mode === 'frist';
  const [off, setOff] = useState('');
  return <div className="stapel">
    <div className="zeile"><F l={t('Wörter im ganzen Buch')}><Num v={g.words ?? 0} leer="" min={0} step={1000} on={(v) => save({ words: v })} /></F><F l={t('Fertig bis')}><Edit type="date" value={g.date} onSave={(v) => save({ date: v })} /></F></div>
    {(g.words ?? 0) > 0 && <p className="klein leise">{seitenEtwa(g.words!)}</p>}
    <F l={t('Tagesziel')}><Sel v={frist ? 'frist' : 'fest'} on={(v) => save({ mode: v as any })} o={[['fest', t('Jeden Tag gleich')], ['frist', t('Aus der Frist berechnet, jeden Tag neu')]]} /></F>
    {!frist && <F l={t('Wörter am Tag')}><Num v={g.daily ?? 0} leer="" min={0} step={100} on={(v) => save({ daily: v })} /></F>}
    <div className="feld"><span className="etikett">{t('An diesen Tagen schreibst du nicht')}</span><Weekdays v={g.free ?? []} on={(free) => void save({ free })} /></div>
    <F l={t('Einzelne freie Tage, zum Beispiel Urlaub')}><div className="zeile"><input type="date" value={off} aria-label={t('Freier Tag')} onChange={(e) => setOff(e.target.value)} /><button className="btn" disabled={!off || g.off?.includes(off)} onClick={() => { void save({ off: [...(g.off ?? []), off].sort() }); setOff(''); }}>{t('Hinzufügen')}</button></div></F>
    {!!g.off?.length && <div style={{ display: 'flex', flexWrap: 'wrap', gap: 5 }}>{g.off.map((d) => <button key={d} className="btn klein" title={t('Wieder entfernen')} style={{ minHeight: 28, padding: '2px 10px' }} onClick={() => void save({ off: g.off!.filter((x) => x !== d) })}>{dt(Date.parse(`${d}T12:00`), false)} ×</button>)}</div>}
  </div>;
}
export function Progress() {
  const g: Goal = useStore((s) => s.settings.ziele) ?? {};
  const days = useStore((s) => s.days);
  const binder = useStore((s) => s.binder);
  const m = useMemo(() => manuscript(binder), [binder]);
  const total = m ? sumWords(m) : 0;
  const today = todayWords(total);
  const goal = dayGoal(g, total, today);
  const eta = finish(g, total, days);
  const left = Math.max(0, (g.words ?? 0) - total);
  const part = g.words ? Math.min(1, total / g.words) : 0;
  const per = pace(days);
  const long = (d: Date) => d.toLocaleDateString(getLang(), { day: 'numeric', month: 'long', year: 'numeric' });
  const late = eta && g.date && iso(eta) > g.date;
  // Plan für die nächsten sieben Tage
  const base = total + Math.max(0, goal - today);
  const plan = Array.from({ length: 7 }, (_, i) => { const n = new Date(); const d = new Date(n.getFullYear(), n.getMonth(), n.getDate() + i, 12); const f = isFree(g, d); return { d, f, w: i === 0 ? goal : f || (g.date && iso(d) > g.date) ? 0 : g.mode === 'frist' && g.words ? Math.min(Math.max(0, g.words - base), goal || Math.ceil(left / Math.max(1, writingDays(g)))) : g.daily ?? 0 }; });
  const chapters = (m?.children ?? []).flatMap((c) => (c.kind === 'part' ? c.children : [c])).filter((c) => !c.trashed).map((c) => ({ c, w: sumWords(c) }));
  const top = Math.max(1, ...chapters.map((x) => x.w));
  const report = () => run(async () => {
    const f = await target('pdf', ` ${t('Fortschritt')}`);
    if (!f) return;
    const v = [...(days?.days ?? [])].reverse();
    const best = [...(days?.days ?? [])].sort((a, b) => b.words - a.words)[0];
    const weeks = new Map<string, number>();
    for (const d of days?.days ?? []) { const x = new Date(`${d.day}T12:00`); x.setDate(x.getDate() - ((x.getDay() + 6) % 7)); weeks.set(iso(x), (weeks.get(iso(x)) ?? 0) + Math.max(0, d.words)); }
    await api('export.report', { path: f, doc: { title: t('Fortschritt'), sub: `${project().title ?? ''}, ${long(new Date())}`, foot: project().title ?? '', lang: getLang(), blocks: [
      { facts: [[t('Umfang'), `${num(total)} ${t('Wörter')}`], ...(g.words ? [[t('Ziel'), `${num(g.words)} ${t('Wörter')} (${Math.round(part * 100)} %)`]] : []), ...(g.date ? [[t('Fertig bis'), long(new Date(`${g.date}T12:00`))]] : []), ...(eta ? [[t('Bei diesem Tempo fertig am'), long(eta)]] : []), [t('Tage in Folge'), String(streak(g, days))], [t('Im Schnitt an Schreibtagen'), `${num(per)} ${t('Wörter')}`], ...(best && best.words > 0 ? [[t('Bester Tag'), `${dt(Date.parse(`${best.day}T12:00`), false)}, ${num(best.words)} ${t('Wörter')}`]] : [])] },
      ...(v.length > 1 ? [{ h: t('Umfang im Verlauf') }, { line: v.map((d) => d.total), goal: g.words ?? 0 }] : []),
      ...(weeks.size ? [{ h: t('Wörter je Woche') }, { bars: [...weeks].slice(0, 26).map(([k, n]) => [t('ab {0}', dt(Date.parse(`${k}T12:00`), false)), n, num(n)]) }] : []),
      ...(chapters.length ? [{ h: t('Umfang der Kapitel') }, { bars: chapters.map((x) => [x.c.title || t('Ohne Titel'), x.w, num(x.w)]) }] : []),
    ] } });
    toast(t('Gespeichert: {0}', f));
  });
  return (
    <div className="ansicht fortschritt">
      <section className="stapel" style={{ gap: 14 }}>
        <div className="zeile"><h2 className="fuell">{t('Fortschritt')}</h2><button className="btn" onClick={() => void report()}><FileDown size={16} />{t('Bericht als PDF')}</button></div>
        <p className="gross">{g.words ? t('{0} von {1} Wörtern', num(total), num(g.words)) : `${num(total)} ${t('Wörter')}`}</p>
        {!!g.words && <span className="balken" style={{ width: '100%', height: 10 }}><i style={{ width: `${part * 100}%` }} /></span>}
        <p>{g.words && !left ? t('Ziel erreicht. Jetzt kommt das Überarbeiten.') : eta ? <>{t('Bei deinem Tempo bist du am {0} fertig.', long(eta))} {g.date && <b style={{ color: late ? 'var(--rot)' : 'var(--gruen)' }}>{late ? t('Das ist nach deiner Frist.') : t('Das passt zu deiner Frist.')}</b>}</> : !g.words ? t('Trag rechts ein, wie lang das Buch werden soll. Dann siehst du, wann du fertig bist.') : t('Nach drei Schreibtagen siehst du hier, wann du voraussichtlich fertig bist.')}</p>
        <div className="plan">{plan.map((x, i) => <div key={i} className={`${i === 0 ? 'heute' : ''}${x.f ? ' frei' : ''}`}><span className="klein">{i === 0 ? t('Heute') : x.d.toLocaleDateString(getLang(), { weekday: 'short' })}</span><b className="zahl">{x.f ? t('frei') : x.w ? num(x.w) : '–'}</b>{i === 0 && !x.f && x.w > 0 && <span className="balken" style={{ width: '100%' }}><i style={{ width: `${Math.max(0, Math.min(100, (today / x.w) * 100))}%` }} /></span>}</div>)}</div>
        <p className="klein leise">{t('Heute geschrieben')}: {num(today)}. {t('Tage in Folge')}: {streak(g, days)}. {per > 0 && t('Im Schnitt {0} Wörter an Schreibtagen.', num(per))}</p>
        <h3>{t('Umfang im Verlauf')}</h3><Curve days={days?.days ?? []} goal={g.words ?? 0} />
        <h3>{t('Schreibtage')}</h3><div style={{ overflowX: 'auto' }}><Heatmap goal={goal || g.daily || 0} /></div>
        {chapters.length > 1 && <><h3>{t('Wörter je Kapitel')}</h3><div className="stapel" style={{ gap: 5 }}>{chapters.map((x) => <div key={x.c.id} className="zeile"><span className="kurz" style={{ width: '32%' }}>{x.c.title || t('Ohne Titel')}</span><span className="balken fuell" style={{ height: 9 }}><i style={{ width: `${(x.w / top) * 100}%` }} /></span><span className="zahl klein" style={{ width: 56, textAlign: 'right' }}>{num(x.w)}</span></div>)}</div></>}
      </section>
      <section className="glas stapel" style={{ padding: 18, alignSelf: 'start', boxShadow: 'none' }}><h3>{t('Dein Ziel')}</h3><GoalForm /></section>
    </div>
  );
}
