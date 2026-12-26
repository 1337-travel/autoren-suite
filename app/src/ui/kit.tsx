import { ArrowLeft, X } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { get, set, useStore } from '../store';
import { getLang, t } from '../i18n';
import { te } from '../meldungen';

export function IB({ title, on, children, ...p }: { title: string; on?: boolean; children: ReactNode } & React.ButtonHTMLAttributes<HTMLButtonElement>) {
  return <button type="button" className={`ib${on ? ' an' : ''}`} title={title} aria-label={title} aria-pressed={on} onMouseDown={(e) => e.preventDefault()} {...p}>{children}</button>;
}
export type Item = null | { label: string; icon?: ReactNode; keys?: string; run: () => void; off?: boolean; on?: boolean };
let openMenu: ((m: { x: number; y: number; items: Item[] } | null) => void) | null = null;
export const menu = (e: { clientX: number; clientY: number; preventDefault?: () => void }, items: Item[]) => {
  e.preventDefault?.();
  openMenu?.({ x: e.clientX, y: e.clientY, items });
};
export const menuAt = (el: Element, items: Item[]) => {
  const r = el.getBoundingClientRect();
  openMenu?.({ x: r.left, y: r.bottom + 3, items });
};
export function MenuHost() {
  const [m, setM] = useState<{ x: number; y: number; items: Item[] } | null>(null);
  const ref = useRef<HTMLDivElement>(null);
  const back = useRef<Element | null>(null);
  openMenu = (v) => { back.current = document.activeElement; setM(v); };
  useLayoutEffect(() => {
    const el = ref.current;
    if (!m || !el) return;
    const r = el.getBoundingClientRect();
    el.style.left = `${Math.max(6, Math.min(m.x, innerWidth - r.width - 8))}px`;
    el.style.top = `${Math.max(6, Math.min(m.y, innerHeight - r.height - 8))}px`;
    el.querySelector<HTMLElement>('button:not(:disabled)')?.focus({ preventScroll: true });
    const off = (e: Event) => { if (!el.contains(e.target as Node)) setM(null); };
    // Esc schließt auch dann, wenn der Fokus woanders liegt
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape' && !el.contains(e.target as Node)) { e.stopPropagation(); setM(null); } };
    const t0 = setTimeout(() => addEventListener('mousedown', off));
    document.addEventListener('keydown', esc, true);
    return () => { clearTimeout(t0); removeEventListener('mousedown', off); document.removeEventListener('keydown', esc, true); };
  }, [m]);
  if (!m) return null;
  const key = (e: React.KeyboardEvent) => {
    const b = [...ref.current!.querySelectorAll<HTMLElement>('button:not(:disabled)')];
    const i = b.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'Escape') { setM(null); (back.current as HTMLElement)?.focus?.(); }
    else if (e.key === 'ArrowDown') b[(i + 1) % b.length]?.focus();
    else if (e.key === 'ArrowUp') b[(i - 1 + b.length) % b.length]?.focus();
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <div className="menue" role="menu" ref={ref} onKeyDown={key} style={{ left: m.x, top: m.y }}>
      {m.items.map((i, k) => i === null ? <hr key={k} /> : (
        <button key={k} role="menuitem" disabled={i.off} className={i.on ? 'an' : ''} onClick={() => { setM(null); i.run(); }}>
          {i.icon}<span className="fuell">{i.label}</span>{i.keys && <span>{i.keys}</span>}
        </button>
      ))}
    </div>
  );
}
export const closeModal = () => set({ modal: null });
export function Modal({ title, children, foot, wide, onClose = closeModal }: { title: string; children: ReactNode; foot?: ReactNode; wide?: boolean; onClose?: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const old = document.activeElement as HTMLElement | null;
    const first = ref.current?.querySelector<HTMLElement>('[autofocus], .inhalt input, .inhalt textarea, .inhalt select, .inhalt button') ?? ref.current;
    first?.focus();
    // Verschwindet der fokussierte Knopf, landet der Fokus auf der Seite. Esc muss trotzdem schließen.
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape' && document.activeElement === document.body) { e.stopPropagation(); close.current(); } };
    document.addEventListener('keydown', esc);
    return () => { document.removeEventListener('keydown', esc); old?.focus?.(); };
  }, []);
  const key = (e: React.KeyboardEvent) => {
    // Schließt die Eingabetaste das Fenster, soll sie nicht noch den Knopf auslösen, der den Fokus zurückbekommt
    if (e.key === 'Enter' && (e.target as HTMLElement).matches('input') && !(e.target as HTMLElement).closest('form')) e.preventDefault();
    if (e.key === 'Escape') { e.stopPropagation(); onClose(); }
    if (e.key !== 'Tab') return;
    const f = [...ref.current!.querySelectorAll<HTMLElement>('button, input, select, textarea, a[href], [tabindex="0"]')].filter((x) => !(x as any).disabled && x.offsetParent);
    const i = f.indexOf(document.activeElement as HTMLElement);
    if (e.shiftKey ? i <= 0 : i === f.length - 1) { e.preventDefault(); f[e.shiftKey ? f.length - 1 : 0]?.focus(); }
  };
  return (
    <div className="schleier" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className={`fenster${wide ? ' breit' : ''}`} role="dialog" aria-modal="true" aria-label={title} ref={ref} tabIndex={-1} onKeyDown={key}>
        <header role="presentation"><h2 className="fuell">{title}</h2><IB title={t('Schließen')} onClick={onClose}><X size={18} /></IB></header>
        <div className="inhalt">{children}</div>
        {foot && <footer>{foot}</footer>}
      </div>
    </div>
  );
}
/** Ein einzelner Name wird abgefragt. */
export function Ask({ data }: { data: any }) {
  const [v, setV] = useState<string>(data.value ?? '');
  const go = () => { if (v.trim()) { closeModal(); data.run(v.trim()); } };
  return <Modal title={data.title} foot={<><button className="btn" onClick={closeModal}>{t('Abbrechen')}</button><button className="btn haupt" disabled={!v.trim()} onClick={go}>{data.ok}</button></>}><label className="feld"><span>{data.label}</span><input value={v} onChange={(e) => setV(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && go()} /></label></Modal>;
}
/** Rückfrage vor Endgültigem. */
export const confirm = (title: string, text: string, label: string, run: () => void) => set({ modal: { name: 'frage', data: { title, text, label, run } } });
export function Confirm({ data }: { data: any }) {
  return <Modal title={data.title} foot={<><button className="btn" onClick={closeModal}>{t('Abbrechen')}</button><button className="btn haupt" onClick={() => { closeModal(); data.run(); }}>{data.label}</button></>}><p>{data.text}</p></Modal>;
}
/** Inhalt einer Seite in lesbarer Breite. Der Rollbalken bleibt dabei am Rand. */
export const breit = (px: number) => ({ '--breit': `${px}px` }) as CSSProperties;
export function F({ l, children, hint, schmal }: { l: string; children: ReactNode; hint?: string; schmal?: boolean }) {
  return <label className={schmal ? 'feld schmal' : 'feld'}><span>{l}</span>{children}{hint && <span className="klein">{hint}</span>}</label>;
}
/** Textfeld, das beim Verlassen oder nach kurzer Pause speichert. */
export function Edit({ value, onSave, area, rows, ...p }: { value: string | undefined | null; onSave: (v: string) => void; area?: boolean; rows?: number; placeholder?: string; className?: string; style?: CSSProperties; type?: string; 'aria-label'?: string; list?: string; readOnly?: boolean }) {
  const [v, setV] = useState(value ?? '');
  const cur = useRef(v);
  const dirty = useRef(false);
  const tm = useRef<number | undefined>(undefined);
  const save = useRef(onSave);
  save.current = onSave;
  const flush = () => {
    clearTimeout(tm.current);
    if (dirty.current) { dirty.current = false; save.current(cur.current); }
  };
  useEffect(() => { if (!dirty.current) { setV(value ?? ''); cur.current = value ?? ''; } }, [value]);
  useEffect(() => flush, []);
  const ch = (x: string) => {
    setV(x);
    cur.current = x;
    dirty.current = true;
    clearTimeout(tm.current);
    tm.current = window.setTimeout(flush, 900);
  };
  const ro = p.readOnly || get().readOnly;
  return area
    ? <textarea {...p} readOnly={ro} rows={rows ?? 4} value={v} onChange={(e) => ch(e.target.value)} onBlur={flush} />
    : <input {...p} readOnly={ro} value={v} onChange={(e) => ch(e.target.value)} onBlur={flush} onKeyDown={(e) => { if (e.key === 'Enter') { flush(); (e.target as HTMLElement).blur(); } }} />;
}
export function Check({ l, v, on, off }: { l: string; v: boolean; on: (v: boolean) => void; off?: boolean }) {
  return <label className="haken"><input type="checkbox" checked={v} disabled={off} onChange={(e) => on(e.target.checked)} /><span>{l}</span></label>;
}
export function Sel({ v, on, o, ...p }: { v: string; on: (v: string) => void; o: [string, string][] } & Omit<React.SelectHTMLAttributes<HTMLSelectElement>, 'value' | 'onChange'>) {
  return <select value={v} onChange={(e) => on(e.target.value)} {...p}>{o.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select>;
}
/** `leer`: Null heißt hier „nichts eingetragen“, dann bleibt das Feld leer und zeigt diesen Hinweis. */
export function Num({ v, on, min, max, step, l, leer }: { v: number; on: (v: number) => void; min?: number; max?: number; step?: number; l?: string; leer?: string }) {
  const show = (x: number) => (leer !== undefined && !x ? '' : String(x));
  const [s, setS] = useState(show(v));
  useEffect(() => setS(show(v)), [v]); // eslint-disable-line
  return <input type="number" aria-label={l} value={s} placeholder={leer || undefined} min={min} max={max} step={step ?? 'any'} onChange={(e) => setS(e.target.value)} onBlur={() => { const n = s.trim() === '' && leer !== undefined ? 0 : parseFloat(s.replace(',', '.')); if (Number.isFinite(n)) on(Math.min(max ?? Infinity, Math.max(min ?? -Infinity, n))); else setS(show(v)); }} onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLElement).blur()} />;
}
export function Toasts() {
  const l = useStore((s) => s.toasts);
  return <div className="meldungen" role="status" aria-live="polite">{l.map((x) => <div key={x.id} className={`meldung ${x.kind}`}><span className="fuell">{x.text}</span>{x.action && <button onClick={() => { x.action!.run(); set({ toasts: get().toasts.filter((y) => y.id !== x.id) }); }}>{x.action.label}</button>}</div>)}</div>;
}
export function Checks({ v }: { v: [string, string][] }) {
  const I: Record<string, string> = { fehler: '✕', warnung: '!', ok: '✓' };
  return <div className="pruef klein">{v.map(([k, x], i) => <div key={i}><b className={k} aria-label={k}>{I[k]}</b><span>{te(x)}</span></div>)}</div>;
}

