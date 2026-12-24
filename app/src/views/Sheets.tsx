import { useEffect } from 'react';
import type { Round } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { boardNumber, seatsByName } from '../lib/seats';

export type Sheet = 'slips' | 'names';

/** Paper the playing hall runs on. It exists only while it is being printed. */
export function Sheets({ t, sheet, round, number, title, name, onDone }: {
  t: Translate; sheet: Sheet; round: Round; number: number; title: string;
  name: (number: number) => string; onDone: () => void;
}) {
  useEffect(() => {
    window.addEventListener('afterprint', onDone);
    const frame = requestAnimationFrame(() => window.print());
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener('afterprint', onDone);
    };
  }, [onDone]);
  const heading = `${title} · ${t('round', number)}`;
  if (sheet === 'names') {
    return (
      <div className="sheet">
        <h2>{heading}</h2>
        <table>
          <thead><tr><th>{t('name')}</th><th>{t('board')}</th><th>{t('colour')}</th><th>{t('opponent')}</th></tr></thead>
          <tbody>
            {seatsByName(round, name, document.documentElement.lang || 'en').map((s) => (
              <tr key={s.player}><td>{name(s.player)}</td><td>{s.board}</td><td>{t(s.white ? 'white' : 'black')}</td><td>{name(s.opponent)}</td></tr>
            ))}
          </tbody>
        </table>
      </div>
    );
  }
  return (
    <div className="sheet slips">
      {round.boards.map((board, i) => (
        <article key={i}>
          <header><b>{heading}</b><b>{t('board')} {boardNumber(round, i)}</b></header>
          {([['white', board.white], ['black', board.black]] as const).map(([side, player]) => (
            <div key={side}><span>{t(side)}</span><strong>{player}. {name(player)}</strong><i /></div>
          ))}
          <p>1 - 0 &emsp; ½ - ½ &emsp; 0 - 1</p>
          <footer><span>{t('signature')} ({t('white')})</span><span>{t('signature')} ({t('black')})</span></footer>
        </article>
      ))}
    </div>
  );
}
