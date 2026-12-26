import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { get } from '../store';
import { getLang, t } from '../i18n';
import { te } from '../messages';

/** Explanation when crossing. The text belongs to the label, therefore buttons and fields do not need to be specified. */
let book: Record<string, string> = {};
let index = new Map<string, string>();
let loaded = '';
/** Marking without abbreviation, omission and attached value: "Size: 18 px */
const bare = (s: string) => s.replace(/\s+/g, ' ').replace(/\s*\((?:Strg|Alt|Esc|F\d|Umschalt|Ctrl|Shift)[^)]*\)$/, '').replace(/:\s.*$/, '').replace(/\s*[…:]$/, '').replace(/\{?\d+\}?/g, '#').trim();
async function load() {
  const l = getLang();
  if (loaded === l) return;
  const { WAS } = await import('../hints');
  book = Object.fromEntries(Object.entries(WAS).map(([k, v]) => [k, v[l === 'en' ? 1 : 0]]));
  index = new Map(Object.keys(WAS).map((k) => {
    // "place/before only if it is really a place: "Big/small" is an inscription
    const i = /^[a-z]+\//.exec(k)?.[0].length ?? 0;
    return [k.slice(0, i) + bare(t(k.slice(i))).toLowerCase(), k];
  }));
  // In comparison, key figures bring their explanation with
  for (const m of (await import('../practice')).METRICS) { const k = `vergleich/${m.n}`; if (!book[k]) { book[k] = t(m.was); index.set(`vergleich/${bare(t(m.n)).toLowerCase()}`, k); } }
  loaded = l;
}
const PART: [string, string][] = [['.schublade', 'papier'], ['.menue', 'menue'], ['.inspektor', 'seite'], ['.kopf', 'kopf'], ['.fuss', 'fuss'], ['.seite', 'binder'], ['.start', 'start']];
function places(el: Element): string[] {
  if (el.closest('.werkzeuge')) return ['kopf', 'ausgabe'];
  if (el.closest('.fenster')) { const m = get().modal?.name ?? 'fenster'; return m === 'einstellungen' ? [m, 'kopf'] : [m]; }
  const p = PART.find(([q]) => el.closest(q))?.[1];
  return p ? [p] : [get().view];
}
/** In menus the abbreviation is next to it, it does not belong to the name. */
const words = (e: Element | null | undefined) => ((e?.querySelector(':scope > .fuell') ?? e)?.textContent ?? '').trim();
export type Spot = { el: HTMLElement; name: string; text?: string; shown: boolean };
/** What's under the pointer, what's it called, and is there an explanation? */
export function spot(x: Element | null): Spot | null {
  // A painted error in the text explains itself
  const bad = x?.closest<HTMLElement>('.grammatik[data-fehler]');
  if (bad) {
    const [msg, rep] = JSON.parse(bad.dataset.fehler!) as [string, string[]];
    return { el: bad, name: t('Grammatik'), text: `${te(msg)} ${rep.length ? t('Rechtsklick zeigt Vorschläge.') : ''}`.trim(), shown: false };
  }
  const el = x?.closest<HTMLElement>('[data-tipp], button, a[href], label.feld, label.haken, select, input, textarea, th, summary, [title], [data-titel]');
  if (!el || el.closest('.ProseMirror, .excalidraw, [data-ohne-hinweis]')) return null;
  const f = el.matches('label') ? el : el.matches('input, select, textarea') ? el.closest<HTMLElement>('label.feld, label.haken') : null;
  const at = f ?? el;
  const own = at.dataset.tipp ?? at.getAttribute('title') ?? at.dataset.titel ?? at.getAttribute('aria-label');
  const seen = f ? words(f.querySelector(':scope > span')) : el.matches('input, select, textarea') ? '' : words(el);
  const name = (f ? seen : own || seen) || '';
  if (!name) return null;
  let text: string | undefined;
  for (const n of [name, seen]) {
    const k = bare(n).toLowerCase();
    if (!k) continue;
    const hit = places(at).map((p) => index.get(`${p}/${k}`)).find(Boolean) ?? index.get(k);
    if (hit) { text = book[hit]; break; }
  }
  return { el: at, name, text, shown: !!seen && bare(seen) === bare(name) };
}
if (new URLSearchParams(location.search).has('test')) (window as any).__spot = async (x: Element) => { await load(); const s = spot(x); return s && { name: s.name, text: s.text, ort: places(x) }; };

