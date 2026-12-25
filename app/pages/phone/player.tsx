// S28, section 3: the page a table code opens.
import { useEffect, useState } from 'react';
import type { Say } from './main';
import { ask, mark, Refused, SHOWN, type Board, type Result } from './server';
import type { Key } from './strings';

const BASIC: [Result, Key][] = [['whiteWins', 'whiteWins'], ['draw', 'draw'], ['blackWins', 'blackWins']];
const MORE: Result[] = ['whiteForfeitWin', 'blackForfeitWin', 'doubleForfeit'];
const TAKEN: Record<string, Key> = { applied: 'applied', queued: 'queued', conflict: 'conflict', same: 'same' };
const REFUSED: Record<string, Key> = {
  confirmed: 'confirmed', roundOver: 'roundOver', tooMany: 'tooMany', unknown: 'unknown', notAllowed: 'notAllowed', notPublished: 'notPublished', offline: 'offline', busy: 'busy',
};
const reason = (error: unknown) => REFUSED[error instanceof Refused ? error.message : ''] ?? 'busy';

export function Player({ code, say }: { code: string; say: Say }) {
  const [board, setBoard] = useState<Board | null>(null);
  const [picked, setPicked] = useState<Result | null>(null);
  const [more, setMore] = useState(false);
  const [said, setSaid] = useState<Key | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    void ask<Board>('/phone/board', { t: code }).then((found) => {
      setBoard(found);
      if (found.state !== 'open') setSaid(found.state);
    }, (e) => setSaid(reason(e)));
  }, [code]);
  const send = (side: 'white' | 'black') => {
    setBusy(true);
    void ask<{ taken: string }>('/phone/report', { t: code, side, result: picked, key: mark() })
      .then((a) => { setSaid(TAKEN[a.taken] ?? 'queued'); setPicked(null); }, (e) => setSaid(reason(e)))
      .finally(() => setBusy(false));
  };
  const open = board?.state === 'open';
  return (
    <>
      {board && board.number > 0 && <h1>{say('round').replace('{n}', String(board.round))} {say('board').replace('{n}', String(board.number))} {say('pairing').replace('{w}', board.white).replace('{b}', board.black)}</h1>}
      {said && <p role="status">{say(said)}</p>}
      {open && !picked && (
        <div className="big">
          {BASIC.map(([result, key]) => <button key={result} type="button" onClick={() => { setPicked(result); setSaid(null); }}>{say(key)}</button>)}
          {more ? MORE.map((result) => <button key={result} type="button" onClick={() => { setPicked(result); setSaid(null); }}>{SHOWN[result]}</button>)
            : <button type="button" onClick={() => setMore(true)}>{say('more')}</button>}
        </div>
      )}
      {open && picked && (
        <>
          <p>{SHOWN[picked]}</p>
          <h2>{say('which')}</h2>
          <div className="two">
            <button type="button" className="primary" disabled={busy} onClick={() => send('white')}>{say('white')} · {board.white}</button>
            <button type="button" className="primary" disabled={busy} onClick={() => send('black')}>{say('black')} · {board.black}</button>
          </div>
          <p><button type="button" onClick={() => setPicked(null)}>{say('back')}</button></p>
        </>
      )}
    </>
  );
}
