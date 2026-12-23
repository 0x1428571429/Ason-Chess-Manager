import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { pageLanguage, setDocumentLanguage } from '../shared/document';
import { rows, type Published, type Tab } from './table';
import { STRINGS } from './strings';
import './style.css';

const language = pageLanguage();
const T = STRINGS[language];
setDocumentLanguage(language);

// A saved page carries its results; a shared one keeps asking for them.
const saved = JSON.parse(document.getElementById('published')?.textContent || 'null') as Published | null;

function Results() {
  const [data, setData] = useState(saved);
  const [gone, setGone] = useState(false);
  const [tab, setTab] = useState<Tab>('p');
  const [find, setFind] = useState('');

  useEffect(() => {
    if (saved) return;
    const load = () => fetch('data.json').then((r) => (r.ok ? r.json() : Promise.reject())).then(
      (next: Published) => { setData(next); setGone(false); },
      () => setGone(true),
    );
    void load();
    const timer = setInterval(load, 5000);
    return () => clearInterval(timer);
  }, []);

  const head = tab === 'p' ? [T.board, T.white, T.result, T.black] : ['#', T.name, T.points];
  const wanted = find.trim().toLowerCase();
  const shown = data ? rows(data, tab, T).filter((r) => !wanted || r.join(' ').toLowerCase().includes(wanted)) : [];

  return (
    <>
      <h1>{gone ? T.gone : data?.name}</h1>
      {data?.cancelled && <p className="cancelled">{T.cancelled}</p>}
      {data?.info?.prizes && <><h2>{T.prizes}</h2><p className="prizes">{data.info.prizes}</p></>}
      <nav>
        {(['p', 's'] as const).map((key) => (
          <button key={key} type="button" className={tab === key ? 'on' : ''} onClick={() => setTab(key)}>{T[key]}</button>
        ))}
      </nav>
      <input type="search" placeholder={T.find} value={find} onChange={(e) => setFind(e.target.value)} />
      <table>
        <thead><tr>{head.map((text) => <th key={text}>{text}</th>)}</tr></thead>
        <tbody>{shown.map((r, i) => <tr key={i}>{r.map((cell, n) => <td key={n}>{cell}</td>)}</tr>)}</tbody>
      </table>
    </>
  );
}

createRoot(document.getElementById('root')!).render(<StrictMode><Results /></StrictMode>);
