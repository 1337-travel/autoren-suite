import { TextSelection } from 'prosemirror-state';
import { useEffect, useState } from 'react';
import { api } from '../api';
import { useActive } from '../editor/SceneEditor';
import { t } from '../i18n';
import { project, run } from '../store';

/** No one is looking for synonyms on articles, interlocutors and the like. */
const KLEIN = /^(der|die|das|den|dem|des|ein|eine[nmrs]?|und|oder|aber|ich|du|er|sie|es|wir|ihr|mich|dich|sich|uns|euch|mir|dir|ihm|ihn|ihnen|sein|seine[nmrs]?|ihre[nmrs]?|mein|meine[nmrs]?|dein|deine[nmrs]?|in|im|an|am|auf|aus|bei|beim|mit|nach|von|vom|vor|zu|zum|zur|um|für|als|wie|dass|wenn|weil|nicht|the|an?|and|or|but|i|you|he|she|it|we|they|his|her|its|their|my|your|of|to|on|at|by|for|with|from|as|is|was|were|be)$/i;
const plain = (w: string) => w.replace(/\s*\([^)]*\)/g, '').trim();
/** Synonyms to the word at the mark. Click replaces it. */
export function Thesaurus() {
  const a = useActive();
  const [q, setQ] = useState('');
  const [r, setR] = useState<{ word?: string; groups?: string[][]; gegenteil?: string[]; missing?: boolean } | null>(null);
  const [n, setN] = useState<Record<string, number>>({});
  const [span, setSpan] = useState<[number, number] | null>(null);
  const st = a?.view.state;
  useEffect(() => {
    if (!st) return;
    const { from, to, empty, $from } = st.selection;
    if (!empty) { const w = st.doc.textBetween(from, to).trim(); if (w && w.length < 40) { setQ(w); setSpan([from, to]); } return; }
    if (!$from.parent.isTextblock) return;
    const s = $from.parent.textBetween(0, $from.parent.content.size, '\n', '\uFFFC');
    const l = /[\p{L}-]*$/u.exec(s.slice(0, $from.parentOffset))![0].length;
    const w = /^[\p{L}-]*/u.exec(s.slice($from.parentOffset))![0].length;
    const x = s.slice($from.parentOffset - l, $from.parentOffset + w);
    if (x.length > 1 && !KLEIN.test(x)) { setQ(x); setSpan([from - l, from + w]); }
  }, [st?.selection]); // eslint-disable-line
  useEffect(() => {
    if (!q.trim()) return setR(null);
    const h = setTimeout(() => run(async () => setR(await api('thes.look', { word: q, lang: project().lang ?? 'de' }))), 200);
    return () => clearTimeout(h);
  }, [q]);
  // How many times does the word already appear in the book? So you don't use the next favorite word
  useEffect(() => {
    if (!r || r.missing || !q.trim()) return setN({});
    let off = false;
    const w = [q, ...(r.groups ?? []).flatMap((g) => g.slice(0, 30)), ...(r.gegenteil ?? [])].map(plain).filter((x) => x && !x.includes(' '));
    void api('werkbank.zaehlen', { words: [...new Set(w)].slice(0, 160), lang: project().lang ?? 'de' }).then((x) => !off && setN(x)).catch(() => {});
    return () => { off = true; };
  }, [r]); // eslint-disable-line
  const take = (w: string) => {
    if (!a || !span) return;
    const old = a.view.state.doc.textBetween(...span);
    if (!old || old.length > 60) return;
    let x = w.replace(/\s*\([^)]*\)/g, '').trim();
    if (/^\p{Lu}/u.test(old) && !/^\p{Lu}/u.test(x)) x = x[0].toUpperCase() + x.slice(1);
    const tr = a.view.state.tr.insertText(x, ...span);
    a.view.dispatch(tr.setSelection(TextSelection.create(tr.doc, span[0], span[0] + x.length)).scrollIntoView());
    a.view.focus();
  };
  return (
    <div className="stapel">
      <input value={q} aria-label={t('Wort')} placeholder={t('Wort')} onChange={(e) => { setQ(e.target.value); setSpan(null); }} />
      {n[plain(q)] > 0 && <p className="klein leise">{n[plain(q)] === 1 ? t('Steht einmal in deinem Buch, in allen Formen.') : t('Steht {0}-mal in deinem Buch, in allen Formen.', n[plain(q)])}</p>}
      {!r ? <p className="leise">{t('Setz die Schreibmarke auf ein Wort.')}</p> : r.missing ? <p className="leise">{t('Synonyme gibt es für deutsche und englische Bücher.')}</p>
        : !r.groups?.length ? <p className="leise">{t('Nichts gefunden.')}</p> : <>{r.word !== q && <p className="klein leise">{t('Grundform')}: {r.word}</p>}{!!r.gegenteil?.length && <div className="stapel" style={{ gap: 6, borderBottom: '1px solid var(--linie)', paddingBottom: 12 }}><h4>{t('Gegenteil')}</h4><div style={{ display: 'flex', flexWrap: 'wrap', gap: 5 }}>{r.gegenteil.map((w) => <button key={w} className="btn klein" style={{ minHeight: 26, padding: '2px 8px' }} disabled={!span} onMouseDown={(e) => e.preventDefault()} onClick={() => take(w)}>{w}{n[plain(w)] > 0 && <span className="leise zahl"> {n[plain(w)]}</span>}</button>)}</div></div>}{r.groups.map((g, i) => <div key={i} style={{ display: 'flex', flexWrap: 'wrap', gap: 5, borderTop: i ? '1px solid var(--linie)' : 0, paddingTop: i ? 10 : 0 }}>{g.slice(0, 30).map((w) => <button key={w} className="btn klein" style={{ minHeight: 26, padding: '2px 8px', whiteSpace: 'normal' }} disabled={!span} onMouseDown={(e) => e.preventDefault()} onClick={() => take(w)}>{w}{n[plain(w)] > 0 && <span className="leise zahl"> {n[plain(w)]}</span>}</button>)}</div>)}</>}
    </div>
  );
}
