import { useCardTheme } from '../papier';
import { useMemo, useRef, useState } from 'react';
import { num, t } from '../i18n';
import { act, create, find, get, live, manuscript, parentOf, patch, run, select, set, sumWords, toast, useStore, walk, type BNode } from '../store';
import { colorOf, labels, nodeMenu, statuses } from '../ui/Binder';
import { figures } from '../ui/Inspector';
import { Edit, menu, Sel, menuAt } from '../ui/kit';
import { mediaFile } from '../api';
import { Pic } from './Codex';

function picture(id: string) {
  const i = Object.assign(document.createElement('input'), { type: 'file', accept: 'image/*' });
  i.onchange = () => { const f = i.files?.[0]; if (f) void run(async () => { const m = await mediaFile(f); if (m) await patch(id, { image: m.sha }); }); };
  i.click();
}
/** Der Behälter, dessen Inhalt gezeigt wird: Kapitel, Teil oder Manuskript. */
export function useBox(): BNode | null {
  const binder = useStore((s) => s.binder);
  const focus = useStore((s) => s.focus);
  const sel = useStore((s) => s.sel);
  return useMemo(() => {
    let n = find(sel[0] ?? focus, binder);
    while (n && !['manuscript', 'part', 'chapter', 'folder'].includes(n.kind)) n = parentOf(n.id);
    return n ?? manuscript(binder);
  }, [binder, focus, sel]);
}
export const Crumbs = ({ n }: { n: BNode }) => {
  const l: BNode[] = [];
  let p: BNode | null = n;
  while (p) { l.unshift(p); p = parentOf(p.id); }
  return <h2 className="kurz">{l.map((x, i) => <span key={x.id}>{i > 0 && <span className="leise"> › </span>}{i < l.length - 1 ? <a href="#" onClick={(e) => { e.preventDefault(); select(x.id); }}>{x.title}</a> : x.title}</span>)}</h2>;
};
export function Cards() {
  const paper = useCardTheme();
  const box = useBox();
  const all = useStore((s) => s.prefs.kartenAlle);
  const by = useStore((s) => s.prefs.kartenNach) ?? '';
  useStore((s) => s.settings);
  const [over, setOver] = useState<string | null>(null);
  const drag = useRef<string[]>([]);
  const grab = useRef<[number, number]>([0, 0]);
  const list = useMemo(() => {
    if (!box) return [];
    if (!all) return box.children.filter(live);
    const o: BNode[] = [];
    walk(box.children, (n) => { if (n.trashed) return false; if (n.kind === 'scene') o.push(n); });
    return o;
  }, [box, all]);
  if (!box) return <div className="leer">{t('Kein Manuskript')}</div>;
  const drop = (target: BNode, after: boolean) => {
    const p = parentOf(target.id);
    if (!p || drag.current.includes(target.id)) return;
    void act('node.move', { ids: drag.current, parent: p.id, index: p.children.findIndex((x) => x.id === target.id) + (after ? 1 : 0) });
  };
  // Freie Anordnung: gemerkte Stelle, sonst ein lockeres Raster
  const spot = (n: BNode, i: number): [number, number] => (n.pin as [number, number] | undefined) ?? [(i % 4) * 270, Math.floor(i / 4) * 300];
  const adopt = () => {
    const l = list.map((n, i) => ({ n, p: spot(n, i) })).sort((a, b) => a.p[1] - b.p[1]);
    // Karten, die ungefähr auf einer Höhe liegen, bilden eine Zeile
    const rows: (typeof l)[] = [];
    for (const x of l) { const r = rows.at(-1); if (r && x.p[1] - r[0].p[1] < 130) r.push(x); else rows.push([x]); }
    const ids = rows.flatMap((r) => r.sort((a, b) => a.p[0] - b.p[0]).map((x) => x.n.id));
    void act('node.move', { ids, parent: box.id, index: 0 }).then(() => toast(t('Reihenfolge übernommen')));
  };
  const card = (n: BNode) => {
    const p = all ? parentOf(n.id) : null;
    return (
      <article key={n.id} data-theme={paper} className={`karte${over === n.id ? ' ziel' : ''}${n.compile === false ? ' aus' : ''}`} style={{ ['--farbe' as any]: colorOf(n.label) }} draggable
        onDragStart={(e) => { if ((e.target as HTMLElement).tagName === 'TEXTAREA') return e.preventDefault(); drag.current = [n.id]; const r = e.currentTarget.getBoundingClientRect(); grab.current = [e.clientX - r.left, e.clientY - r.top]; e.dataTransfer.setData('text/x-knoten', n.id); }}
        onDragOver={(e) => { e.preventDefault(); if (over !== n.id) setOver(n.id); }} onDragLeave={() => setOver(null)}
        onDrop={(e) => { if (by === 'frei') return; e.preventDefault(); setOver(null); const r = e.currentTarget.getBoundingClientRect(); drop(n, e.clientX > r.left + r.width / 2); }}
        onContextMenu={(e) => { if ((e.target as HTMLElement).tagName !== 'TEXTAREA') menu(e, [{ label: n.image ? t('Anderes Bild …') : t('Bild auf die Karte …'), run: () => picture(n.id) }, null, ...nodeMenu(n)]); }} onDoubleClick={(e) => { if ((e.target as HTMLElement).className.includes('unten')) { select(n.id); set({ view: ['chapter', 'part'].includes(n.kind) ? 'karten' : 'schreiben' }); } }}>
        {n.status && by !== 'status' && <span className="stempel" aria-hidden>{n.status}</span>}
        {n.image && <button className="karten-bild" aria-label={t('Bild der Karte')} onContextMenu={(e) => { e.preventDefault(); e.stopPropagation(); menu(e, [{ label: t('Bild entfernen'), run: () => patch(n.id, { image: null }) }]); }}><Pic sha={n.image as string} alt="" size={230} /></button>}
        <Edit className="t" value={n.title} aria-label={t('Titel')} onSave={(v) => patch(n.id, { title: v })} />
        <Edit area value={n.synopsis} aria-label={t('Zusammenfassung')} placeholder={t('Was passiert hier?')} onSave={(v) => patch(n.id, { synopsis: v })} />
        {(n.keywords?.length ?? 0) > 0 && <div className="worte">{n.keywords!.slice(0, 6).map((k) => <span key={k}>{k}</span>)}</div>}
        {n.target ? <div className="balken" title={t('{0} von {1} Wörtern', num(sumWords(n)), num(n.target))}><i style={{ width: `${Math.min(100, (sumWords(n) / n.target) * 100)}%` }} /></div> : null}
        <button className="mehr" aria-label={t('Mehr zu dieser Karte')} title={t('Mehr zu dieser Karte')} onClick={(e) => menuAt(e.currentTarget, [{ label: n.image ? t('Anderes Bild …') : t('Bild auf die Karte …'), run: () => picture(n.id) }, null, ...nodeMenu(n)])}>⋯</button>
        <div className="unten"><span className="kurz">{p ? p.title : n.children.length ? t(n.children.filter(live).length === 1 ? '1 Szene' : '{0} Szenen', n.children.filter(live).length) : by === 'status' ? '' : n.pov ? get().codex[n.pov]?.name ?? '' : ''}</span><button className="btn" style={{ minHeight: 22, padding: '0 8px', fontSize: 12 }} onClick={() => { set({ sel: [n.id], focus: n.id, view: n.children.length ? 'karten' : 'schreiben' }); }}>{num(sumWords(n))} {t('Wörter')}</button></div>
      </article>
    );
  };
  const cols: [string, BNode[], Record<string, unknown>][] | null = by === 'status' ? [...statuses().map((s) => [s, list.filter((n) => n.status === s), { status: s }] as any), [t('Ohne Status'), list.filter((n) => !n.status || !statuses().includes(n.status)), { status: null }]]
    : by === 'label' ? [...labels().map((l) => [l.name, list.filter((n) => n.label === l.name), { label: l.name }] as any), [t('Ohne Etikett'), list.filter((n) => !n.label), { label: null }]]
    : by === 'pov' ? [...figures().map(([i, e]) => [e.name, list.filter((n) => n.pov === i), { pov: i }] as any).filter((x: any) => x[1].length || get().codex[x[2].pov]?.main), [t('Ohne Perspektive'), list.filter((n) => !n.pov), { pov: null }]] : null;
  return (
    <>
      <div className="ansicht-kopf"><Crumbs n={box} /><span className="fuell" />
        <Sel v={all ? 'alle' : 'eben'} on={(v) => { void import('../store').then((m) => m.setPrefs({ kartenAlle: v === 'alle' })); }} aria-label={t('Umfang')} style={{ width: 'auto' }} o={[['eben', t('Nur diese Ebene')], ['alle', t('Alle Szenen darunter')]]} />
        <Sel v={by} on={(v) => { void import('../store').then((m) => m.setPrefs({ kartenNach: v })); }} aria-label={t('Spalten')} style={{ width: 'auto' }} o={[['', t('In Reihenfolge')], ['status', t('Spalten nach Status')], ['label', t('Spalten nach Etikett')], ['pov', t('Spalten nach Perspektive')], ['frei', t('Frei anordnen')]]} />
        {by === 'frei' && !all && list.length > 1 && <button className="btn" title={t('Zeile für Zeile, von links nach rechts')} onClick={adopt}>{t('Als Reihenfolge übernehmen')}</button>}
        <button className="btn haupt" onClick={() => create(box.kind === 'manuscript' || box.kind === 'part' ? 'chapter' : 'scene', box.id, box.kind === 'manuscript' || box.kind === 'part' ? t('Neues Kapitel') : t('Neue Szene')).then(() => set({ sel: [box.id], view: 'karten' }))}>{t('Neue Karte')}</button></div>
      <div className="ansicht">
        {!list.length && <div className="leer"><h2>{t('Noch keine Karten')}</h2><p>{t('Jede Karte ist eine Szene oder ein Kapitel. Zieh sie, um die Reihenfolge zu ändern.')}</p></div>}
        {cols ? <div style={{ display: 'grid', gridAutoFlow: 'column', gridAutoColumns: 'minmax(230px, 1fr)', gap: 18, alignItems: 'start', minWidth: 'min-content' }}>{cols.map(([k, l, p]) => (
          <section key={k} className="stapel" style={{ minHeight: 300 }} onDragOver={(e) => e.preventDefault()} onDrop={(e) => { e.preventDefault(); e.stopPropagation(); setOver(null); if (drag.current.length) void patch(drag.current, p); }}><h3>{k} <span className="leise zahl">{l.length}</span></h3>{l.map((n) => card(n))}</section>))}</div>
          : by === 'frei' ? <div className="pinnwand" onDragOver={(e) => e.preventDefault()} onDrop={(e) => {
              e.preventDefault(); e.stopPropagation(); setOver(null);
              const id = drag.current[0]; if (!id) return;
              const r = e.currentTarget.getBoundingClientRect();
              void patch(id, { pin: [Math.max(0, Math.round((e.clientX - r.left - grab.current[0]) / 10) * 10), Math.max(0, Math.round((e.clientY - r.top - grab.current[1]) / 10) * 10)] });
            }} style={{ height: Math.max(700, ...list.map((n, i) => spot(n, i)[1] + 330)), width: Math.max(900, ...list.map((n, i) => spot(n, i)[0] + 270)) }}>{list.map((n, i) => <div key={n.id} style={{ position: 'absolute', left: spot(n, i)[0], top: spot(n, i)[1], width: 240 }}>{card(n)}</div>)}</div>
          : <div className="karten">{list.map(card)}</div>}
      </div>
    </>
  );
}
export { get };
