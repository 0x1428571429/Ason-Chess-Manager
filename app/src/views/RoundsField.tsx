/** How many rounds a Swiss has, held to what its players can be paired for (S10, 10). */
import { useState } from 'react';
import { Btn } from '../components/ui';
import type { ViewProps } from './Players';

export function RoundsField({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const [rounds, setRounds] = useState(String(tournament.roundsPlanned));
  const [keep, setKeep] = useState(false);
  const players = tournament.players.length;
  const typed = Number(rounds);
  // Everyone meeting everyone; an odd field needs one more round for the byes.
  const most = players + (players % 2) - 1;
  const counted = players >= 2;
  const tooMany = counted && typed !== tournament.roundsPlanned && typed > most;
  const roundRobin = counted && !tooMany && typed >= players - 1 && !tournament.rounds.length && !keep;
  const message = tooMany ? t('tooManyFor', players, most) : '';
  return (
    <>
      <label>{t('rounds')}
        <input name="rounds" type="number" min={1} max={30} value={rounds} aria-invalid={tooMany}
          // An invalid field keeps the form from being saved.
          ref={(input) => input?.setCustomValidity(message)}
          onChange={(e) => { setRounds(e.target.value); setKeep(false); }} />
      </label>
      {tooMany && <p className="error" role="alert">{message}</p>}
      {roundRobin && (
        <div className="round-hint" role="status">
          <p>{t('roundRobinHint', players, typed, players - 1)}</p>
          <Btn onClick={() => void run('set_system', { index, system: 'roundRobin' })}>{t('toRoundRobin')}</Btn>
          <Btn onClick={() => setKeep(true)}>{t('keepSwiss')}</Btn>
        </div>
      )}
      {counted && !tooMany && typed === players - 2 && !tournament.rounds.length && <p className="round-hint">{t('nearRoundLimit')}</p>}
    </>
  );
}
