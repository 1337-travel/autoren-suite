const feld = document.getElementById('code');
const stand = document.getElementById('stand');
chrome.storage.local.get('code').then(({ code }) => { feld.value = code ?? ''; });
document.getElementById('ok').addEventListener('click', async () => {
  const code = feld.value.trim();
  await chrome.storage.local.set({ code });
  stand.textContent = 'Prüfe …';
  try {
    const r = await fetch('http://127.0.0.1:38917/ok', { method: 'POST', headers: { 'content-type': 'application/json', 'x-code': code }, body: '{}' });
    stand.textContent = r.ok ? 'Verbunden. Ein Klick auf das Symbol legt die offene Seite im geöffneten Buch ab.' : (await r.json()).fehler;
  } catch {
    stand.textContent = 'Die Autoren-Suite ist nicht geöffnet oder nimmt noch keine Seiten an.';
  }
});
