import { Copy, ExternalLink, Lightbulb, Plus, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { api, openExternal } from '../api';
import { newId } from '../editor/suggest';
import { groesseVon, layoutOf, vorlagen, vorlagenDa } from '../buchseiten';
import { druck, ebook, gedruckt, grenzen, grossesFormat, mindest, netto, QUELLEN, SATZ, sprung, STAND, type Druckart, type Satz } from '../gewinn';
import { dt, groesse, komma, num, t } from '../i18n';
import { flushAll, get, project, put, run, scenes, toast, useStore } from '../store';
import { breit, Check, Checks, Edit, F, Head, IB, Num, Sel } from '../ui/kit';

// ---------- Klappentext ----------
type Fassung = { id: string; name: string; text: string; ts: number };
const FRAGEN: [string, string, string][] = [
  ['wer', 'Wer ist die Hauptfigur, in einem Satz?', 'Greta, 34, repariert Uhren und spricht seit dem Tod ihres Bruders mit niemandem.'],
  ['was', 'Was reißt sie aus ihrem Alltag?', 'Dann liegt eine Uhr auf ihrem Tisch, die sie selbst ins Grab gelegt hat.'],
  ['ziel', 'Was will sie, und wer oder was steht im Weg?', 'Sie muss herausfinden, wer das Grab geöffnet hat. Das ganze Dorf schweigt.'],
  ['einsatz', 'Was verliert sie, wenn es schiefgeht?', 'Mit jeder Antwort rückt sie näher an die Nacht, in der ihr Bruder starb, und an ihre eigene Schuld.'],
  ['haken', 'Welche Frage soll offen bleiben?', 'Was, wenn er nie in diesem Grab gelegen hat?'],
];
const FRAGEN_SACH: [string, string, string][] = [
  ['wer', 'Für wen ist das Buch?', 'Du willst dein erstes Hochbeet bauen und hast noch nie eine Säge gehalten?'],
  ['was', 'Welches Problem kennen diese Menschen?', 'Die meisten Anleitungen setzen voraus, was Anfänger gerade nicht wissen.'],
  ['ziel', 'Was können sie nach dem Lesen?', 'Dieses Buch führt in zwölf Schritten vom leeren Balkon zur ersten Ernte.'],
  ['einsatz', 'Was macht dein Buch anders?', 'Jeder Schritt mit Einkaufsliste, Zeitangabe und einem Plan B, wenn etwas schiefgeht.'],
  ['haken', 'Warum soll man dir glauben?', 'Von einer Tischlerin, die in zwanzig Jahren jeden Fehler selbst gemacht hat.'],
];
/** Wendungen, die in sehr vielen Klappentexten stehen. */
const FLOSKELN = ['nichts ist, wie es scheint', 'nichts ist wie es scheint', 'ein wettlauf gegen die zeit', 'wettlauf gegen die zeit', 'dunkles geheimnis', 'dunkle geheimnisse', 'dem tod ins auge', 'atemberaubend', 'packend', 'fesselnd', 'mitreißend', 'stellt ihr leben auf den kopf', 'ihr leben auf den kopf', 'sein leben auf den kopf', 'ihre welt gerät ins wanken', 'auf der suche nach sich selbst', 'gefühlvoll', 'emotionale achterbahn', 'achterbahn der gefühle', 'nichts mehr, wie es war', 'nothing is as it seems', 'race against time', 'dark secret', 'gripping', 'page-turner', 'unputdownable', 'turned upside down', 'heart-wrenching', 'rollercoaster'];
const words = (s: string) => s.split(/\s+/).filter((w) => /[\p{L}\d]/u.test(w)).length;
export function Blurb() {
  const k = useStore((s) => s.settings.klappentext) ?? {};
  const pr = project();
  const codex = useStore((s) => s.codex);
  const l: Fassung[] = k.fassungen ?? [];
  const [id, setId] = useState<string | null>(null);
  const [other, setOther] = useState('');
  const [late, setLate] = useState<string[]>([]);
  const cur = l.find((x) => x.id === (id ?? k.aktiv)) ?? l[0];
  const [text, setText] = useState(cur?.text ?? '');
  useEffect(() => { setText(cur?.text ?? ''); }, [cur?.id]); // eslint-disable-line
  const S = (q: any) => put('settings', 'klappentext', q);
  const save = (v: string) => { if (cur && v !== cur.text) void S({ fassungen: l.map((x) => (x.id === cur.id ? { ...x, text: v, ts: Date.now() } : x)) }); };
  useEffect(() => { if (!cur) return; const h = setTimeout(() => save(text), 500); return () => clearTimeout(h); }, [text]); // eslint-disable-line
  const add = (v: string, name?: string) => { const x = { id: newId(), name: name ?? t('Fassung {0}', l.length + 1), text: v, ts: Date.now() }; void S({ fassungen: [...l, x], aktiv: x.id }); setId(x.id); };
  useEffect(() => { if (!l.length && pr.description) add(pr.description, t('Aus dem Buch')); }, []); // eslint-disable-line
  // Wer erst im letzten Viertel auftaucht, verrät im Klappentext zu viel
  useEffect(() => { void run(async () => { const w = await api<Record<string, Record<string, number>>>('codex.where'); const o = scenes(get().binder).filter((n) => n.kind === 'scene').map((n) => n.id); const first = new Map<string, number>(); o.forEach((s, i) => Object.keys(w[s] ?? {}).forEach((c) => { if (!first.has(c)) first.set(c, i / o.length); })); setLate(o.length >= 8 ? [...first].filter(([, at]) => at > 0.72).map(([c]) => c) : []); }); }, []);
  const sach = ['sachbuch', 'wissenschaft'].includes(pr.archetype ?? '');
  const Q = sach ? FRAGEN_SACH : FRAGEN;
  const ans = k.fragen ?? {};
  const got = Q.filter(([q]) => ans[q]?.trim());
  const n = words(text);
  const low = text.toLowerCase();
  const found = [...new Set(FLOSKELN.filter((f) => low.includes(f)))];
  const names = Object.entries(codex).filter(([, e]) => (e.kind ?? 'figur') === 'figur' && String(e.name ?? '').split(' ').some((x) => x.length > 2 && new RegExp(`(^|[^\\p{L}])${x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}s?($|[^\\p{L}])`, 'u').test(text)));
  const spoil = names.filter(([i]) => late.includes(i)).map(([, e]) => e.name);
  const first = text.trim().split(/(?<=[.!?…][“”"«]?)\s+/)[0] ?? '';
  const ps = text.split(/\n\s*\n|\n/).filter((x) => x.trim());
  const checks: [string, string][] = !text.trim() ? [] : [
    [n >= 60 && n <= 180 ? 'ok' : 'warnung', n < 60 ? t('{0} Wörter. Etwas kurz, üblich sind 80 bis 180.', n) : n > 180 ? t('{0} Wörter. Lang, üblich sind 80 bis 180. Im Shop sieht man zuerst nur den Anfang.', n) : t('{0} Wörter, eine gute Länge.', n)],
    [words(first) <= 18 ? 'ok' : 'warnung', words(first) <= 18 ? t('Der erste Satz ist kurz und greifbar.') : t('Der erste Satz hat {0} Wörter. Ein kurzer Anfang zieht mehr.', words(first))],
    [ps.length > 1 || n < 70 ? 'ok' : 'warnung', ps.length > 1 || n < 70 ? t('In Absätze geteilt, gut zu überfliegen.') : t('Teil den Text in zwei oder drei Absätze, dann liest er sich im Shop leichter.')],
    [names.length <= 3 ? 'ok' : 'warnung', names.length <= 3 ? t('Nicht zu viele Namen.') : t('{0} Namen. Mehr als drei merkt sich beim ersten Lesen niemand.', names.length)],
    ...(found.length ? [['warnung', t('Oft gelesene Wendungen: {0}. Sag es mit etwas, das nur in deinem Buch vorkommt.', found.map((f) => `„${f}“`).join(', '))] as [string, string]] : []),
    ...(spoil.length ? [['warnung', t('{0} taucht erst gegen Ende auf. Verrätst du damit etwas?', spoil.join(', '))] as [string, string]] : []),
    ...(!sach ? [[/\?|…|doch|aber|bis |but|until/i.test(ps.at(-1) ?? '') ? 'ok' : 'warnung', /\?|…|doch|aber|bis |but|until/i.test(ps.at(-1) ?? '') ? t('Am Ende bleibt etwas offen.') : t('Der Schluss klingt abgeschlossen. Eine offene Frage macht neugieriger.')] as [string, string]] : []),
    [text.length <= 4000 ? 'ok' : 'fehler', t('{0} von 4.000 Zeichen, die Amazon erlaubt.', num(text.length))],
  ];
  const b = l.find((x) => x.id === other);
  const used = !!cur && (pr.description ?? '').trim() === cur.text.trim() && !!cur.text.trim();
  return <div className="ansicht stapel" style={{ gap: 18, ...breit(1180) }}><Head h={t('Klappentext')} p={t('Nach dem Umschlag entscheidet dieser kurze Text, ob jemand dein Buch kauft. Schreib ruhig mehrere Fassungen und vergleich sie.')} />
    <div className="werkstatt"><section className="stapel" style={{ gap: 12 }}>
      <div className="chips">{l.map((x) => <button key={x.id} className="chip" aria-pressed={x.id === cur?.id} onClick={() => { save(text); setId(x.id); void S({ aktiv: x.id }); }}>{x.name}</button>)}<button className="chip" onClick={() => add('')}><Plus size={14} aria-hidden /> {t('Neue Fassung')}</button></div>
      <>
        {cur && <div className="zeile"><Edit value={cur.name} aria-label={t('Name der Fassung')} style={{ maxWidth: 220 }} onSave={(v) => S({ fassungen: l.map((x) => (x.id === cur.id ? { ...x, name: v } : x)) })} /><span className="fuell" /><IB title={t('Fassung verdoppeln')} onClick={() => add(text, `${cur.name} 2`)}><Copy size={16} /></IB><IB title={t('Fassung löschen')} onClick={() => { const alt = l; void S({ fassungen: l.filter((x) => x.id !== cur.id), aktiv: null }); setId(null); toast(t('Fassung gelöscht'), 'ok', { label: t('Rückgängig'), run: () => void S({ fassungen: alt, aktiv: cur.id }) }); }}><Trash2 size={16} /></IB></div>}
        <textarea className="klapptext" rows={13} value={text} aria-label={t('Klappentext')} placeholder={t('Schreib los, oder beantworte rechts die fünf Fragen und lass dir einen Anfang zusammenstellen.')} onChange={(e) => { if (!cur) add(e.target.value); setText(e.target.value); }} onBlur={() => save(text)} />
        <div className="zeile" style={{ flexWrap: 'wrap' }}><button className="btn haupt" disabled={!text.trim() || used} onClick={() => { save(text); void put('settings', 'project', { description: text.trim() }); void put('settings', 'umschlag', { blurb: null }); toast(t('Steht jetzt auf dem Umschlag, im E-Book und in den Metadaten.')); }}>{used ? t('Wird im Buch benutzt') : t('Ins Buch übernehmen')}</button>{l.length > 1 && <Sel v={other} on={setOther} aria-label={t('Vergleichen mit')} style={{ width: 'auto' }} o={[['', t('Daneben zeigen …')], ...l.filter((x) => x.id !== cur.id).map((x) => [x.id, x.name] as [string, string])]} />}</div>
        {b && <div className="nebenfassung"><b>{b.name}</b><p style={{ whiteSpace: 'pre-wrap' }}>{b.text || t('Noch leer.')}</p><span className="klein leise">{t('{0} Wörter', words(b.text))}</span></div>}
        {checks.length > 0 && <section className="stapel" style={{ gap: 6 }}><h3>{t('Prüfung')}</h3><Checks v={checks} /></section>}
      </>
    </section>
    <aside className="stapel" style={{ gap: 14 }}>
      <section className="stapel" style={{ gap: 9 }}><h3>{t('Fünf Fragen')}</h3>{Q.map(([q, f, ex]) => <F key={q} l={t(f)}><Edit area rows={3} value={ans[q]} placeholder={`${t('Zum Beispiel')}: ${t(ex)}`} onSave={(v) => S({ fragen: { ...ans, [q]: v } })} /></F>)}
        <button className="btn" disabled={got.length < 2} onClick={() => add([got.filter(([q]) => q === 'wer' || q === 'was').map(([q]) => ans[q].trim()).join(' '), got.filter(([q]) => q === 'ziel' || q === 'einsatz').map(([q]) => ans[q].trim()).join(' '), ans.haken?.trim() ?? ''].filter(Boolean).join('\n\n'))}><Lightbulb size={15} />{t('Anfang daraus machen')}</button></section>
      {text.trim() && <section className="stapel" style={{ gap: 6 }}><h3>{t('So sieht man es im Shop')}</h3><div className="shopkasten"><b>{pr.title || t('Dein Buch')}</b><span className="klein leise">{pr.author}</span><p>{text.trim()}</p><span className="weiter">{t('Mehr lesen')}</span></div><p className="klein leise">{t('Meist sind nur die ersten Zeilen zu sehen. Dort muss stehen, worum es geht.')}</p></section>}
    </aside></div>
  </div>;
}
// ---------- Preis ----------
const eur = (v: number) => `${v < 0 ? '−' : ''}${Math.abs(v).toFixed(2).replace('.', komma())}\u00a0€`;
const zahl = (s: unknown) => { const v = parseFloat(String(s ?? '').replace(',', '.')); return Number.isFinite(v) ? v : 0; };
/** Diese Anbieter nennen keine Formel, nur einen Rechner. Deshalb trägt man ein, was er sagt. */
const ANDERE: { id: string; n: string; art: 'druck' | 'ebook'; was: string; url: string }[] = [
  { id: 'bod', n: 'BoD', art: 'druck', was: 'Honorar laut Preiskalkulator, beim Verkauf im Buchhandel', url: 'https://www.bod.de/' },
  { id: 'epubli', n: 'epubli', art: 'druck', was: '70 % von dem, was nach Steuer, Druck und Vertrieb übrig ist', url: 'https://www.epubli.com/buch/verdienst' },
  { id: 'tredition', n: 'tredition', art: 'druck', was: 'Honorar laut Kalkulator, beim Verkauf im Buchhandel', url: 'https://tredition.com/autorenhonorar/' },
  { id: 'tolinodruck', n: 'tolino media', art: 'druck', was: 'Honorar laut Buchprojekt. Dazu einmal 18,90 € je Buch', url: 'https://www.tolino-media.de/printbuch/kosten-honorar/' },
  { id: 'tolino', n: 'tolino media', art: 'ebook', was: '87 % vom Verkaufserlös bei 3,99 € bis 24,98 €, sonst 67 %. Den Rabatt der Händler davor nennt tolino nicht', url: 'https://www.tolino-media.de/ebook/kosten-honorar/' },
];
const Weg = ({ u, children }: { u: string; children: string }) => <a href="#" onClick={(e) => { e.preventDefault(); void openExternal(u); }}>{children}</a>;
type Eintrag = { v: number; preis: number; seiten: number; ts: number };
export function Price() {
  const c = useStore((s) => s.settings.preis) ?? {};
  const m = useStore((s) => s.settings.meldung) ?? {};
  const saved = useStore((s) => s.settings.layout) ?? {};
  const st = useStore((s) => s.stand) as { seiten: number } | undefined;
  const [tpl, setTpl] = useState(vorlagenDa());
  const [mb, setMb] = useState<number>(c.mb0 ?? 0);
  const S = (q: any) => put('settings', 'preis', q);
  useEffect(() => { void vorlagen().then(setTpl); }, []);
  useEffect(() => { void run(async () => { await flushAll(); const x = await api('export.epub', { keep: true, opts: { store: 'kindle', theme: 'klassik', cover: get().settings.ebook?.cover ?? '' } }).catch(() => null); if (x?.size) { setMb(x.size / 1048576); void S({ mb0: x.size / 1048576 }); } }); }, []); // eslint-disable-line
  if (!tpl) return <div className="leer">{t('Lade …')}</div>;
  const l = layoutOf(saved, tpl.templates);
  const s: Satz = { ...SATZ, mwst: c.mwst ?? SATZ.mwst };
  const gemessen = st?.seiten ?? saved.seiten ?? 0;
  const seiten: number = c.seiten || gemessen;
  const gross = grossesFormat(l.width, l.height);
  const farbe: Druckart = c.farbe ?? (l.color ? 'standard' : 'schwarz');
  const druckPreis = zahl(m.price_print) || c.druck || 12.99;
  const hcPreis = c.gebunden ?? 22.99;
  const ebookPreis = zahl(m.price_ebook) || c.ebook || 4.99;
  const tb = druck('taschenbuch', farbe, seiten, gross);
  const hc = druck('gebunden', farbe, seiten, gross);
  const kosten = c.kosten ?? {};
  const menge = c.menge ?? 100;
  const selbst = { stueck: 0, rabatt: 0, ...(c.selbst ?? {}) } as { stueck: number; rabatt: number };
  const an: Record<string, Eintrag> = c.andere ?? {};
  type R = { id: string; n: string; g: number; how: string; art: 'druck' | 'ebook'; alt?: string };
  const wie = (r: { netto: number; prozent: number; ab: number }, was: string, preis: number) => t('{0} ohne Mehrwertsteuer sind {1}. Davon {2} %, minus {3} {4}.', eur(preis), eur(r.netto), r.prozent, eur(r.ab), was);
  const rows: R[] = [];
  if (tb !== null) { const r = gedruckt(druckPreis, tb, s); rows.push({ id: 'tb', n: t('Taschenbuch bei Amazon'), art: 'druck', g: r.bleibt, how: wie(r, t('Druck'), druckPreis) }); }
  if (hc !== null && c.hc) { const r = gedruckt(hcPreis, hc, s); rows.push({ id: 'hc', n: t('Gebundenes Buch bei Amazon'), art: 'druck', g: r.bleibt, how: wie(r, t('Druck'), hcPreis) }); }
  const eb = ebook(ebookPreis, mb, s);
  rows.push({ id: 'eb', n: t('E-Book bei Amazon'), art: 'ebook', g: eb.bleibt, how: eb.ab ? t('{0} ohne Mehrwertsteuer sind {1}. Minus {2} Lieferung, davon {3} %.', eur(ebookPreis), eur(eb.netto), eur(eb.ab), eb.prozent) : t('{0} ohne Mehrwertsteuer sind {1}. Davon {2} %.', eur(ebookPreis), eur(eb.netto), eb.prozent) });
  for (const a of ANDERE) { const e = an[a.id]; if (!e?.v) continue; const p = a.art === 'druck' ? druckPreis : ebookPreis; const alt = Math.abs(e.preis - p) > 0.004 || (a.art === 'druck' && e.seiten !== seiten); rows.push({ id: a.id, n: a.art === 'druck' ? t('Taschenbuch über {0}', a.n) : t('E-Book über {0}', a.n), art: a.art, g: e.v, how: t('Von dir eingetragen am {0}, bei {1}', dt(e.ts, false), eur(e.preis)), alt: alt ? t('Preis oder Seitenzahl haben sich seitdem geändert. Sieh dort noch einmal nach.') : undefined }); }
  if (selbst.stueck > 0) {
    const n = netto(druckPreis, s.mwst);
    rows.push({ id: 'direkt', n: t('Selbst gedruckt und selbst verkauft'), art: 'druck', g: n - selbst.stueck, how: t('{0} ohne Mehrwertsteuer, minus {1} Druck', eur(n), eur(selbst.stueck)) });
    if (selbst.rabatt > 0) rows.push({ id: 'laden', n: t('Selbst gedruckt, über einen Buchladen'), art: 'druck', g: n * (1 - selbst.rabatt / 100) - selbst.stueck, how: t('{0} ohne Mehrwertsteuer, minus {1} % für den Laden, minus {2} Druck', eur(n), selbst.rabatt, eur(selbst.stueck)) });
  }
  const max = Math.max(...rows.map((r) => r.g), 0.01);
  const sum = Object.values(kosten).reduce((a: number, b) => a + zahl(b), 0);
  const wahl = rows.find((r) => r.id === c.womit) ?? rows[0];
  const minP = tb === null ? 0 : mindest(tb, s);
  const sp = sprung(s);
  const gr = grenzen('taschenbuch', farbe);
  const hint: string[] = [
    ...(seiten > 0 && tb === null && gr ? [t('Amazon druckt so ein Taschenbuch nur mit {0} bis {1} Seiten. Deins hat {2}.', gr[0], gr[1], num(seiten))] : []),
    ...(tb !== null && druckPreis < minP ? [t('Unter {0} nimmt Amazon das Taschenbuch nicht an: Der Preis deckt den Druck nicht.', eur(minP))] : tb !== null && druckPreis < sp ? [t('Ab {0} zahlt Amazon beim Taschenbuch {1} statt {2} %. Das wären {3} statt {4} je Buch.', eur(sp), s.oben, s.unten, eur(gedruckt(sp, tb, s).bleibt), eur(gedruckt(druckPreis, tb, s).bleibt))] : []),
    ...(ebookPreis < s.ebVon ? [t('Unter {0} zahlt Amazon beim E-Book nur {1} %.', eur(s.ebVon), s.ebUnten)] : ebookPreis > s.ebBis ? [t('Über {0} zahlt Amazon beim E-Book nur {1} %.', eur(s.ebBis), s.ebUnten)] : []),
    ...(ebookPreis >= s.ebVon && ebookPreis <= s.ebBis && tb !== null && ebookPreis > druckPreis * 0.8 ? [t('Für {0} % muss das E-Book mindestens ein Fünftel billiger sein als das gedruckte Buch, also höchstens {1}.', s.ebOben, eur(Math.floor(druckPreis * 80) / 100))] : []),
  ];
  const put2 = (key: string, own: string, v: number) => { void S({ [own]: v }); void put('settings', 'meldung', { [key]: v ? v.toFixed(2) : '' }); };
  const regler = (n: string, v: number, lo: number, hi: number, on: (x: number) => void, hin: string) => <label><span>{n}</span><b>{eur(v)}</b><input type="range" min={lo} max={hi} step={0.5} value={Math.min(hi, Math.max(lo, Math.round((v + 0.01) * 2) / 2))} aria-label={hin} onChange={(e) => on(Math.round((+e.target.value - 0.01) * 100) / 100)} /></label>;
  return <div className="ansicht stapel" style={{ gap: 26, ...breit(1080) }}><Head h={t('Preis und Gewinn')} p={t('Was bleibt dir von jedem verkauften Buch? Verändere den Preis und sieh sofort, was sich ändert.')} />
    <div className="preisfelder">{regler(t('Taschenbuch'), druckPreis, 5, 40, (v) => put2('price_print', 'druck', v), t('Preis des Taschenbuchs'))}{c.hc && hc !== null && regler(t('Gebundenes Buch'), hcPreis, 10, 60, (v) => void S({ gebunden: v }), t('Preis des gebundenen Buchs'))}{regler(t('E-Book'), ebookPreis, 1, 20, (v) => put2('price_ebook', 'ebook', v), t('Preis des E-Books'))}</div>
    <div className="gewinn-basis"><span><b>{seiten ? t('{0} Seiten', num(seiten)) : t('Noch keine Seiten')}</b>{c.seiten ? t('von dir eingetragen') : t('ausgezählt, {0}', groesseVon(l))}</span><F l={t('Druck')}><Sel v={farbe} on={(v) => S({ farbe: v })} o={[['schwarz', t('Schwarz')], ['standard', t('Farbe, Standard')], ['premium', t('Farbe, Premium')]]} /></F><F l={t('Andere Seitenzahl')}><Num v={c.seiten ?? 0} leer={gemessen ? String(gemessen) : ''} min={0} step={2} on={(v) => S({ seiten: v || null })} /></F>{grenzen('gebunden', farbe) && hc !== null && <Check l={t('Auch gebunden')} v={!!c.hc} on={(v) => S({ hc: v })} />}</div>
    {hint.length > 0 && <Checks v={hint.map((h) => ['warnung', h] as [string, string])} />}
    <div className="gewinn" role="table" aria-label={t('Gewinn je verkauftem Buch')}>{rows.map((r) => <div key={r.id} role="row"><span role="cell"><b>{r.n}</b><small className="leise">{r.how}</small>{r.alt && <small style={{ color: 'var(--rot)' }}>{r.alt}</small>}</span><span role="cell" className="balken" aria-hidden><i style={{ width: `${Math.max(0, (r.g / max) * 100)}%` }} data-art={r.art} /></span><b role="cell" className="zahl" style={{ color: r.g < 0 ? 'var(--rot)' : undefined }}>{eur(r.g)}</b></div>)}</div>
    <p className="klein leise">{t('Schätzung für Amazon.de. Prüfe den Betrag vor der Veröffentlichung bei KDP. Sätze vom {0}:', dt(new Date(STAND).getTime(), false))} <Weg u={QUELLEN.taschenbuch}>{t('Druckkosten Taschenbuch')}</Weg>, <Weg u={QUELLEN.gebunden}>{t('Druckkosten gebunden')}</Weg>, <Weg u={QUELLEN.schwelle}>{t('Anteil beim gedruckten Buch')}</Weg>, <Weg u={QUELLEN.ebook}>{t('Anteil beim E-Book')}</Weg>, <Weg u={QUELLEN.lieferung}>{t('Lieferkosten beim E-Book')}</Weg>. {t('Dein E-Book ist {0} groß.', groesse(mb * 1048576))}</p>
        <section className="stapel" style={{ gap: 10 }}><h3>{t('Andere Anbieter')}</h3><p className="leise" style={{ maxWidth: '72ch' }}>{t('Diese Firmen verraten nicht, wie sie rechnen, sie haben nur eigene Rechner. Gib dort {0} Seiten und {1} ein und trag hier ein, was dir bleibt. Dann steht es oben im Vergleich.', num(seiten), eur(druckPreis))}</p>
      <div className="anbieter">{ANDERE.map((a) => <div key={a.id}><span><b>{a.n}</b><small className="leise">{a.art === 'druck' ? t('Taschenbuch') : t('E-Book')}. {t(a.was)}.</small></span><button className="btn" onClick={() => void openExternal(a.url)}><ExternalLink size={15} />{t('Seite öffnen')}</button><F l={t('Bleibt dir je Buch (€)')}><Num v={an[a.id]?.v ?? 0} leer="" min={0} step={0.1} on={(v) => S({ andere: { ...an, [a.id]: v ? { v, preis: a.art === 'druck' ? druckPreis : ebookPreis, seiten, ts: Date.now() } : undefined } })} /></F></div>)}</div></section>
    <section className="stapel" style={{ gap: 10 }}><h3>{t('Selbst drucken lassen')}</h3><p className="leise">{t('Trag ein, was in deinem Angebot steht.')}</p><div className="zeile" style={{ alignItems: 'end', maxWidth: 520 }}><F l={t('Druck je Stück (€)')}><Num v={selbst.stueck} leer="" min={0} step={0.1} on={(v) => S({ selbst: { ...selbst, stueck: v } })} /></F><F l={t('Rabatt für den Buchladen (%)')}><Num v={selbst.rabatt} leer="" min={0} step={5} on={(v) => S({ selbst: { ...selbst, rabatt: v } })} /></F></div></section>
    <section className="stapel" style={{ gap: 10 }}><h3>{t('Ab wann lohnt es sich?')}</h3><div className="zeile" style={{ flexWrap: 'wrap', alignItems: 'end' }}>{([['lektorat', 'Lektorat (€)'], ['umschlag', 'Umschlag (€)'], ['werbung', 'Werbung (€)'], ['sonst', 'Sonstiges (€)']] as [string, string][]).map(([i, n]) => <F key={i} l={t(n)}><Num v={zahl(kosten[i])} leer="" min={0} step={50} on={(v) => S({ kosten: { ...kosten, [i]: v } })} /></F>)}</div>
      <div className="zeile" style={{ alignItems: 'end', maxWidth: 620 }}><F l={t('Rechne mit')}><Sel v={wahl.id} on={(v) => S({ womit: v })} o={rows.map((r) => [r.id, r.n])} /></F><F l={t('Verkaufte Bücher')}><Num v={menge} min={0} step={50} on={(v) => S({ menge: v })} /></F></div>
      <p>{wahl.g <= 0 ? t('So machst du mit jedem Buch Verlust.') : sum > 0 ? t('Deine Kosten von {0} sind nach {1} verkauften Büchern wieder drin.', eur(sum), num(Math.ceil(sum / wahl.g))) : t('Trag oben ein, was dich das Buch gekostet hat.')} {menge > 0 && wahl.g > 0 && t('Bei {0} Verkäufen bleiben dir {1}.', num(menge), eur(wahl.g * menge - sum))}</p></section>
    <div className="zeile klein leise"><span className="fuell">{t('In Deutschland gilt die Buchpreisbindung: Der Preis muss überall gleich sein. Auf deinen Gewinn kommen noch Steuern. Das hier ist keine Steuerberatung.')}</span><F l={t('Mehrwertsteuer (%)')} schmal><Num v={s.mwst} min={0} step={1} on={(v) => S({ mwst: v === SATZ.mwst ? null : v })} /></F></div>
  </div>;
}
