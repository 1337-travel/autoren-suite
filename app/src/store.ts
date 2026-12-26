import { useSyncExternalStore } from 'react';
import { api, inApp, invokeApp } from './api';
import { setLang, t } from './i18n';
import { te } from './meldungen';

export type BNode = {
  id: string; kind: string; title: string; words: number; chars: number; updated: number; children: BNode[];
  synopsis?: string; notes?: string; status?: string; label?: string; trashed?: number | null; compile?: boolean; target?: number;
  numbered?: boolean; hide_title?: boolean; pov?: string; place?: string; date?: string; time?: string; duration?: string; tension?: number; valence?: number; pin?: [number, number]; image?: string; lines?: string[];
  characters?: string[]; media?: string; mime?: string; url?: string; keywords?: string[]; returned?: boolean; [k: string]: unknown;
};
export type Coll = Record<string, any>;
export type View = 'schreiben' | 'karten' | 'gliederung' | 'plot' | 'zeit' | 'codex' | 'tafel' | 'recherche' | 'pruefen' | 'ausgabe' | 'fortschritt' | 'handlung' | 'stilgang' | 'fehler' | 'anhoeren' | 'augen' | 'vergleich' | 'plan' | 'widerspruch' | 'stil';
/** Laufender Schreibsprint. */
export type Sprint = { start: number; end: number; from: number; min: number; ziel: number; vor?: boolean; zen?: boolean };
export type Present = { name: string; role: string; scene: string | null; ts: number };
export type State = {
  ready: boolean; prefs: any; info: any; path: string | null; id: string; readOnly: boolean; role: '' | 'coautor' | 'lektorat' | 'kommentar'; person: string; sync: boolean; elsewhere: string; conflicts: number; present: Present[]; cloud: string | null; backupDir: string;
  binder: BNode[]; settings: Coll; codex: Coll; comments: Coll; sources: Coll; plot: Coll; boards: Coll; relations: Coll; events: Coll;
  view: View; seite: string; sel: string[]; focus: string | null; inspector: string | null; zen: boolean; days: any; saving: number; backed: number;
  toasts: { id: number; text: string; kind: 'ok' | 'fehler'; action?: { label: string; run: () => void } }[];
  /** Geholte Schriften, Vergleichsregal und wohin die Ansicht „Vergleichen“ springen soll */
  schriften?: Record<string, any>; sprint?: Sprint | null; /** Halt im Rundgang */ tour?: number | null; /** Gesetzter Stand des Buchs, siehe `buchseiten.ts` */ stand?: any; regal?: Record<string, any>; vergleichTab?: string; vergleichBuch?: string;
  modal: { name: string; data?: any } | null; suggest: boolean; pass: number; jump: { scene: string; block: number; from: number; to: number; n: number } | null;
};
let s: State = {
  ready: false, prefs: {}, info: {}, path: null, id: '', readOnly: false, role: '', person: '', sync: false, elsewhere: '', conflicts: 0, present: [], cloud: null, backupDir: '', binder: [], settings: {}, codex: {}, comments: {}, sources: {}, plot: {}, boards: {}, relations: {}, events: {},
  view: 'schreiben', seite: 'ueberblick', sel: [], focus: null, inspector: 'karte', zen: false, days: null, saving: 0, backed: 0, toasts: [], modal: null, suggest: false, pass: 0, jump: null,
};
const subs = new Set<() => void>();
export const get = () => s;
export function set(p: Partial<State>) {
  s = { ...s, ...p };
  subs.forEach((f) => f());
}
const sub = (f: () => void) => {
  subs.add(f);
  return () => void subs.delete(f);
};
export function useStore<T>(f: (s: State) => T): T {
  return useSyncExternalStore(sub, () => f(s));
}

let tid = 0;
export function toast(text: string, kind: 'ok' | 'fehler' = 'ok', action?: { label: string; run: () => void }) {
  const id = ++tid;
  set({ toasts: [...s.toasts.slice(-3), { id, text, kind, action }] });
  setTimeout(() => set({ toasts: s.toasts.filter((x) => x.id !== id) }), kind === 'fehler' ? 9000 : 4500);
}
/** Aktion mit Fehlermeldung statt Absturz. */
export async function run<T>(f: () => Promise<T>): Promise<T | undefined> {
  try {
    return await f();
  } catch (e) {
    toast(te((e as Error).message), 'fehler');
    return undefined;
  }
}

