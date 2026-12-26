import { useMemo } from 'react';
import { get, set, setPrefs, useStore } from './store';

/** Combine the fourfold contrast textures in public/paper with the selected paper, desk, ink and lighting colors. */
export type Paper = { id: string; name: string; tag: string; nacht: string; bild?: string; riss?: boolean; linien?: boolean; dunkel?: boolean };
export const PAPERS: Paper[] = [
  { id: 'glatt', name: 'Glatt', tag: '', nacht: '' },
  { id: 'werk', name: 'Werkdruck', tag: '#faf5e9', nacht: '#23252c', bild: 'werk' },
  { id: 'buetten', name: 'Bütten', tag: '#f7f2e8', nacht: '#24262d', bild: 'buetten', riss: true },
  { id: 'leinen', name: 'Leinen', tag: '#f4f0e6', nacht: '#22252b', bild: 'leinen' },
  { id: 'gerippt', name: 'Gerippt', tag: '#f6f1e3', nacht: '#25262a', bild: 'gerippt' },
  { id: 'alt', name: 'Vergilbt', tag: '#eedfbd', nacht: '#2e281e', bild: 'alt' },
  { id: 'recycling', name: 'Recycling', tag: '#e8e3d9', nacht: '#292a2b', bild: 'recycling' },
  { id: 'notizbuch', name: 'Notizbuch', tag: '#fbf8ef', nacht: '#22252c', bild: 'werk', linien: true },
  { id: 'schwarz', name: 'Schwarz', tag: '#1d1f24', nacht: '#17181c', bild: 'buetten', riss: true, dunkel: true },
];
export const INKS: [id: string, name: string, tag: string][] = [['schwarz', 'Schwarz', '#1c1a18'], ['blau', 'Blauschwarz', '#1d2c52'], ['sepia', 'Sepia', '#4a2c14'], ['gruen', 'Dunkelgrün', '#1f4031']];
export const DESKS: { id: string; name: string; bild?: string; tag: string; nacht: string; size: number; dunkel?: boolean }[] = [
  { id: 'glas', name: 'Glas', tag: '', nacht: '', size: 0 },
  { id: 'filz-hell', name: 'Heller Filz', bild: 'filz', tag: '#d6d3ca', nacht: '#33332f', size: 420 },
  { id: 'filz-dunkel', name: 'Dunkler Filz', bild: 'filz', tag: '#2e3a36', nacht: '#1f2825', size: 420, dunkel: true },
  { id: 'holz', name: 'Holz', bild: 'holz', tag: '#5d3a20', nacht: '#3f2816', size: 1100, dunkel: true },
];
/** Writing fonts grouped by style. */
export const WRITE_FONTS: [string, [string, string][]][] = [
  ['Zum Lesen', [['Literata', 'Buchschrift, ruhig'], ['EB Garamond', 'klassischer Roman'], ['Lora', 'weich, modern'], ['Newsreader', 'wie gute Zeitung'], ['Source Serif 4', 'sachlich'], ['Crimson Pro', 'fein, alt'], ['Vollkorn', 'kräftig, warm'], ['Alegreya', 'lebendig'], ['Spectral', 'leicht, elegant'], ['Cormorant Garamond', 'zart, für große Schrift'], ['Libre Baskerville', 'breit, würdig'], ['PT Serif', 'schlicht'], ['IBM Plex Serif', 'klar, technisch']]],
  ['Schreibmaschine', [['Courier Prime', 'Manuskript, Drehbuch'], ['Special Elite', 'alte Schreibmaschine'], ['IBM Plex Mono', 'moderner Entwurf']]],
  ['Handschrift', [['Kalam', 'flotte Notiz'], ['Caveat', 'feiner Stift']]],
  ['Ohne Serifen und leicht lesbar', [['Source Sans 3', 'nüchtern'], ['Atkinson Hyperlegible', 'bei Sehschwäche'], ['OpenDyslexic', 'bei Leseschwäche']]],
];
type P = Record<string, any>;
/** Finished moods: all together with one click. */
export const MOODS: { id: string; name: string; p: P }[] = [
  { id: 'roman', name: 'Roman', p: { papier: 'werk', tisch: 'glas', tinte: 'schwarz', font: 'Literata', lampe: false, papierHell: false, theme: 'loeschblatt' } },
  { id: 'klar', name: 'Klar', p: { papier: 'glatt', tisch: 'glas', tinte: 'schwarz', font: 'Source Serif 4', lampe: false, papierHell: false, theme: 'loeschblatt' } },
  { id: 'maschine', name: 'Schreibmaschine bei Lampenlicht', p: { papier: 'alt', tisch: 'holz', tinte: 'schwarz', font: 'Special Elite', lampe: true, papierHell: true, theme: 'nacht' } },
  { id: 'notiz', name: 'Notizbuch', p: { papier: 'notizbuch', tisch: 'filz-hell', tinte: 'blau', font: 'Kalam', lampe: false, papierHell: false, theme: 'loeschblatt' } },
  { id: 'atelier', name: 'Atelier', p: { papier: 'buetten', tisch: 'filz-dunkel', tinte: 'sepia', font: 'EB Garamond', lampe: false, papierHell: true, theme: 'nacht' } },
  { id: 'nacht', name: 'Nachtschicht', p: { papier: 'schwarz', tisch: 'filz-dunkel', tinte: 'schwarz', font: 'IBM Plex Serif', lampe: false, papierHell: false, theme: 'nacht' } },
];
export const moodOf = (p: P) => MOODS.find((m) => Object.entries(m.p).every(([k, v]) => (p[k] ?? DEF[k]) === v))?.id;
const DEF: P = { papier: 'werk', tisch: 'glas', tinte: 'schwarz', font: 'Literata', lampe: false, papierHell: false, theme: 'loeschblatt' };
export const paperOf = (p: P) => PAPERS.find((x) => x.id === (p.papier ?? DEF.papier)) ?? PAPERS[1];
export const deskOf = (p: P) => DESKS.find((x) => x.id === p.tisch) ?? DESKS[0];

