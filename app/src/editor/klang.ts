import { get } from '../store';

/** Tippgeräusch, im Browser erzeugt: ein kurzer Knack aus Rauschen, bei der Schreibmaschine mit Anschlag und Glocke am Absatz. */
let ctx: AudioContext | null = null;
let noise: AudioBuffer | null = null;
export function click(kind: string, enter: boolean) {
  try {
    ctx ??= new AudioContext();
    if (!noise) { noise = ctx.createBuffer(1, ctx.sampleRate * 0.12, ctx.sampleRate); const d = noise.getChannelData(0); for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1; }
    const now = ctx.currentTime;
    const hit = (f: number, q: number, vol: number, len: number, at = 0) => {
      const s = ctx!.createBufferSource(); s.buffer = noise;
      const b = ctx!.createBiquadFilter(); b.type = 'bandpass'; b.frequency.value = f * (0.93 + Math.random() * 0.14); b.Q.value = q;
      const g = ctx!.createGain(); g.gain.setValueAtTime(vol, now + at); g.gain.exponentialRampToValueAtTime(0.0001, now + at + len);
      s.connect(b).connect(g).connect(ctx!.destination); s.start(now + at); s.stop(now + at + len);
    };
    if (kind === 'maschine') {
      hit(2600, 1.2, 0.34, 0.035); hit(420, 2.5, 0.5, 0.06, 0.004);
      if (enter) { const o = ctx.createOscillator(); const g = ctx.createGain(); o.frequency.value = 2350; g.gain.setValueAtTime(0.07, now + 0.05); g.gain.exponentialRampToValueAtTime(0.0001, now + 1.1); o.connect(g).connect(ctx.destination); o.start(now + 0.05); o.stop(now + 1.1); }
    } else hit(1500, 1.4, 0.1, 0.028);
  } catch { /* kein Ton verfügbar */ }
}
export function listen(): () => void {
  const f = (e: KeyboardEvent) => {
    const k = get().prefs.klang;
    if (!k || e.repeat || e.ctrlKey || e.metaKey || e.altKey || !(e.target as HTMLElement).closest?.('.ProseMirror')) return;
    if (e.key.length === 1 || ['Enter', 'Backspace'].includes(e.key)) click(k, e.key === 'Enter');
  };
  document.addEventListener('keydown', f, true);
  return () => document.removeEventListener('keydown', f, true);
}
/** Pause und Schreibzeit. Beides meldet sich nur, solange das Programm offen ist. */
export function reminders(say: (text: string) => void, t: (s: string) => string): () => void {
  let since = 0, last = 0, told = '';
  const key = () => { const n = Date.now(); if (n - last > 5 * 60_000) since = n; last = n; };
  document.addEventListener('keydown', key, true);
  const iv = setInterval(() => {
    const p = get().prefs;
    const n = Date.now();
    if (p.pause && since && n - last < 60_000 && n - since > p.pause * 60_000) { say(t('Zeit für eine kurze Pause. Schau kurz aus dem Fenster und streck dich.')); since = n; }
    const z = p.schreibzeit;
    if (z?.an) {
      const d = new Date();
      const day = d.toDateString();
      const now = `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
      if (now === z.zeit && told !== day && !(z.tage ?? []).includes((d.getDay() + 6) % 7)) { told = day; if (n - last > 10 * 60_000) say(t('Es ist deine Schreibzeit.')); }
    }
  }, 20_000);
  return () => { clearInterval(iv); document.removeEventListener('keydown', key, true); };
}
