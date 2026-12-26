import { useEffect, useState } from 'react';
import { X } from 'lucide-react';
import { chord, COMMANDS, keyLabel, ownKeys, viewCommands, type Command } from '../commands';
import { t } from '../i18n';
import { setPrefs, useStore } from '../store';
import { IB } from './kit';

/** Fixed abbreviations of the editor that cannot be killed. */
export const KEYS: [string, string][] = [
  ['Strg+Eingabe', 'Neue Szene hinter der aktuellen'], ['Strg+K, Strg+P', 'Suche für alles: Szenen, Figuren, Befehle, Einstellungen'], ['Strg+B, I, U', 'Fett, kursiv, unterstrichen'], ['Strg+Umschalt+K', 'Kapitälchen'], ['Strg+Umschalt+H', 'Hervorheben'], ['Strg+Alt+1, 2, 3, 0', 'Überschriften, Absatz'],
  ['Strg+Umschalt+Leertaste', 'Geschütztes Leerzeichen'], ['Alt+Links, Alt+Rechts', 'Zurück und vor, wie im Browser'], ['Alt+Hoch, Alt+Runter', 'Beim Überarbeiten: vorige und nächste Stelle'], ['Tab', 'Drehbuch: nächste Absatzart'], ['***', 'Szenentrenner (am Zeilenanfang)'], ['Esc', 'Schließen, ablenkungsfreien Modus verlassen'],
];
const TAKEN = ['Strg+B', 'Strg+I', 'Strg+U', 'Strg+Z', 'Strg+Y', 'Strg+C', 'Strg+V', 'Strg+X', 'Strg+A', 'Strg+K', 'Strg+P', 'Strg+Eingabe', 'Strg+Umschalt+K', 'Strg+Umschalt+H', 'Strg+Umschalt+X', 'Strg+Umschalt+Z'];
/** All abbreviations at a glance, each command can be certified with its own abbreviation. */
export function Keys() {
  useStore((s) => s.prefs.kuerzel);
  const own = ownKeys();
  const [q, setQ] = useState('');
  const [on, setOn] = useState<string | null>(null);
  const [bad, setBad] = useState('');
  const all: Command[] = [...COMMANDS, ...viewCommands()];
  useEffect(() => {
    if (!on) return;
    const f = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') return setOn(null);
      const c = chord(e);
      if (!c) return;
      // Without Ctrl or Alt, the abbreviation would trigger when writing
      if (!/^F\d+$/.test(c.split('+').at(-1)!) && !/^(Strg|Alt)\+/.test(c)) return setBad(t('Nimm Strg oder Alt dazu, sonst löst es beim Schreiben aus.'));
      if (TAKEN.includes(c)) return setBad(t('{0} gehört fest zum Schreiben.', keyLabel(c)));
      const other = all.find((x) => x.id !== on && (own[x.id] ?? x.keys) === c);
      if (other) return setBad(t('{0} ist schon vergeben: {1}', keyLabel(c), t(other.name)));
      void setPrefs({ kuerzel: { ...own, [on]: c } });
      setOn(null);
      setBad('');
    };
    addEventListener('keydown', f, true);
    return () => removeEventListener('keydown', f, true);
  });
  const list = all.filter((x) => !q || `${t(x.name)} ${x.also ? t(x.also) : ''} ${own[x.id] ?? x.keys ?? ''}`.toLowerCase().includes(q.toLowerCase()));
  return <>
    <input value={q} placeholder={t('Befehl oder Taste suchen')} aria-label={t('Befehl oder Taste suchen')} onChange={(e) => setQ(e.target.value)} />
    {bad && <p role="alert" style={{ color: 'var(--rot)' }}>{bad}</p>}
    <div className="tasten">{list.map((x) => { const k = own[x.id] ?? x.keys; return <div key={x.id}><span className="fuell">{t(x.name)}</span>{on === x.id ? <b style={{ color: 'var(--tinte)' }}>{t('Tasten drücken, Esc bricht ab')}</b> : <button className="btn" title={t('Kürzel ändern')} aria-label={`${t('Kürzel ändern')}: ${t(x.name)}, ${k ? keyLabel(k) : t('festlegen')}`} onClick={() => { setBad(''); setOn(x.id); }}>{k ? <kbd>{keyLabel(k)}</kbd> : <span className="leise klein">{t('festlegen')}</span>}</button>}{own[x.id] ? <IB title={t('Eigenes Kürzel entfernen')} onClick={() => { const { [x.id]: _x, ...rest } = own; void _x; void setPrefs({ kuerzel: rest }); }}><X size={14} /></IB> : <span style={{ width: 32 }} />}</div>; })}</div>
    <h3>{t('Beim Schreiben')}</h3><table className="fakten"><tbody>{KEYS.map(([k, l]) => <tr key={k}><th><kbd>{k.split(', ').map(keyLabel).join(', ')}</kbd></th><td>{t(l)}</td></tr>)}</tbody></table>
  </>;
}