const textures: Record<string, string> = {"alt": "aged", "buetten": "handmade", "filz": "felt", "gerippt": "ribbed", "holz": "wood", "karton": "cardboard", "leder": "leather", "leinen": "linen", "recycling": "recycled", "werk": "book"};
const imgs = new Map<string, Promise<HTMLImageElement>>();
const img = (n: string) => { if (!imgs.has(n)) imgs.set(n, new Promise((ok, no) => { const i = new Image(); i.onload = () => ok(i); i.onerror = no; i.src = `./paper/${textures[n] ?? n}.webp`; })); return imgs.get(n)!; };
const tiles = new Map<string, Promise<string>>();
/** Tile of color and structure as the address of an image. */
export function tile(bild: string, color: string, alpha: number): Promise<string> {
  const k = `${bild}|${color}|${alpha.toFixed(3)}`;
  if (!tiles.has(k)) {
    // The controller creates many intermediate levels, will keep only the last
    if (tiles.size > 24) { const [old, u] = tiles.entries().next().value!; tiles.delete(old); void u.then((x) => setTimeout(() => URL.revokeObjectURL(x), 4000)); }
    tiles.set(k, img(bild).then((i) => new Promise<string>((ok) => {
      const c = document.createElement('canvas');
      c.width = i.naturalWidth; c.height = i.naturalHeight;
      const x = c.getContext('2d')!;
      x.fillStyle = color; x.fillRect(0, 0, c.width, c.height);
      x.globalAlpha = Math.min(1, alpha); x.globalCompositeOperation = 'hard-light'; x.drawImage(i, 0, 0);
      c.toBlob((b) => ok(b ? URL.createObjectURL(b) : ''), 'image/png');
    })));
  }
  return tiles.get(k)!;
}
const LAMP = 'radial-gradient(75vw 85vh at 26% 4%, rgb(255 206 128 / .26), transparent 62%), linear-gradient(rgb(14 8 3 / .30), rgb(14 8 3 / .52))';
/** The course of the dark theme read from the style sheet */
function evening() { const x = document.createElement('i'); x.dataset.theme = 'nacht'; document.body.append(x); const g = getComputedStyle(x).getPropertyValue('--grund').trim(); x.remove(); return g; }
let turn = 0;
/** Bring everything to the side: runs with the theme, the tiles come a moment later. */
export async function dress(p: P, dark: boolean) {
  const d = document.documentElement;
  const n = ++turn;
  const plain = d.dataset.theme === 'kontrast';
  const pa = plain ? PAPERS[0] : paperOf(p);
  const de = plain ? DESKS[0] : deskOf(p);
  const night = pa.dunkel || (dark && !p.papierHell);
  const k = (p.papierStark ?? 100) / 100;
  const lamp = p.lampe && !plain;
  d.dataset.papier = pa.linien ? 'linien' : pa.riss ? 'riss' : 'glatt';
  d.dataset.tisch = de.bild ? (de.dunkel || dark || lamp ? 'dunkel' : 'hell') : lamp ? 'dunkel' : 'glas';
  const css = (key: string, v: string) => (v ? d.style.setProperty(key, v) : d.style.removeProperty(key));
  const col = (night ? pa.nacht : pa.tag) || (dark && !night ? '#ffffff' : '');
  css('--papierfarbe', col);
  // On light paper it becomes darker to the edge, on dark only a warm glow remains
  const glow = !lamp ? '' : night ? 'radial-gradient(80vw 90vh at 38% 0, rgb(255 206 128 / .13), transparent 70%) fixed' : 'radial-gradient(95vw 120vh at 34% -6%, rgb(255 220 150 / .16) 0, rgb(214 150 66 / .15) 46%, rgb(120 74 22 / .24) 100%) fixed';
  const eve = dark || lamp; // With lamp light it is evening, even in the bright theme
  const dc = de.bild ? (eve ? de.nacht : de.tag) : '';
  if (!de.bild && !lamp) { css('--grund', ''); css('--rahmen', ''); }
  const [a, b, card] = await Promise.all([
    pa.bild && k > 0 ? tile(pa.bild, col, 0.25 * k * (night ? 0.8 : 1)) : '',
    de.bild ? tile(de.bild, dc, 0.4) : '',
    plain || k === 0 ? '' : tile('karton', dark && !p.papierHell ? (de.bild ? '#2b2a28' : '#242838') : d.dataset.theme === 'sepia' ? '#fbf1da' : '#fcf8ef', 0.25 * Math.min(1.3, k)),
  ]);
  if (n !== turn) return;
  const base = a ? `url(${a}) 0 0 / 512px, ${col}` : col;
  css('--papier', base ? (glow ? `${glow}, ${base}` : base) : glow ? `${glow}, var(--blatt)` : '');
  css('--karton', card ? `url(${card}) 0 0 / 420px` : '');
  if (de.bild || lamp) {
    // Without your own table, the lamp light is above the course of the theme
    const g = de.bild ? `url(${b}) 0 0 / ${de.size}px, ${dc}` : evening();
    css('--grund', lamp ? `${LAMP}, ${g}` : g);
    css('--rahmen', de.bild ? dc : '');
  }
}
/** What the leaf itself needs: colors, ink and, when sheets and surfaces are different light, the right theme. */
export function useSheet(words = 0) {
  const p = useStore((s) => s.prefs) as P;
  const pages = useStore((s) => s.settings.layout?.seiten) as number | undefined;
  const theme = document.documentElement.dataset.theme;
  return useMemo(() => {
    if (theme === 'kontrast') return {};
    const pa = paperOf(p);
    const dark = theme === 'nacht';
    const night = pa.dunkel || (dark && !p.papierHell);
    const col = (night ? pa.nacht : pa.tag) || (dark && !night ? '#ffffff' : '');
    // In the semi-darkness of the lamp the ink must be darker, otherwise the distance to the paper is missing
    const own = INKS.find((x) => x[0] === p.tinte)?.[2];
    const ink = own && p.lampe ? `color-mix(in srgb, ${own} 72%, #000)` : own;
    const st: P = {};
    if (col) st['--blatt'] = col;
    if (!night && (ink || p.tinte)) { st['--schrift'] = ink; st['--leise'] = `color-mix(in srgb, ${ink} 72%, ${col || '#fff'})`; }
    if (night && p.lampe) st['--schrift'] = '#f1e8d8';
    if (p.stapel !== false && !pa.riss) { const [sh, h] = stack(words, pages, col || (night ? '#1c2130' : '#ffffff'), !!night); st['--stapel'] = sh; st['--stapelhoehe'] = `${h}px`; }
    return { style: st as React.CSSProperties, 'data-theme': night === dark ? undefined : night ? 'nacht' : 'loeschblatt' };
  }, [p.papier, p.tinte, p.papierHell, p.stapel, p.lampe, theme, words, pages]); // eslint-disable-line
}
/** The pile under the leaf grows with the book: 20 pages are a few leaves, 400 a thick pack. */
export function stack(words: number, pages: number | undefined, color: string, night: boolean): [string, number] {
  const s = Math.max(1, pages ?? words / 250);
  const n = Math.min(18, Math.max(1, Math.round(1.15 * s ** 0.43)));
  const o: string[] = [];
  let y = 0;
  for (let i = 1; i <= n; i++) {
    // Small, always same irregularity, otherwise it looks printed
    const j = ((i * 7919) % 13) / 13;
    const x = i * 0.95 + j * 1.5;
    y = i * 1.45 + j * 0.5;
    o.push(`${x.toFixed(1)}px ${y.toFixed(1)}px 0 0 color-mix(in srgb, ${color} ${100 - i * 0.7}%, #000)`, `${(x + 0.5).toFixed(1)}px ${(y + 0.6).toFixed(1)}px 0 0 ${night ? 'rgb(255 255 255 / .16)' : 'rgb(70 50 20 / .34)'}`);
  }
  return [o.join(', '), Math.ceil(y)];
}
/** Place lines in the notebook on the baseline of the selected font. */
export function ruleLines() {
  const d = document.documentElement;
  const m = document.createElement('div');
  m.className = 'linienmass';
  m.innerHTML = 'x<i></i>';
  document.body.append(m);
  const y = m.lastElementChild!.getBoundingClientRect().bottom - m.getBoundingClientRect().top;
  const z = Number(get().prefs.zoom ?? 100) / 100;
  m.remove();
  if (y > 0) d.style.setProperty('--phase', `${(y / z + 3).toFixed(2)}px`);
}
document.fonts?.addEventListener?.('loadingdone', () => { if (document.documentElement.dataset.papier === 'linien') ruleLines(); });
/** Flashcards follow the paper, not the surface. */
export const useCardTheme = () => { const p = useStore((s) => s.prefs) as P; return document.documentElement.dataset.theme === 'nacht' && p.papierHell ? 'loeschblatt' : undefined; };
/** If writing is directly on a dark table, it needs bright colors, even if the theme is light. */
export const useDeskTheme = () => { const p = useStore((s) => s.prefs) as P; const th = document.documentElement.dataset.theme; return th !== 'nacht' && th !== 'kontrast' && (deskOf(p).dunkel || p.lampe) ? 'nacht' : undefined; };
export const openDesk = () => { if (get().path && !['schreiben', 'karten'].includes(get().view)) set({ view: 'schreiben' }); set({ modal: { name: 'papier' } }); };
export const wear = (id: string) => void setPrefs(MOODS.find((m) => m.id === id)!.p);
