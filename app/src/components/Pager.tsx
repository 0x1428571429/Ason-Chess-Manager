import { useEffect, useState } from 'react';
import { Btn } from './ui';

const SIZE = 100;

/** Large events are shown a page at a time, so that no list slows the window.
 *  Printing first puts every row on the page; ✕ goes back. */
export function usePage<T>(rows: T[]) {
  const [page, setPage] = useState(0);
  const [all, setAll] = useState(false);
  const pages = Math.max(1, Math.ceil(rows.length / SIZE));
  const current = Math.min(page, pages - 1);
  const start = all ? 0 : current * SIZE;
  useEffect(() => {
    if (!all) return;
    const back = () => setAll(false);
    window.addEventListener('afterprint', back);
    const frame = requestAnimationFrame(() => window.print());
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener('afterprint', back);
    };
  }, [all]);
  const print = () => (pages > 1 && !all ? setAll(true) : window.print());
  const pager = pages > 1 && (
    <div className="toolbar">
      {all ? <Btn onClick={() => setAll(false)}>✕</Btn> : (
        <>
          <Btn disabled={current === 0} onClick={() => setPage(current - 1)}>‹</Btn>
          <span>{current + 1} / {pages}</span>
          <Btn disabled={current === pages - 1} onClick={() => setPage(current + 1)}>›</Btn>
        </>
      )}
    </div>
  );
  /** Turns to the page that holds this row. */
  const reveal = (row: number) => setPage(Math.floor(Math.max(row, 0) / SIZE));
  return { start, shown: all ? rows : rows.slice(start, start + SIZE), pager, print, reveal };
}