/** Kürzel und Farbe für Mitarbeitende: gleicher Name, gleiche Farbe auf allen Geräten. */
export const initials = (n: string) => (n || '?').split(/\s+/).filter(Boolean).slice(0, 2).map((x) => [...x][0].toUpperCase()).join('');
export const tone = (n: string) => `var(--p${([...(n || '?')].reduce((a, c) => (a * 31 + c.codePointAt(0)!) >>> 0, 7) % 5) + 1})`;
/** Wochentage zum Anklicken, Montag zuerst. */
export function Weekdays({ v, on }: { v: number[]; on: (v: number[]) => void }) {
  const n = Array.from({ length: 7 }, (_, i) => new Date(2024, 0, 1 + i, 12));
  return <div className="tage">{n.map((d, i) => <button key={i} type="button" aria-pressed={v.includes(i)} title={d.toLocaleDateString(getLang(), { weekday: 'long' })} onClick={() => on(v.includes(i) ? v.filter((x) => x !== i) : [...v, i])}>{d.toLocaleDateString(getLang(), { weekday: 'short' }).slice(0, 2)}</button>)}</div>;
}

/** Überschrift einer Seite mit einem Satz, wozu sie da ist. */
export const Head = ({ h, p }: { h: string; p: string }) => <div className="seitenkopf"><h2>{h}</h2><p className="leise">{p}</p></div>;

/** Überschrift mit Weg zurück zur Übersicht: „← Recherche › Ein Ort“ */
export function Pfad({ root, back, name, children }: { root: string; back: () => void; name?: string; children?: ReactNode }) {
  return <div className="pfad"><button className="btn" onClick={back} title={t('Zurück zur Übersicht')}><ArrowLeft size={16} />{root}</button>{name && <h2 className="kurz">{name}</h2>}{children}</div>;
}