// ---------- Projekt ----------
const COLLS = ['settings', 'codex', 'comments', 'sources', 'plot', 'boards', 'relations', 'events'] as const;
function take(v: any): Partial<State> {
  const o: any = { path: v.path, id: v.id, readOnly: v.read_only, role: v.role ?? '', person: v.person ?? '', sync: !!v.sync, conflicts: v.conflicts ?? 0, cloud: v.cloud, binder: v.binder, backupDir: v.backup_dir };
  for (const c of COLLS) o[c] = v[c] ?? {};
  return o;
}
export async function boot() {
  const info = await api('app.info');
  setLang(info.prefs.lang ?? 'de');
  set({ info, prefs: info.prefs });
  theme();
  if (info.open) { await refresh(); resume(); void tick(); void lastBackup(); }
  set({ ready: true });
  // Nach dem Sprung auf eine neue Hauptversion einmal zeigen, was neu ist. Wer neu anfängt, hat noch keine Bücher.
  if ((s.prefs.neues ?? 0) < 3.2) { if (s.prefs.recent?.length && !location.search.includes('test')) set({ modal: { name: 'neues' } }); else void setPrefs({ neues: 3.2 }); }
}
export function theme() {
  const p = s.prefs;
  const d = document.documentElement;
  const dark = p.theme === 'nacht' || (p.theme === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
  d.dataset.theme = dark ? 'nacht' : ['grau', 'sepia', 'kontrast'].includes(p.theme) ? p.theme : 'loeschblatt';
  d.style.setProperty('--text-font', `"${p.font ?? 'Literata'}"`);
  // Eine geholte Schrift liegt nicht im Programm, sie muss erst angemeldet werden
  if (p.font) void import('./laeden').then((m) => m.ensure(p.font)).catch(() => {});
  d.style.setProperty('--text-size', `${p.size ?? 18}px`);
  d.style.setProperty('--text-leading', `${p.leading ?? 1.6}`);
  d.style.setProperty('--text-width', `${p.width ?? 38}em`);
  d.style.setProperty('--text-spur', `${(p.abstand ?? 0) / 100}em`);
  d.style.setProperty('--text-indent', p.indent === false ? '0' : '1.4em');
  d.style.setProperty('--text-gap', p.indent === false ? '0.8em' : '0');
  // Durchscheinen nur, wo es flüssig läuft und niemand darauf verzichten will. WebKit unter Linux rechnet Unschärfe in Software.
  const slow = s.info.os === 'linux' && inApp;
  d.dataset.glas = p.glas === false || matchMedia('(prefers-reduced-transparency: reduce)').matches || matchMedia('(prefers-contrast: more)').matches || slow ? 'aus' : 'an';
  d.dataset.ruhig = p.ruhig ? 'an' : 'aus';
  (document.body.style as any).zoom = p.zoom && p.zoom !== 100 ? String(p.zoom / 100) : '';
  void import('./papier').then(async (m) => { await m.dress(p, dark); m.ruleLines(); if (inApp) void invokeApp('window_color', { dark: dark || d.dataset.tisch === 'dunkel', color: getComputedStyle(d).getPropertyValue('--rahmen').trim() }).catch(() => {}); });
  d.lang = p.lang ?? 'de';
}
let pn = 0;
let saveChain: Promise<any> = Promise.resolve();
export async function setPrefs(p: Record<string, unknown>) {
  set({ prefs: { ...s.prefs, ...p } });
  if ('lang' in p) setLang(p.lang as string);
  theme();
  // Der Reihe nach speichern. Nur die letzte Antwort zählt, sonst überschreibt eine frühere, was danach gesetzt wurde
  const n = ++pn;
  const r = await (saveChain = saveChain.then(() => run(() => api('app.prefs', p))));
  if (r && n === pn) set({ prefs: r });
}
export function opened(v: any) {
  set({ ...take(v), present: [], elsewhere: '', days: null, ...(guest(v.role) ? { inspector: 'kommentare' } : {}), view: 'schreiben', sel: [], focus: null, suggest: false, pass: 0, modal: null });
  resume();
  tick();
  void lastBackup();
}
const lastBackup = () => api<any[]>('backup.list').then((l) => set({ backed: l[0]?.ts ?? 0 }), () => {});
/** Dort weitermachen, wo zuletzt geschrieben wurde. */
function resume() {
  let last: string | null = null;
  try { last = localStorage.getItem(`ort:${s.id}`); } catch { /* egal */ }
  const buch = buchszenen(s.binder);
  const n = buch.find((x) => x.id === last) ?? buch[0] ?? scenes(s.binder)[0];
  if (n && !n.trashed) select(n.id);
}
/** Die Szene, an der zuletzt geschrieben wurde. Ansichten für Material kehren dorthin zurück. */
export let lastScene = '';
let kept = '';
subs.add(() => {
  if (s.focus && s.focus !== lastScene && ['scene', 'chapter', 'front', 'back'].includes(find(s.focus)?.kind ?? '')) lastScene = s.focus;
  if (s.path && s.focus && s.focus !== kept) { kept = s.focus; try { localStorage.setItem(`ort:${s.id}`, kept); } catch { /* egal */ } }
});
export async function refresh() {
  const v = await api('project.state');
  set(take(v));
}
let rt: number | undefined;
export const refreshSoon = (ms = 400) => {
  clearTimeout(rt);
  rt = window.setTimeout(() => run(refresh), ms);
};
export function confirmBackupFailure(error: unknown, proceed: () => void) {
  const message = (error as Error)?.message ?? '';
  if (!message.startsWith('BACKUP_FAILED: ')) throw error;
  const path = get().path;
  set({ modal: { name: 'frage', data: {
    title: t('Sicherung fehlgeschlagen'),
    text: t('Die letzte Sicherung konnte nicht erstellt werden. Abbrechen hält das Buch geöffnet. Prüfe den Sicherungsordner und den freien Speicherplatz.') + ' ' + message.slice('BACKUP_FAILED: '.length),
    label: t('Ohne neue Sicherung schließen'),
    run: () => { if (path === get().path) proceed(); },
  } } });
}
export function closeProject() {
  return closeToShelf(false);
}
async function closeToShelf(skipBackup: boolean) {
  return run(async () => {
    await flushAll();
    // Letzter Stand für die Startseite. Das Regal zeigt damit, wo es weitergeht.
    await run(async () => { const { noteShelf } = await import('./shelf'); const { dayGoal } = await import('./ziele'); const m = manuscript(); const total = m ? sumWords(m) : 0; const h = s.days?.days?.[0]; const today = h ? total - (h.total - h.words) : 0; await noteShelf(today, dayGoal(s.settings.ziele ?? {}, total, today)); });
    await flushAll();
    if (get().saving) throw new Error(t('Noch nicht gespeichert. Bitte erneut versuchen.'));
    try { await api('project.close', { skipBackup }); }
    catch (error) { confirmBackupFailure(error, () => void closeToShelf(true)); return; }
    const info = await api('app.info');
    set({ path: null, binder: [], prefs: info.prefs, sel: [], focus: null });
  });
}
export async function tick() {
  if (!s.path) return;
  if (!(await run(async () => { await flushAll(); return true; }))) return;
  const r = await run(() => api('project.tick'));
  if (r) {
    if (r.elsewhere && !s.elsewhere) toast(t('„{0}“ hat dieses Projekt gerade auch geöffnet. Schließ es auf einem der beiden Geräte, sonst entsteht eine Konfliktkopie.', r.elsewhere), 'fehler');
    set({ days: r.days, elsewhere: r.elsewhere ?? '' });
    if (r.backup) set({ backed: Date.now() });
    if (r.backup_error) toast(`${t('Sicherung fehlgeschlagen')}: ${r.backup_error}`, 'fehler');
  }
}

/** Ausstehende Tastatureingaben aller Editoren sofort speichern. */
export const flushers = new Set<() => Promise<void>>();
export const flushAll = async () => {
  await Promise.all([...flushers].map((f) => f()));
};
/** Editoren nach Änderungen im Kern neu einlesen. */
export const reloaders = new Map<string, Set<() => void>>();
export const reloadScenes = (ids?: string[]) => (ids ?? [...reloaders.keys()]).forEach((i) => reloaders.get(i)?.forEach((f) => f()));

// ---------- Binder ----------
export const walk = (n: BNode[], f: (n: BNode, depth: number, parent: BNode | null) => void | false, d = 0, p: BNode | null = null) => {
  for (const x of n) if (f(x, d, p) !== false) walk(x.children, f, d + 1, x);
};
export function find(id: string | null | undefined, n = s.binder): BNode | null {
  if (!id) return null;
  let r: BNode | null = null;
  walk(n, (x) => { if (x.id === id) r = x; });
  return r;
}
export function parentOf(id: string): BNode | null {
  let r: BNode | null = null;
  walk(s.binder, (x, _d, p) => { if (x.id === id) r = p; });
  return r;
}
/** Wo eine Szene steht: „Erstes Buch › Erstes Kapitel“. Ohne Teile nur das Kapitel. */
export function placeOf(id: string): string {
  const l: string[] = [];
  for (let p = parentOf(id); p && p.kind !== 'manuscript'; p = parentOf(p.id)) if (p.title) l.unshift(p.title);
  return l.join(' › ');
}
export const manuscript = (b = s.binder) => b.find((n) => n.kind === 'manuscript') ?? null;
export const live = (n: BNode) => !n.trashed;
/** Dasselbe, aber nur was im Manuskript steht: ohne Notizen aus der Recherche. */
export const buchszenen = (b = s.binder) => { const m = manuscript(b); return m ? scenes([m]) : []; };
/** Einträge mit eigenem Text in Lesereihenfolge. */
export function scenes(n: BNode[]): BNode[] {
  const o: BNode[] = [];
  walk(n, (x) => {
    if (x.trashed) return false;
    if (x.kind === 'scene' || x.kind === 'note' || x.kind === 'front' || x.kind === 'back' || (x.words > 0 && x.kind !== 'manuscript')) o.push(x);
  });
  return o;
}
export const sumWords = (n: BNode): number => (n.trashed ? 0 : n.words + n.children.reduce((a, c) => a + sumWords(c), 0));
export function select(id: string, multi = false) {
  const sel = multi ? (s.sel.includes(id) ? s.sel.filter((x) => x !== id) : [...s.sel, id]) : [id];
  set({ sel, focus: sel.includes(s.focus ?? '') ? s.focus : (scenes(sel.map((i) => find(i)!).filter(Boolean))[0]?.id ?? id) });
}
/** Verlauf wie im Browser: jede besuchte Ansicht mit ihrer Auswahl. */
type Place = { view: View; sel: string[]; focus: string | null };
const visited: Place[] = [];
let spot = -1;
let jumping = false;
subs.add(() => {
  if (jumping || !s.path) { if (!s.path) { visited.length = 0; spot = -1; } return; }
  const c = visited[spot];
  if (c && c.view === s.view && c.sel[0] === s.sel[0] && c.sel.length === s.sel.length) return;
  if (!s.sel.length) return;
  visited.splice(spot + 1);
  visited.push({ view: s.view, sel: s.sel, focus: s.focus });
  if (visited.length > 100) visited.shift();
  spot = visited.length - 1;
});
export const canGo = (d: 1 | -1) => !!visited[spot + d];
export function go(d: 1 | -1) {
  let i = spot + d;
  // Gelöschte Szenen überspringen
  while (visited[i] && !find(visited[i].sel[0])) i += d;
  if (!visited[i]) return;
  spot = i;
  jumping = true;
  set(visited[i]);
  jumping = false;
}
/** Direkte, sofort sichtbare Änderung an Metadaten. */
export async function patch(ids: string | string[], p: Record<string, unknown>) {
  const l = Array.isArray(ids) ? ids : [ids];
  const go = (n: BNode[]): BNode[] => n.map((x) => ({ ...x, ...(l.includes(x.id) ? p : {}), children: go(x.children) }));
  set({ binder: go(s.binder) });
  await run(() => api('node.update', { ids: l, patch: p }));
}
export async function act(cmd: string, args: Record<string, unknown>) {
  await flushAll();
  const r = await run(() => api(cmd, args));
  await run(refresh);
  return r;
}
export async function create(kind: string, parent: string | null, title = '', index?: number, extra: Record<string, unknown> = {}) {
  const id = await act('node.create', { kind, parent, title, index, extra });
  if (id) set({ sel: [id], focus: id });
  return id as string | undefined;
}
/** Neue Szene hinter der aktuellen. */
export async function newScene() {
  const cur = find(s.focus);
  const m = manuscript();
  if (!cur || cur.kind === 'manuscript') return create('scene', m?.children.filter(live).at(-1)?.id ?? m?.id ?? null, t('Neue Szene'));
  if (cur.kind === 'chapter' || cur.kind === 'part') return create('scene', cur.id, t('Neue Szene'));
  const p = parentOf(cur.id);
  const i = p ? p.children.findIndex((x) => x.id === cur.id) : -1;
  return create('scene', p?.id ?? m?.id ?? null, t('Neue Szene'), i + 1);
}
export async function newChapter() {
  const cur = find(s.focus);
  const m = manuscript();
  let c = cur;
  while (c && c.kind !== 'chapter') c = parentOf(c.id);
  const p = c ? parentOf(c.id) : m;
  const i = c && p ? p.children.findIndex((x) => x.id === c!.id) + 1 : undefined;
  const id = await create('chapter', p?.id ?? m?.id ?? null, t('Neues Kapitel'), i);
  if (id) await create('scene', id, t('Neue Szene'));
  return id;
}
export async function undoStructure(redo = false) {
  await flushAll();
  const r = await run(() => api(redo ? 'redo' : 'undo'));
  await run(refresh);
  reloadScenes();
  if (r === null) toast(redo ? t('Es gibt nichts zu wiederholen.') : t('Es gibt nichts rückgängig zu machen.'));
  return r;
}

// ---------- Sammlungen ----------
type CName = (typeof COLLS)[number];
export async function put(name: CName, id: string, p: Record<string, unknown>, replace = false): Promise<string | undefined> {
  // Für den gemeinsamen Codex einer Reihe: der neuere Eintrag gewinnt
  if (name === 'codex' && !('x' in p)) p = { ...p, changed: Date.now() };
  if (id) {
    const old = replace ? {} : (s[name][id] ?? {});
    set({ [name]: { ...s[name], [id]: { ...old, ...p } } } as any);
  }
  const r = await run(() => api('coll.put', { name, id, patch: p, replace }));
  if (!id && r) set({ [name]: { ...s[name], [r as string]: { ...p } } } as any);
  return r as string | undefined;
}
export async function del(name: CName, ids: string[]) {
  const c = { ...s[name] };
  ids.forEach((i) => delete c[i]);
  set({ [name]: c } as any);
  await run(() => api('coll.delete', { name, ids }));
}
/** Als Gast eingeladen: Gliederung und Einstellungen gehören der Autorin. */
export const guest = (r = s.role) => r === 'lektorat' || r === 'kommentar';
export const ROLES: Record<string, string> = { '': 'Autor', coautor: 'Co-Autor', lektorat: 'Lektorat', kommentar: 'Nur kommentieren' };
export const project = () => s.settings.project ?? {};

/** Name des Kapitels, mit dem Teil davor, wenn der Name im Buch mehrmals vorkommt („Zweites Buch, Fünftes Kapitel“). */
let named: { b: BNode[]; n: Map<string, number>; up: Map<string, BNode> } | null = null;
export function chapterName(id: string): string {
  // Eltern einmal je Gliederung nachschlagen, sonst wird es bei tausend Szenen träge
  if (named?.b !== s.binder) {
    const n = new Map<string, number>();
    const up = new Map<string, BNode>();
    walk(s.binder, (x, _d, p) => { if (p) up.set(x.id, p); if (x.kind === 'chapter' && !x.trashed) n.set(x.title, (n.get(x.title) ?? 0) + 1); });
    named = { b: s.binder, n, up };
  }
  const c = named.up.get(id);
  if (!c) return '';
  const part = named.up.get(c.id);
  return (named.n.get(c.title) ?? 0) > 1 && part?.kind === 'part' ? `${part.title}, ${c.title}` : c.title;
}
