import { te } from './meldungen';
import { createRoot } from 'react-dom/client';
import 'prosemirror-view/style/prosemirror.css';
import 'prosemirror-tables/style/tables.css';
import './style.css';
import { App } from './App';
import { logError } from './report';
import { boot, get, run, set, toast } from './store';

addEventListener('error', (e) => logError(e.error ?? new Error(e.message)));
addEventListener('unhandledrejection', (e) => { console.error(e.reason); if (get().ready) toast(te(String((e.reason as Error)?.message ?? e.reason)), 'fehler'); });
void run(boot);
createRoot(document.getElementById('root')!).render(<App />);
if (import.meta.env.DEV || location.search.includes('test')) Object.assign(window, { __s: get, __set: set });
