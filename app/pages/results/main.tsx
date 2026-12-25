import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { pageLanguage, setDocumentLanguage } from '../shared/document';
import { reasons, rows, scores, type Published, type Tab } from './table';
import { Replay } from '../../src/components/Replay';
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
  const [open, setOpen] = useState<number | null>(null);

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

  // S33: a page shared from WeChat is named by its title: the event and the round.
  const played = data?.rounds.length ?? 0;
  useEffect(() => { if (data) document.title = played ? `${data.name} · ${T.p} ${played}` : data.name; }, [data?.name, played]);

  const head = tab === 'p' ? [T.board, T.white, T.result, T.black] : ['#', T.name, T.points];
  const wanted = find.trim().toLowerCase();
  const shown = data ? rows(data, tab, T).filter((r) => !wanted || r.join(' ').toLowerCase().includes(wanted)) : [];

  // The table is the first column of the pairings.
  const games = tab === 'p' && data ? scores(data) : [];
  const viewed = games.find((g) => g.table === open);
  const why = tab === 'p' && data ? reasons(data, T) : [];
  const download = (text: string, title: string) => {
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([`${text}\n`], { type: 'application/x-chess-pgn' }));
    link.download = `${title}.pgn`;
    link.click();
  };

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
        <tbody>{shown.map((r, i) => (
          <tr key={i}>{r.map((cell, n) => (
            <td key={n}>
              {n === 0 && games.some((g) => g.table === cell)
                ? <button type="button" className="game" aria-label={`${T.game} ${cell}`} onClick={() => setOpen(open === cell ? null : Number(cell))}>{cell} ♟&#xFE0E;</button>
                : cell}
            </td>
          ))}</tr>
        ))}</tbody>
      </table>
      {why.length > 0 && (
        <details className="why">
          <summary>{T.why}</summary>
          <ul>{why.map((line) => <li key={line}>{line}</li>)}</ul>
        </details>
      )}
      {viewed && (
        <section className="score">
          <h2>{viewed.title}</h2>
          <Replay key={viewed.table} game={viewed.game} labels={{ first: T.first, previous: T.previous, next: T.next, last: T.last }} />
          <button type="button" onClick={() => download(viewed.game.pgn, viewed.title)}>{T.download}</button>
        </section>
      )}
    </>
  );
}

createRoot(document.getElementById('root')!).render(<StrictMode><Results /></StrictMode>);
