import { StrictMode, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { pageLanguage, setDocumentLanguage } from '../shared/document';
import { STRINGS } from '../results/strings';
import { open, type Keys } from './event';
import { readKeys, rows, type Event } from './table';
import '../results/style.css';

const language = pageLanguage();
const T = STRINGS[language];
setDocumentLanguage(language);

// A copy that is handed out can carry the keys; without them it asks for them.
const own = document.getElementById('keys')?.textContent?.trim();

/** Opens a saved event with nothing else: no app, no internet, no server. */
function Reader() {
  const [keys, setKeys] = useState<Keys | null>(() => (own ? readKeys(own) : null));
  const [event, setEvent] = useState<Event | null>(null);
  const [round, setRound] = useState<number | null>(null);
  const [failed, setFailed] = useState('');

  const takeKeys = async (file?: File) => {
    if (!file) return;
    try { setKeys(readKeys(await file.text())); setFailed(''); } catch { setFailed(T.badKeys); }
  };
  const takeEvent = async (file?: File) => {
    if (!file || !keys) return;
    try {
      const next = open(new Uint8Array(await file.arrayBuffer()), keys) as Event;
      setEvent(next);
      setRound(next.rounds?.at(-1)?.number ?? null);
      setFailed('');
    } catch (reason) {
      setEvent(null);
      setFailed((reason as Error).message === 'newer' ? T.newer : T.badFile);
    }
  };
  const head = round === null ? ['#', T.name, T.points] : [T.board, T.white, T.result, T.black];

  return (
    <>
      <h1>{event?.name ?? 'Ason Chess Reader'}</h1>
      {!keys && <label>{T.keys}<input type="file" accept=".json" onChange={(e) => void takeKeys(e.target.files?.[0])} /></label>}
      {keys && <label>{T.file}<input type="file" onChange={(e) => void takeEvent(e.target.files?.[0])} /></label>}
      {failed && <p className="cancelled" role="alert">{failed}</p>}
      {event && <p>{T.updated} {new Date(event.updatedAt).toLocaleString(language)}</p>}
      {event?.status === 'withdrawn' && <p className="cancelled">{T.withdrawn}</p>}
      {event?.status === 'cancelled' && <p className="cancelled">{T.cancelled}</p>}
      {event && event.status !== 'withdrawn' && (
        <>
          <nav>
            {event.rounds?.map((r) => <button key={r.number} type="button" className={round === r.number ? 'on' : ''} aria-label={`${T.p} ${r.number}`} onClick={() => setRound(r.number)}>{r.number}</button>)}
            <button type="button" className={round === null ? 'on' : ''} onClick={() => setRound(null)}>{T.s}</button>
          </nav>
          <table>
            <thead><tr>{head.map((text) => <th key={text}>{text}</th>)}</tr></thead>
            <tbody>{rows(event, round, T).map((r, i) => <tr key={i}>{r.map((cell, n) => <td key={n}>{cell}</td>)}</tr>)}</tbody>
          </table>
        </>
      )}
    </>
  );
}

createRoot(document.getElementById('root')!).render(<StrictMode><Reader /></StrictMode>);
