import { CalendarDays, CalendarPlus, Cake, FileText, Flag, Flower2, MapPin, Plus, Trash2, Undo2, User } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { newId } from '../editor/suggest';
import { num, t } from '../i18n';
import { addDays, dayMonth, dayNo, today, useCal, weekday, yearLength, yearOf } from '../kalender';
import { StoryDate } from '../ui/StoryDate';
import { del, find, get, patch, put, set, setPrefs, toast, useStore } from '../store';
import { colorOf } from '../ui/Binder';
import { figures, places } from '../ui/Inspector';
import { closeModal, confirm, Edit, F, IB, menuAt, Modal, Sel } from '../ui/kit';
import { Pic } from './Codex';
import { useScenes } from './Plot';
import { COLORS } from './Straenge';

type Ev = { id: string; title: string; ts: number; day: number; date: string; time?: string; lane: string; art: 'szene' | 'ereignis' | 'geburt' | 'tod'; color?: string; wer: string[]; ort?: string; bis?: string; note?: string; nr?: number };
const go = (id: string) => set({ view: 'schreiben', sel: [id], focus: id });
const openEv = (data: any) => set({ modal: { name: 'ereignis', data } });
/** Ereignis anlegen oder ändern. Für Szenen nur Tag und Uhrzeit. */
export function EreignisDialog({ data }: { data?: any }) {
  const c = useCal();
  const scene = data?.scene ? find(data.scene) : null;
  const old = data?.id ? get().events[data.id] : null;
  const [v, setV] = useState<any>(() => scene ? { date: scene.date ?? data.date ?? '', time: scene.time ?? '' } : { title: old?.title ?? '', date: old?.date ?? data?.date ?? '', time: old?.time ?? '', bis: old?.bis ?? '', wer: old?.wer ?? (data?.wer ? [data.wer] : []), ort: old?.ort ?? data?.ort ?? '', color: old?.color ?? '', note: old?.note ?? '' });
  const S = (x: any) => setV((o: any) => ({ ...o, ...x }));
  const fig = figures();
  const save = async (more = false) => {
    if (scene) { await patch(scene.id, { date: v.date || null, time: v.time || null }); return closeModal(); }
    if (!v.date) return void toast(t('Trag ein, wann das passiert.'), 'fehler');
    await put('events', data?.id ?? newId(), { title: v.title.trim() || t('Ereignis'), date: v.date, time: v.time || null, bis: v.bis || null, wer: v.wer.length ? v.wer : null, ort: v.ort || null, color: v.color || null, note: v.note.trim() || null });
    if (more) { S({ title: '', time: '', bis: '', note: '' }); toast(t('Eingetragen')); setTimeout(() => document.querySelector<HTMLInputElement>('.fenster .inhalt input')?.focus(), 30); } else closeModal();
  };
  const w = c ? 280 : 180;
  return <Modal title={scene ? t('Wann spielt „{0}“?', scene.title) : old ? t('Ereignis bearbeiten') : t('Neues Ereignis')} foot={<>{old && <button className="btn weg" onClick={() => confirm(t('Ereignis löschen?'), t('„{0}“ wird aus der Zeitleiste entfernt.', old.title), t('Löschen'), () => void del('events', [data.id]))}><Trash2 size={15} />{t('Löschen')}</button>}{scene && <button className="btn" onClick={() => { closeModal(); go(scene.id); }}><FileText size={15} />{t('Szene öffnen')}</button>}<span className="fuell" />{!scene && !old && <button className="btn" onClick={() => void save(true)}>{t('Eintragen und nächstes')}</button>}<button className="btn haupt" onClick={() => void save()}>{scene || old ? t('Speichern') : t('Eintragen')}</button></>}>
    <div className="stapel" style={{ gap: 15 }}>
      {!scene && <F l={t('Was passiert?')}><input autoFocus value={v.title} placeholder={t('z. B. Die Schleuse bricht')} onChange={(e) => S({ title: e.target.value })} onKeyDown={(e) => { if (e.key === 'Enter' && v.date) void save(); }} /></F>}
      <div className={c ? 'stapel' : 'wannfeld'}><div className="feld"><span>{t('Tag')}</span><StoryDate value={v.date} label={t('Tag')} style={{ width: w }} onSave={(x) => S({ date: x })} /></div><F l={t('Uhrzeit')}><input type="time" value={v.time ?? ''} onChange={(e) => S({ time: e.target.value })} /></F>{!scene && <div className="feld"><span>{t('Dauert bis')}</span><StoryDate value={v.bis} label={t('Dauert bis')} style={{ width: w }} onSave={(x) => S({ bis: x })} /></div>}</div>
      {v.date && <p className="klein leise">{weekday(v.date)}</p>}
      {!scene && <>{fig.length > 0 && <div className="feld"><span>{t('Wer ist dabei?')}</span><div className="chips">{fig.map(([i, e]) => <button key={i} className="chip" aria-pressed={v.wer.includes(i)} onClick={() => S({ wer: v.wer.includes(i) ? v.wer.filter((x: string) => x !== i) : [...v.wer, i] })}>{e.image ? <Pic sha={e.image} alt="" size={22} /> : <User size={14} />}{e.name}</button>)}</div></div>}
        {places().length > 0 && <F l={t('Wo?')}><Sel v={v.ort} on={(x) => S({ ort: x })} o={[['', '–'], ...places().map(([i, e]) => [i, e.name] as [string, string])]} /></F>}
        <F l={t('Notiz')}><textarea rows={3} value={v.note} placeholder={t('Was man darüber wissen muss')} onChange={(e) => S({ note: e.target.value })} /></F>
        <div className="feld"><span>{t('Farbe')}</span><div className="zeile" style={{ gap: 7 }}>{COLORS.map((x, nr) => <button key={x} className="farbpunkt" style={{ background: x }} aria-label={`${t('Farbe')} ${nr + 1}`} aria-pressed={v.color === x} onClick={() => S({ color: v.color === x ? '' : x })} />)}</div></div></>}
    </div></Modal>;
}
export function Time() {
  const sc = useScenes();
  const events = useStore((s) => s.events);
  const codex = useStore((s) => s.codex);
  const c = useCal();
  const lane = useStore((s) => s.prefs.zeitSpur) ?? 'pov';
  const mode = useStore((s) => s.prefs.zeitAnsicht) ?? 'leiste';
  const life = useStore((s) => s.prefs.zeitLeben) !== false;
  const names = useMemo(() => new Map([...figures(), ...places()].map(([i, e]) => [i, e])), [codex]);
  const all = useMemo<Ev[]>(() => {
    const mk = (e: Omit<Ev, 'ts' | 'day'>): Ev => { const ts = dayNo(e.date, e.time, c); return { ...e, ts, day: Math.floor(dayNo(e.date, '00:00', c)) }; };
    return [
      ...sc.map((s, i) => ({ s, i })).filter(({ s }) => s.n.date).map(({ s, i }) => mk({ id: s.n.id, title: s.n.title, date: s.n.date!, time: s.n.time, art: 'szene', color: colorOf(s.n.label), nr: i + 1, wer: s.n.pov ? [s.n.pov] : [], ort: s.n.place, lane: lane === 'pov' ? s.n.pov ?? '' : lane === 'place' ? s.n.place ?? '' : lane === 'chapter' ? s.ch : '' })),
      ...Object.entries(events).filter(([, e]) => e.date).map(([id, e]) => mk({ id, title: e.title, date: e.date, time: e.time, art: 'ereignis', color: e.color, wer: e.wer ?? [], ort: e.ort, bis: e.bis, note: e.note, lane: '§' })),
      ...(life ? figures().flatMap(([i, e]) => [e.born && mk({ id: `g${i}`, title: t('{0} wird geboren', e.name), date: e.born, art: 'geburt', wer: [i], lane: '§' }), e.died && mk({ id: `t${i}`, title: t('{0} stirbt', e.name), date: e.died, art: 'tod', wer: [i], lane: '§' })].filter(Boolean) as Ev[]) : []),
    ].filter((e, _i, l) => Number.isFinite(e.ts) && !((e.art === 'geburt' || e.art === 'tod') && l.some((x) => x.art === 'ereignis' && x.day === e.day && (x.wer.includes(e.wer[0]) || x.title.includes(String(names.get(e.wer[0])?.name ?? '?').split(' ')[0]))))).sort((a, b) => a.ts - b.ts);
  }, [sc, events, lane, c, codex, life]);
  const lanes = [...new Set(['§', ...all.map((e) => e.lane)])].sort((a, b) => (a === '§' ? -1 : b === '§' ? 1 : !a ? 1 : !b ? -1 : 0));
  const lname = (l: string) => (l === '§' ? t('Ereignisse') : names.get(l)?.name ?? (l || (lane === 'none' ? t('Alle Szenen') : lane === 'pov' ? t('Ohne Perspektive') : lane === 'place' ? t('Ohne Ort') : t('Ohne Angabe'))));
  const days = [...new Set(all.map((e) => e.day))];
  const dateOf = (d: number) => all.find((e) => e.day === d)!.date;
  const gap = (d: number) => { const yr = c ? yearLength(c) : 365.25; const mo = c ? yr / c.months.length : 30.4; return d >= yr * 2 ? t('{0} Jahre', Math.round(d / yr)) : d >= mo * 2 ? t('{0} Monate', Math.round(d / mo)) : d >= 2 ? t('{0} Tage', d) : ''; };
  // Szenen, die in der Geschichte früher liegen als die Szene davor im Buch
  const dated = sc.filter((s) => s.n.date);
  const back = new Set(dated.filter((s, i) => i > 0 && dayNo(s.n.date!, s.n.time) < dayNo(dated[i - 1].n.date!, dated[i - 1].n.time)).map((s) => s.n.id));
  const missing = sc.filter((s) => !s.n.date);
  // Spalten: Tage und dazwischen schmale Lücken
  const cols: ({ d: number } | { g: string })[] = days.flatMap((d, i) => [...(i && gap(d - days[i - 1]) ? [{ g: gap(d - days[i - 1]) }] : []), { d }]);
  const years: { y: number | null; n: number }[] = [];
  for (const k of cols) { const y = 'd' in k ? yearOf(dateOf(k.d)) : null; if ('g' in k) { years.push({ y: null, n: 1 }); continue; } if (years.length && years.at(-1)!.y === y) years.at(-1)!.n++; else years.push({ y, n: 1 }); }
  const last = all.filter((e) => e.art !== 'geburt').at(-1)?.date;
  const fresh = (x: any = {}) => openEv({ date: last ?? today(), ...x });
  const drop = (e: React.DragEvent, d: number) => { const k = e.dataTransfer.getData('application/x-zeit'); if (!k) return; e.preventDefault(); const [a, id] = [k.slice(0, 1), k.slice(1)]; void (a === 's' ? patch(id, { date: dateOf(d) }) : put('events', id, { date: dateOf(d) })); };
  const over = (e: React.DragEvent) => { if (e.dataTransfer.types.includes('application/x-zeit')) e.preventDefault(); };
  const drag = (k: string) => ({ draggable: true, onDragStart: (e: React.DragEvent) => { e.dataTransfer.setData('application/x-zeit', k); e.dataTransfer.effectAllowed = 'move'; } });
  // Lücken füllen: jede Szene ohne Datum einen Tag nach der Szene davor
  const fill = async (step: number) => { let d = ''; for (const s of sc) { if (s.n.date) { d = s.n.date; continue; } d = d ? addDays(d, step) : dated[0]?.n.date ? addDays(dated[0].n.date!, -step * sc.indexOf(dated[0])) : today(); await patch(s.n.id, { date: d }); } toast(t('{0} Szenen haben jetzt ein Datum. Strg+Alt+Z macht es rückgängig.', num(missing.length))); };
  // Beim Öffnen dorthin, wo das Buch beginnt, nicht zur ältesten Geburt
  const box = useRef<HTMLDivElement>(null);
  const start = days.findIndex((d) => all.some((e) => e.day === d && e.art === 'szene'));
  useEffect(() => { const el = box.current?.querySelectorAll<HTMLElement>('.zeittag')[Math.max(0, start)]; if (el && box.current) box.current.scrollLeft = Math.max(0, el.offsetLeft - 210); }, [mode, days.length > 0]); // eslint-disable-line
  const icon = (e: Ev, s = 15) => (e.art === 'szene' ? <span className="szenennr">{e.nr}</span> : e.art === 'geburt' ? <Cake size={s} /> : e.art === 'tod' ? <Flower2 size={s} /> : <Flag size={s} />);
  const act = (e: Ev) => (e.art === 'szene' ? openEv({ scene: e.id }) : e.art === 'ereignis' ? openEv({ id: e.id }) : (set({ view: 'codex' }), setTimeout(() => dispatchEvent(new CustomEvent('codex', { detail: e.id.slice(1) })), 40)));
  const Karte = ({ e }: { e: Ev }) => <button className="zeitkarte" data-art={e.art} style={{ '--f': e.color ?? (e.art === 'szene' ? 'var(--leise)' : e.art === 'ereignis' ? 'var(--tinte)' : 'var(--p3)') } as any} {...(e.art === 'szene' || e.art === 'ereignis' ? drag(`${e.art === 'szene' ? 's' : 'e'}${e.id}`) : {})} onClick={() => act(e)}>
    <span className="zeitkopf">{icon(e)}{e.time && <time>{e.time}</time>}{back.has(e.id) && <em><Undo2 size={12} />{t('Rückblende')}</em>}</span><b>{e.title}</b>
    {(e.bis || e.ort) && <small>{[e.bis && t('bis {0}', dayMonth(e.bis, c)), e.ort && names.get(e.ort)?.name].filter(Boolean).join(', ')}</small>}
    {e.art === 'ereignis' && e.wer.length > 0 && <span className="werreihe">{e.wer.slice(0, 5).map((i) => { const p = names.get(i); return p ? p.image ? <Pic key={i} sha={p.image} alt={p.name} size={24} /> : <i key={i} title={p.name}>{String(p.name)[0]}</i> : null; })}</span>}</button>;
  return (
    <>
      <div className="ansicht-kopf"><h2>{t('Zeitleiste')}</h2>
        <nav className="reiter" role="tablist" aria-label={t('Ansicht')}>{([['leiste', t('Zeitstrahl')], ['liste', t('Liste')]] as [string, string][]).map(([k, n]) => <button key={k} role="tab" aria-selected={mode === k} onClick={() => setPrefs({ zeitAnsicht: k })}>{n}</button>)}</nav>
        <span className="fuell" />
        {mode === 'leiste' && <Sel v={lane} on={(v) => setPrefs({ zeitSpur: v })} aria-label={t('Spuren')} style={{ width: 'auto' }} o={[['pov', t('Eine Zeile je Figur')], ['place', t('Eine Zeile je Ort')], ['chapter', t('Eine Zeile je Kapitel')], ['none', t('Alle Szenen in einer Zeile')]]} />}
        <button className="btn" onClick={(e) => menuAt(e.currentTarget, [{ label: t('Geburt und Tod aus dem Codex zeigen'), on: life, run: () => setPrefs({ zeitLeben: !life }) }, { label: c ? t('Kalender dieser Welt …') : t('Eigener Kalender für eine erfundene Welt …'), icon: <CalendarDays size={15} />, run: () => set({ modal: { name: 'kalender' } }) }, ...(missing.length ? [null, { label: t('Szenen ohne Datum: jede einen Tag nach der vorigen'), icon: <CalendarPlus size={15} />, run: () => void fill(1) }, { label: t('Szenen ohne Datum: alle am Tag der vorigen'), run: () => void fill(0) }] : [])])} aria-haspopup="menu">{t('Mehr')}</button>
        <button className="btn haupt" onClick={() => fresh()}><Plus size={16} />{t('Neues Ereignis')}</button></div>
      {!all.length ? <div className="ansicht straengeleer"><svg className="strangbild" viewBox="0 0 640 150" role="img" aria-label={t('Beispiel für einen Zeitstrahl')}><path d="M20 84 H250 M290 84 H620" stroke="var(--tinte)" strokeWidth="3" /><path d="M256 76 l8 16 M272 76 l8 16" stroke="var(--tinte)" strokeWidth="3" />{([[60, t('Kindheit'), 'var(--p3)'], [170, t('Der Streit'), 'var(--rot)'], [340, t('Rückkehr'), 'var(--tinte)'], [460, t('Entdeckung'), 'var(--gruen)'], [570, t('Heute'), 'var(--tinte)']] as [number, string, string][]).map(([x, n, f], i) => <g key={x}><circle cx={x} cy="84" r="8" fill="var(--blatt)" stroke={f} strokeWidth="4" /><rect x={x - 48} y={i % 2 ? 106 : 26} width="96" height="32" rx="9" fill={f} opacity=".14" /><text x={x} y={i % 2 ? 127 : 47} textAnchor="middle" fontSize="13.5" fontWeight="600" fill="var(--schrift)">{n}</text></g>)}</svg>
        <h2>{t('Was passiert wann?')}</h2><p>{t('Hier steht deine Geschichte in der Reihenfolge, in der sie wirklich geschieht, auch wenn du sie anders erzählst. Trag ein, was vor dem Buch war und was zwischen den Szenen passiert. Szenen mit einem Datum erscheinen von selbst.')}</p>
        <div className="zeile"><button className="btn haupt gross" onClick={() => openEv({})}><Plus size={17} />{t('Erstes Ereignis eintragen')}</button>{sc.length > 0 && <button className="btn gross" onClick={() => void fill(1)}>{t('Allen Szenen ein Datum geben')}</button>}</div></div>
        : mode === 'liste' ? <div className="ansicht"><table className="tabelle zeitliste"><thead><tr><th style={{ width: c ? 290 : 170 }}>{t('Tag')}</th><th style={{ width: 118 }}>{t('Uhrzeit')}</th><th>{t('Was passiert')}</th><th style={{ width: 190 }}>{t('Wer')}</th><th style={{ width: 150 }}>{t('Wo')}</th><th style={{ width: 44 }}><span className="nur-vorlesen">{t('Löschen')}</span></th></tr></thead><tbody>
          {all.map((e) => { const own = e.art === 'ereignis'; const s = e.art === 'szene'; const save = (x: any) => (s ? patch(e.id, x) : put('events', e.id, x)); return <tr key={e.id} data-art={e.art}><td>{own || s ? <StoryDate value={e.date} label={t('Tag')} onSave={(v) => v && void save({ date: v })} /> : <span className="fest">{dayMonth(e.date, c)} {yearOf(e.date)}</span>}</td><td>{own || s ? <Edit type="time" value={e.time} aria-label={t('Uhrzeit')} onSave={(v) => void save({ time: v || null })} /> : null}</td>
            <td><div className="zeile" style={{ gap: 9 }}>{icon(e)}{own ? <Edit value={e.title} aria-label={t('Was passiert')} onSave={(v) => void save({ title: v })} /> : <button className="nurtext" onClick={() => (s ? go(e.id) : act(e))}>{e.title}{back.has(e.id) && <em> {t('Rückblende')}</em>}</button>}</div></td><td className="klein">{e.wer.map((i) => names.get(i)?.name).filter(Boolean).join(', ')}</td><td className="klein">{e.ort ? names.get(e.ort)?.name : ''}</td><td>{own && <IB title={t('Ereignis bearbeiten')} onClick={() => act(e)}><Flag size={15} /></IB>}</td></tr>; })}
          <tr><td colSpan={6}><button className="btn leicht" onClick={() => fresh()}><Plus size={15} />{t('Neues Ereignis')}</button></td></tr></tbody></table></div>
        : <div className="zeitstrahl" ref={box} style={{ gridTemplateColumns: `196px ${cols.map((k) => ('g' in k ? '76px' : 'minmax(186px, 1fr)')).join(' ')}` }}>
          <div className="ecke" />{years.map((y, i) => (y.y === null ? <div key={i} className="zeitjahr ohne" /> : <div key={i} className="zeitjahr" style={{ gridColumn: `span ${y.n}` }}><span>{y.y}{c?.era ? ` ${c.era}` : ''}</span></div>))}
          <div className="ecke tag" />{cols.map((k, i) => ('g' in k ? <div key={i} className="zeitluecke"><span>{k.g}</span></div> : <div key={i} className="zeittag"><b>{dayMonth(dateOf(k.d), c)}</b><small>{weekday(dateOf(k.d), c)}</small></div>))}
          {lanes.map((l) => { const p = names.get(l); return <div key={l} style={{ display: 'contents' }}><div className="zeitspur">{l === '§' ? <Flag size={17} /> : p?.image ? <Pic sha={p.image} alt="" size={34} /> : lane === 'place' ? <MapPin size={17} /> : lane === 'pov' && l ? <User size={17} /> : <FileText size={17} />}<b>{lname(l)}</b></div>
            {cols.map((k, i) => ('g' in k ? <div key={i} className="zeitfeld luecke" /> : <div key={i} className="zeitfeld" data-art={l === '§' ? 'e' : undefined} onDragOver={over} onDrop={(e) => drop(e, k.d)}>{all.filter((e) => e.lane === l && e.day === k.d).map((e) => <Karte key={e.id} e={e} />)}<button className="zeitplus" aria-label={t('Ereignis am {0} eintragen', dayMonth(dateOf(k.d), c))} onClick={() => openEv({ date: dateOf(k.d), ...(lane === 'pov' && p ? { wer: l } : lane === 'place' && p ? { ort: l } : {}) })}><Plus size={15} /></button></div>))}</div>; })}
        </div>}
      {missing.length > 0 && all.length > 0 && <details className="ohnedatum" open={missing.length < 13}><summary>{missing.length === 1 ? t('1 Szene ohne Datum') : t('{0} Szenen ohne Datum', num(missing.length))}<span className="leise">{t('Zieh sie auf einen Tag oder klick sie an.')}</span></summary><div>{missing.slice(0, 200).map((s) => <button key={s.n.id} {...drag(`s${s.n.id}`)} onClick={() => openEv({ scene: s.n.id, date: last })}><span className="szenennr">{sc.indexOf(s) + 1}</span>{s.n.title}</button>)}</div></details>}
    </>
  );
}
