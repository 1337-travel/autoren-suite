import { useEffect, useLayoutEffect, useState } from 'react';
import { t } from '../i18n';
import { get, set, setPrefs, useStore, type View } from '../store';

/** Highlight a single control in the live interface and explain it in one sentence. */
const STOPS: { at: string; view?: View; title: string; text: string }[] = [
  { at: '.schritte', view: 'schreiben', title: 'Vier Schritte bis zum Buch', text: 'Planen, Schreiben, Überarbeiten, Veröffentlichen. Du kannst jederzeit hin und her springen.' },
  { at: '.baum', view: 'schreiben', title: 'Deine Gliederung', text: 'Kapitel enthalten Szenen. Ein Klick öffnet, ziehen ordnet um, ein Rechtsklick zeigt alles Weitere.' },
  { at: '.blatt', view: 'schreiben', title: 'Hier schreibst du', text: 'Gespeichert wird von selbst. Mit Strg+Eingabe beginnt die nächste Szene.' },
  { at: '.inspektor', view: 'schreiben', title: 'Alles zu dieser Szene', text: 'Worum es geht, wer erzählt, Notizen, Kommentare, frühere Stände und Synonyme.' },
  { at: '.werkzeuge', view: 'codex', title: 'Werkzeuge zum Schritt', text: 'Beim Planen findest du hier Karten, Plot, Zeitleiste und den Codex mit Figuren und Orten. Beim Überarbeiten stehen hier die Schritte der Reihe nach.' },
  { at: '.suchfeld', title: 'Wenn du etwas suchst', text: 'Strg+K findet Szenen, Figuren, Befehle, Einstellungen und die Hilfe.' },
  { at: '.fuss', title: 'Immer im Blick', text: 'Links dein Tagesziel, rechts die letzte Sicherung. Ein Klick darauf zeigt alle früheren Fassungen.' },
];
export const startGuide = () => set({ modal: { name: 'fuehrung' } });
export function Guide() {
  const [i, setI] = useState(0);
  const [r, setR] = useState<DOMRect | null>(null);
  const view = useStore((s) => s.view);
  const s = STOPS[i];
  useEffect(() => { if (s.view && get().view !== s.view) set({ view: s.view }); if (s.at === '.inspektor' && !get().inspector) set({ inspector: 'karte' }); }, [i]); // eslint-disable-line
  useLayoutEffect(() => {
    const f = () => setR(document.querySelector(s.at)?.getBoundingClientRect() ?? null);
    f();
    const a = setTimeout(f, 60);
    const b = setTimeout(f, 350);
    addEventListener('resize', f);
    return () => { clearTimeout(a); clearTimeout(b); removeEventListener('resize', f); };
  }, [i, view]); // eslint-disable-line
  const end = () => { set({ modal: null }); void setPrefs({ fuehrung: true }); };
  const go = (d: number) => (i + d >= STOPS.length ? end() : setI(Math.max(0, i + d)));
  const W = 340;
  const box = r && { left: Math.max(6, r.left - 6), top: Math.max(6, r.top - 6), width: Math.min(innerWidth - 12, r.width + 12), height: Math.min(innerHeight - 12, r.height + 12) };
  // Next to where there is place: right, left, otherwise below or above
  const at = !box ? { left: innerWidth / 2 - W / 2, top: innerHeight / 2 - 100 }
    : box.left + box.width + W + 24 < innerWidth && box.height > 120 ? { left: box.left + box.width + 16, top: Math.min(innerHeight - 230, Math.max(20, box.top + 30)) }
    : box.left - W - 24 > 0 && box.height > 120 ? { left: box.left - W - 16, top: Math.min(innerHeight - 230, Math.max(20, box.top + 30)) }
    : box.top + box.height + 220 < innerHeight ? { left: Math.max(16, Math.min(innerWidth - W - 16, box.left + box.width / 2 - W / 2)), top: box.top + box.height + 14 } : { left: Math.max(16, Math.min(innerWidth - W - 16, box.left + box.width / 2 - W / 2)), top: Math.max(16, box.top - 210) };
  return <div className="fuehrung" role="dialog" aria-modal="true" aria-label={t('Kurze Führung')} onKeyDown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); end(); } else if (e.key === 'ArrowRight') go(1); else if (e.key === 'ArrowLeft') go(-1); }}>
    {box && <div className="licht" style={box} />}
    <div className="fenster schild-f" style={{ ...at, width: W }}><span className="klein leise">{t('{0} von {1}', i + 1, STOPS.length)}</span><h2 aria-live="polite">{t(s.title)}</h2><p>{t(s.text)}</p><div className="zeile" style={{ marginTop: 6 }}><button className="btn leicht" onClick={end}>{t('Beenden')}</button><span className="fuell" />{i > 0 && <button className="btn" onClick={() => go(-1)}>{t('Zurück')}</button>}<button key={i} autoFocus className="btn haupt" onClick={() => go(1)}>{i === STOPS.length - 1 ? t('Fertig') : t('Weiter')}</button></div></div>
  </div>;
}
