import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { pageLanguage, setDocumentLanguage } from '../shared/document';
import { Deputy } from './deputy';
import { Player } from './player';
import { TEXT, type Key } from './strings';
import './page.css';

const language = pageLanguage();
setDocumentLanguage(language);
export type Say = (key: Key) => string;
const say: Say = (key) => TEXT[language][key];
document.title = say('title');

/** The page the self-check asks a phone to open (S28 R16). */
function Test() {
  const [answer, setAnswer] = useState<Key>('sending');
  useEffect(() => {
    void fetch('/phone/test', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{}' })
      .then((r) => setAnswer(r.ok ? 'connected' : 'offline'), () => setAnswer('offline'));
  }, []);
  return <h1 role="status">{say(answer)}</h1>;
}

function Page() {
  const [hash, setHash] = useState(location.hash);
  useEffect(() => {
    const changed = () => setHash(location.hash);
    window.addEventListener('hashchange', changed);
    return () => window.removeEventListener('hashchange', changed);
  }, []);
  const code = new URLSearchParams(hash.slice(1)).get('t');
  if (code) return <Player key={code} code={code} say={say} />;
  return hash === '#test' ? <Test /> : <Deputy say={say} />;
}

createRoot(document.getElementById('root')!).render(<StrictMode><Page /></StrictMode>);
