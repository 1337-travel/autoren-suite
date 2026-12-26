import { useEffect, useRef, useState } from 'react';
import { anteil, groesseVon, layoutOf, setzen, SIZES, sizeOf, vorlagen, type Stand, type Vorlagen } from '../buchseiten';
import { getLang, num, t } from '../i18n';
import { manuscript, put, setPrefs, sumWords, useStore } from '../store';
import { Check, closeModal, F, Modal, Sel } from './kit';

/** Wie dick wird das Buch? Nichts davon ist geschätzt: Jede Zahl kommt aus dem fertigen Satz. */
const VERGLEICH = ['120x190', '125x190', '135x215', '148x210', '152x229'];
export function Umfang() {
  const st = useStore((s) => s.stand) as Stand | undefined;
  const saved = useStore((s) => s.settings.layout) ?? {};
  const mark = useStore((s) => s.prefs.buchseiten) !== false;
  const ro = useStore((s) => s.readOnly);
  const leer = useStore((s) => { const m = manuscript(s.binder); return !m || !sumWords(m); });
  const [v, setV] = useState<Vorlagen | null>(null);
  const [o, setO] = useState<Record<string, number>>({});
  const [busy, setBusy] = useState(false);
  const stop = useRef(false);
  useEffect(() => { void vorlagen().then(setV); return () => { stop.current = true; }; }, []);
  if (!v) return <Modal title={t('So dick wird dein Buch')}><p className="leise">{t('Lade …')}</p></Modal>;
  const l = layoutOf(saved, v.templates);
  const film = l.template === 'drehbuch';
  const S = (p: any) => put('settings', 'layout', p);
  const vergleiche = async () => {
    setBusy(true);
    stop.current = false;
    for (const k of VERGLEICH) {
      if (stop.current) break;
      const z = SIZES.find((x) => x[0] === k)!;
      const r = await setzen({ ...l, width: z[2], height: z[3] }).catch(() => null);
      if (r && !stop.current) setO((q) => ({ ...q, [k]: r.seiten }));
    }
    setBusy(false);
  };
  const most = Math.max(1, ...Object.values(o));
  return <Modal title={t('So dick wird dein Buch')} foot={<><button className="btn" onClick={() => { closeModal(); void import('../store').then((m) => m.set({ view: 'ausgabe', seite: 'druck' })); }}>{t('Seiten ansehen und gestalten')}</button><button className="btn haupt" onClick={closeModal}>{t('Fertig')}</button></>}>
    <div className="stapel" style={{ gap: 20 }}>
      <div className="umfang"><b className="zahl">{st ? num(st.seiten) : leer ? '0' : '…'}</b><div><h3>{t('Buchseiten')}</h3><p className="leise">{st ? t('Größe {0}, Schrift {1} mit {2} Punkt. Dafür setzt das Programm dein ganzes Buch wie für den Druck und zählt die Seiten, mit Titelseite, Impressum und den leeren Seiten dazwischen.', groesseVon(l), l.font, String(l.size).replace('.', ',')) : leer ? t('Sobald du etwas geschrieben hast, stehen hier die Seiten deines gedruckten Buchs.') : t('Setze dein Buch …')}</p></div></div>
      {!film && <div className="zeile"><div className="fuell"><F l={t('Buchgröße')}><Sel v={sizeOf(l)?.[0] ?? ''} disabled={ro} on={(x) => { const z = SIZES.find((y) => y[0] === x); if (z) { setO({}); void S({ eigene: { ...(saved.eigene ?? {}), width: z[2], height: z[3] } }); } }} o={[...(sizeOf(l) ? [] : [['', groesseVon(l)] as [string, string]]), ...SIZES.map((z) => [z[0], t(z[1])] as [string, string])]} /></F></div>
        <div className="fuell"><F l={t('Gestaltung')}><Sel v={saved.vorlage ?? v.templates[0].id} disabled={ro} on={(x) => { setO({}); const { width, height } = saved.eigene ?? {}; void S({ vorlage: x, eigene: width ? { width, height } : {} }); }} o={v.templates.filter((x) => !['drehbuch', 'screenplay'].includes(x.id)).map((x) => [x.id, t(x.name)])} /></F></div></div>}
      {!film && <div className="stapel" style={{ gap: 8 }}><div className="zeile"><b className="fuell">{t('Dasselbe Buch in anderen Größen')}</b><button className="btn" disabled={busy || !st} onClick={() => void vergleiche()}>{busy ? t('Setze …') : t('Vergleichen')}</button></div>
        {Object.keys(o).length > 0 && <div className="umfang-reihen">{VERGLEICH.filter((k) => o[k]).map((k) => { const z = SIZES.find((x) => x[0] === k)!; return <div key={k}><span>{t(z[1])}</span><i style={{ width: `${(o[k] / most) * 100}%` }} aria-current={sizeOf(l)?.[0] === k || undefined} /><b className="zahl">{num(o[k])}</b></div>; })}</div>}</div>}
      {!leer && <table className="tabelle"><tbody>
        <tr><td>{t('Wörter')}</td><td className="zahl">{st ? num(st.woerter) : '…'}</td><td className="klein leise">{t('Alles, was gedruckt wird, mit Überschriften, Vor- und Nachwort')}</td></tr>
        <tr><td>{t('Zeichen')}</td><td className="zahl">{st ? num(st.zeichen) : '…'}</td><td className="klein leise">{t('Mit Leerzeichen')}</td></tr>
        <tr><td>{t('Normseiten')}</td><td className="zahl">{st ? num(st.norm) : '…'}</td><td className="klein leise">{t('30 Zeilen zu 60 Zeichen, ausgezählt. Danach rechnen Verlage und Lektorate ab.')}</td></tr>
        <tr><td>{t('Wörter je Buchseite')}</td><td className="zahl">{st ? num(Math.round((st.chars ? st.woerter : 0) / Math.max(1, st.text))) : '…'}</td><td className="klein leise">{t('Bei deiner Gestaltung')}</td></tr>
      </tbody></table>}
      <div className="stapel" style={{ gap: 8 }}><Check l={t('Beim Schreiben am Rand zeigen, wo eine Buchseite beginnt')} v={mark} on={(x) => setPrefs({ buchseiten: x })} />
        {st && st.zeile > 0 && !film && <div className="zeile"><span className="fuell klein leise">{t('Das Blatt beim Schreiben ist endlos und meist breiter als ein Buch. Du kannst die Zeilen so lang machen wie im Druck.')}</span><button className="btn" onClick={() => setPrefs({ width: Math.round(st.zeile) })}>{t('Zeilen wie im Buch')}</button></div>}</div>
    </div>
  </Modal>;
}
export const seitenText = (st: Stand | undefined, ids: string[], chars: number) => {
  if (!st) return '';
  const r = ids.length === 1 ? st.von[ids[0]] : undefined;
  if (r) return r[0] === r[1] ? (getLang() === 'en' ? `page ${num(r[0])}` : t('Seite {0}', num(r[0]))) : t('Seite {0} bis {1}', num(r[0]), num(r[1]));
  const n = anteil(st, chars);
  return n < 1 ? t('unter 1 Seite') : t('rund {0} Seiten', num(Math.round(n)));
};
