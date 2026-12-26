import type { EditorView } from 'prosemirror-view';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { t } from '../i18n';
import { get, scenes, set, useStore, walk } from '../store';
import { Check, Sel } from './kit';

/** Input windows on footnotes, receipts, register entries, cross references and images. */
export function Atoms() {
  const [a, setA] = useState<{ view: EditorView; pos: number } | null>(null);
  const [v, setV] = useState<any>({});
  const ref = useRef<HTMLDivElement>(null);
  const sources = useStore((s) => s.sources);
  useEffect(() => {
    const f = (e: Event) => { const d = (e as CustomEvent).detail; const n = d.view.state.doc.nodeAt(d.pos); if (n) { setA(d); setV(n.attrs); } };
    addEventListener('atom', f);
    return () => removeEventListener('atom', f);
  }, []);
  const node = a?.view.state.doc.nodeAt(a.pos);
  const type = node?.type.name;
  useLayoutEffect(() => {
    if (!a || !ref.current) return;
    const c = a.view.coordsAtPos(a.pos);
    const r = ref.current.getBoundingClientRect();
    ref.current.style.left = `${Math.max(8, Math.min(c.left - 40, innerWidth - r.width - 12))}px`;
    ref.current.style.top = `${c.bottom + r.height + 12 > innerHeight ? Math.max(8, c.top - r.height - 8) : c.bottom + 8}px`;
    ref.current.querySelector<HTMLElement>('textarea, input, select')?.focus();
  }, [a, type]);
  if (!a || !node) return null;
  const close = (save: boolean) => {
    const cur = a.view.state.doc.nodeAt(a.pos);
    if (cur?.type === node.type) {
      const empty = (type === 'footnote' && !v.text?.trim()) || (type === 'index_mark' && !v.term?.trim()) || (type === 'citation' && !v.keys) || (type === 'xref' && !v.target);
      const tr = a.view.state.tr;
      if (save && empty) tr.delete(a.pos, a.pos + cur.nodeSize);
      else if (save) tr.setNodeMarkup(a.pos, undefined, v);
      if (tr.docChanged) a.view.dispatch(tr.setMeta('roh', true));
    }
    setA(null);
    a.view.focus();
  };
  const F = (l: string, k: string, area = false) => <label className="feld"><span>{l}</span>{area ? <textarea rows={4} value={v[k] ?? ''} onChange={(e) => setV({ ...v, [k]: e.target.value })} /> : <input value={v[k] ?? ''} onChange={(e) => setV({ ...v, [k]: e.target.value || null })} />}</label>;
  const targets: [string, string][] = [];
  walk(get().binder, (n) => { if (['chapter', 'part'].includes(n.kind) && !n.trashed) targets.push([n.id, n.title]); });
  const src = Object.values(sources).filter((s: any) => s.key) as any[];
  const list = src.map((s) => [s.key, `${s.author ?? ''}: ${s.title ?? s.key}`] as [string, string]);
  const keys = String(v.keys ?? '').split(',').map((k) => k.trim()).filter(Boolean);
  return (
    <>
      <div style={{ position: 'fixed', inset: 0, zIndex: 39 }} onMouseDown={() => close(true)} />
      <div ref={ref} className="menue stapel" style={{ width: 340, padding: 14, zIndex: 40 }} role="dialog" onKeyDown={(e) => { if (e.key === 'Escape') { e.preventDefault(); close(true); } if (e.key === 'Enter' && (e.ctrlKey || (e.target as HTMLElement).tagName === 'INPUT')) { e.preventDefault(); close(true); } }}>
        {type === 'footnote' && <>{F(v.kind ? t('Endnote') : t('Fußnote'), 'text', true)}{list.length > 0 && <Sel v="" aria-label={t('Beleg einfügen')} on={(k) => { if (k) setV({ ...v, text: `${(v.text ?? '').trimEnd()}${v.text?.trim() ? ' ' : ''}[@${k}, S. ]` }); }} o={[['', t('Beleg einfügen …')], ...list]} />}<Check l={t('Als Endnote am Buchende')} v={!!v.kind} on={(x) => setV({ ...v, kind: x ? 'end' : null })} /></>}
        {type === 'index_mark' && <>{F(t('Stichwort'), 'term')}{F(t('Unterstichwort'), 'sub')}{F(t('siehe'), 'see')}<label className="feld"><span>{t('Register')}</span><Sel v={v.register ?? 'sach'} on={(x) => setV({ ...v, register: x })} o={[['sach', t('Sachregister')], ['personen', t('Personenregister')]]} /></label><Check l={t('Hauptfundstelle (fett)')} v={!!v.main} on={(x) => setV({ ...v, main: x || null })} /></>}
        {type === 'citation' && (src.length ? <><label className="feld"><span>{t('Quelle')}</span>{[...keys, ''].map((k, i) => <Sel key={i} v={k} aria-label={t('Quelle')} on={(x) => setV({ ...v, keys: (x ? [...keys.slice(0, i), x, ...keys.slice(i + 1)] : keys.filter((_, j) => j !== i)).join(',') })} o={[['', i ? t('Weitere Quelle …') : '–'], ...list]} />)}</label>{F(t('Davor, z. B. vgl.'), 'prefix')}{F(t('Fundstelle, z. B. S. 12'), 'locator')}</> : <p>{t('Es gibt noch keine Quellen.')} <button className="btn" onClick={() => { close(true); set({ view: 'recherche', modal: null }); }}>{t('Quellen anlegen')}</button></p>)}
        {type === 'xref' && <><label className="feld"><span>{t('Ziel')}</span><Sel v={v.target ?? ''} on={(x) => setV({ ...v, target: x, text: v.text || targets.find((y) => y[0] === x)?.[1] })} o={[['', '–'], ...targets, ...scenes(get().binder).map((n) => [n.id, '› ' + n.title] as [string, string])]} /></label>{F(t('Angezeigter Text'), 'text')}</>}
        {type === 'image' && <>{F(t('Bildbeschreibung für Blinde (nötig fürs E-Book)'), 'alt', true)}<Check l={t('Nur Schmuck, keine Beschreibung nötig')} v={!!v.decorative} on={(x) => setV({ ...v, decorative: x || null })} /><label className="feld"><span>{t('Platz im Buch')}</span><Sel v={v.spread ? 'doppel' : v.full ? 'seite' : ''} on={(x) => setV({ ...v, full: x === 'seite' || null, spread: x === 'doppel' || null })} o={[['', t('Im Text')], ['seite', t('Ganze Seite')], ['doppel', t('Doppelseite')]]} /></label>
          {!v.full && !v.spread && <>{F(t('Bildunterschrift'), 'caption')}<label className="feld"><span>{t('Breite')}: {v.width ?? 100} %</span><input type="range" min={10} max={100} step={5} value={v.width ?? 100} onChange={(e) => setV({ ...v, width: +e.target.value })} /></label></>}
          {(v.full || v.spread) && <>{F(t('Text auf dem Bild'), 'overlay', true)}<div className="zeile"><Sel v={v.pos ?? 'unten'} aria-label={t('Wo der Text steht')} on={(x) => setV({ ...v, pos: x })} o={[['oben', t('Oben')], ['mitte', t('Mitte')], ['unten', t('Unten')]]} /><Sel v={v.ink ?? 'dunkel'} aria-label={t('Schriftfarbe')} on={(x) => setV({ ...v, ink: x })} o={[['dunkel', t('Dunkle Schrift')], ['hell', t('Helle Schrift')]]} /></div></>}</>}
        <div className="zeile"><button className="btn weg" onClick={() => { a.view.dispatch(a.view.state.tr.delete(a.pos, a.pos + node.nodeSize)); setA(null); a.view.focus(); }}>{t('Entfernen')}</button><span className="fuell" /><button className="btn haupt" onClick={() => close(true)}>{t('Fertig')}</button></div>
      </div>
    </>
  );
}
