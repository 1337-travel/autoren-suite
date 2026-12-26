import { Globe } from 'lucide-react';
import { t } from '../i18n';
import { useStore } from '../store';
import { allow } from '../laeden';

/** Einmalige Frage, bevor ein Laden ins Internet geht. */
export function NetzFrage({ was, hosts, text }: { was: 'schriften' | 'buecher'; hosts: string[]; text: string }) {
  const ok = useStore((s) => s.prefs.netz?.[was] === true);
  if (ok) return null;
  return <div className="netzfrage" role="group" aria-label={t('Erlaubnis fürs Internet')} id="netzfrage"><Globe size={20} aria-hidden /><div className="fuell"><b>{t('Darf das Programm dafür ins Internet?')}</b><p>{text} {t('Es spricht dann mit {0}. Diese Rechner sehen deine IP-Adresse, aber nichts aus deinem Buch.', hosts.join(', '))}</p></div><button className="btn haupt" onClick={() => void allow(was)}>{t('Erlauben')}</button></div>;
}
/** Ohne Erlaubnis geklickt: zur Frage führen statt still nichts zu tun. */
export function askNet() {
  const e = document.getElementById('netzfrage');
  if (!e) return;
  e.scrollIntoView({ block: 'nearest' });
  e.classList.remove('ruf');
  void e.offsetWidth;
  e.classList.add('ruf');
  e.querySelector('button')?.focus();
}
