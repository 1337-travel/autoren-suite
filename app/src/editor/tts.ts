import { TextSelection } from 'prosemirror-state';
import { useSyncExternalStore } from 'react';
import { get, project, toast } from '../store';
import { api, fromB64 } from '../api';
import { t } from '../i18n';
import { te } from '../meldungen';
import { blocks, blockText, at } from './pos';
import { activeView, paint, views } from './SceneEditor';

/** Vorlesen Satz für Satz: mit den Stimmen des Betriebssystems oder einem eigenen Programm. */
let on = false;
let turn: object = {};
let paused = false;
let sound: HTMLAudioElement | null = null;
/** Mitgelieferte Stimmen, einmal beim Start gefragt */
export type Builtin = { ready: boolean; langs: string[]; voices: { id: string; name: string; female: boolean }[] };
let builtin: Builtin = { ready: false, langs: [], voices: [] };
const asking = api<Builtin>('voice.list').then((x) => { builtin = x; say(); }).catch(() => {});
export const useBuiltin = () => useSyncExternalStore((f) => (subs.add(f), () => void subs.delete(f)), () => builtin);
/** Welche mitgelieferte Stimme spricht: die gewählte, sonst Clara, wenn sie die Sprache des Buchs kann. */
export const suiteVoice = (lang: string): string | null => {
  const p = get().prefs.stimme as string | undefined;
  if (!builtin.ready) return null;
  if (p?.startsWith('suite:')) return p;
  return !p && builtin.langs.includes(lang.slice(0, 2)) ? 'suite:1' : null;
};
/** Vom Programm berechneter Ton: mitgelieferte Stimme oder eigenes Vorleseprogramm (z. B. Piper) */
const made = (lang: string) => (get().prefs.stimme === 'eigen' ? '' : suiteVoice(lang));
let idle = 0;
/** Ton als Blob: Adressen mit `data:` verbietet die Sicherheitsregel des Fensters. */
const player = (b64: string) => {
  const u = URL.createObjectURL(new Blob([fromB64(b64) as BlobPart], { type: 'audio/wav' }));
  const a = new Audio(u);
  a.addEventListener('ended', () => URL.revokeObjectURL(u), { once: true });
  return a;
};
/** Eine Hörprobe der gewählten Stimme */
export async function sample(text: string, lang: string) {
  const v = made(lang);
  if (v === null) return false;
  sound?.pause();
  sound = player((await api<{ data: string }>('voice.say', { text, voice: v || undefined, lang })).data);
  await sound.play();
  return true;
}
const subs = new Set<() => void>();
const say = () => subs.forEach((f) => f());
export const useTts = () => useSyncExternalStore((f) => (subs.add(f), () => void subs.delete(f)), () => (on ? (paused ? 'pause' : 'an') : 'aus'));
/** Der Satz, der gerade gesprochen wird. */
export type Spoken = { id: string; block: number; from: number; to: number; text: string };
let now: Spoken | null = null;
export const useNow = () => useSyncExternalStore((f) => (subs.add(f), () => void subs.delete(f)), () => (on ? now : null));
export const setRate = (r: number) => { if (sound) sound.playbackRate = r; };
export const voices = () => ('speechSynthesis' in window ? speechSynthesis.getVoices() : []);
/** Windows liefert die Stimmen erst kurz nach der ersten Frage. */
let asked: Promise<SpeechSynthesisVoice[]> | null = null;
export function voicesReady(): Promise<SpeechSynthesisVoice[]> {
  if (voices().length || !('speechSynthesis' in window)) return Promise.resolve(voices());
  return (asked ??= new Promise((ok) => {
    const end = Date.now() + 4000;
    const look = () => {
      if (!voices().length && Date.now() < end) return void setTimeout(look, 100);
      asked = null;
      ok(voices());
    };
    look();
  }));
}
export function stop() {
  on = false;
  speechSynthesis.cancel();
  sound?.pause();
  sound = null;
  // Nach einer Weile gibt die Stimme ihren Speicher frei
  clearTimeout(idle);
  idle = window.setTimeout(() => { if (!on) void api('voice.free').catch(() => {}); }, 120_000);
  views.forEach((_v, id) => paint(id, 'vorlesen', []));
  say();
}
export function pause() {
  paused = !paused;
  if (sound) void (paused ? sound.pause() : sound.play());
  else if (paused) speechSynthesis.pause();
  else speechSynthesis.resume();
  say();
}
/** Sätze eines Absatzes. „am 3. Mai“, „Dr. Meyer“ und „z. B.“ werden nicht zerrissen, auch wenn der Browser dort trennt. */
const OPEN = /(?:^|[\s(„“"»])(?:\d{1,3}|\p{L}|Dr|Prof|Hr|Fr|Nr|St|Mr|Mrs|Ms|No|ca|bzw|vgl|evtl|geb|sog|Abs|Bd|Kap|[IVX]+)\.\s*$/u;
export function sentences(text: string, lang: string): { index: number; segment: string }[] {
  const out: { index: number; segment: string }[] = [];
  for (const { index, segment } of new Intl.Segmenter(lang, { granularity: 'sentence' }).segment(text)) {
    const last = out.at(-1);
    if (last && OPEN.test(last.segment) && last.segment.length + segment.length < 400) last.segment += segment;
    else out.push({ index, segment });
  }
  return out;
}
export async function speak() {
  await asking;
  const mainLang = project().lang ?? 'de';
  const v0 = made(mainLang);
  if (v0 === null && !(await voicesReady()).length) return toast(t('Auf diesem Gerät ist keine Vorlesestimme installiert.'), 'fehler');
  const a = activeView();
  if (!a) return toast(t('Klicke zuerst in den Text, ab dem vorgelesen werden soll.'));
  const q: { id: string; block: number; from: number; to: number; text: string }[] = [];
  const order = [...document.querySelectorAll<HTMLElement>('[data-scene-editor]')].map((e) => e.dataset.sceneEditor!);
  for (const id of order.slice(order.indexOf(a.id))) {
    const v = views.get(id);
    if (!v) continue;
    const sel = id === a.id ? v.state.selection : null;
    blocks(v.state.doc).forEach((b, i) => {
      for (const s of sentences(blockText(b.node), mainLang)) {
        const to = s.index + s.segment.trimEnd().length;
        if (!s.segment.trim() || (sel && at(b, to, true) < sel.from) || (sel && !sel.empty && at(b, s.index) >= sel.to)) continue;
        q.push({ id, block: i, from: s.index, to, text: s.segment });
      }
    });
    if (sel && !sel.empty) break;
  }
  stop();
  on = true;
  paused = false;
  say();
  const show = (x: (typeof q)[number]) => {
    now = x;
    say();
    views.forEach((_v, id) => id !== x.id && paint(id, 'vorlesen', []));
    paint(x.id, 'vorlesen', [{ block: x.block, from: x.from, to: x.to, cls: 'vorlesen' }]);
    const v = views.get(x.id);
    const b = v && blocks(v.state.doc)[x.block];
    if (!v || !b) return;
    // Auf die Zeile rollen, nicht auf den Absatz: Am Absatzanfang ist der Elternknoten sonst der ganze Text
    const y = v.coordsAtPos(at(b, x.from));
    let box = v.dom.parentElement;
    while (box && !(box.scrollHeight > box.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(box).overflowY))) box = box.parentElement;
    if (!box) return;
    const r = box.getBoundingClientRect();
    if (y.top < r.top + r.height * 0.15 || y.bottom > r.top + r.height * 0.75) box.scrollTo({ top: box.scrollTop + y.top - r.top - r.height * 0.35, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  };
  if (v0 !== null) {
    // Den nächsten Satz schon berechnen, während der jetzige läuft
    const make = (x?: (typeof q)[number]) => (x ? api<{ data: string }>('voice.say', { text: x.text, voice: v0 || undefined, lang: mainLang }).then((r) => r.data, (e) => e as Error) : null);
    let ahead = make(q[0]);
    const mine = {};
    turn = mine;
    const play = async () => {
      const x = q.shift();
      const d = await ahead;
      if (!on || turn !== mine) return;
      if (!x || !d) return stop();
      if (d instanceof Error) { stop(); return toast(te(d.message), 'fehler'); }
      ahead = make(q[0]);
      sound = player(d);
      sound.onended = () => void play();
      sound.onerror = () => { stop(); toast(t('Der Ton kann nicht abgespielt werden.'), 'fehler'); };
      sound.playbackRate = get().prefs.tempo ?? 1;
      show(x);
      if (!paused) await sound.play().catch(() => {});
    };
    void play();
    return;
  }
  const next = () => {
    const x = q.shift();
    if (!on || !x) return stop();
    const u = new SpeechSynthesisUtterance(x.text);
    const p = get().prefs;
    const lang = project().lang ?? 'de';
    u.voice = voices().find((v) => v.voiceURI === p.stimme) ?? voices().find((v) => v.lang.startsWith(lang.slice(0, 2))) ?? null;
    u.lang = u.voice?.lang ?? lang;
    u.rate = p.tempo ?? 1;
    u.onstart = () => show(x);
    u.onend = next;
    u.onerror = () => { if (on) next(); };
    speechSynthesis.speak(u);
  };
  next();
}
export { TextSelection };
void voicesReady();
// ---------- Rundgang ----------
let guide: object | null = null;
/** Einen erklärenden Text vorlesen, Satz für Satz. Endet mit `true`, wenn er ganz gelesen wurde. */
export async function tell(text: string, lang: string): Promise<boolean> {
  await asking;
  hush();
  const mine = (guide = {});
  const v = builtin.ready && builtin.langs.includes(lang.slice(0, 2)) ? (String(get().prefs.stimme ?? '').startsWith('suite:') ? String(get().prefs.stimme) : 'suite:1') : null;
  if (!v) return false;
  const l = sentences(text, lang).map((x) => x.segment.trim()).filter(Boolean);
  const make = (x?: string) => (x ? api<{ data: string }>('voice.say', { text: x, voice: v, lang }).then((r) => r.data, () => null) : Promise.resolve(null));
  let ahead = make(l[0]);
  for (let i = 0; i < l.length; i++) {
    const d = await ahead;
    if (guide !== mine || !d) return false;
    ahead = make(l[i + 1]);
    const a = (told = player(d));
    a.playbackRate = get().prefs.tempo ?? 1;
    const ok = await new Promise<boolean>((done) => { a.onended = () => done(true); a.onerror = () => done(false); a.onpause = () => { if (!a.ended) done(false); }; a.play().catch(() => done(false)); });
    if (!ok || guide !== mine) return false;
  }
  return true;
}
let told: HTMLAudioElement | null = null;
export const hush = () => { guide = null; told?.pause(); told = null; };
