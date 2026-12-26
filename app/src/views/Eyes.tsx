import { BookOpenCheck, FileType2, MessageSquare, PencilRuler, Printer, UsersRound } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { api } from '../api';
import { num, t } from '../i18n';
import { find, flushAll, run, set, useStore } from '../store';

/** Andere lesen lassen und alles einsammeln, was zurückkommt. */
export function Eyes() {
  const comments = useStore((s) => s.comments);
  const [ch, setCh] = useState<Record<string, number>>({});
  useEffect(() => { void run(async () => { await flushAll(); setCh(await api('scene.changes')); }); }, []);
  const open = useMemo(() => Object.entries(comments).filter(([, c]: any) => !c.parent && !c.resolved), [comments]);
  const per = useMemo(() => { const m = new Map<string, number>(); open.forEach(([, c]: any) => { if (c.scene && find(c.scene)) m.set(c.scene, (m.get(c.scene) ?? 0) + 1); }); return m; }, [open]);
  const ids = [...new Set([...per.keys(), ...Object.keys(ch).filter((k) => ch[k] && find(k))])];
  const sum = Object.values(ch).reduce((a, b) => a + b, 0);
  const pub = (seite: string) => () => set({ view: 'ausgabe', seite });
  const W: [any, string, string, string, () => void][] = [
    [BookOpenCheck, t('Testleser'), t('Sie bekommen eine Datei von dir, lesen im Browser und schreiben etwas an den Rand. Ohne Konto.'), t('Datei für Testleser'), pub('leser')],
    [FileType2, t('Lektorat mit Word'), t('Du gibst eine Word-Datei ab und holst die Änderungen danach Stelle für Stelle zurück.'), t('Word-Datei ausgeben'), pub('word')],
    [UsersRound, t('Zusammen im Programm'), t('Lektorin oder Co-Autor öffnen dasselbe Buch auf ihrem Rechner, über einen Ordner in eurer Cloud. Du siehst, wer gerade dabei ist.'), t('Gemeinsamen Ordner wählen'), () => set({ modal: { name: 'einstellungen', data: { tab: 'abgleich' } } })],
    [Printer, t('Auf Papier'), t('Normseiten mit breitem Rand zum Anstreichen. Auf Papier sieht man andere Fehler als am Bildschirm.'), t('Normseiten ausgeben'), pub('word')],
  ];
  return (
    <div className="ansicht stapel" style={{ gap: 24 }}>
      <div><h2>{t('Lass andere lesen')}</h2><p className="leise" style={{ maxWidth: '66ch', marginTop: 4 }}>{t('Nach dem zehnten Lesen siehst du deine eigenen Fehler nicht mehr. Such dir zwei bis fünf Menschen, die solche Bücher gern lesen.')}</p></div>
      <div className="augen">{W.map(([I, n, d, b, f]) => <section key={n}><I size={22} style={{ color: 'var(--tinte)' }} aria-hidden /><h3>{n}</h3><p className="leise">{d}</p><button className="btn" onClick={f}>{b}</button></section>)}</div>
      <div className="stapel" style={{ gap: 9, maxWidth: 820 }}><h3>{t('Was zurückgekommen ist')}</h3>
        {!ids.length ? <p className="leise">{t('Noch nichts. Kommentare und Vorschläge erscheinen hier, sobald jemand etwas dazu geschrieben hat.')}</p> : <><p>{[open.length === 1 ? t('1 offener Kommentar') : t('{0} offene Kommentare', num(open.length)), sum === 1 ? t('1 vorgeschlagene Änderung') : t('{0} vorgeschlagene Änderungen', num(sum))].join(', ')}</p>
          <div className="liste">{ids.map((id) => <div key={id} className="eintrag" style={{ cursor: 'default' }}><span className="fuell kurz">{find(id)!.title}</span>{!!per.get(id) && <button className="btn" onClick={() => set({ view: 'schreiben', sel: [id], focus: id, inspector: 'kommentare' })}><MessageSquare size={15} />{t('Kommentare: {0}', per.get(id)!)}</button>}{!!ch[id] && <button className="btn" onClick={() => set({ view: 'schreiben', sel: [id], focus: id, inspector: 'aenderungen' })}><PencilRuler size={15} />{t('Änderungen: {0}', ch[id])}</button>}</div>)}</div></>}
      </div>
    </div>
  );
}
