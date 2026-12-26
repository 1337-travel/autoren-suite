import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { getLang, num, t } from '../i18n';
import { chapterName, create, find, flushAll, get, manuscript, project, refresh, reloadScenes, run, scenes, set, sumWords, toast } from '../store';
import { closeModal, Modal } from './kit';
import { Qr } from './Qr';

/** The book in simple form for the mobile phone: chapters, scenes, paragraphs. */
async function book() {
  await flushAll();
  const l = scenes(get().binder).filter((n) => ['scene', 'front', 'back'].includes(n.kind));
  const docs = await api<Record<string, any>>('scene.nodes', { ids: l.map((n) => n.id) });
  const paras = (d: any): string[] => { const o: string[] = []; const w = (n: any) => { if (['paragraph', 'heading', 'verse', 'message', 'screenplay', 'code_block'].includes(n.type)) { const x = (n.content ?? []).map((c: any) => (c.type === 'text' ? c.text : c.type === 'hard_break' ? '\n' : '')).join(''); if (x.trim()) o.push(x); } else (n.content ?? []).forEach(w); }; w(d ?? {}); return o; };
  const ch: { title: string; scenes: any[] }[] = [];
  for (const n of l) { const c = chapterName(n.id) || n.title; if (ch.at(-1)?.title !== c) ch.push({ title: c, scenes: [] }); ch.at(-1)!.scenes.push({ id: n.id, title: n.title || t('Ohne Titel'), words: n.words, text: paras(docs[n.id]) }); }
  const m = manuscript();
  return { title: project().title ?? '', words: m ? sumWords(m) : 0, focus: get().focus, chapters: ch };
}
const para = (x: string) => ({ type: 'paragraph', content: [{ type: 'text', text: x }] });
const lines = (x: string) => x.split(/\n+/).map((y) => y.trim()).filter(Boolean);
/** What came from the cell phone, put it in the book: Notes in the folder "From Mobile Phone," text to the end of the scene. */
async function place(items: { kind: string; text: string; scene?: string }[]) {
  for (const x of items) {
    const n = x.kind === 'text' ? find(x.scene) : null;
    if (n && !n.trashed) {
      await flushAll();
      const d = await api('scene.node', { id: n.id });
      const old = (d.content ?? []).filter((c: any) => c.type !== 'paragraph' || c.content?.length);
      await api('scene.set', { id: n.id, doc: { ...d, content: [...old, ...lines(x.text).map(para)] }, label: t('Vom Handy') });
      await refresh();
      reloadScenes([n.id]);
      toast(t('Vom Handy an „{0}“ angehängt', n.title));
      continue;
    }
    let f = get().binder.find((b) => b.kind === 'folder' && !b.trashed && b.vomHandy)?.id;
    const was = { sel: get().sel, focus: get().focus };
    f ??= await create('folder', null, t('Vom Handy'), undefined, { vomHandy: true });
    const id = f && (await create('note', f, lines(x.text)[0]?.slice(0, 60) || t('Notiz')));
    if (id) await api('scene.set', { id, doc: { type: 'doc', content: lines(x.text).map(para) }, label: t('Vom Handy') });
    await refresh();
    set(was);
    toast(t('Notiz vom Handy angekommen'));
  }
}
export function Phone() {
  const [url, setUrl] = useState('');
  const [on, setOn] = useState(false);
  const [n, setN] = useState(0);
  const busy = useRef(false);
  useEffect(() => {
    let off = false;
    const local = location.search.includes('test');
    void run(async () => {
      const r = await api('phone.start', { local, book: await book(), words: { lang: getLang(), notiz: t('Notiz'), weiter: t('Weiterschreiben'), lesen: t('Lesen'), woerter: t('Wörter'), da: t('Verbunden'), weg: t('Rechner nicht erreichbar'), wartet: t('{0} warten'), ablegen: t('In die Notizen legen'), anhaengen: t('An die Szene anhängen'), angekommen: t('Angekommen'), spaeter: t('Gemerkt. Geht hinaus, sobald der Rechner erreichbar ist.'), notizhilfe: t('Was ist dir eingefallen? Mit dem Mikrofon auf der Tastatur kannst du auch diktieren.'), weiterhilfe: t('Hier weiterschreiben …'), szene: t('Szene'), alle: t('Alle Kapitel') } });
      if (off) return void api('phone.stop');
      setUrl(r.url);
    });
    const h = setInterval(async () => {
      if (busy.current) return;
      busy.current = true;
      try { const r = await api('phone.take'); setOn(r.connected); if (r.items.length) { await place(r.items); setN((x) => x + r.items.length); await api('phone.book', { book: await book() }); } } catch { /* next time */ } finally { busy.current = false; }
    }, 2500);
    return () => { off = true; clearInterval(h); void api('phone.take').then((r) => place(r.items)).finally(() => api('phone.stop')); };
  }, []);
  return <Modal title={t('Handy verbinden')} foot={<button className="btn haupt" onClick={closeModal}>{t('Beenden')}</button>}><div className="stapel">
    <p>{t('Richte die Kamera deines Handys auf den Code. Es öffnet sich eine Seite, auf der du dein Buch liest, Notizen ablegst und an einer Szene weiterschreibst.')}</p>
    <div style={{ display: 'grid', placeItems: 'center', gap: 12, padding: 8 }}>{url ? <Qr text={url} size={230} /> : <p className="leise">{t('Moment …')}</p>}<span className="zeile"><span className="punkt" style={{ background: on ? 'var(--gruen)' : 'var(--leise)' }} />{on ? t('Handy ist verbunden') : t('Warte auf dein Handy')}{n > 0 && `, ${t('{0} Beiträge angekommen', num(n))}`}</span></div>
    <p className="klein leise">{t('Beide Geräte müssen im selben WLAN sein. Fragt Windows, ob das Programm im Netzwerk erreichbar sein darf, erlaube es für private Netzwerke. Der Zugang gilt nur, solange dieses Fenster offen ist, und nur mit diesem Code. Benutze ihn nicht in einem fremden WLAN.')}</p>
    {url && <button className="btn leicht klein" style={{ justifySelf: 'start' }} onClick={() => run(async () => { await navigator.clipboard.writeText(url); toast(t('Kopiert')); })}>{t('Adresse kopieren')}</button>}
  </div></Modal>;
}
