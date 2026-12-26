import { FileDown } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { api } from '../api';
import { dt, num, t } from '../i18n';
import { flushAll, project, run, set, toast } from '../store';
import { target } from '../target';
import { useScenes } from './Plot';

type Sc = { id: string; head: string; inside: string; place: string; time: string; who: string[]; lines: number };
/** "INN. KITCHEN – NIGHT" disassemble */
const cut = (h: string) => { const m = /^\s*(INT\.?\/EXT\.?|INNEN\/AUSSEN|I\/E|INNEN|AUSSEN|AUßEN|INT|EXT)\.?\s*(.*)$/i.exec(h); const rest = (m?.[2] ?? h).split(/\s+[-–—]\s+/); const time = rest.length > 1 ? rest.pop()! : ''; const k = (m?.[1] ?? '').toUpperCase(); return { inside: /\/|I\/E/.test(k) ? t('innen und außen') : /^(INNEN|INT)/.test(k) ? t('innen') : k ? t('außen') : '', place: rest.join(', ').trim(), time: time.trim() }; };
/** Excerpts for the shooting: scenes, characters with speech content, film locations. */
export function Script() {
  const sc = useScenes();
  const [d, setD] = useState<{ scenes: Sc[]; who: { name: string; n: number; words: number; sc: Set<string> }[] } | null>(null);
  useEffect(() => { void run(async () => {
    await flushAll();
    const docs = await api<Record<string, any>>('scene.nodes', { ids: sc.map((s) => s.n.id) });
    const scenes: Sc[] = [];
    const who = new Map<string, { name: string; n: number; words: number; sc: Set<string> }>();
    for (const s of sc) {
      let cur: Sc | null = null;
      let say = '';
      const tx = (n: any): string => (n.content ?? []).map((c: any) => c.text ?? '').join('');
      for (const n of docs[s.n.id]?.content ?? []) {
        const x = tx(n).trim();
        const k = n.type === 'screenplay' ? n.attrs?.kind : 'action';
        if (k === 'scene') { cur = { id: s.n.id, head: x, ...cut(x), who: [], lines: 1 }; scenes.push(cur); continue; }
        if (!cur && x) { cur = { id: s.n.id, head: s.n.title, ...cut(s.n.title), who: [], lines: 0 }; scenes.push(cur); }
        if (!cur) continue;
        cur.lines += Math.max(1, Math.ceil(x.length / (k === 'dialogue' ? 35 : 60))) + (k === 'dialogue' || k === 'paren' ? 0 : 1);
        if (k === 'character') { say = x.replace(/\s*\(.*\)\s*$/, '').toUpperCase(); if (!say) continue; if (!cur.who.includes(say)) cur.who.push(say); const w = who.get(say) ?? { name: say, n: 0, words: 0, sc: new Set<string>() }; w.n++; w.sc.add(`${s.n.id}|${cur.head}`); who.set(say, w); }
        else if (k === 'dialogue' && say) who.get(say)!.words += x.split(/\s+/).filter(Boolean).length;
      }
    }
    setD({ scenes, who: [...who.values()].sort((a, b) => b.words - a.words) });
  }); }, [sc]);
  const places = useMemo(() => { const m = new Map<string, { place: string; inside: Set<string>; time: Set<string>; n: number; e: number }>(); for (const s of d?.scenes ?? []) { const k = s.place.toUpperCase() || '–'; const x = m.get(k) ?? { place: s.place || '–', inside: new Set(), time: new Set(), n: 0, e: 0 }; x.n++; x.e += eighths(s.lines); if (s.inside) x.inside.add(s.inside); if (s.time) x.time.add(s.time.toLowerCase()); m.set(k, x); } return [...m.values()].sort((a, b) => b.n - a.n); }, [d]);
  if (!d) return <p className="leise">{t('Zähle …')}</p>;
  if (!d.scenes.length) return <p className="leise">{t('Sobald Szenenüberschriften und Dialoge im Drehbuch stehen, erscheinen hier die Auszüge.')}</p>;
  const all = d.who.reduce((a, w) => a + w.words, 0) || 1;
  const T1 = d.scenes.map((s, i) => [String(i + 1), s.head, s.who.join(', '), pages(eighths(s.lines))]);
  const T2 = d.who.map((w) => [w.name, num(w.sc.size), num(w.n), num(w.words), `${Math.round((w.words / all) * 100)} %`]);
  const T3 = places.map((p) => [p.place, [...p.inside].join(', '), [...p.time].join(', '), num(p.n), pages(p.e)]);
  const H1 = [t('Nr.'), t('Szene'), t('Figuren'), t('Seiten')];
  const H2 = [t('Figur'), t('Szenen'), t('Einsätze'), t('Wörter'), t('Redeanteil')];
  const H3 = [t('Drehort'), t('Innen oder außen'), t('Tageszeit'), t('Szenen'), t('Seiten')];
  const out = () => run(async () => { const f = await target('pdf', ` ${t('Drehauszüge')}`); if (!f) return; await api('export.report', { path: f, doc: { title: t('Drehauszüge'), sub: `${project().title ?? ''}, ${dt(Date.now(), false)}`, foot: project().title ?? '', lang: project().lang ?? 'de', blocks: [{ h: t('Szenen') }, { table: { head: H1, rows: T1, cols: [0.4, 3, 3, 0.8] } }, { break: true }, { h: t('Figuren') }, { table: { head: H2, rows: T2 } }, { h: t('Drehorte') }, { table: { head: H3, rows: T3 } }] } }); toast(t('Gespeichert: {0}', f.split(/[\\/]/).pop()!)); });
  const Tab = ({ h, r, go }: { h: string[]; r: string[][]; go?: (i: number) => void }) => <table className="tabelle" style={{ maxWidth: 1000 }}><thead><tr>{h.map((x) => <th key={x}>{x}</th>)}</tr></thead><tbody>{r.map((x, i) => <tr key={i}>{x.map((y, k) => <td key={k} style={{ padding: '6px 9px' }}>{go && k === 1 ? <button className="titel" onClick={() => go(i)}>{y}</button> : y}</td>)}</tr>)}</tbody></table>;
  return <div className="stapel" style={{ gap: 20 }}><div className="zeile"><p className="fuell leise">{t('{0} Szenen, {1} Figuren mit Text, {2} Drehorte. Eine Seite entspricht etwa einer Minute.', num(d.scenes.length), num(d.who.length), num(places.length))}</p><button className="btn" onClick={() => void out()}><FileDown size={16} />{t('Als PDF')}</button></div>
    <h3>{t('Figuren')}</h3><Tab h={H2} r={T2} /><h3>{t('Drehorte')}</h3><Tab h={H3} r={T3} /><h3>{t('Szenen')}</h3><Tab h={H1} r={T1} go={(i) => set({ view: 'schreiben', sel: [d.scenes[i].id], focus: d.scenes[i].id })} /></div>;
}
/** Length in eight pages, 55 lines per page, at least one eighth */
const eighths = (lines: number) => Math.max(1, Math.round((lines / 55) * 8));
const pages = (e: number) => { const [a, b] = [Math.floor(e / 8), e % 8]; return `${a || !b ? a : ''}${a && b ? ' ' : ''}${b ? `${b}/8` : ''}`; };
