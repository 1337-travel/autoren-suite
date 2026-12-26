import { Box, ChevronDown, ChevronRight, Dices, Flag, Lightbulb, MapPin, Plus, Trash2, User, Users, Volume2, X } from 'lucide-react';
import { Life, Sheets } from '../ui/CodexTools';
import { Fragment, lazy, Suspense, useEffect, useMemo, useState } from 'react';
import { api, mediaUrl } from '../api';
import { newId } from '../editor/suggest';
import { num, t } from '../i18n';
import { chapterName, del, flushAll, get, parentOf, put, run, scenes, set, setPrefs, useStore } from '../store';
import { Auftritte } from './Auftritte';
import { Family, KIN } from './Family';
import { Check, confirm, Edit, F, IB, menuAt, Sel } from '../ui/kit';
import * as tts from '../editor/tts';

const Graph = lazy(() => import('./Graph').then((m) => ({ default: m.Graph })));
type Field = [string, string, boolean?];
export const KIND: Record<string, { name: string; many: string; icon: any; fields: Field[] }> = {
  figur: { name: 'Figur', many: 'Figuren', icon: User, fields: [['role', 'Rolle in der Geschichte'], ['age', 'Alter, wenn du kein Geburtsdatum einträgst'], ['life', 'Geboren und gestorben'], ['look', 'Aussehen', true], ['want', 'Was sie will', true], ['need', 'Was sie braucht', true], ['fear', 'Angst, wunder Punkt', true], ['voice', 'Sprache und Eigenheiten', true], ['past', 'Vorgeschichte', true], ['arc', 'Entwicklung', true]] },
  ort: { name: 'Ort', many: 'Orte', icon: MapPin, fields: [['region', 'Liegt in'], ['look', 'Aussehen', true], ['sound', 'Geräusche, Gerüche, Licht', true], ['past', 'Geschichte', true]] },
  gegenstand: { name: 'Gegenstand', many: 'Gegenstände', icon: Box, fields: [['look', 'Aussehen', true], ['owner', 'Gehört'], ['meaning', 'Bedeutung', true]] },
  gruppe: { name: 'Gruppe', many: 'Gruppen', icon: Users, fields: [['goal', 'Ziel', true], ['members', 'Mitglieder', true], ['past', 'Geschichte', true]] },
  begriff: { name: 'Begriff', many: 'Begriffe und Regeln', icon: Lightbulb, fields: [['meaning', 'Bedeutung', true], ['rules', 'Regeln und Grenzen', true]] },
  ereignis: { name: 'Ereignis', many: 'Ereignisse', icon: Flag, fields: [['when', 'Wann'], ['meaning', 'Folgen', true]] },
};
export function Pic({ sha, alt, size = 40 }: { sha?: string; alt: string; size?: number }) {
  const [u, setU] = useState('');
  useEffect(() => { setU(''); if (sha) mediaUrl(sha).then(setU).catch(() => {}); }, [sha]);
  return u ? <img src={u} alt={alt} style={{ width: size, height: size, objectFit: 'cover', borderRadius: size > 60 ? 5 : '50%', flex: 'none' }} /> : null;
}
/** Aussprache für das Vorlesen, zum Beispiel „Schiwon“ für Siobhán. */
function Spoken({ e, save }: { e: any; save: (v: string) => void }) {
  const b = tts.useBuiltin();
  const lang = useStore((s) => s.settings.project?.lang) ?? 'de';
  if (!b.ready) return null;
  return <F l={t('Aussprache')}><div className="zeile"><Edit value={e.say} placeholder={t('nur wenn der Name falsch vorgelesen wird, z. B. „Schiwon“ für Siobhán')} onSave={save} /><IB title={t('Anhören')} onClick={() => run(async () => { await tts.sample(e.say || e.name || '', lang); })}><Volume2 size={17} /></IB></div></F>;
}
export function Codex() {
  const codex = useStore((s) => s.codex);
  const rel = useStore((s) => s.relations);
  const mode = useStore((s) => s.prefs.codexAnsicht) ?? 'liste';
  const [id, setId] = useState<string | null>(null);
  const [q, setQ] = useState('');
  const [where, setWhere] = useState<Record<string, Record<string, number>>>({});
  useEffect(() => { const f = (e: Event) => { setId((e as CustomEvent).detail); void setPrefs({ codexAnsicht: 'liste' }); }; addEventListener('codex', f); return () => removeEventListener('codex', f); }, []);
  useEffect(() => { const h = setTimeout(() => run(async () => { await flushAll(); setWhere(await api('codex.where')); }), 400); return () => clearTimeout(h); }, [codex]);
  const totals = useMemo(() => { const c: Record<string, number> = {}; Object.values(where).forEach((m) => Object.entries(m).forEach(([k, n]) => { c[k] = (c[k] ?? 0) + n; })); return c; }, [where]);
  const list = Object.entries(codex).filter(([, e]) => !q || JSON.stringify(e).toLowerCase().includes(q.toLowerCase())).sort((a, b) => (a[1].name ?? '').localeCompare(b[1].name ?? ''));
  const add = async (kind: string) => { const i = newId(); await put('codex', i, { kind, name: t(KIND[kind].name) }); setId(i); };
  // Ohne Auswahl den ersten Eintrag zeigen statt einer leeren Seite
  const first = Object.keys(KIND).flatMap((k) => list.filter(([, x]) => (x.kind ?? 'figur') === k))[0]?.[0];
  useEffect(() => { if (!id && first && !q) setId(first); }, [id, first]); // eslint-disable-line
  const e = id ? codex[id] : null;
  const K = KIND[e?.kind ?? 'figur'] ?? KIND.figur;
  const order = scenes(get().binder);
  // Auftritte nach dem Ende einer Figur
  const endAt = e ? Math.max(-1, ...(e.states ?? []).filter((x: any) => x.end).map((x: any) => order.findIndex((n) => n.id === x.from))) : -1;
  const late = endAt >= 0 ? order.slice(endAt + 1).filter((n) => where[n.id]?.[id!]) : [];
  const S = (k: string, v: unknown) => put('codex', id!, { [k]: v, ...(k === 'name' ? { vorlage: null } : {}) });
  return (
    <>
      <div className="ansicht-kopf"><h2>{t('Codex')}</h2><span className="fuell" /><Sel v={mode} on={(v) => setPrefs({ codexAnsicht: v })} aria-label={t('Ansicht')} style={{ width: 'auto' }} o={[['liste', t('Einträge')], ['netz', t('Beziehungen')], ['stammbaum', t('Stammbaum')], ['auftritte', t('Wer kommt wo vor')]]} /><button className="btn" onClick={(x) => menuAt(x.currentTarget, [{ label: t('Namen finden …'), run: () => set({ modal: { name: 'namen' } }) }, { label: t('Kalender dieser Welt …'), run: () => set({ modal: { name: 'kalender' } }) }, null, { label: t('Personenverzeichnis oder Glossar …'), run: () => set({ modal: { name: 'verzeichnis' } }) }, null, { label: t('Als Webseite für mich'), run: () => void import('../wiki').then((m) => m.saveWiki(false)) }, { label: t('Als Begleitheft für Leser'), run: () => void import('../wiki').then((m) => m.saveWiki(true)) }])}>{t('Werkzeuge')}<ChevronDown size={15} /></button><button className="btn haupt" onClick={(x) => menuAt(x.currentTarget, Object.entries(KIND).map(([k, v]) => ({ label: t(v.name), icon: <v.icon size={15} />, run: () => { void setPrefs({ codexAnsicht: 'liste' }); void add(k); } })))}><Plus size={16} />{t('Neuer Eintrag')}</button></div>
      {mode === 'netz' ? <Suspense fallback={<div className="leer">{t('Lade …')}</div>}><Graph open={(i) => { setId(i); void setPrefs({ codexAnsicht: 'liste' }); }} /></Suspense>
        : mode === 'stammbaum' ? <Family open={(i) => { setId(i); void setPrefs({ codexAnsicht: 'liste' }); }} />
        : mode === 'auftritte' ? <div className="ansicht"><Auftritte open={(i) => { setId(i); void setPrefs({ codexAnsicht: 'liste' }); }} /></div>
        : <div className="zwei">
          <nav><input value={q} placeholder={t('Codex durchsuchen')} aria-label={t('Codex durchsuchen')} onChange={(x) => setQ(x.target.value)} style={{ marginBottom: 8 }} />
            {Object.entries(KIND).map(([k, v]) => { const l = list.filter(([, x]) => (x.kind ?? 'figur') === k); return l.length ? <section key={k} style={{ marginBottom: 12 }}><h3 style={{ padding: '4px 9px' }}>{t(v.many)}</h3><div className="liste">{l.map(([i, x]) => <button key={i} className={i === id ? 'an' : ''} onClick={() => setId(i)}>{x.image ? <Pic sha={x.image} alt="" size={24} /> : <v.icon size={16} />}<span className="fuell kurz">{x.name}</span>{totals[i] > 0 && <span className="klein leise zahl" title={t('{0}-mal im Text genannt', num(totals[i]))}>{num(totals[i])}×</span>}</button>)}</div></section> : null; })}
            {!list.length && <p className="leise klein" style={{ padding: 9 }}>{q ? t('Nichts gefunden.') : t('Leg Figuren, Orte und Gegenstände an. Ihre Namen werden im Text erkannt, auch gebeugt.')}</p>}</nav>
          <div>{!e ? <div className="leer"><h2>{t('Figuren, Orte und Dinge')}</h2><p>{t('Wähle links einen Eintrag oder leg einen an. Das Programm erkennt die Namen dann überall im Text.')}</p>{!Object.keys(codex).length && <button className="btn haupt" onClick={() => void add('figur')}>{t('Erste Figur anlegen')}</button>}</div> : (
            <div className="stapel" key={id} style={{ padding: '22px 28px', maxWidth: 820 }}>
              <div className="zeile" style={{ alignItems: 'start', gap: 20 }}>
                <div className="stapel fuell"><F l={t('Name')}><div className="zeile"><Edit value={e.name} style={{ font: '600 20px var(--buch)' }} onSave={(v) => S('name', v)} />{['figur', 'ort'].includes(e.kind ?? 'figur') && <IB title={t('Namen finden')} onClick={() => set({ modal: { name: 'namen', data: { id } } })}><Dices size={17} /></IB>}</div></F>
                  <F l={t('Andere Namen')}><Edit value={Array.isArray(e.aliases) ? e.aliases.join(', ') : e.aliases} placeholder={t('Spitznamen, Titel, mit Komma getrennt')} onSave={(v) => S('aliases', v)} /></F>
                  <Spoken e={e} save={(v) => S('say', v)} />
                  <div className="zeile"><F l={t('Art')}><Sel v={e.kind ?? 'figur'} on={(v) => S('kind', v)} o={Object.entries(KIND).map(([k, v]) => [k, t(v.name)])} /></F><F l={t('Im Text erkennen')}><Sel v={e.match ?? ''} on={(v) => S('match', v)} o={[['', t('auch gebeugt')], ['genau', t('nur genau so')], ['aus', t('nicht')]]} /></F></div></div>
                <button className="codexbild" title={t('Bild wählen')} onClick={() => set({ modal: { name: 'bild', data: { id } } })}>{e.image ? <Pic sha={e.image} alt={e.name} size={130} /> : <span className="leerbild"><K.icon size={34} aria-hidden /></span>}<span className="btn klein">{e.image ? t('Anderes Bild') : t('Bild wählen')}</span></button>
              </div>
              <F l={t('In einem Satz')}><Edit area rows={2} value={e.summary} onSave={(v) => S('summary', v)} /></F>
              {(e.kind ?? 'figur') === 'figur' && <Life id={id!} e={e} at={order.filter((n) => where[n.id]?.[id!] || n.pov === id).map((n) => n.id)} save={S} />}
              {K.fields.filter(([k]) => (k === 'life' ? !!e.life : k === 'age' ? !!e.age || !e.born : true)).map(([k, l, a]) => <F key={k} l={t(l)}><Edit area={a} rows={2} value={e[k]} onSave={(v) => S(k, v)} /></F>)}
              {(e.own ?? []).map((o: { k: string; v: string }, i: number) => <div key={i} className="zeile" style={{ alignItems: 'start' }}><Edit value={o.k} aria-label={t('Feldname')} style={{ width: 180 }} onSave={(v) => S('own', e.own.map((y: any, j: number) => (j === i ? { ...y, k: v } : y)))} /><Edit area rows={2} value={o.v} aria-label={o.k} onSave={(v) => S('own', e.own.map((y: any, j: number) => (j === i ? { ...y, v } : y)))} /><IB title={t('Feld entfernen')} onClick={() => S('own', e.own.filter((_: any, j: number) => j !== i))}><X size={15} /></IB></div>)}
              <button className="btn" style={{ justifySelf: 'start' }} onClick={() => S('own', [...(e.own ?? []), { k: t('Eigenes Feld'), v: '' }])}>{t('Eigenes Feld hinzufügen')}</button>
              <Sheets key={`q${id}`} e={{ ...e, __id: id }} save={S} />
              <details><summary>{t('Für die Leser')}</summary><div className="stapel" style={{ paddingTop: 8 }}><F l={t('Text für die Leser')} hint={t('Steht im Personenverzeichnis, im Glossar und im Begleitheft. Leer: der Satz oben.')}><Edit area rows={2} value={e.leser} onSave={(v) => S('leser', v)} /></F>{(e.kind ?? 'figur') === 'figur' && <F l={t('Gruppe im Verzeichnis')}><Edit value={e.gruppe} placeholder={t('zum Beispiel: Am Hof, Im Dorf')} onSave={(v) => S('gruppe', v)} /></F>}<Check l={t('Den Lesern verschweigen')} v={!!e.verborgen} on={(v) => S('verborgen', v || null)} /></div></details>
              <F l={t('Notizen')}><Edit area rows={5} value={e.notes} onSave={(v) => S('notes', v)} /></F>
              <h3>{t('Zustand im Lauf der Geschichte')}</h3>
              <p className="klein leise">{t('Was gilt ab welcher Szene? Zum Beispiel: verletzt, wohnt in Bremen, tot. Der Text erscheint, wenn du im Manuskript über den Namen fährst.')}</p>
              {(e.states ?? []).map((x: any, i: number) => <div key={i} className="zeile"><Sel v={x.from ?? ''} aria-label={t('Ab Szene')} style={{ flex: 1 }} on={(v) => S('states', e.states.map((y: any, j: number) => (j === i ? { ...y, from: v } : y)))} o={[['', '–'], ...order.filter((n) => n.kind === 'scene').map((n) => [n.id, `${parentOf(n.id)?.title} › ${n.title}`] as [string, string])]} /><Edit value={x.text} aria-label={t('Zustand')} style={{ flex: 1 }} onSave={(v) => S('states', e.states.map((y: any, j: number) => (j === i ? { ...y, text: v } : y)))} /><span title={t('Tritt danach nicht mehr auf')}><Check l={t('Ende')} v={!!x.end} on={(v) => S('states', e.states.map((y: any, j: number) => (j === i ? { ...y, end: v || undefined } : y)))} /></span><IB title={t('Zustand entfernen')} onClick={() => S('states', e.states.filter((_: any, j: number) => j !== i))}><X size={15} /></IB></div>)}
              {late.length > 0 && <p style={{ color: 'var(--rot)' }}>{t('Kommt nach dem eingetragenen Ende noch vor in')}: {late.map((n) => n.title).join(', ')}</p>}
              <button className="btn" style={{ justifySelf: 'start' }} onClick={() => S('states', [...(e.states ?? []), { from: get().focus && order.some((n) => n.id === get().focus) ? get().focus : '', text: '' }])}>{t('Zustand hinzufügen')}</button>
              <h3>{t('Beziehungen')}</h3>
              {Object.entries(rel).filter(([, r]) => r.a === id || r.b === id).map(([ri, r]) => { const o = r.a === id ? r.b : r.a; return <div key={ri} className="zeile"><Sel v={o} aria-label={t('Mit')} on={(v) => put('relations', ri, r.a === id ? { b: v } : { a: v })} o={Object.entries(codex).filter(([i]) => i !== id).map(([i, x]) => [i, x.name])} /><Sel v={r.kin === 'eltern' && r.b === id ? 'kind' : r.kin ?? ''} aria-label={t('Verwandtschaft')} style={{ width: 150 }} on={(v) => put('relations', ri, v === 'kind' ? { a: o, b: id, kin: 'eltern' } : v === 'eltern' ? { a: id, b: o, kin: 'eltern' } : { kin: v || null })} o={Object.entries(KIN).map(([k, l]) => [k, t(l)])} /><Edit value={r.label} placeholder={t('z. B. Schwester, schuldet Geld')} aria-label={t('Beziehung')} onSave={(v) => put('relations', ri, { label: v })} /><IB title={t('Beziehung entfernen')} onClick={() => del('relations', [ri])}><X size={15} /></IB></div>; })}
              <button className="btn" style={{ justifySelf: 'start' }} disabled={Object.keys(codex).length < 2} onClick={() => put('relations', newId(), { a: id, b: Object.keys(codex).find((x) => x !== id), label: '' })}>{t('Beziehung hinzufügen')}</button>
              <Mentions id={id!} where={where} order={order} />
              {(e.kind ?? 'figur') === 'figur' && <Check l={t('Hauptfigur')} v={!!e.main} on={(v) => S('main', v || null)} />}
              <Check l={t('In der ganzen Reihe')} v={!!e.series} on={(v) => S('series', v || null)} />
              <button className="btn weg" style={{ justifySelf: 'start', marginTop: 10 }} onClick={() => confirm(t('Eintrag löschen?'), t('„{0}“ und seine Beziehungen werden gelöscht. Der Text in den Szenen ändert sich nicht.', e.name), t('Löschen'), () => { void del('relations', Object.entries(rel).filter(([, r]) => r.a === id || r.b === id).map((x) => x[0])); void del('codex', [id!]); setId(null); })}><Trash2 size={15} />{t('Eintrag löschen')}</button>
            </div>)}</div>
        </div>}
    </>
  );
}
type Mention = { scene: string; block: number; from: number; to: number; word: string; before: string; after: string };
/** Wo ein Eintrag vorkommt: erste und letzte Stelle, längste Pause, benutzte Namen, jede Nennung zum Anspringen. */
function Mentions({ id, where, order }: { id: string; where: Record<string, Record<string, number>>; order: ReturnType<typeof scenes> }) {
  const [r, setR] = useState<{ hits: Mention[]; forms: Record<string, number> } | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const at = order.map((n, i) => (where[n.id]?.[id] ? i : -1)).filter((i) => i >= 0);
  const key = at.map((i) => where[order[i].id][id]).join();
  useEffect(() => { let off = false; setR(null); if (at.length) void run(async () => { const x = await api('codex.mentions', { id }); if (!off) setR(x as any); }); return () => { off = true; }; }, [id, key]); // eslint-disable-line
  if (!at.length) return <><h3>{t('Kommt vor in')}</h3><p className="leise">{t('Noch in keiner Szene.')}</p></>;
  const name = (i: number) => `${chapterName(order[i].id)} › ${order[i].title}`;
  let gap = [0, 0, 0];
  for (let i = 1; i < at.length; i++) if (at[i] - at[i - 1] - 1 > gap[0]) gap = [at[i] - at[i - 1] - 1, at[i - 1], at[i]];
  const go = (n: string) => set({ view: 'schreiben', sel: [n], focus: n });
  const L = ({ i }: { i: number }) => <a href="#" onClick={(e) => { e.preventDefault(); go(order[i].id); }}>{name(i)}</a>;
  return <><h3>{t('Kommt vor in')}</h3>
    <table className="fakten"><tbody><tr><th>{t('Zum ersten Mal')}</th><td><L i={at[0]} /></td></tr><tr><th>{t('Zuletzt')}</th><td><L i={at.at(-1)!} />{order.length - 1 - at.at(-1)! > 0 && <span className="leise"> {t('danach noch {0} Szenen ohne', order.length - 1 - at.at(-1)!)}</span>}</td></tr>
      {gap[0] > 1 && <tr><th>{t('Längste Pause')}</th><td>{t('{0} Szenen', gap[0])}, {t('zwischen')} <L i={gap[1]} /> {t('und')} <L i={gap[2]} /></td></tr>}
      {r && Object.keys(r.forms).length > 0 && <tr><th>{t('Genannt als')}</th><td>{Object.entries(r.forms).sort((a, b) => b[1] - a[1]).slice(0, 14).map(([w, n]) => `${w} (${num(n)})`).join(', ')}</td></tr>}</tbody></table>
    <div className="liste">{at.map((i) => { const n = order[i]; const on = open === n.id; return <Fragment key={n.id}><button aria-expanded={on} onClick={() => setOpen(on ? null : n.id)}>{on ? <ChevronDown size={14} /> : <ChevronRight size={14} />}<span className="fuell kurz">{name(i)}</span><span className="zahl leise">{where[n.id][id]}</span></button>
      {on && <div className="nennungen">{(r?.hits ?? []).filter((h) => h.scene === n.id).map((h, k) => <button key={k} onClick={() => set({ view: 'schreiben', sel: [n.id], focus: n.id, jump: { scene: n.id, block: h.block, from: h.from, to: h.to, n: Math.random() } })}>…{h.before}<b>{h.word}</b>{h.after}…</button>)}</div>}</Fragment>; })}</div></>;
}
