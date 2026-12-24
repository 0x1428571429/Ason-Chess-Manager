import { useEffect, useMemo, useState } from 'react';
import { moveNumber, moved, placed, squareName, type Score } from '../lib/replay';
import './replay.css';

// The solid shapes for both sides, coloured by the style sheet; the text mark
// keeps the pawn from turning into an emoji.
const SHAPE: Record<string, string> = { k: '♚', q: '♛', r: '♜', b: '♝', n: '♞', p: '♟' };

export interface ReplayLabels { first: string; previous: string; next: string; last: string }

/** A board to step through a game on: ← → a half-move, Home and End the ends.
 *  Used by the desktop window and the results page. */
export function Replay({ game, labels }: { game: Score; labels: ReplayLabels }) {
  const [ply, setPly] = useState(0);
  const boards = useMemo(() => game.line.reduce((all, [, uci]) => [...all, moved(all[all.length - 1], uci)], [placed(game.start)]), [game]);
  const end = game.line.length;
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const to = event.key === 'ArrowLeft' ? (p: number) => p - 1
        : event.key === 'ArrowRight' ? (p: number) => p + 1
          : event.key === 'Home' ? () => 0
            : event.key === 'End' ? () => end : null;
      if (!to) return;
      event.preventDefault();
      setPly((p) => Math.min(end, Math.max(0, to(p))));
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [end]);
  const buttons = [
    [labels.first, '⏮', 0], [labels.previous, '‹', Math.max(0, ply - 1)], [labels.next, '›', Math.min(end, ply + 1)], [labels.last, '⏭', end],
  ] as const;
  return (
    <div className="replay">
      <div>
        <div className="replay-board" dir="ltr">
          {boards[ply].map((piece, i) => (
            <span key={i} className={(i + Math.floor(i / 8)) % 2 ? 'dark-square' : ''} data-square={squareName(i)} data-piece={piece}>
              {piece && <b className={piece === piece.toUpperCase() ? 'white-piece' : 'black-piece'}>{SHAPE[piece.toLowerCase()]}&#xFE0E;</b>}
            </span>
          ))}
        </div>
        <div className="replay-steps" dir="ltr">
          {buttons.map(([label, mark, to]) => <button key={label} type="button" aria-label={label} title={label} onClick={() => setPly(to)}>{mark}</button>)}
        </div>
      </div>
      <ol className="replay-moves" dir="ltr">
        {game.line.map(([san, , comment], i) => (
          <li key={i}>
            {moveNumber(game.start, i)}
            <button type="button" aria-current={ply === i + 1 ? 'step' : undefined} onClick={() => setPly(i + 1)}>{san}</button>
            {comment && <em>{comment}</em>}
          </li>
        ))}
        <li>{game.result}</li>
      </ol>
    </div>
  );
}
