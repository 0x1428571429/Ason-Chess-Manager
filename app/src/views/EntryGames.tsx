// The table of the games of a round, and under it who is not at a board.
import type { Dispatch, RefObject, SetStateAction } from 'react';
import { points, RESULTS, type ByeType, type GameResult, type Tournament } from '../lib/api';
import type { Results } from '../lib/entry';
import type { Translate } from '../lib/i18n';
import { boardNumber } from '../lib/seats';
import { Btn } from '../components/ui';
import { BYES, ROW, type Again, type Find, type Model } from './entryModel';

type Props = {
  t: Translate; current: Tournament['rounds'][number]; round: number; model: Model; beyond: boolean; checking: boolean;
  rows: number[]; first: number; end: number; results: Results; byes: Tournament['rounds'][number]['byes'];
  again: Again | null; menu: number; byeAt: number | null;
  scroller: RefObject<HTMLDivElement | null>; setScroll: (scroll: { top: number; height: number }) => void;
  verifiedOf: (board: number) => boolean | undefined; unratedOf: (result: GameResult) => boolean;
  name: (n: number) => string; before: (n: number) => string; shown: (result: GameResult | null) => string; worth: (kind: ByeType) => number;
  focusRow: (focus: number) => void; enter: (board: number, value: GameResult | null, move: boolean) => void; flipColors: (board: number) => void;
  setFind: Dispatch<SetStateAction<Find | null>>; setMenu: (menu: number) => void; setByeAt: (player: number) => void; setSpecial: (special: boolean) => void;
};

export function EntryGames({
  t, current, round, model, beyond, checking, rows, first, end, results, byes, again, menu, byeAt, scroller, setScroll,
  verifiedOf, unratedOf, name, before, shown, worth, focusRow, enter, flipColors, setFind, setMenu, setByeAt, setSpecial,
}: Props) {
  return (
    <div className="games" hidden={beyond} ref={scroller} onScroll={(e) => setScroll({ top: e.currentTarget.scrollTop, height: e.currentTarget.clientHeight })}>
      <div className="game head">
        <span>{t('board')}</span><span>#</span><span>{t('white')}</span><span>{t('points')}</span>
        <span>{t('result')}</span><span>{t('points')}</span><span>{t('black')}</span><span>#</span>
      </div>
      {model.missing && !rows.length && <p className="hint empty">{t('noneMissing')}</p>}
      <div style={{ height: first * ROW }} />
      {rows.slice(first, end).map((i) => {
        const board = current.boards[i];
        const result = results[i];
        const checked = verifiedOf(i);
        const hidden = checking && result !== 'adjourned' && checked !== true;
        const waiting = again && again.round === round && again.board === i && i === model.focus ? again : null;
        return (
          <div key={i} className={`game${i === model.focus && byeAt === null ? ' current' : ''}${checked === false ? ' held' : ''}${checking && checked === true ? ' matched' : ''}`} aria-current={i === model.focus && byeAt === null} aria-selected={i === model.focus && byeAt === null} onClick={() => { focusRow(i); setFind(null); }}
            onContextMenu={(e) => { e.preventDefault(); focusRow(i); setMenu(i); }}>
            <span>{boardNumber(current, i)}</span><span>{board.white}</span><span className="clip">{name(board.white)}</span><span>{before(board.white)}</span>
            <span className="result">
              <button type="button" tabIndex={-1} className={waiting ? 'waiting' : undefined} aria-label={t('result')} title={!hidden && result && unratedOf(result) ? t('unratedHint') : undefined}
                onClick={(e) => { e.stopPropagation(); focusRow(i); setMenu(menu === i ? -1 : i); }}>
                {hidden ? '?' : `${checking && checked ? '✓ ' : ''}${shown(result) || '–'}`}
              </button>
              {waiting && <span className="again" role="status">{t('pressAgain', waiting.label, shown(waiting.value))}</span>}
              {menu === i && (
                <ul>
                  {RESULTS.map((value) => (
                    <li key={value}><button type="button" onClick={(e) => { e.stopPropagation(); setMenu(-1); enter(i, value, true); }}>{shown(value)}</button></li>
                  ))}
                  {!checking && (
                    <>
                      <li><button type="button" onClick={(e) => { e.stopPropagation(); setMenu(-1); enter(i, null, false); }}>{t('clearResult')}</button></li>
                      <li><button type="button" onClick={(e) => { e.stopPropagation(); setMenu(-1); flipColors(i); }}>{t('playedOtherColors')}</button></li>
                    </>
                  )}
                </ul>
              )}
            </span>
            <span>{before(board.black)}</span><span className="clip">{name(board.black)}</span><span>{board.black}</span>
          </div>
        );
      })}
      <div style={{ height: (rows.length - end) * ROW }} />
      {current.byes.length > 0 && (
        <>
          <h3>{t('byesAndAbsent')}</h3>
          {byes.map((bye) => (
            <div key={bye.player} className={`game bye${byeAt === bye.player ? ' current' : ''}`} aria-current={byeAt === bye.player}
              ref={byeAt === bye.player ? (row) => row?.scrollIntoView({ block: 'nearest' }) : undefined}
              onClick={() => { if (bye.kind !== 'pairing') { setByeAt(bye.player); setMenu(-1); setSpecial(false); } }}>
              <span /><span>{bye.player}</span><span className="clip">{name(bye.player)}</span><span />
              <span>{t(BYES[bye.kind])}</span><span>{points(worth(bye.kind))}</span><span /><span />
            </div>
          ))}
        </>
      )}
    </div>
  );
}
