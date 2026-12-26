// Nur auf Klick: Seite auslesen und an das Programm auf diesem Rechner geben.
const ZIEL = 'http://127.0.0.1:38917';

async function senden(pfad, inhalt) {
  const { code } = await chrome.storage.local.get('code');
  if (!code) return { ok: false, fehlt: true, text: 'Bitte zuerst den Kopplungscode eintragen.' };
  try {
    const r = await fetch(ZIEL + pfad, { method: 'POST', headers: { 'content-type': 'application/json', 'x-code': code }, body: JSON.stringify(inhalt ?? {}) });
    const v = await r.json().catch(() => ({}));
    return { ok: r.ok, fehlt: r.status === 401, text: v.fehler ?? '' };
  } catch {
    return { ok: false, text: 'Die Autoren-Suite ist nicht geöffnet oder nimmt keine Seiten an.' };
  }
}
/** Läuft in der Seite. Ohne Skripte, mit den Adressen, die der Browser tatsächlich benutzt. */
function auslesen() {
  const k = document.documentElement.cloneNode(true);
  k.querySelectorAll('script, noscript').forEach((e) => e.remove());
  const da = document.documentElement.querySelectorAll('img');
  k.querySelectorAll('img').forEach((e, i) => { const s = da[i]?.currentSrc; if (s && !s.startsWith('blob:')) { e.setAttribute('src', s); e.removeAttribute('srcset'); } });
  // Eingetipptes gehört nicht in die Ablage
  k.querySelectorAll('input, textarea').forEach((e) => { e.removeAttribute('value'); if (e.tagName === 'TEXTAREA') e.textContent = ''; });
  return { url: location.href, html: '<!DOCTYPE html>' + k.outerHTML };
}
async function zeigen(tab, zeichen, farbe, titel) {
  await chrome.action.setBadgeBackgroundColor({ tabId: tab, color: farbe });
  await chrome.action.setBadgeText({ tabId: tab, text: zeichen });
  await chrome.action.setTitle({ tabId: tab, title: titel });
}
chrome.action.onClicked.addListener(async (tab) => {
  let s;
  try {
    [{ result: s }] = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: auslesen });
  } catch {
    return zeigen(tab.id, '!', '#b3212f', 'Diese Seite lässt sich nicht auslesen.');
  }
  const r = await senden('/clip', s);
  await zeigen(tab.id, r.ok ? '✓' : '!', r.ok ? '#1b6e47' : '#b3212f', r.ok ? 'Abgelegt' : r.text);
  if (r.fehlt) chrome.runtime.openOptionsPage();
});
