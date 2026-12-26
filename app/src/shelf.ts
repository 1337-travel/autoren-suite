import { api, mediaUrl } from './api';

import { buchszenen, find, get, manuscript, project, sumWords } from './store';
/** What the home page needs to know about a book without opening it. */
export type Book = { path: string; title: string; ts: number; author?: string; words?: number; goal?: number; last?: { title: string; text: string; id: string }; today?: number; plan?: number; cover?: string; coverOf?: string };
const TONES = ['#24366e', '#7a1f3d', '#1f5a4c', '#8a5f14', '#51406f', '#9a3f28', '#255d78', '#3d3f4d'];
const hash = (s: string) => [...s].reduce((a, c) => (a * 31 + c.codePointAt(0)!) >>> 0, 7);
export const cloth = (title: string) => TONES[hash(title) % TONES.length];
/** Every third book is bound in leather, the others in linen. */
export const leather = (title: string) => hash(`${title}l`) % 3 === 0;
export const height = (title: string) => 196 + (hash(`${title}h`) % 5) * 7;
let was = '';
/** Reduced cover for the shelf. */
async function thumb(sha: string): Promise<string> {
  const i = new Image();
  i.src = await mediaUrl(sha);
  await i.decode();
  const c = document.createElement('canvas');
  c.width = 260;
  c.height = Math.min(420, Math.round((260 * i.naturalHeight) / i.naturalWidth));
  c.getContext('2d')!.drawImage(i, 0, 0, c.width, c.height);
  return c.toDataURL('image/jpeg', 0.8);
}
/** Stand of the open book for the start page remember. */
export async function noteShelf(today = 0, plan = 0): Promise<void> {
  const s = get();
  if (!s.path) return;
  const m = manuscript(s.binder);
  // Notes from the research do not count: "Continue writing" means the book
  const im = !!s.focus && buchszenen(s.binder).some((n) => n.id === s.focus);
  const id = im && find(s.focus!)?.words ? s.focus : null;
  let last: Book['last'];
  if (id) {
    const d = await api('scene.node', { id });
    const l: string[] = [];
    const w = (n: any) => { if (['paragraph', 'verse', 'message', 'screenplay'].includes(n.type)) { const x = (n.content ?? []).map((c: any) => (c.type === 'text' ? c.text : ' ')).join('').trim(); if (x) l.push(x); } else (n.content ?? []).forEach(w); };
    w(d);
    const { sentences } = await import('./editor/tts');
    const x = l.at(-1) ?? '';
    const sen = sentences(x, String(project().lang ?? 'de')).map((y) => y.segment.trim()).filter(Boolean);
    const text = sen.slice(-2).join('\u2028');
    if (text) last = { id, title: find(id)!.title, text: text.slice(-420) };
  }
  const p = project();
  const sha: string = s.settings.ebook?.cover ?? '';
  const info: Partial<Book> = { title: p.title ?? '', author: p.author ?? '', words: m ? sumWords(m) : 0, goal: s.settings.ziele?.words ?? 0, last, today, plan };
  const key = JSON.stringify([s.path, info, sha]);
  if (key === was) return;
  was = key;
  const old = (s.prefs.recent ?? []).find((x: Book) => x.path === s.path);
  if (!im && old?.last && find(old.last.id)) info.last = old.last;
  if (sha !== (old?.coverOf ?? '')) { info.coverOf = sha; info.cover = sha ? await thumb(sha).catch(() => '') : ''; }
  await api('shelf.put', { info });
}
