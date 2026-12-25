// S29: the read-only page on the local network. It only ever reads.
import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import type { Language } from '../../src/lib/i18n';
import { DEFAULTS, type LiveBoard, type Settings, type ShowData } from '../../src/lib/show';
import { Show } from '../../src/views/screen/Show';

interface Page { data: ShowData; settings: Partial<Settings>; language: Language; live: { boards: LiveBoard[]; connected: boolean } | null }

function Screen() {
  const [page, setPage] = useState<Page>();
  useEffect(() => {
    const load = () => void fetch('/screen/data.json')
      .then((r) => (r.ok ? r.json() as Promise<Page> : Promise.reject(new Error(String(r.status)))))
      .then(setPage, () => setPage((last) => last && { ...last, live: last.live && { ...last.live, connected: false } }));
    load();
    const timer = setInterval(load, 2000);
    return () => clearInterval(timer);
  }, []);
  return page ? <Show data={page.data} settings={{ ...DEFAULTS, ...page.settings }} language={page.language} live={page.live ?? undefined} /> : null;
}

createRoot(document.getElementById('root')!).render(<StrictMode><Screen /></StrictMode>);
