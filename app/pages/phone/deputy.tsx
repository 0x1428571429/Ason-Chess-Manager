// S28, section 2: an assistant arbiter's tables. Entries are kept on the phone
// until the computer has them.
import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import type { Say } from './main';
import { ask, mark, Refused, SHOWN, type DeputyBoard, type DeputyView, type Entry, type Result } from './server';

const CODE = 'deputyCode';
const WAITING = 'deputyWaiting';
const VIEW = 'deputyView';
const BATCH = 100;

function stored<T>(key: string, none: T): T {
  try {
    return JSON.parse(localStorage.getItem(key) ?? '') as T;
  } catch {
    return none;
  }
}

export function Deputy({ say }: { say: Say }) {
  const [code, setCode] = useState(() => stored(CODE, ''));
  const [view, setView] = useState<DeputyView | null>(() => stored(VIEW, null));
  const [waiting, setWaiting] = useState<Entry[]>(() => stored(WAITING, []));
  const [picking, setPicking] = useState<number | null>(null);
  const [refused, setRefused] = useState(0);
  const [wrong, setWrong] = useState(false);
  const [busy, setBusy] = useState(false);
  const sending = useRef(false);
  const keep = useCallback((next: (list: Entry[]) => Entry[]) => setWaiting((list) => {
    const kept = next(list);
    localStorage.setItem(WAITING, JSON.stringify(kept));
    return kept;
  }), []);

  /** Uploads what waits, then reads the tables again. */
  const sync = useCallback(async () => {
    if (!code || sending.current) return;
    sending.current = true;
    try {
      const reports = stored<Entry[]>(WAITING, []).slice(0, BATCH);
      if (reports.length) {
        const { results } = await ask<{ results: { key: string; error?: string }[] }>('/phone/deputy/report', { code, reports });
        const done = new Set(results.map((r) => r.key));
        keep((list) => list.filter((e) => !done.has(e.key)));
        setRefused((n) => n + results.filter((r) => r.error).length);
      }
      const found = await ask<DeputyView>('/phone/deputy', { code });
      localStorage.setItem(VIEW, JSON.stringify(found));
      setView(found);
      setWrong(false);
      setBusy(false);
    } catch (error) {
      // Out of reach: what waits stays, and goes out with the next try.
      setBusy(error instanceof Refused && error.message === 'busy');
      if (error instanceof Refused && error.message === 'notAllowed') {
        setWrong(true);
        setView(null);
        localStorage.removeItem(VIEW);
      }
    } finally {
      sending.current = false;
    }
  }, [code, keep]);

  useEffect(() => {
    void sync();
    const again = () => void sync();
    const timer = setInterval(again, 3000);
    window.addEventListener('online', again);
    return () => { clearInterval(timer); window.removeEventListener('online', again); };
  }, [sync]);

  const signIn = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const typed = String(new FormData(event.currentTarget).get('code') ?? '').trim();
    localStorage.setItem(CODE, JSON.stringify(typed));
    setCode(typed);
    setWrong(false);
  };
  const enter = (board: DeputyBoard, result: Result) => {
    const entry: Entry = { key: mark(), round: view!.round, board: board.board, white: board.white, black: board.black, result, at: Date.now() };
    keep((list) => [...list, entry]);
    setPicking(null);
    void sync();
  };

  if (!view) {
    return (
      <form onSubmit={signIn}>
        <h1>{say('deputy')}</h1>
        <input name="code" aria-label={say('code')} placeholder={say('code')} autoComplete="off" autoCapitalize="none" defaultValue={code} />{' '}
        <button type="submit" className="primary">{say('signIn')}</button>
        {wrong && <p className="error" role="alert">{say('wrongCode')}</p>}
        {busy && <p className="error" role="alert">{say('busy')}</p>}
      </form>
    );
  }
  const own = (board: DeputyBoard) => [...waiting].reverse().find((e) => e.round === view.round && e.board === board.board);
  return (
    <>
      {waiting.length > 0 && <p className="waiting" role="status">{say('toUpload').replace('{n}', String(waiting.length))}</p>}
      <h1>{view.event} · {say('round').replace('{n}', String(view.round))}</h1>
      <p>{view.name} · {view.from}–{view.to}</p>
      {refused > 0 && <p className="error" role="alert">{say('refused').replace('{n}', String(refused))}</p>}
      {view.boards.map((board) => (
        <section key={`${view.round}.${board.board}`} data-board={board.number}>
          <button type="button" className="row" aria-expanded={picking === board.board} onClick={() => setPicking(picking === board.board ? null : board.board)}>
            <span>{board.number}. {board.whiteName} – {board.blackName}</span>
            <b>{own(board) ? SHOWN[own(board)!.result] : board.result ? SHOWN[board.result] : '–'}{board.waiting && ' …'}</b>
          </button>
          {picking === board.board && (
            <div className="two">
              {(Object.keys(SHOWN) as Result[]).map((result) => <button key={result} type="button" data-result={result} onClick={() => enter(board, result)}>{SHOWN[result]}</button>)}
            </div>
          )}
        </section>
      ))}
    </>
  );
}
