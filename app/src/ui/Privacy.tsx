import { useEffect, useState } from 'react';
import { api } from '../api';
import { num, t } from '../i18n';
import { run, setPrefs, toast, useStore } from '../store';
import { target } from '../target';
import { Check } from './kit';
import { UPDATES_IM_NETZ } from './Update';

/** Jede Verbindung, die das Programm aufbauen kann, mit Zustand und Schalter. */
export function Privacy() {
  const p = useStore((s) => s.prefs);
  const s = useStore((x) => x.settings);
  const open = useStore((x) => !!x.path);
  const sync = useStore((x) => x.sync);
  const [log, setLog] = useState<any>(null);
  useEffect(() => { if (open) void run(async () => setLog(await api('log.read'))); }, [open]);
  const L: [string, boolean, string, string][] = [
    [t('Nach Updates suchen'), UPDATES_IM_NETZ && p.updates !== false, UPDATES_IM_NETZ ? t('Einmal am Tag. Übertragen werden nur Version und Betriebssystem.') : t('Gibt es erst, wenn das Programm veröffentlicht ist.'), UPDATES_IM_NETZ ? 'programm' : ''],
    [t('Wörterbuch laden'), p.woerterbuch === true, t('Ein einziges Mal, wenn du die Rechtschreibung einschaltest. Es kommt von GitHub oder jsDelivr, danach prüft dein Rechner allein.'), 'pruefung'],
    [t('Abgleich zwischen Geräten'), sync, t('Nur verschlüsselte Pakete, in den Ordner, den du wählst.'), 'abgleich'],
    [t('LanguageTool'), !!p.lt_url, t('Nur, wenn du eine Adresse einträgst. Dann geht der geprüfte Text an diesen Server.'), 'pruefung'],
    [t('Browser-Erweiterung'), !!p.bruecke, t('Nimmt Webseiten aus deinem Browser an. Bleibt auf deinem Rechner.'), ''],
    [t('Handy im WLAN'), false, t('Nur, solange das Fenster dafür offen ist, und nur in deinem eigenen Netz.'), ''],
    [t('Schriften holen'), !!p.netz?.schriften, t('Nur, wenn du eine Schrift antippst oder holst. Die Datei kommt von GitHub oder jsDelivr, übertragen wird nur ihr Name.'), 'schriften'],
    [t('Bücher holen'), !!p.netz?.buecher, t('Nur, wenn du die Bücherliste oder ein Buch holst. Es kommt von Project Gutenberg, GitHub (ELTeC) oder DraCor. Dein Text wird nie mitgeschickt.'), 'bibliothek'],
    [t('Webseiten für die Recherche speichern'), false, t('Nur auf Klick, und nur die Seite, die du angibst.'), ''],
  ];
  const total = (log?.days ?? []).reduce((a: any, d: any) => ({ typed: a.typed + d.typed, pasted: a.pasted + d.pasted }), { typed: 0, pasted: 0 });
  const proof = () => run(async () => {
    const f = await target('pdf', ` ${t('Schreibnachweis')}`);
    if (!f) return;
    await api('log.report', { path: f, words: { title: t('Schreibnachweis'), sub: t('Wie dieses Buch entstanden ist, aufgezeichnet auf dem Rechner der Autorin oder des Autors'), book: t('Buch'), author: t('Autorin oder Autor'), first: t('Erster Schreibtag'), last: t('Letzter Schreibtag'), days: t('Tage mit Text'), time: t('Schreibzeit'), typed: t('Getippte Zeichen'), pasted: t('Eingefügte Zeichen'), deleted: t('Wieder gelöschte Zeichen'), share: t('Anteil getippt'), words: t('Wörter im Manuskript'), hash: t('Prüfsumme des Manuskripts (SHA-256)'), course: t('Umfang im Verlauf'), daily: t('Tag für Tag'), day: t('Tag'), big: t('Größere Einfügungen'), note: t('Das Protokoll wird beim Schreiben Tag für Tag fortgeschrieben, jeder Tag enthält die Prüfsumme des Tages davor. Es enthält keinen Text aus dem Buch. Es ist ein Beleg, kein Beweis: Wer das Programm verändert, könnte es fälschen.'), chain: t('Kette der Tage'), ok: t('lückenlos'), broken: t('unterbrochen am {0}'), h: t('Std.'), min: t('Min.') } });
    toast(t('Gespeichert: {0}', f.split(/[\\/]/).pop()!));
  });
  return <>
    <p>{t('Dein Text liegt nur auf deinem Rechner. Das Programm hat kein Konto, zählt nichts mit und schickt keine Berichte. Das hier sind alle Verbindungen, die es überhaupt aufbauen kann:')}</p>
    <div className="liste">{L.map(([n, on, d, tab]) => <div key={n} className="eintrag" style={{ cursor: 'default', alignItems: 'start' }}><span className="marke" data-ok={on} aria-hidden>{on ? '✓' : ''}</span><div className="fuell"><b>{n}</b> <span className="klein leise">{on ? t('eingeschaltet') : t('aus')}</span><div className="klein leise">{d}</div></div>{tab && <button className="btn klein" onClick={() => dispatchEvent(new CustomEvent('reiter', { detail: tab }))}>{t('Ändern')}</button>}</div>)}</div>
    <h3>{t('Schreibprotokoll')}</h3>
    <p className="leise">{t('Hält fest, wie viel du tippst, einfügst und löschst, aber nie, was. Daraus wird auf Wunsch ein Nachweis, dass ein Mensch dieses Buch geschrieben hat.')}</p>
    <Check l={t('Schreibprotokoll führen')} v={p.protokoll !== false} on={(v) => setPrefs({ protokoll: v })} />
    {open && log && <><p>{log.days.length ? t('{0} Tage, {1} Zeichen getippt, {2} eingefügt.', num(log.days.length), num(total.typed), num(total.pasted)) : t('Noch nichts aufgezeichnet.')}</p><button className="btn" style={{ justifySelf: 'start' }} disabled={!log.days.length} onClick={() => void proof()}>{t('Schreibnachweis als PDF')}</button></>}
    {!open && <p className="klein leise">{t('Den Nachweis gibst du aus, während das Buch offen ist.')}</p>}
    {!!s && <span hidden />}
  </>;
}
