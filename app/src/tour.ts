import { api } from './api';
import { t } from './i18n';
import { get, opened, project, put, run, set, setPrefs, toast } from './store';

/** Exercise book: a full novel with around 600 pages to try out search, sentence and edition. */
export async function openDemo() {
  await run(async () => {
    toast(t('Lege das Übungsbuch an …'));
    opened(await api('project.demo', { parent: get().prefs.ordner ?? get().info.home }));
    const F: [string, string, string, boolean?][] = [
      ['Wilhelm', 'Wilhelm Meister, Meister', 'Kaufmannssohn, der zum Theater will.', true], ['Mariane', 'Marianen', 'Schauspielerin, Wilhelms erste Liebe.'], ['Barbara', '', 'Marianes alte Dienerin.'], ['Werner', '', 'Wilhelms Freund und Schwager, denkt in Zahlen.'],
      ['Philine', 'Philinen', 'Schauspielerin, leichtlebig und klug.', true], ['Laertes', '', 'Schauspieler, enttäuscht von den Frauen.'], ['Mignon', '', 'Rätselhaftes Kind, das Wilhelm freikauft.', true], ['Harfner', 'der Alte, Augustin', 'Alter Sänger mit einer schweren Schuld.'],
      ['Aurelie', 'Aurelien', 'Schauspielerin, Schwester von Serlo.'], ['Serlo', '', 'Theaterdirektor.'], ['Jarno', '', 'Kühler Menschenkenner, gehört zur Turmgesellschaft.'], ['Lothario', '', 'Baron, Haupt der Turmgesellschaft.'], ['Therese', 'Theresen', 'Tüchtige Gutsverwalterin.'], ['Natalie', 'Natalien', 'Die „Amazone“, Lotharios Schwester.', true], ['Felix', '', 'Kind, dessen Herkunft lange unklar bleibt.'], ['Melina', '', 'Schauspieler und später Direktor der Truppe.']];
    const id: Record<string, string> = {};
    for (const [name, aliases, summary, main] of F) id[name] = (await put('codex', '', { kind: 'figur', name, aliases, summary, main: main ?? null }))!;
    for (const [a, b, label] of [['Wilhelm', 'Mariane', 'liebt'], ['Barbara', 'Mariane', 'dient'], ['Wilhelm', 'Werner', 'Freund'], ['Wilhelm', 'Mignon', 'beschützt'], ['Harfner', 'Mignon', 'Vater'], ['Serlo', 'Aurelie', 'Bruder'], ['Lothario', 'Natalie', 'Bruder'], ['Lothario', 'Therese', 'liebt'], ['Wilhelm', 'Natalie', 'liebt'], ['Jarno', 'Lothario', 'Vertrauter']]) await put('relations', '', { a: id[a], b: id[b], label });
    const { refresh } = await import('./store');
    await refresh();
  });
}
/** Tour with the completed sample book. If there is already the book, it continues there. */
export async function openTour() {
  await run(async () => {
    const p = get().prefs.beispiel as string | undefined;
    let da = false;
    if (p) { try { await api('project.peek', { dir: p }); if (get().path !== p) opened(await api('project.open', { dir: p })); da = !!project().beispiel; } catch { /* moved or deleted: create new */ } }
    if (!da) {
      toast(t('Lege das Beispielbuch an …'));
      const { anlegen } = await import('./samples');
      await anlegen();
      await setPrefs({ beispiel: get().path, rundgang: 0 });
    }
    else if (project().beispiel !== undefined) { const { nachruesten, STAND } = await import('./samples'); if (project().beispiel !== STAND) await nachruesten(); }
    set({ tour: Number(get().prefs.rundgang ?? 0) });
  });
}
