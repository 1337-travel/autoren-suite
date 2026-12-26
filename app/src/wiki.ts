import { api, mediaUrl } from './api';
import { SHEETS } from './fragen';
import { t } from './i18n';
import { showDate } from './kalender';
import { get, project, run, toast } from './store';
import { target } from './target';
import { KIND } from './views/Codex';
/** Der Codex als eine einzige Webseite: für Leserinnen, für das Lektorat oder zum Nachschlagen auf dem Handy. */
const h = (s: unknown) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
async function small(sha: string): Promise<string> {
  try { const i = new Image(); i.src = await mediaUrl(sha); await i.decode(); const c = document.createElement('canvas'); const k = Math.min(1, 700 / Math.max(i.naturalWidth, i.naturalHeight)); c.width = i.naturalWidth * k; c.height = i.naturalHeight * k; c.getContext('2d')!.drawImage(i, 0, 0, c.width, c.height); return c.toDataURL('image/jpeg', 0.84); } catch { return ''; }
}
export async function wikiHtml(readers: boolean): Promise<string> {
  const cx = Object.entries(get().codex).filter(([, e]) => e.name && !(readers && e.verborgen)).sort((a, b) => a[1].name.localeCompare(b[1].name, 'de'));
  // Längste Namen zuerst, damit „Anna Berg“ vor „Anna“ verlinkt wird
  const names = cx.flatMap(([id, e]) => [e.name, ...String(e.aliases ?? '').split(',')].map((n: string) => [n.trim(), id] as const)).filter(([n]) => n.length > 2).sort((a, b) => b[0].length - a[0].length);
  const by = new Map(names.map(([n, i]) => [n, i]));
  const re = names.length ? new RegExp(`(?<![\\p{L}\\p{N}])(${names.map(([n]) => h(n).replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})(?![\\p{L}\\p{N}])`, 'gu') : null;
  const link = (s: string, me: string) => { const x = h(s).replace(/\n+/g, '<br>'); return re ? x.replace(re, (m) => { const i = by.get(m.replace(/&amp;/g, '&')); return i && i !== me ? `<a href="#${i}">${m}</a>` : m; }) : x; };
  const rel = Object.values(get().relations);
  let body = '';
  let nav = '';
  for (const [k, K] of Object.entries(KIND)) {
    const l = cx.filter(([, e]) => (e.kind ?? 'figur') === k);
    if (!l.length) continue;
    nav += `<h2>${h(t(K.many))}</h2>${l.map(([i, e]) => `<a href="#${i}">${h(e.name)}</a>`).join('')}`;
    for (const [i, e] of l) {
      const img = e.image ? await small(e.image) : '';
      const facts: [string, string][] = readers ? [] : [[t('Geboren am'), showDate(e.born)], [t('Gestorben am'), showDate(e.died)], ...K.fields.map(([f, n]) => [t(n), e[f]] as [string, string]), ...(e.own ?? []).map((o: any) => [o.k, o.v]), ...SHEETS.flatMap((s) => s.q.filter(([q]) => e.q?.[q]).map(([q, n, o]) => [t(n), o ? t(o.find((x) => x[0] === e.q[q])?.[1] ?? '') : e.q[q]] as [string, string])), [t('Notizen'), e.notes]];
      const r = readers ? [] : rel.filter((x: any) => x.a === i || x.b === i).map((x: any) => { const o = x.a === i ? x.b : x.a; const n = get().codex[o]?.name; return n ? `<li><a href="#${o}">${h(n)}</a>${x.label ? `: ${h(x.label)}` : ''}</li>` : ''; }).join('');
      body += `<article id="${i}" data-n="${h(`${e.name} ${e.aliases ?? ''}`.toLowerCase())}">${img ? `<img src="${img}" alt="${h(e.name)}">` : ''}<h3>${h(e.name)}</h3><p class="k">${h(t(K.name))}${e.aliases ? `, ${t('auch')} ${h(e.aliases)}` : ''}</p>${readers ? `<p>${link(e.leser || e.summary || '', i)}</p>` : `${e.summary ? `<p class="s">${link(e.summary, i)}</p>` : ''}<dl>${facts.filter((x) => String(x[1] ?? '').trim()).map(([a, b]) => `<dt>${h(a)}</dt><dd>${link(String(b), i)}</dd>`).join('')}</dl>${r ? `<h4>${h(t('Beziehungen'))}</h4><ul>${r}</ul>` : ''}`}</article>`;
    }
  }
  const p = project();
  return `<!doctype html><html lang="${h(p.lang ?? 'de')}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${h(p.title)}: ${h(t('Die Welt des Buchs'))}</title><style>
:root{--t:#1b2030;--l:#59617a;--b:#fff;--g:#eef1f8;--a:#2b42ae;--r:#dfe4f0}@media(prefers-color-scheme:dark){:root{--t:#e6e8f0;--l:#a7afc4;--b:#1a1e2a;--g:#12151f;--a:#a6b8ff;--r:#30364a}}
*{box-sizing:border-box}html{scroll-behavior:smooth;scroll-padding-top:20px}body{margin:0;background:var(--g);color:var(--t);font:17px/1.6 Georgia,"Times New Roman",serif}a{color:var(--a)}
nav{position:fixed;inset:0 auto 0 0;width:250px;overflow:auto;padding:22px;font:15px/1.5 system-ui,sans-serif;border-right:1px solid var(--r)}nav h1{font-size:18px;margin:0 0 14px}nav h2{font-size:13px;color:var(--l);margin:18px 0 4px}nav a{display:block;text-decoration:none;color:inherit;padding:3px 0}nav input{width:100%;font:inherit;padding:8px 10px;border:1px solid var(--r);border-radius:8px;background:var(--b);color:inherit}
main{margin-left:250px;padding:26px;max-width:820px}article{background:var(--b);border-radius:6px;padding:26px 30px;margin:0 0 18px;overflow:hidden}article img{float:right;width:210px;max-width:40%;border-radius:4px;margin:0 0 14px 22px}h3{font-size:25px;line-height:1.2;margin:0}.k{color:var(--l);font:14px system-ui,sans-serif;margin:3px 0 14px}.s{font-size:19px}dt{font:600 14px system-ui,sans-serif;color:var(--l);margin-top:12px}dd{margin:0}h4{margin:18px 0 4px}ul{margin:0;padding-left:20px}
@media(max-width:760px){nav{position:static;width:auto;border:0;padding-bottom:0}nav a{display:inline-block;margin-right:14px}main{margin:0;padding:16px}}</style></head><body><nav><h1>${h(p.title)}</h1><input type="search" placeholder="${h(t('Suchen'))}" aria-label="${h(t('Suchen'))}" oninput="var q=this.value.toLowerCase();document.querySelectorAll('article').forEach(function(a){a.hidden=a.dataset.n.indexOf(q)<0&&a.textContent.toLowerCase().indexOf(q)<0})">${nav}</nav><main>${body}</main></body></html>`;
}
export const saveWiki = (readers: boolean) => run(async () => { const f = await target('html', ` ${readers ? t('Begleitheft') : t('Codex')}`); if (!f) return; await api('export.file', { path: f, text: await wikiHtml(readers) }); toast(t('Gespeichert: {0}', f.split(/[\\/]/).pop()!)); });
