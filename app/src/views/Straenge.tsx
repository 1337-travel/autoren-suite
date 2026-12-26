import { ArrowDown, ArrowUp, Ellipsis, Pencil, Plus, Trash2, TriangleAlert } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { newId } from '../editor/suggest';
import { dt, num, t } from '../i18n';
import { del, get, patch, put, run, set, toast, useStore } from '../store';
import { figures, lines } from '../ui/Inspector';
import { closeModal, confirm, F, IB, menuAt, Modal, Sel } from '../ui/kit';
import { useScenes } from './Plot';
import { STRAENGE, strands } from './Vorlagen';

export const COLORS = ['#2b3fa8', '#b3212f', '#1b6e47', '#a87500', '#7b4bc4', '#c2378a', '#0f7f8c', '#6b5b4b'];
/** Welche Arten von Strängen es gibt, jede mit ihrer Frage und einem Beispiel. */
export const ARTEN: { id: string; name: string; frage: string; bsp: string; farbe: number }[] = [
  { id: 'haupt', name: 'Haupthandlung', frage: 'Was will die Hauptfigur, und bekommt sie es?', bsp: 'Greta sucht den Besitzer der fremden Uhr.', farbe: 0 },
  { id: 'innen', name: 'Innere Entwicklung', frage: 'Was muss die Hauptfigur über sich lernen?', bsp: 'Greta verzeiht sich den Abend am Deich.', farbe: 1 },
  { id: 'neben', name: 'Nebenhandlung', frage: 'Welche zweite Geschichte läuft mit und trifft auf die erste?', bsp: 'Dem Dorf soll die Schleuse genommen werden.', farbe: 2 },
  { id: 'beziehung', name: 'Beziehung', frage: 'Finden zwei Menschen zueinander oder auseinander?', bsp: 'Greta und Paul: Kann sie ihm noch trauen?', farbe: 5 },
  { id: 'raetsel', name: 'Rätsel oder Geheimnis', frage: 'Was soll der Leser wissen wollen, und wann erfährt er es?', bsp: 'Wer hat die Seite aus dem Kirchenbuch geschnitten?', farbe: 4 },
  { id: 'gegner', name: 'Gegenseite', frage: 'Was tut der Gegenspieler, während wir nicht hinsehen?', bsp: 'Der Mann am Steg beobachtet das Haus.', farbe: 7 },
  { id: 'figur', name: 'Weg einer Figur', frage: 'Wie verändert sich diese Figur vom Anfang bis zum Ende?', bsp: 'Pauls Weg vom Schweigen zum Geständnis.', farbe: 6 },
  { id: 'thema', name: 'Thema oder Motiv', frage: 'Welcher Gedanke, welches Bild kehrt immer wieder?', bsp: 'Uhren, die rückwärts gehen.', farbe: 3 },
];
const cid = (scene: string, line: string) => `${scene}:${line}`;
/** Fenster zum Anlegen und Ändern eines Strangs. */
export function StrangDialog({ data }: { data?: any }) {
  const old = data?.id ? get().plot[data.id] : null;
  const [v, setV] = useState({ name: old?.name ?? '', art: old?.art ?? '', frage: old?.frage ?? '', color: old?.color ?? COLORS[lines().length % COLORS.length], figur: old?.figur ?? '' });
  const S = (x: Partial<typeof v>) => setV((o) => ({ ...o, ...x }));
  const pick = (a: (typeof ARTEN)[number]) => setV((o) => ({ ...o, art: a.id, name: !o.name || ARTEN.some((x) => t(x.name) === o.name) ? t(a.name) : o.name, frage: !o.frage || ARTEN.some((x) => t(x.frage) === o.frage) ? t(a.frage) : o.frage, color: old || lines().some(([, l]) => l.color === COLORS[a.farbe]) ? o.color : COLORS[a.farbe] }));
  const save = async () => {
    const i = data?.id ?? newId();
    await put('plot', i, { ...(old ? {} : { kind: 'strang', order: Math.max(-1, ...lines().map(([, l]) => l.order ?? 0)) + 1 }), name: v.name.trim() || t('Neuer Strang'), color: v.color, art: v.art || null, frage: v.frage.trim() || null, figur: v.figur || null });
    closeModal();
    if (!old) { toast(t('Angelegt. Klick jetzt in ein Feld der neuen Zeile und schreib, was dort passiert.')); setTimeout(() => document.querySelector(`[data-strang="${i}"]`)?.scrollIntoView({ block: 'center', behavior: 'smooth' }), 60); }
  };
  const ex = ARTEN.find((a) => a.id === v.art);
  return <Modal title={old ? t('Strang bearbeiten') : t('Neuer Handlungsstrang')} wide foot={<><button className="btn" onClick={closeModal}>{t('Abbrechen')}</button><button className="btn haupt" onClick={() => void run(save)}>{old ? t('Speichern') : t('Strang anlegen')}</button></>}>
    <p className="leise" style={{ marginBottom: 16, maxWidth: '68ch' }}>{t('Ein Handlungsstrang ist eine Geschichte innerhalb deiner Geschichte. Er stellt eine Frage, die den Leser weiterlesen lässt, und beantwortet sie irgendwann.')}</p>
    <div className="strangdialog"><div className="strangarten" role="group" aria-label={t('Was für ein Strang?')}>{ARTEN.map((a) => <button key={a.id} aria-pressed={v.art === a.id} onClick={() => pick(a)}><i style={{ background: COLORS[a.farbe] }} /><span><b>{t(a.name)}</b><small>{t(a.frage)}</small></span></button>)}</div>
      <div className="stapel" style={{ gap: 14 }}>
        <F l={t('Name')}><input value={v.name} autoFocus placeholder={t('z. B. Das Rätsel der Uhr')} onChange={(e) => S({ name: e.target.value })} onKeyDown={(e) => { if (e.key === 'Enter') void run(save); }} /></F>
        <F l={t('Welche Frage stellt er?')}><textarea rows={2} value={v.frage} placeholder={t('z. B. Wem gehört die Uhr, und warum geht sie rückwärts?')} onChange={(e) => S({ frage: e.target.value })} /></F>
        {ex && <p className="klein leise">{t('Beispiel')}: {t(ex.bsp)}</p>}
        <div className="feld"><span>{t('Farbe')}</span><div className="zeile" style={{ gap: 7 }}>{COLORS.map((c, nr) => <button key={c} className="farbpunkt" style={{ background: c }} aria-label={`${t('Farbe')} ${nr + 1}`} aria-pressed={v.color === c} onClick={() => S({ color: c })} />)}<input type="color" aria-label={t('Eigene Farbe')} value={v.color} style={{ width: 34, height: 27, padding: 1 }} onChange={(e) => S({ color: e.target.value })} /></div></div>
        {figures().length > 0 && <F l={t('Gehört zu einer Figur')}><Sel v={v.figur} on={(x) => S({ figur: x })} o={[['', t('keiner bestimmten')], ...figures().map(([i, e]) => [i, e.name] as [string, string])]} /></F>}
      </div></div>
  </Modal>;
}
/** Kleines Schaubild für die leere Seite: So sieht ein Buch mit drei Strängen aus. */
const Schaubild = () => <svg className="strangbild" viewBox="0 0 640 168" role="img" aria-label={t('Drei Stränge laufen nebeneinander durch zehn Szenen')}>{[0, 1, 2].map((z) => { const at = [[0, 1, 3, 5, 8, 9], [1, 4, 6, 8], [2, 3, 6, 7, 9]][z]; const c = COLORS[[0, 1, 2][z]]; const y = 40 + z * 46; return <g key={z}><path d={`M${132 + at[0] * 52} ${y} H${132 + at.at(-1)! * 52}`} stroke={c} strokeWidth="4" opacity=".35" /><text x="0" y={y + 5} fontSize="14" fontWeight="600" fill="var(--schrift)">{[t('Haupthandlung'), t('Beziehung'), t('Rätsel')][z]}</text>{at.map((i) => <rect key={i} x={114 + i * 52} y={y - 13} width="36" height="26" rx="7" fill={c} />)}</g>; })}{Array.from({ length: 10 }, (_, i) => <text key={i} x={132 + i * 52} y="14" fontSize="12" textAnchor="middle" fill="var(--leise)">{i + 1}</text>)}</svg>;
/** Feld für eine Szene in einem Strang: ansehen, anklicken, schreiben. */
function Feld({ sc, id, l, text, on, thru }: { sc: { id: string; title: string }; id: string; l: any; text?: string; on: boolean; thru: string }) {
  const [edit, setEdit] = useState(false);
  const [v, setV] = useState('');
  const ref = useRef<HTMLTextAreaElement>(null);
  const plot = () => get().plot;
  const mark = (yes: boolean) => { const cur: string[] = (get().binder && (sceneOf(sc.id)?.lines as string[])) ?? []; if (yes !== cur.includes(id)) void patch(sc.id, { lines: yes ? [...cur, id] : cur.filter((x) => x !== id) }); };
  const save = (x: string) => { setEdit(false); const y = x.trim(); if (y !== (text ?? '')) void put('plot', cid(sc.id, id), { kind: 'zelle', text: y }); if (y) mark(true); };
  const clear = () => { setEdit(false); void put('plot', cid(sc.id, id), { kind: 'zelle', text: '' }); mark(false); };
  useEffect(() => { if (edit) { ref.current?.focus(); ref.current?.setSelectionRange(9999, 9999); } }, [edit]);
  const label = `${sc.title}, ${l.name}`;
  return <div className="strangfeld" data-an={on || undefined} data-linie={thru || undefined} style={{ '--f': l.color } as any}
    onDragOver={(e) => { if (e.dataTransfer.types.includes('application/x-zelle')) e.preventDefault(); }}
    onDrop={(e) => { const k = e.dataTransfer.getData('application/x-zelle'); if (!k || k === cid(sc.id, id)) return; e.preventDefault(); const c = plot()[k]; const [s, z] = k.split(':'); void put('plot', cid(sc.id, id), { kind: 'zelle', text: [text, c?.text].filter(Boolean).join(' ') }); mark(true); void put('plot', k, { kind: 'zelle', text: '' }); const from = (sceneOf(s)?.lines as string[]) ?? []; void patch(s, { lines: from.filter((x) => x !== z) }); }}>
    {edit ? <div className="strangeingabe"><textarea ref={ref} rows={4} value={v} aria-label={label} placeholder={t('Was passiert hier in diesem Strang?')} onChange={(e) => setV(e.target.value)} onBlur={(e) => { if (!(e.relatedTarget as HTMLElement | null)?.closest('.strangeingabe')) save(v); }} onKeyDown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); setEdit(false); } if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); save(v); } }} />
      <div className="zeile"><button className="btn klein haupt" onClick={() => save(v)}>{t('Fertig')}</button>{!on && !v && <button className="btn klein" title={t('Der Strang kommt hier vor, du schreibst aber noch nichts dazu.')} onClick={() => { mark(true); setEdit(false); }}>{t('Nur ankreuzen')}</button>}{on && <button className="btn klein" onClick={clear}>{t('Entfernen')}</button>}</div></div>
      : on ? <button className="strangkarte" draggable onDragStart={(e) => { e.dataTransfer.setData('application/x-zelle', cid(sc.id, id)); e.dataTransfer.effectAllowed = 'move'; }} aria-label={`${label}: ${text || t('kommt vor')}`} onClick={() => { setV(text ?? ''); setEdit(true); }}>{text || <span className="leise">{t('kommt vor')}</span>}</button>
      : <button className="strangleer" aria-label={t('{0}: eintragen, was passiert', label)} onClick={() => { setV(''); setEdit(true); }}><Plus size={16} /></button>}
  </div>;
}
let sceneOf: (id: string) => any = () => null;
/** Alle Stränge als Zeilen, die Szenen als Spalten. */
export function Straenge() {
  const sc = useScenes();
  const plot = useStore((s) => s.plot);
  const order = useStore((s) => s.prefs.matrixFolge) ?? 'buch';
  useStore((s) => s.codex);
  const ls = lines();
  sceneOf = (id) => sc.find((x) => x.n.id === id)?.n;
  // Nach erzählter Zeit: Szenen ohne Datum bleiben hinter ihrer Vorgängerin im Buch
  const rows = useMemo(() => { if (order !== 'zeit') return sc; let last = ''; return sc.map((s, i) => { if (s.n.date) last = `${s.n.date} ${s.n.time ?? ''}`; return { s, k: last, i }; }).sort((a, b) => (a.k < b.k ? -1 : a.k > b.k ? 1 : a.i - b.i)).map((x) => x.s); }, [sc, order]);
  if (!ls.length) return <div className="ansicht straengeleer"><Schaubild /><h2>{t('Welche Geschichten laufen durch dein Buch?')}</h2>
    <p>{t('Fast jedes Buch erzählt mehrere Geschichten zugleich: die Suche, die Liebe, das alte Geheimnis. Jede davon ist ein Handlungsstrang. Hier bekommt jeder Strang eine Zeile und jede Szene eine Spalte. So siehst du auf einen Blick, welcher Strang wo vorankommt und welcher zu lange verschwindet.')}</p>
    <div className="zeile"><button className="btn haupt gross" onClick={() => set({ modal: { name: 'strang' } })}><Plus size={17} />{t('Ersten Strang anlegen')}</button></div>
    <h3>{t('Oder gleich mit mehreren anfangen')}</h3><div className="musterkarten">{STRAENGE.map((x) => <button key={x.id} onClick={() => void strands(x.id)}><b>{t(x.name)}</b><span>{t(x.text)}{x.l.length ? ` ${x.l.map((y) => t(y)).join(', ')}` : ''}</span></button>)}</div></div>;
  const bands: { t: string; n: number }[] = [];
  for (const s of rows) { const name = order === 'zeit' ? (s.n.date ? dt(new Date(`${s.n.date}T12:00`).getTime(), false) : '') : s.ch; if (bands.length && bands.at(-1)!.t === name) bands.at(-1)!.n++; else bands.push({ t: name, n: 1 }); }
  const move = (k: number, d: number) => { const x = ls[k]; const y = ls[k + d]; if (!x || !y) return; ls.forEach(([i], j) => void put('plot', i, { order: j === k ? k + d : j === k + d ? k : j })); };
  const remove = (i: string) => confirm(t('Strang entfernen?'), t('Was du in dieser Zeile notiert hast, geht verloren. Die Szenen bleiben.'), t('Entfernen'), () => del('plot', [i, ...Object.keys(plot).filter((k) => k.endsWith(`:${i}`))]));
  return <div className="straenge" style={{ gridTemplateColumns: `272px repeat(${rows.length}, minmax(168px, 1fr))` }}>
    <div className="ecke" />{bands.map((b, i) => <div key={i} className="strangband" style={{ gridColumn: `span ${b.n}` }} title={b.t}><span>{b.t}</span></div>)}
    <div className="ecke unten"><span className="klein leise">{t('{0} Stränge, {1} Szenen', num(ls.length), num(rows.length))}</span></div>{rows.map((s, i) => <button key={s.n.id} className="strangszene" title={t('Szene öffnen')} onClick={() => set({ view: 'schreiben', sel: [s.n.id], focus: s.n.id })}><small>{sc.indexOf(s) + 1}</small><b>{s.n.title || t('Ohne Titel')}</b><span hidden>{i}</span></button>)}
    {ls.map(([i, l], k) => {
      const on = rows.map((s) => !!(s.n.lines as string[] | undefined)?.includes(i) || !!plot[cid(s.n.id, i)]?.text);
      const [a, z] = [on.indexOf(true), on.lastIndexOf(true)];
      const c = on.filter(Boolean).length;
      let gap = 0; let run_ = 0; on.slice(a, z + 1).forEach((x) => { run_ = x ? 0 : run_ + 1; gap = Math.max(gap, run_); });
      const tail = c ? rows.length - 1 - z : 0;
      const long = Math.max(4, Math.round(rows.length / 4));
      const fig = l.figur ? get().codex[l.figur]?.name : '';
      return <div key={i} data-strang={i} style={{ display: 'contents' }}>
        <div className="strangkopf" style={{ '--f': l.color } as any}><button className="strangname" title={t('Strang bearbeiten')} onClick={() => set({ modal: { name: 'strang', data: { id: i } } })}><b>{l.name}</b>{(l.art || fig) && <small>{[l.art && t(ARTEN.find((x) => x.id === l.art)?.name ?? ''), fig].filter(Boolean).join(', ')}</small>}{l.frage && <span>{l.frage}</span>}</button>
          <IB title={t('Mehr zu diesem Strang')} aria-haspopup="menu" onClick={(e: any) => menuAt(e.currentTarget, [{ label: t('Bearbeiten …'), icon: <Pencil size={15} />, run: () => set({ modal: { name: 'strang', data: { id: i } } }) }, { label: t('Nach oben'), icon: <ArrowUp size={15} />, off: !k, run: () => move(k, -1) }, { label: t('Nach unten'), icon: <ArrowDown size={15} />, off: k === ls.length - 1, run: () => move(k, 1) }, null, { label: t('Strang entfernen'), icon: <Trash2 size={15} />, run: () => remove(i) }])}><Ellipsis size={17} /></IB>
          <span className="strangstand">{c === 0 ? t('Noch in keiner Szene') : c === 1 ? t('In 1 Szene') : t('In {0} Szenen', num(c))}{gap >= long ? <em><TriangleAlert size={13} />{t('{0} Szenen Pause', num(gap))}</em> : tail >= long ? <em><TriangleAlert size={13} />{t('endet {0} Szenen vor Schluss', num(tail))}</em> : null}</span></div>
        {rows.map((s, j) => <Feld key={s.n.id} sc={{ id: s.n.id, title: s.n.title }} id={i} l={l} text={plot[cid(s.n.id, i)]?.text} on={on[j]} thru={c > 1 && j >= a && j <= z ? (j === a ? 'rechts' : j === z ? 'links' : 'ganz') : ''} />)}
      </div>;
    })}
    <button className="strangneu" onClick={() => set({ modal: { name: 'strang' } })}><Plus size={17} />{t('Neuer Strang')}</button>
  </div>;
}
