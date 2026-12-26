import { StoryDate } from '../ui/StoryDate';
import { Fragment, useMemo } from 'react';
import { num, t } from '../i18n';
import { patch, set, setPrefs, sumWords, useStore, walk, type BNode } from '../store';
import { icon, labels, nodeMenu, statuses } from '../ui/Binder';
import { FieldCell, useFields } from '../ui/Fields';
import { figures, places } from '../ui/Inspector';
import { Edit, menu, menuAt, Num, Sel } from '../ui/kit';
import { Crumbs, useBox } from './Cards';

const COLS: [string, string][] = [['synopsis', 'Zusammenfassung'], ['status', 'Status'], ['label', 'Etikett'], ['pov', 'Perspektive'], ['place', 'Ort'], ['date', 'Datum'], ['words', 'Wörter'], ['target', 'Wortziel'], ['compile', 'Ausgeben']];
export function Outline() {
  const box = useBox();
  // Etiketten nur zeigen, wenn schon eines vergeben ist
  const used = useMemo(() => { let u = false; if (box) walk(box.children, (n) => { if (n.label) u = true; }); return u; }, [box]);
  const cols: string[] = useStore((s) => s.prefs.spalten) ?? ['synopsis', 'status', ...(used ? ['label'] : []), 'pov', 'words', 'target'];
  useStore((s) => s.codex);
  useStore((s) => s.settings);
  const rows = useMemo(() => { const o: [BNode, number][] = []; if (box) walk(box.children, (n, d) => { if (n.trashed) return false; o.push([n, d]); }); return o; }, [box]);
  if (!box) return null;
  const own = useFields();
  const has = (k: string) => cols.includes(k);
  const hidden = (id: string) => cols.includes(`-${id}`);
  const mine = own.filter((f) => !hidden(f.id));
  const cell = (k: string, n: BNode) => {
    switch (k) {
      case 'synopsis': return <Edit area rows={n.synopsis && n.synopsis.length > 90 ? 2 : 1} value={n.synopsis} aria-label={t('Zusammenfassung')} onSave={(v) => patch(n.id, { synopsis: v })} />;
      case 'status': return <Sel v={n.status ?? ''} aria-label={t('Status')} on={(v) => patch(n.id, { status: v || null })} o={[['', ''], ...statuses().map((x) => [x, x] as [string, string])]} />;
      case 'label': return <Sel v={n.label ?? ''} aria-label={t('Etikett')} on={(v) => patch(n.id, { label: v || null })} o={[['', ''], ...labels().map((x) => [x.name, x.name] as [string, string])]} />;
      case 'pov': return <Sel v={n.pov ?? ''} aria-label={t('Perspektive')} on={(v) => patch(n.id, { pov: v || null })} o={[['', ''], ...figures().map(([i, e]) => [i, e.name] as [string, string])]} />;
      case 'place': return <Sel v={n.place ?? ''} aria-label={t('Ort')} on={(v) => patch(n.id, { place: v || null })} o={[['', ''], ...places().map(([i, e]) => [i, e.name] as [string, string])]} />;
      case 'date': return <StoryDate value={n.date} label={t('Datum')} onSave={(v) => patch(n.id, { date: v || null })} />;
      case 'words': return num(sumWords(n));
      case 'target': return <Num v={n.target ?? 0} leer="" l={t('Wortziel')} min={0} on={(v) => patch(n.id, { target: v || null })} />;
      default: return <input type="checkbox" aria-label={t('Ausgeben')} checked={n.compile !== false} onChange={(e) => patch(n.id, { compile: e.target.checked ? null : false })} />;
    }
  };
  return (
    <>
      <div className="ansicht-kopf"><Crumbs n={box} /><span className="fuell" /><span className="zahl leise">{num(sumWords(box))} {t('Wörter')}</span><button className="btn" onClick={(e) => menuAt(e.currentTarget, [...COLS.map(([k, l]) => ({ label: t(l), on: has(k), run: () => setPrefs({ spalten: has(k) ? cols.filter((x) => x !== k) : [...cols, k] }) })), ...(own.length ? [null, ...own.map((f) => ({ label: f.name, on: !hidden(f.id), run: () => setPrefs({ spalten: hidden(f.id) ? cols.filter((x) => x !== `-${f.id}`) : [...cols, `-${f.id}`] }) }))] : []), null, { label: t('Eigene Felder …'), run: () => set({ modal: { name: 'felder' } }) }])}>{t('Spalten')}</button></div>
      <div className="ansicht" style={{ paddingTop: 2 }}>
        <table className="tabelle"><thead><tr><th style={{ minWidth: 230 }}>{t('Titel')}</th>{COLS.filter(([k]) => has(k)).map(([k, l]) => <th key={k} style={{ width: k === 'synopsis' ? '40%' : undefined, minWidth: k === 'synopsis' ? 200 : k === 'status' ? 148 : k === 'label' ? 152 : ['pov', 'place'].includes(k) ? 118 : 68, textAlign: k === 'words' ? 'right' : undefined }}>{t(l)}</th>)}{mine.map((f) => <th key={f.id} style={{ minWidth: 110 }}>{f.name}</th>)}</tr></thead>
          <tbody>{rows.map(([n, d]) => <Fragment key={n.id}><tr onContextMenu={(e) => { if (!/INPUT|TEXTAREA|SELECT/.test((e.target as HTMLElement).tagName)) menu(e, nodeMenu(n)); }}>
            <td><div className="zeile" style={{ paddingLeft: 6 + d * 18, gap: 4 }}><button className="ib" title={t('Öffnen')} onClick={() => set({ sel: [n.id], focus: n.id, view: 'schreiben' })}>{icon(n)}</button><Edit area rows={1} className="einzeilig" value={n.title} aria-label={t('Titel')} style={{ fontWeight: d === 0 || n.children.length ? 600 : 400 }} onSave={(v) => patch(n.id, { title: v.replace(/\s*\n\s*/g, ' ') })} /></div></td>
            {COLS.filter(([k]) => has(k)).map(([k]) => <td key={k} className={k === 'words' ? 'zahl' : ''}>{cell(k, n)}</td>)}{mine.map((f) => <td key={f.id}><FieldCell f={f} n={n} /></td>)}</tr></Fragment>)}</tbody></table>
        {!rows.length && <div className="leer" style={{ minHeight: 200 }}>{t('Hier gibt es noch nichts.')}</div>}
      </div>
    </>
  );
}
