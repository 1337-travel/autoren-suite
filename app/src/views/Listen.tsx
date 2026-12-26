import { useEffect, useRef, useState } from 'react';
import { api, pick, showInFolder } from '../api';
import { num, t } from '../i18n';
import { te } from '../meldungen';
import { flushAll, get, put, run, toast, useStore, walk } from '../store';
import { Check, F, Head } from '../ui/kit';
import { VoicePick } from '../ui/Dialogs';
import * as tts from '../editor/tts';

type Job = { run: boolean; done: number; all: number; files: string[]; dir: string; error: string | null };
/** Das Buch zum Anhören: Kapitel als MP3, gesprochen von der mitgelieferten Stimme. Zum Prüfen unterwegs, nicht als fertiges Hörbuch. */
export function Listen() {
  const binder = useStore((s) => s.binder);
  const lang = useStore((s) => s.settings.project?.lang) ?? 'de';
  const r = useStore((s) => s.settings.hoeren) ?? {};
  useStore((s) => s.prefs.stimme);
  const b = tts.useBuiltin();
  const [j, setJ] = useState<Job | null>(null);
  const began = useRef(0);
  const ch: [string, string, number][] = [];
  walk(binder, (n) => { if (n.trashed) return false; if (['chapter', 'front', 'back'].includes(n.kind)) { let w = 0; walk([n], (x) => { if (x.trashed || x.compile === false) return false; w += x.words; }); ch.push([n.id, n.title, w]); return false; } });
  const pickd: string[] = (r.chapters ?? []).filter((i: string) => ch.some((c) => c[0] === i));
  const words = ch.filter((c) => !pickd.length || pickd.includes(c[0])).reduce((a, c) => a + c[2], 0);
  // 150 Wörter in der Minute, so schnell liest auch ein Hörbuchsprecher
  const min = Math.max(1, Math.round(words / 150 / (get().prefs.tempo ?? 1)));
  useEffect(() => {
    let off = false;
    const look = async () => { const x = await api<Job>('voice.progress').catch(() => null); if (off || !x) return; setJ((o) => { if (o?.run && !x.run) x.error ? toast(te(x.error), 'fehler') : x.files.length && toast(x.files.length === 1 ? t('Hördatei gespeichert') : t('{0} Hördateien gespeichert', x.files.length)); return x; }); };
    void look();
    const i = setInterval(look, 700);
    return () => { off = true; clearInterval(i); };
  }, []);
  const voice = tts.suiteVoice(lang);
  const go = async () => {
    await flushAll();
    const d = await pick({ mode: 'folder', title: t('Wohin sollen die Hördateien?') });
    if (d && (await run(() => api('voice.book', { dir: d, ids: pickd, voice })))) { began.current = Date.now(); setJ(await api('voice.progress')); }
  };
  const part = j?.all ? j.done / j.all : 0;
  const left = began.current && part > 0.03 ? Math.ceil(((Date.now() - began.current) / part) * (1 - part) / 6e4) : 0;
  if (!b.ready) return <div className="leer"><p>{t('Die eingebaute Stimme fehlt in dieser Installation.')}</p></div>;
  return <div className="ansicht"><div className="stapel" style={{ maxWidth: 620 }}>
    <Head h={t('Hör dir dein Buch an')} p={t('Eine Computerstimme spricht deine Kapitel als MP3-Dateien. Nimm sie auf dem Handy mit und hör unterwegs, wo es noch holpert.')} />
    <VoicePick />
    {!voice && <p className="klein" style={{ color: 'var(--rot)' }}>{t('Hördateien gibt es nur mit einer mitgelieferten Stimme. Bitte wähle oben eine aus.')}</p>}
    <fieldset className="stapel" style={{ gap: 2, border: 0, padding: 0, margin: 0 }}><legend className="etikett">{t('Kapitel')}</legend>
      <Check l={t('Das ganze Buch')} v={!pickd.length} on={(v) => v && put('settings', 'hoeren', { chapters: [] })} />
      <div style={{ maxHeight: 260, overflow: 'auto', paddingLeft: 24 }}>{ch.map(([id, n]) => <Check key={id} l={n || t('Ohne Titel')} v={pickd.includes(id)} on={(v) => put('settings', 'hoeren', { chapters: v ? [...pickd, id] : pickd.filter((x) => x !== id) })} />)}</div></fieldset>
    <p className="klein leise">{!words ? t('Hier steht noch kein Text.') : min < 90 ? t('{0} Wörter, etwa {1} min zum Hören.', num(words), num(min)) : t('{0} Wörter, etwa {1} Stunden zum Hören.', num(words), num(Math.round(min / 60)))}</p>
    {j?.run ? <div className="stapel" style={{ gap: 6 }} role="status"><div className="balken" style={{ width: '100%', height: 8 }}><i style={{ width: `${Math.round(part * 100)}%` }} /></div><div className="zeile"><span className="fuell klein">{t('{0} % fertig, {1} Dateien gespeichert.', Math.round(part * 100), j.files.length)}{left > 0 ? ` ${t('Noch etwa {0} Minuten.', left)}` : ''} {t('Du kannst weiterschreiben.')}</span><button className="btn" onClick={() => run(() => api('voice.cancel'))}>{t('Abbrechen')}</button></div></div>
      : <div className="zeile"><button className="btn haupt" disabled={!voice || !words} onClick={go}>{t('Hördateien speichern')}</button></div>}
    {!j?.run && !!j?.files.length && <F l={t('Zuletzt gespeichert in')}><div className="zeile"><input readOnly value={j.dir} /><button className="btn" onClick={() => void showInFolder(`${j.dir}/${j.files[0]}`)}>{t('Im Ordner zeigen')}</button></div></F>}
    <p className="klein leise">{t('Gedacht zum Prüfen. Willst du eine Aufnahme veröffentlichen, musst du dazusagen, dass eine Computerstimme spricht. Frag vorher beim Händler, ob er das annimmt.')}</p>
  </div></div>;
}
