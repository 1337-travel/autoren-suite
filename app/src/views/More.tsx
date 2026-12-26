import { ArrowDown, ArrowUp, Plus, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, mediaFile } from '../api';
import { t } from '../i18n';
import { project, put, run, toast, useStore } from '../store';
import { Check, Edit, F, IB, Sel, Head } from '../ui/kit';
import { Pic } from './Codex';

export const SHOPS: [string, string][] = [['kindle', 'Amazon'], ['tolino', 'tolino'], ['apple', 'Apple Books'], ['kobo', 'Kobo'], ['generisch', 'Alle anderen']];
type Book = { title: string; subtitle?: string; series?: string; nr?: string; blurb?: string; cover?: string; isbn?: string; links?: Record<string, string> };
/** One entry per dealer. At Amazon, the ten-digit ASIN is sufficient. */
function Links({ v, on }: { v: Record<string, string>; on: (v: Record<string, string>) => void }) {
  return <div className="stapel" style={{ gap: 6 }}>{SHOPS.map(([k, n]) => <label key={k} className="zeile"><span className="klein" style={{ width: 96, flex: 'none' }}>{t(n)}</span><Edit value={v[k]} placeholder={k === 'kindle' ? t('ASIN oder Link') : k === 'generisch' ? t('ein Link, der zu jedem Laden führt') : 'https://…'} aria-label={t(n)} onSave={(x) => on({ ...v, [k]: x.trim() })} /></label>)}</div>;
}
function Shown({ n }: { n: any }): any {
  if (n.type === 'text') { let r: any = n.text; for (const m of n.marks ?? []) r = m.type === 'strong' ? <b>{r}</b> : m.type === 'link' ? <a title={m.attrs.href} href={m.attrs.href} onClick={(e) => e.preventDefault()}>{r}</a> : r; return r; }
  if (n.type === 'image') return <Pic sha={n.attrs.src} alt={n.attrs.alt} size={90} />;
  const c = (n.content ?? []).map((x: any, i: number) => <Shown key={i} n={x} />);
  return n.type === 'heading' ? <h4 style={{ marginTop: 10 }}>{c}</h4> : <p style={{ margin: '0 0 7px' }}>{c}</p>;
}
/** Further books, reviews and newsletters as a page in the book, in the e-book with the links of the respective dealer. */
export function More() {
  const m = useStore((s) => s.settings.mehr) ?? {};
  const S = (k: string, v: unknown) => put('settings', 'mehr', { [k]: v });
  const books: Book[] = m.books ?? [];
  const [open, setOpen] = useState<number | null>(null);
  const [shop, setShop] = useState('kindle');
  const [see, setSee] = useState<{ title: string; kind: string; node: any }[]>([]);
  useEffect(() => { const h = setTimeout(() => run(async () => setSee(await api('export.more', { store: shop === 'druck' ? undefined : shop }))), 250); return () => clearTimeout(h); }, [JSON.stringify(m), shop]); // eslint-disable-line
  const B = (i: number, p: Partial<Book>) => S('books', books.map((b, j) => (j === i ? { ...b, ...p } : b)));
  const swap = (i: number, j: number) => { const b = [...books]; [b[i], b[j]] = [b[j], b[i]]; void S('books', b); setOpen(null); };
  const take = () => run(async () => {
    const l = (await api<any[]>('series.list')).map((x, i) => ({ ...x, nr: String(i + 1) })).filter((x) => !x.here && !x.error && x.title);
    const add = l.filter((x) => !books.some((b) => b.title === x.title)).map((x) => ({ title: x.title, subtitle: x.subtitle ?? '', series: m.series ?? '', nr: x.nr, blurb: x.blurb ?? '', isbn: x.isbn ?? '', links: x.links ?? {} }));
    if (!add.length) return toast(l.length ? t('Alle Bände der Reihe stehen schon da.') : t('Dieses Buch gehört noch zu keiner Reihe. Verbinde die Bände im Projektmenü unter „Buchreihe …“.'));
    await S('books', [...books, ...add]);
    if (!m.place || m.place === 'aus') await S('place', 'hinten');
  });
  const place = m.place ?? 'aus';
  const missing = shop === 'druck' ? [] : books.filter((b) => b.title && !b.links?.[shop] && !b.links?.generisch);
  return <div className="ansicht"><Head h={t('Weitere Bücher')} p={t('Leser, die gerade fertig sind, greifen am ehesten zum nächsten Buch. Diese Seite entsteht bei jeder Ausgabe neu und zeigt im E-Book nur die Links des jeweiligen Händlers, denn fremde Links lehnen die Läden ab.')} /><div style={{ display: 'grid', gridTemplateColumns: 'minmax(320px, 520px) minmax(260px, 400px)', gap: 44 }}>
    <div className="stapel">
      <F l={t('Seite „Weitere Bücher“')}><Sel v={place} on={(v) => S('place', v)} o={[['aus', t('Nicht ins Buch')], ['hinten', t('Hinten im Buch')], ['vorn', t('Vorn, nur die Titel')], ['beide', t('Vorn die Titel, hinten ausführlich')]]} /></F>
      {place !== 'aus' && <>
        <F l={t('Überschrift')}><Edit value={m.heading} placeholder={t('ergibt sich von selbst')} onSave={(v) => S('heading', v)} /></F>
        <Check l={t('Um eine Bewertung bitten')} v={!!m.review} on={(v) => S('review', v)} />
        <div className="zeile"><F l={t('Newsletter oder Website')}><Edit value={m.news} placeholder="https://…" onSave={(v) => S('news', v.trim())} /></F><F l={t('Text davor')}><Edit value={m.news_text} placeholder={t('Nachricht bekommen, wenn ein neues Buch erscheint:')} onSave={(v) => S('news_text', v)} /></F></div>
      </>}
      <details open={!!m.review}><summary>{t('Links zu diesem Buch')}</summary><div className="stapel" style={{ paddingTop: 8 }}><p className="klein leise">{t('Für die Bitte um eine Bewertung und damit andere Bände der Reihe hierher verweisen können.')}</p><Links v={m.own ?? {}} on={(v) => S('own', v)} /></div></details>
      <h3>{t('Bücher')}</h3>
      <div className="stapel" style={{ gap: 8 }}>{books.map((b, i) => <div key={i} className="karte-rand" style={{ border: '1px solid var(--linie)', borderRadius: 6, padding: '8px 12px', background: 'var(--blatt)' }}>
        <div className="zeile"><button className="btn leicht fuell" style={{ justifyContent: 'start', fontWeight: 600 }} aria-expanded={open === i} onClick={() => setOpen(open === i ? null : i)}>{b.title || t('Ohne Titel')}</button><IB title={t('Nach oben')} disabled={!i} onClick={() => swap(i, i - 1)}><ArrowUp size={15} /></IB><IB title={t('Nach unten')} disabled={i === books.length - 1} onClick={() => swap(i, i + 1)}><ArrowDown size={15} /></IB><IB title={t('Buch entfernen')} onClick={() => { setOpen(null); void S('books', books.filter((_, j) => j !== i)); }}><X size={15} /></IB></div>
        {open === i && <div className="stapel" style={{ paddingTop: 10 }}>
          <F l={t('Titel')}><Edit value={b.title} onSave={(v) => B(i, { title: v })} /></F><F l={t('Untertitel')}><Edit value={b.subtitle} onSave={(v) => B(i, { subtitle: v })} /></F>
          <div className="zeile"><F l={t('Reihe')}><Edit value={b.series} onSave={(v) => B(i, { series: v })} /></F><F l={t('Band')}><Edit value={b.nr} onSave={(v) => B(i, { nr: v })} /></F><F l="ISBN"><Edit value={b.isbn} onSave={(v) => B(i, { isbn: v })} /></F></div>
          <F l={t('Ein paar Sätze zum Buch')}><Edit area rows={3} value={b.blurb} onSave={(v) => B(i, { blurb: v })} /></F>
          <div className="zeile">{b.cover && <Pic sha={b.cover} alt="" size={64} />}<label className="btn">{b.cover ? t('Anderes Titelbild') : t('Titelbild wählen')}<input type="file" hidden accept="image/png,image/jpeg" onChange={async (x) => { const f = x.target.files?.[0]; const r = f && (await run(() => mediaFile(f))); if (r) void B(i, { cover: r.sha }); }} /></label>{b.cover && <button className="btn" onClick={() => B(i, { cover: '' })}>{t('Entfernen')}</button>}</div>
          <Links v={b.links ?? {}} on={(v) => B(i, { links: v })} />
        </div>}
      </div>)}</div>
      <div className="zeile"><button className="btn" onClick={() => { void S('books', [...books, { title: '', links: {} }]); setOpen(books.length); if (place === 'aus') void S('place', 'hinten'); }}><Plus size={15} />{t('Buch hinzufügen')}</button><button className="btn" onClick={take}>{t('Bände der Reihe übernehmen')}</button></div>
    </div>
    <div className="stapel" style={{ alignContent: 'start' }}>
      <h3>{t('So steht es im Buch')}</h3>
      <Sel v={shop} on={setShop} aria-label={t('Fassung')} o={[...SHOPS.map(([k, n]) => [k, `E-Book: ${t(n)}`] as [string, string]), ['druck', t('Gedrucktes Buch')]]} />
      {place === 'aus' ? <p className="leise">{t('Die Seite ist ausgeschaltet.')}</p> : !see.length ? <p className="leise">{t('Noch nichts einzusetzen.')}</p> : see.map((u, i) => <div key={i} className="mehr-seite" style={{ background: 'var(--blatt)', border: '1px solid var(--linie)', borderRadius: 4, padding: '20px 24px', fontFamily: 'var(--text-font)', lineHeight: 1.5 }}><h3 style={{ marginBottom: 10 }}>{u.title}</h3><Shown n={u.node} /></div>)}
      {place !== 'aus' && missing.length > 0 && <p className="klein" style={{ color: 'var(--rot)' }}>{t('Ohne Link in dieser Fassung: {0}', missing.map((b) => b.title).join(', '))}</p>}
      <p className="klein leise">{t('Eigene Leseproben setzt du als Nachspann in die Gliederung.')} {project().author ? '' : t('Der Name der Autorin oder des Autors fehlt noch in den Einstellungen.')}</p>
    </div>
  </div></div>;
}
