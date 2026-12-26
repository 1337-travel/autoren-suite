import { CalendarRange, CircleCheckBig, Eye, FolderSearch, GitCompareArrows, Headphones, LayoutGrid, ListChecks, ListTree, PencilLine, Search, Shapes, Spline, Scale, ScanText, SpellCheck, Target, UsersRound, Waypoints } from 'lucide-react';
import type { View } from './store';
/** Alle Ansichten. Die ersten zehn liegen auf Strg+1 bis Strg+0. */
export const VIEWS: [View, string, any][] = [['schreiben', 'Schreiben', PencilLine], ['karten', 'Karten', LayoutGrid], ['gliederung', 'Gliederung', ListTree], ['plot', 'Plot', Spline], ['zeit', 'Zeitleiste', CalendarRange], ['codex', 'Codex', UsersRound], ['tafel', 'Tafel', Shapes], ['recherche', 'Recherche', FolderSearch], ['pruefen', 'Alle Berichte', CircleCheckBig], ['ausgabe', 'Veröffentlichen', Eye], ['fortschritt', 'Fortschritt', Target], ['handlung', 'Handlung', Waypoints], ['stilgang', 'Sätze', Search], ['fehler', 'Fehler', SpellCheck], ['anhoeren', 'Anhören', Headphones], ['augen', 'Andere Augen', Eye], ['vergleich', 'Vergleichen und lernen', Scale], ['plan', 'Dein Plan', ListChecks], ['widerspruch', 'Widersprüche', GitCompareArrows], ['stil', 'Stilprüfung', ScanText]];
/** Die vier Schritte auf dem Weg zum Buch. Jeder zeigt nur, was man dabei braucht. */
export const STEPS: { id: string; name: string; show: View[]; nummern?: boolean }[] = [
  { id: 'planen', name: 'Planen', show: ['plan', 'karten', 'gliederung', 'plot', 'zeit', 'codex', 'tafel', 'recherche', 'fortschritt'] },
  { id: 'schreiben', name: 'Schreiben', show: ['schreiben'] },
  { id: 'ueberarbeiten', name: 'Überarbeiten', show: ['handlung', 'widerspruch', 'stil', 'stilgang', 'fehler', 'anhoeren', 'augen', 'vergleich', 'pruefen'], nummern: true },
  { id: 'veroeffentlichen', name: 'Veröffentlichen', show: ['ausgabe'] },
];
export const stepOf = (v: View) => STEPS.find((s) => s.show.includes(v)) ?? STEPS[1];
export const viewName = (v: View) => VIEWS.find((x) => x[0] === v)?.[1] ?? v;
export const viewIcon = (v: View) => VIEWS.find((x) => x[0] === v)?.[2];