const KEY = /\s*\(((?:Strg|Alt|Esc|F\d|Umschalt|Ctrl|Shift)[^)]*)\)$/;
export function HintHost() {
  const [s, setS] = useState<Spot | null>(null);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let now: Spot | null = null;
    let tm = 0;
    let warm = 0;
    let clicks = 0;
    let rest = { x: -9, y: -9 };
    const press = (e: PointerEvent) => { clicks++; rest = { x: e.clientX, y: e.clientY }; hide(true); };
    const hide = (stay?: unknown) => {
      clearTimeout(tm);
      if (!now) return;
      const { el } = now;
      const back = () => { if (el.dataset.titel !== undefined && now?.el !== el) { if (!el.hasAttribute('title')) el.setAttribute('title', el.dataset.titel); delete el.dataset.titel; } };
      // After a click the pointer is still on it, then otherwise the gray box of the browser would come
      if (stay === true) el.addEventListener('pointerleave', () => setTimeout(back, 0), { once: true });
      if (el.getAttribute('aria-describedby') === 'tipp') el.removeAttribute('aria-describedby');
      now = null;
      if (stay !== true) back();
      warm = Date.now();
      setS(null);
    };
    const show = async (x: Element | null, wait: number, at?: { x: number; y: number }) => {
      const c = clicks;
      await load();
      if (c !== clicks) return;
      const n = spot(x);
      if (n && now?.el === n.el) return clearTimeout(tm);
      // The field does not catch clicks. If the pointer is on it, it still stops as long as there is nothing else underneath it.
      const b = document.getElementById('tipp')?.getBoundingClientRect();
      const on = !!b && !!at && at.x >= b.left - 8 && at.x <= b.right + 8 && at.y >= b.top - 8 && at.y <= b.bottom + 8;
      if (on && !n) return clearTimeout(tm);
      clearTimeout(tm);
      if (!n) { tm = window.setTimeout(hide, 120); return; }
      const off = get().prefs.erklaeren === false;
      if (off && !n.el.matches('.grammatik')) n.text = undefined;
      // If the name is already there and there is nothing to explain, it remains silent
      if (!n.text && n.shown) { tm = window.setTimeout(hide, 120); return; }
      tm = window.setTimeout(() => {
        hide();
        const veil = document.querySelector('.schleier');
        if (!n.el.isConnected || document.querySelector('.zieht') || (veil && !veil.contains(n.el))) return;
        const old = n.el.getAttribute('title');
        if (old !== null) { n.el.dataset.titel = old; n.el.removeAttribute('title'); }
        // Don't touch anything in the text itself, the editor would rewrite the position
        if (n.text && !n.el.matches('.grammatik') && !n.el.hasAttribute('aria-describedby')) n.el.setAttribute('aria-describedby', 'tipp');
        now = n;
        setS(n);
      }, on ? 350 : Date.now() - warm < 400 || now ? 90 : wait);
    };
    // If after a click only the content under the dormant pointer changes, nobody wants to have explained anything
    const over = (e: PointerEvent) => { if (e.pointerType !== 'touch' && Math.hypot(e.clientX - rest.x, e.clientY - rest.y) > 3) void show(e.target as Element, 450, e); };
    const focus = (e: FocusEvent) => { const x = e.target as Element; if (Date.now() - tab < 900 && x.matches?.(':focus-visible') && !x.matches('input, textarea, [contenteditable]')) void show(x, 700); };
    let tab = 0; // Only those who walk with the keyboard get the explanation to the field. If the program sets the focus, it remains silent.
    const key = (e: KeyboardEvent) => { if (/^(Tab|Arrow)/.test(e.key)) tab = Date.now(); if (e.key === 'Escape' || e.key.length === 1) hide(); };
    document.addEventListener('pointerover', over);
    document.addEventListener('focusin', focus);
    document.addEventListener('focusout', hide);
    document.addEventListener('keydown', key, true);
    document.addEventListener('pointerdown', press, true);
    document.addEventListener('scroll', hide, true);
    document.documentElement.addEventListener('pointerleave', hide);
    addEventListener('blur', hide);
    // If the target disappears, the explanation disappears
    const iv = setInterval(() => { if (now && (!now.el.isConnected || (document.querySelector('.schleier') && !now.el.closest('.schleier')))) hide(); }, 300);
    return () => {
      clearInterval(iv);
      hide();
      document.removeEventListener('pointerover', over);
      document.removeEventListener('focusin', focus);
      document.removeEventListener('focusout', hide);
      document.removeEventListener('keydown', key, true);
      document.removeEventListener('pointerdown', press, true);
      document.removeEventListener('scroll', hide, true);
      document.documentElement.removeEventListener('pointerleave', hide);
      removeEventListener('blur', hide);
    };
  }, []);
  useLayoutEffect(() => {
    const b = box.current;
    if (!b || !s) return;
    const r = s.el.getBoundingClientRect();
    const w = b.offsetWidth;
    const h = b.offsetHeight;
    // In the right bar and in menus next to it, otherwise underneath without covering the next field
    const side = s.el.closest('.inspektor, .schublade, .menue, .fenster nav');
    let x = r.left + Math.min(r.width / 2, 120) - Math.min(w / 2, 120);
    let y = r.bottom + 7;
    if (side) {
      const q = side.getBoundingClientRect();
      x = q.left - w - 8 > 4 ? q.left - w - 8 : q.right + 8;
      if (side.matches('.menue') && q.right + 8 + w < innerWidth) x = q.right + 8;
      y = r.top;
    } else if (y + h > innerHeight - 6) y = r.top - h - 7;
    b.style.left = `${Math.max(6, Math.min(x, innerWidth - w - 6))}px`;
    b.style.top = `${Math.max(6, Math.min(y, innerHeight - h - 6))}px`;
    b.style.visibility = 'visible';
  }, [s]);
  if (!s) return null;
  const k = KEY.exec(s.name);
  return (
    <div id="tipp" role="tooltip" ref={box} className={s.text ? 'tipp voll' : 'tipp'} style={{ visibility: 'hidden' }}>
      <b>{s.name.replace(KEY, '')}{k && <kbd>{k[1]}</kbd>}</b>
      {s.text && <span>{s.text}</span>}
    </div>
  );
}
