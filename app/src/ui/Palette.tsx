import { BookText, Zap as Cmd, CornerDownLeft, FileText, Search, Settings2, UsersRound } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { COMMANDS, keyLabel, ownKeys, SETTINGS, viewCommands } from '../commands';
import { t } from '../i18n';
import { get, scenes, set, useStore, type View, placeOf } from '../store';
import { TOPICS } from './Help';
import { closeModal } from './kit';

import { viewIcon } from '../views';
type Row = { id: string; l: string; s?: string; also?: string; keys?: string; icon: any; group: string; run: () => void; w: number };
const plain = (s: string) => s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/ß/g, 'ss');
/** Bewertung: Anfang des Namens vor Wortanfang vor irgendwo, Buchstaben in Reihenfolge zuletzt. */
export function score(q: string, l: string, also = ''): number {
  if (!q) return 1;
  const a = plain(l);
  const b = plain(also);
  let sum = 0;
  for (const w of plain(q).split(/\s+/).filter(Boolean)) {
    if (a.startsWith(w)) sum += 100 - Math.min(40, a.length - w.length);
    else if (a.split(/[\s,„“"–:-]+/).some((x) => x.startsWith(w))) sum += 55;
    else if (a.includes(w)) sum += 30;
    else if (b.split(/\s+/).some((x) => x.startsWith(w))) sum += 26;
    else {
      let i = 0;
      for (const c of a) if (c === w[i]) i++;
      if (w.length < 3 || i < w.length) return 0;
      sum += 4;
    }
  }
  return sum;
}
let recent: string[] = [];
/** Eine Suche für alles: Szenen, Codex, Befehle, Einstellungen und Hilfe. */
export function Palette() {
  const [q, setQ] = useState('');
  const [i, setI] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const back = useRef(document.activeElement as HTMLElement | null);
  const open = useStore((s) => !!s.path);
  const rows = useMemo<Row[]>(() => {
    const own = ownKeys();
    const o: Row[] = [];
    if (open) {
      for (const n of scenes(get().binder)) o.push({ id: `s:${n.id}`, l: n.title || t('Ohne Titel'), s: placeOf(n.id), also: n.synopsis, icon: FileText, group: t('Szenen'), w: 6, run: () => set({ view: 'schreiben', sel: [n.id], focus: n.id }) });
      for (const [id, e] of Object.entries(get().codex)) o.push({ id: `c:${id}`, l: e.name ?? '', s: t('Codex'), also: e.aliases, icon: UsersRound, group: t('Codex'), w: 5, run: () => { set({ view: 'codex' }); setTimeout(() => dispatchEvent(new CustomEvent('codex', { detail: id })), 60); } });
      for (const c of viewCommands()) o.push({ id: c.id, l: t(c.name), s: c.also && c.also !== c.name ? t(c.also) : undefined, icon: viewIcon(c.id.slice(8) as View) ?? Cmd, group: t('Gehe zu'), w: 8, keys: own[c.id] ?? c.keys, run: c.run });
    }
    for (const c of COMMANDS) if (open || c.start) o.push({ id: c.id, l: t(c.name), also: c.also && t(c.also), icon: Cmd, group: t('Befehle'), w: 7, keys: own[c.id] ?? c.keys, run: c.run });
    for (const [l, tab, also] of SETTINGS) if (open || !['buch', 'listen', 'ziele', 'abgleich'].includes(tab)) o.push({ id: `e:${l}`, l: t(l), also: also && t(also), s: t('Einstellungen'), icon: Settings2, group: t('Einstellungen'), w: 3, run: () => set({ modal: { name: 'einstellungen', data: { tab } } }) });
    TOPICS.forEach(([l, p], k) => o.push({ id: `h:${l}`, l: t(l), also: p.map((x) => t(x)).join(' '), s: t('Hilfe'), icon: BookText, group: t('Hilfe'), w: 1, run: () => set({ modal: { name: 'hilfe', data: { i: k } } }) }));
    return o;
  }, [open]);
  const hits = useMemo(() => {
    if (!q.trim()) {
      const r = recent.map((id) => rows.find((x) => x.id === id)).filter((x): x is Row => !!x).map((x) => ({ ...x, group: t('Zuletzt benutzt') }));
      const rest = rows.filter((x) => !recent.includes(x.id));
      return [...r, ...rest.filter((x) => x.group === t('Gehe zu')), ...rest.filter((x) => x.group === t('Befehle')).slice(0, 12)];
    }
    const m = rows.map((x) => ({ x, v: score(q, x.l, x.also) })).filter((x) => x.v > 0).sort((a, b) => b.v - a.v || b.x.w - a.x.w).slice(0, 60);
    // Gruppen in der Reihenfolge ihres besten Treffers
    const g = [...new Set(m.map((x) => x.x.group))];
    return g.flatMap((k) => m.filter((x) => x.x.group === k).slice(0, 12).map((x) => x.x));
  }, [q, rows]);
  const go = (x?: Row) => { if (!x) return; recent = [x.id, ...recent.filter((y) => y !== x.id)].slice(0, 5); closeModal(); x.run(); };
  useEffect(() => { box.current?.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' }); }, [i, hits]);
  useEffect(() => () => { setTimeout(() => { if (!get().modal && document.activeElement === document.body) back.current?.focus?.(); }); }, []);
  return (
    <div className="schleier oben" onMouseDown={(e) => e.target === e.currentTarget && closeModal()}>
      <div className="palette" role="dialog" aria-modal="true" aria-label={t('Suchen oder Befehl')}>
        <div className="eingabe"><Search size={19} aria-hidden /><input autoFocus role="combobox" aria-expanded aria-controls="treffer" aria-activedescendant={hits[i] ? `t-${i}` : undefined} value={q} placeholder={open ? t('Szene, Figur, Befehl oder Frage') : t('Befehl, Einstellung oder Frage')} aria-label={t('Suchen oder Befehl')} onChange={(e) => { setQ(e.target.value); setI(0); }} onKeyDown={(e) => {
          if (e.key === 'Escape') { e.stopPropagation(); closeModal(); }
          else if (e.key === 'ArrowDown') setI(Math.min(hits.length - 1, i + 1));
          else if (e.key === 'ArrowUp') setI(Math.max(0, i - 1));
          else if (e.key === 'PageDown') setI(Math.min(hits.length - 1, i + 8));
          else if (e.key === 'PageUp') setI(Math.max(0, i - 8));
          else if (e.key === 'Enter') go(hits[i]);
          else if (e.key !== 'Tab') return;
          e.preventDefault();
        }} /></div>
        <div className="treffer" id="treffer" role="listbox" aria-label={t('Treffer')} ref={box}>{hits.map((x, k) => { const I = x.icon; return <div key={`${x.group}${x.id}`} role="presentation">{(k === 0 || hits[k - 1].group !== x.group) && <div className="gruppe" role="presentation">{x.group}</div>}<div id={`t-${k}`} role="option" aria-selected={k === i} onMouseMove={() => k !== i && setI(k)} onClick={() => go(x)}><I size={16} aria-hidden /><span className="kurz">{x.l}</span>{x.s && <span className="leise klein kurz">{x.s}</span>}<span className="fuell" />{x.keys && <kbd>{keyLabel(x.keys)}</kbd>}{k === i && <CornerDownLeft size={14} aria-hidden />}</div></div>; })}
          {!hits.length && <p className="leise" style={{ padding: 18 }}>{t('Nichts gefunden. Im Text des Buchs suchst du mit Strg+F.')}</p>}</div>
      </div>
    </div>
  );
}
