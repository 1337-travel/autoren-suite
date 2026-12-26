import { ArrowRight, Check as CheckI, Plus, Scale, X } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { api } from '../api';
import { newId } from '../editor/suggest';
import { dt, num, t } from '../i18n';
import { find, flushAll, get, manuscript, patch, placeOf, put, run, set, setPrefs, sumWords, toast, useStore, walk, type BNode, type View } from '../store';
import { Head, IB } from '../ui/kit';
import { jumpTo, openCodex, tasks, useOpen, type Aufgabe } from '../ui/Seite';
import { STEPS } from '../views';
import { useScenes } from './Plot';

type Punkt = { k: string; l: string; ok: boolean; info?: string; teil?: number; los: () => void; was: string; kann?: boolean };
const goV = (view: View) => () => set({ view });
const goP = (seite: string) => () => set({ view: 'ausgabe', seite });
const inspect = (inspector: string) => () => set({ view: 'schreiben', inspector });
/** Der Stand des ganzen Buchs, Schritt für Schritt aus dem Projekt gelesen. */
export function usePlan(): Record<string, Punkt[]> {
  const sc = useScenes();
  const S = useStore((s) => s.settings);
  const codex = useStore((s) => s.codex);
  const plot = useStore((s) => s.plot);
  const comments = useStore((s) => s.comments);
  const binder = useStore((s) => s.binder);
  const open = useOpen();
  const [ch, setCh] = useState(0);
  const [no, setNo] = useState<number | null>(null);
  useEffect(() => { let off = false; void run(async () => { await flushAll(); const c = await api<Record<string, number>>('scene.changes'); if (!off) setCh(Object.values(c).reduce((a, b) => a + b, 0)); const w = await api<any[]>('werkbank.widerspruch'); if (!off) setNo(w.filter((x) => !get().settings.widerspruch?.gut?.[x.k]).length); }); return () => { off = true; }; }, [binder, codex, S.widerspruch]);
  const p = S.project ?? {};
  const sach = ['sachbuch', 'wissenschaft', 'gedichte'].includes(p.archetype ?? '');
  const figs = Object.values(codex).filter((e) => (e.kind ?? 'figur') === 'figur');
  const deep = figs.filter((e) => [e.want, e.need, e.fear, e.look, e.summary].filter((x) => String(x ?? '').trim()).length >= 2);
  const st = Object.values(plot).filter((x) => x.kind === 'station');
  const strands = Object.values(plot).filter((x) => x.kind === 'strang');
  const w = manuscript(binder) ? sumWords(manuscript(binder)!) : 0;
  const goal = S.ziele?.words ?? 0;
  const full = sc.filter((s) => s.n.words > 0);
  const empty = sc.filter((s) => !s.n.words && s.n.compile !== false);
  const planned = sc.filter((s) => s.n.synopsis || s.n.words);
  const asked = sc.filter((s) => s.n.ausgang || s.n.ziel || s.n.konflikt);
  const g = S.gang ?? {};
  const part = (k: string) => (full.length ? full.filter((s) => g[k]?.[s.n.id]).length / full.length : 0);
  const talk = Object.values(comments).filter((c: any) => !c.parent && !c.resolved && !c.offen).length;
  const pct = (v: number) => t('{0} %', Math.round(v * 100));
  return {
    planen: [
      { k: 'titel', l: t('Titel und Name'), ok: !!p.title && !!p.author, was: t('Eintragen'), los: () => set({ modal: { name: 'einstellungen', data: { tab: 'buch' } } }) },
      ...(!sach ? [{ k: 'figuren', l: t('Figuren mit einem Ziel und einem Gesicht'), ok: deep.length > 0, teil: figs.length ? deep.length / figs.length : 0, info: figs.length ? t('{0} Figuren, {1} davon beschrieben', figs.length, deep.length) : t('noch keine Figur angelegt'), was: t('Zum Codex'), los: goV('codex') }] : []),
      { k: 'plot', l: sach ? t('Aufbau des Buchs') : t('Handlung in groben Zügen'), ok: st.length > 0 || strands.length > 0, info: st.length || strands.length ? [st.length && t('{0} Stationen', st.length), strands.length && t('{0} Stränge', strands.length)].filter(Boolean).join(', ') : undefined, was: t('Zum Plot'), los: goV('plot') },
      { k: 'szenen', l: t('Szenen kurz beschrieben'), ok: sc.length >= 3 && planned.length === sc.length, teil: sc.length ? planned.length / sc.length : 0, info: t('{0} von {1} Szenen', planned.length, sc.length), was: t('Zu den Karten'), los: goV('karten') },
      { k: 'ziel', l: t('Ein Ziel in Wörtern'), ok: goal > 0, info: goal ? t('{0} Wörter', num(goal)) : undefined, was: t('Ziel setzen'), los: goV('fortschritt') },
    ],
    schreiben: [
      { k: 'roh', l: t('Rohfassung'), ok: goal ? w >= goal * 0.95 && !empty.length : w > 0 && !empty.length, teil: goal ? Math.min(1, w / goal) : sc.length ? full.length / sc.length : 0, info: goal ? t('{0} von {1} Wörtern', num(w), num(goal)) : t('{0} Wörter', num(w)), was: t('Weiterschreiben'), los: goV('schreiben') },
      { k: 'leer', l: t('Keine leere Szene mehr'), ok: sc.length > 0 && !empty.length, info: empty.length ? t('{0} noch leer', empty.length) : undefined, was: t('Erste leere öffnen'), los: () => (empty[0] ? jumpTo({ scene: empty[0].n.id }) : set({ view: 'schreiben' })) },
      { k: 'offen', l: t('Offene Stellen nachgetragen'), ok: !!full.length && !!open && !open.length, info: open?.length ? t('{0} offen', open.length) : undefined, was: t('Abarbeiten'), los: inspect('offen') },
    ],
    ueberarbeiten: [
      { k: 'handlung', l: t('Handlung geprüft'), ok: full.length > 0 && asked.length === sc.length, teil: sc.length ? asked.length / sc.length : 0, info: t('{0} von {1} Szenen', asked.length, sc.length), was: t('Prüfen'), los: goV('handlung') },
      { k: 'widerspruch', l: t('Keine Widersprüche'), ok: no === 0 && full.length > 0, info: no ? t('{0} gefunden', no) : undefined, was: t('Ansehen'), los: goV('widerspruch') },
      { k: 'saetze', l: t('Sätze durchgegangen'), ok: part('stil') === 1, teil: part('stil'), info: pct(part('stil')), was: t('Weitermachen'), los: goV('stilgang') },
      { k: 'fehler', l: t('Fehler durchgegangen'), ok: part('fehler') === 1, teil: part('fehler'), info: pct(part('fehler')), was: t('Weitermachen'), los: goV('fehler') },
      { k: 'hoeren', l: t('Einmal laut gehört'), ok: false, kann: true, was: t('Vorlesen lassen'), los: goV('anhoeren') },
      { k: 'augen', l: t('Von anderen gelesen'), ok: false, kann: true, was: t('Testleser einladen'), los: goV('augen') },
      { k: 'kommentare', l: t('Kommentare und Vorschläge erledigt'), ok: !!full.length && !talk && !ch, info: talk || ch ? t('{0} offen', talk + ch) : undefined, was: t('Ansehen'), los: inspect(talk ? 'kommentare' : 'aenderungen') },
    ],
    veroeffentlichen: [
      { k: 'klappentext', l: t('Klappentext'), ok: !!String(p.description ?? '').trim(), was: t('Schreiben'), los: goP('klappentext') },
      { k: 'umschlag', l: t('Umschlag'), ok: !!(S.umschlag?.entwurf || S.umschlag?.image), was: t('Entwurf wählen'), los: goP('umschlag') },
      { k: 'satz', l: t('Buchseiten gestaltet'), ok: !!S.layout?.vorlage || !!S.layout?.eigene, info: S.layout?.seiten ? t('{0} Seiten', S.layout.seiten) : undefined, was: t('Ansehen'), los: goP('druck') },
      { k: 'ebook', l: t('E-Book mit Titelbild'), ok: !!S.ebook?.cover, was: t('Ansehen'), los: goP('ebook') },
      { k: 'impressum', l: t('Impressum'), ok: !!p.copyright, was: t('Eintragen'), los: () => set({ modal: { name: 'einstellungen', data: { tab: 'buch' } } }) },
      { k: 'isbn', l: t('ISBN für den Buchhandel'), ok: !!p.isbn, kann: true, was: t('Eintragen'), los: () => set({ modal: { name: 'einstellungen', data: { tab: 'buch' } } }) },
      { k: 'preis', l: t('Preis'), ok: !!(S.meldung?.price_print || S.meldung?.price_ebook), was: t('Ausrechnen'), los: goP('preis') },
    ],
  };
}
export function Plan() {
  const P = usePlan();
  const own = useStore((s) => s.settings.plan) ?? {};
  const binder = useStore((s) => s.binder);
  const [v, setV] = useState('');
  const yes: Record<string, string> = own.hand ?? {};
  const H = (k: string, x: string | null) => void put('settings', 'plan', { hand: { ...yes, [k]: x ?? undefined } });
  const state = (x: Punkt) => (yes[x.k] === 'weg' ? 'weg' : x.ok || yes[x.k] === 'ok' ? 'ok' : 'offen');
  const all = STEPS.flatMap((s) => P[s.id].map((x) => ({ s, x })));
  const count = all.filter(({ x }) => state(x) !== 'weg');
  const done = count.filter(({ x }) => state(x) === 'ok').length;
  const next = all.find(({ x }) => state(x) === 'offen');
  const book = manuscript(binder);
  const mine = useMemo(() => { const o: { n: BNode; a: Aufgabe }[] = []; walk(binder, (x) => { if (x.trashed) return false; tasks(x).forEach((a) => o.push({ n: x, a })); }); return o; }, [binder]);
  const tick = (n: BNode, a: Aufgabe, ok: boolean) => patch(n.id, { aufgaben: tasks(n).map((x) => (x.id === a.id ? { ...x, ok } : x)) });
  return <div className="ansicht stapel meinplan" style={{ gap: 24 }}>
    <div className="zeile" style={{ alignItems: 'end', flexWrap: 'wrap' }}><div className="fuell"><Head h={t('Dein Plan')} p={t('Was fertig ist, was fehlt und was als Nächstes kommt. Das Programm schaut selbst nach, du kannst Punkte aber auch abhaken oder weglassen.')} /></div><div className="planstand"><b>{t('{0} von {1}', done, count.length)}</b><span className="balken"><i style={{ width: `${(done / Math.max(1, count.length)) * 100}%` }} /></span></div></div>
    {next ? <section className="alsnaechstes"><div><small>{t('Als Nächstes')}</small><b>{next.x.l}</b>{next.x.info && <span>{next.x.info}</span>}</div><button className="btn haupt" onClick={next.x.los}>{next.x.was}<ArrowRight size={16} /></button></section> : <section className="alsnaechstes"><div><b>{t('Alles erledigt.')}</b><span>{t('Dein Buch ist bereit.')}</span></div><button className="btn haupt" onClick={() => set({ view: 'ausgabe' })}>{t('Zum Veröffentlichen')}</button></section>}
    <div className="plansteps">{STEPS.map((s) => { const l = P[s.id]; const c = l.filter((x) => state(x) !== 'weg'); return <section key={s.id}><header><h3>{t(s.name)}</h3><span className="klein leise">{t('{0} von {1}', c.filter((x) => state(x) === 'ok').length, c.length)}</span></header>
      {l.map((x) => { const z = state(x); return <div key={x.k} data-z={z}><button className="planhaken" role="checkbox" aria-checked={z === 'ok'} aria-label={x.l} disabled={x.ok && yes[x.k] !== 'weg'} title={x.ok ? t('Vom Programm erkannt') : z === 'ok' ? t('Wieder öffnen') : t('Von Hand abhaken')} onClick={() => H(x.k, z === 'ok' ? null : 'ok')}>{z === 'ok' && <CheckI size={14} />}</button>
        <button className="planpunkt" onClick={x.los} title={x.was}><span>{x.l}{x.kann && z === 'offen' ? <small className="leise"> {t('kann')}</small> : null}</span>{x.info && z !== 'weg' && <small className="leise">{x.info}</small>}{x.teil !== undefined && z === 'offen' && x.teil > 0 && <span className="balken"><i style={{ width: `${x.teil * 100}%` }} /></span>}</button>
        {z === 'weg' ? <button className="btn leicht klein" onClick={() => H(x.k, null)}>{t('Doch zeigen')}</button> : z === 'offen' && <IB title={t('Brauche ich nicht')} onClick={() => H(x.k, 'weg')}><X size={14} /></IB>}</div>; })}</section>; })}</div>
    <section className="stapel planeigen" style={{ gap: 8 }}><h3>{t('Deine Aufgaben')}</h3><p className="klein leise">{t('Hier und in den Notizen rechts neben dem Text. Beides ist dieselbe Liste.')}</p>
      <div className="aufgaben">{mine.map(({ n, a }) => <div key={a.id} data-ok={a.ok || undefined}><input type="checkbox" checked={!!a.ok} aria-label={a.t} onChange={(e) => void tick(n, a, e.target.checked)} /><span className="planaufgabe">{a.t}{n.kind !== 'manuscript' && <button className="btn leicht klein" onClick={() => { set({ view: 'schreiben', sel: [n.id], focus: n.id, inspector: 'notizen' }); void setPrefs({ notizArt: 'szene' }); }}>{n.title}</button>}</span><IB title={t('Aufgabe entfernen')} onClick={() => void patch(n.id, { aufgaben: tasks(n).filter((x) => x.id !== a.id) })}><X size={14} /></IB></div>)}
        {book && <form onSubmit={(e) => { e.preventDefault(); if (v.trim()) { void patch(book.id, { aufgaben: [...tasks(book), { id: newId().slice(0, 10), t: v.trim() }] }); setV(''); } }}><Plus size={15} aria-hidden /><input value={v} placeholder={t('Aufgabe hinzufügen')} aria-label={t('Aufgabe hinzufügen')} onChange={(e) => setV(e.target.value)} /></form>}</div></section>
  </div>;
}
// ---------- Widersprüche ----------
type Fund = { art: string; k: string; figur?: string; name?: string; wert: string[]; stellen: { scene?: string; titel?: string; block?: number; from?: number; to?: number; satz?: string; wort?: string; codex?: string }[] };
const TAGE = ['Montag', 'Dienstag', 'Mittwoch', 'Donnerstag', 'Freitag', 'Samstag', 'Sonntag'];
const say = (x: Fund): [string, string] => {
  const n = x.name ?? '';
  const w = x.wert;
  switch (x.art) {
    case 'augen': return [t('{0} hat zwei Augenfarben', n), t('Einmal steht dort „{0}“, einmal „{1}“.', w[0].toLowerCase(), w[1].toLowerCase())];
    case 'haare': return [t('{0} hat zwei Haarfarben', n), t('Einmal steht dort „{0}“, einmal „{1}“.', w[0], w[1])];
    case 'alter': return [t('Das Alter von {0} passt nicht', n), t('Im Text steht {0}. Nach Geburtstag und Datum der Szene wären es {1}.', w[0], w[1])];
    case 'alter2': return [t('{0} hat zwei verschiedene Alter', n), t('Im Text stehen {0} und {1} Jahre.', w[0], w[1])];
    case 'wochentag': return [t('Der Wochentag passt nicht zum Datum'), t('Im Text steht {0}. Der {1} war ein {2}.', w[0], dt(new Date(`${w[2]}T12:00`).getTime(), false), t(TAGE[+w[1]] ?? ''))];
    case 'zweiorte': return [t('{0} ist an zwei Orten zugleich', n), t('Am {0}{1} in {2} und in {3}.', dt(new Date(`${w[2]}T12:00`).getTime(), false), w[3] ? ` ${t('um {0}', w[3])}` : '', w[0], w[1])];
    case 'tot': return [t('{0} tritt nach dem Ende noch auf', n), t('Laut Codex endet die Geschichte dieser Figur in „{0}“.', w[0])];
    case 'name': return [t('Ist „{0}“ ein Tippfehler?', w[0]), t('Sonst heißt es {1}-mal „{0}“.', w[1], w[2])];
    case 'zeit': return [t('Diese Szene steht in einer anderen Zeitform'), w[0] === 'praesens' ? t('Hier wird in der Gegenwart erzählt, sonst in der Vergangenheit.') : t('Hier wird in der Vergangenheit erzählt, sonst in der Gegenwart.')];
    case 'ich': return [t('Diese Szene hat eine andere Erzählform'), w[1] === 'ich' ? t('Hier erzählt ein Ich, sonst nicht.') : t('Hier erzählt kein Ich, sonst schon.')];
    default: return [x.art, w.join(', ')];
  }
};
export function Contra() {
  const gut = useStore((s) => s.settings.widerspruch?.gut) ?? {};
  const saving = useStore((s) => s.saving);
  const codex = useStore((s) => s.codex);
  const [l, setL] = useState<Fund[] | null>(null);
  const [old, setOld] = useState(false);
  useEffect(() => { if (saving) return; let off = false; const h = setTimeout(() => void run(async () => { await flushAll(); const x = await api('werkbank.widerspruch'); if (!off) setL(x); }), l ? 400 : 0); return () => { off = true; clearTimeout(h); }; }, [saving, codex]); // eslint-disable-line
  const ok = (x: Fund, on: boolean) => { const o = gut; void put('settings', 'widerspruch', { gut: { ...o, [x.k]: on ? Date.now() : undefined } }); if (on) toast(t('Wird nicht mehr gemeldet'), 'ok', { label: t('Rückgängig'), run: () => void put('settings', 'widerspruch', { gut: { ...o, [x.k]: undefined } }) }); };
  const show = (l ?? []).filter((x) => !!gut[x.k] === old);
  const hid = (l ?? []).filter((x) => gut[x.k]).length;
  return <div className="ansicht stapel" style={{ gap: 20 }}><div className="zeile" style={{ alignItems: 'end' }}><div className="fuell"><Head h={t('Widersprüche')} p={t('Augenfarben, Alter, Wochentage, Orte, Namen und Zeitform: Das Programm vergleicht das ganze Buch mit sich selbst und mit dem Codex.')} /></div>{(hid > 0 || old) && <button className="btn" aria-pressed={old} onClick={() => setOld(!old)}>{old ? t('Zurück zu den offenen') : t('Für gut befunden ({0})', hid)}</button>}</div>
    {!l ? <p className="leise">{t('Vergleiche das ganze Buch …')}</p> : !show.length ? <div className="leer-hinweis"><Scale size={34} /><h3>{t('Nichts gefunden')}</h3><p className="leise">{t('Je mehr im Codex und auf den Karteikarten steht (Aussehen, Geburtstag, Datum und Ort der Szenen), desto mehr kann das Programm vergleichen. Alles findet es nicht.')}</p><button className="btn" onClick={() => set({ view: 'codex' })}>{t('Zum Codex')}</button></div>
      : <><p className="klein leise">{show.length === 1 ? t('1 Stelle zum Nachsehen. Manches ist Absicht, dann klick auf „Stimmt so“.') : t('{0} Stellen zum Nachsehen. Manches ist Absicht, dann klick auf „Stimmt so“.', show.length)}</p><div className="funde">{show.map((x) => { const [h, p] = say(x); return <article key={x.k}><header><div><b>{h}</b><p>{p}</p></div><button className="btn klein" onClick={() => ok(x, !old)}>{old ? t('Wieder melden') : t('Stimmt so')}</button></header>
        <div className="belege">{x.stellen.map((s, i) => s.codex ? <button key={i} onClick={() => openCodex(s.codex!)}><small className="leise">{t('Im Codex')}</small><span>{codex[s.codex]?.name}: <mark>{s.wort}</mark></span></button> : <button key={i} onClick={() => jumpTo({ scene: s.scene!, block: s.block, from: s.from, to: s.to })}><small className="leise">{placeOf(s.scene!) ? `${placeOf(s.scene!)} › ` : ''}{s.titel ?? find(s.scene)?.title}</small>{s.satz && <span>{split(s.satz, s.wort)}</span>}</button>)}</div></article>; })}</div></>}
  </div>;
}
const split = (s: string, w?: string) => { const i = w ? s.indexOf(w) : -1; return i < 0 || !w ? s : <>{s.slice(0, i)}<mark>{w}</mark>{s.slice(i + w.length)}</>; };
