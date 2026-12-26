import { useEffect, useState } from 'react';
import { X } from 'lucide-react';
import { daysIn, PRESETS, useCal, weekday, yearLength, type Cal } from '../kalender';
import { num, t } from '../i18n';
import { get, put, useStore } from '../store';
import { Check, closeModal, Edit, F, IB, Modal, Num } from './kit';

/** Datum in der Geschichte: Kalenderfeld oder, bei eigener Zeitrechnung, Tag, Monat und Jahr. */
export function StoryDate({ value, onSave, label, style }: { value?: string | null; onSave: (v: string) => void; label?: string; style?: React.CSSProperties }) {
  const c = useCal();
  const m = /^(-?\d+)-(\d+)-(\d+)/.exec(value ?? '');
  const [d, setD] = useState({ y: m?.[1] ?? '', m: m ? String(+m[2]) : '1', t: m ? String(+m[3]) : '' });
  useEffect(() => { setD({ y: m?.[1] ?? '', m: m ? String(+m[2]) : '1', t: m ? String(+m[3]) : '' }); }, [value]); // eslint-disable-line
  if (!c) return <Edit type="date" value={value} aria-label={label} onSave={onSave} style={style} />;
  const save = (x: typeof d) => { setD(x); if (!x.y && !x.t) { if (value) onSave(''); return; } if (x.y && x.t) { const y = +x.y; const mo = Math.max(1, Math.min(c.months.length, +x.m)); const da = Math.max(1, Math.min(daysIn(c, y, mo), +x.t)); const v = `${y}-${String(mo).padStart(2, '0')}-${String(da).padStart(2, '0')}`; if (v !== value) onSave(v); } };
  return <span className="datum" role="group" aria-label={label ?? t('Datum')} title={weekday(value)} style={style}>
    <input inputMode="numeric" value={d.t} placeholder={t('Tag')} aria-label={t('Tag')} onChange={(e) => setD({ ...d, t: e.target.value.replace(/\D/g, '') })} onBlur={() => save(d)} onKeyDown={(e) => e.key === 'Enter' && save(d)} />
    <select value={d.m} aria-label={t('Monat')} onChange={(e) => save({ ...d, m: e.target.value })}>{c.months.map((x, i) => <option key={i} value={i + 1}>{x.name}</option>)}</select>
    <input inputMode="numeric" value={d.y} placeholder={t('Jahr')} aria-label={t('Jahr')} onChange={(e) => setD({ ...d, y: e.target.value.replace(/[^\d-]/g, '') })} onBlur={() => save(d)} onKeyDown={(e) => e.key === 'Enter' && save(d)} /></span>;
}
/** Eigene Zeitrechnung einrichten. */
export function CalendarDialog() {
  const saved = useStore((s) => s.settings.kalender) as Cal | undefined;
  const c: Cal = saved ?? { months: [] };
  const S = (p: Partial<Cal>) => put('settings', 'kalender', p as any);
  const M = (l: Cal['months']) => S({ months: l });
  return <Modal title={t('Kalender dieser Welt')} foot={<button className="btn haupt" onClick={closeModal}>{t('Fertig')}</button>}><div className="stapel">
    <Check l={t('Eigene Zeitrechnung benutzen')} v={!!c.on} on={(v) => void S(v && !c.months.length ? PRESETS[0][1]() : { on: v })} />
    {!c.on ? <p className="leise">{t('Dein Buch benutzt unseren Kalender. Für eine erfundene Welt legst du hier eigene Monate, Wochentage und Schaltjahre fest. Zeitleiste und Alter rechnen dann damit.')}</p> : <>
      <div className="zeile" style={{ flexWrap: 'wrap' }}>{PRESETS.map(([n, f]) => <button key={n} className="btn klein" onClick={() => void S(f())}>{t(n)}</button>)}</div>
      <div className="stapel" style={{ gap: 6 }}><h3>{t('Monate')}</h3>{c.months.map((m, i) => <div key={i} className="zeile"><span className="klein leise zahl" style={{ width: 20 }}>{i + 1}</span><Edit value={m.name} aria-label={t('Name des Monats')} onSave={(v) => M(c.months.map((x, j) => (j === i ? { ...x, name: v } : x)))} /><span style={{ width: 90, flex: 'none' }}><Num v={m.days} min={1} max={999} step={1} l={t('Tage')} on={(v) => M(c.months.map((x, j) => (j === i ? { ...x, days: Math.round(v) } : x)))} /></span><IB title={t('Monat entfernen')} disabled={c.months.length < 2} onClick={() => M(c.months.filter((_, j) => j !== i))}><X size={15} /></IB></div>)}
        <div className="zeile"><button className="btn" onClick={() => M([...c.months, { name: t('Neuer Monat'), days: 30 }])}>{t('Monat hinzufügen')}</button><span className="leise klein">{t('Ein Jahr hat {0} Tage.', num(yearLength(c)))}</span></div></div>
      <F l={t('Wochentage')} hint={t('Mit Komma getrennt. Leer, wenn es keine Woche gibt.')}><Edit value={(c.week ?? []).join(', ')} placeholder={t('Erdtag, Feuertag, Wassertag, Windtag, Ruhetag')} onSave={(v) => S({ week: v.split(',').map((x) => x.trim()).filter(Boolean) })} /></F>
      <F l={t('Zusatz hinter dem Jahr')}><Edit value={c.era} placeholder={t('nach der Flut')} onSave={(v) => S({ era: v })} /></F>
      <div className="zeile"><F l={t('Schaltjahr alle … Jahre (0: nie)')}><Num v={c.leapEvery ?? 0} min={0} max={1000} step={1} on={(v) => S({ leapEvery: Math.round(v) })} /></F><F l={t('Zusätzliche Tage')}><Num v={c.leapDays ?? 1} min={1} max={60} step={1} on={(v) => S({ leapDays: Math.round(v) })} /></F></div>
      {Object.values(get().events).length + 0 > 0 && <p className="klein leise">{t('Schon eingetragene Daten behalten ihre Zahlen für Jahr, Monat und Tag.')}</p>}
    </>}
  </div></Modal>;
}
