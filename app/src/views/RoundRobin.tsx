import { useEffect, useRef, useState } from 'react';
import type { Tournament } from '../lib/api';
import type { ViewProps } from './Players';
import type { Translate } from '../lib/i18n';
import { Btn } from '../components/ui';

/** The two rounds of the first cycle that change places, as the core has it. */
export function swappedRounds(tournament: Tournament): [number, number] | null {
  const entrants = tournament.teams?.teams.length ?? tournament.players.length;
  const cycle = entrants + (entrants % 2) - 1;
  return tournament.swapLast && tournament.system === 'roundRobin' && tournament.cycles >= 2 && cycle >= 3 ? [cycle - 1, cycle] : null;
}

export function SwapHint({ t, tournament }: { t: Translate; tournament: Tournament }) {
  const rounds = swappedRounds(tournament);
  return rounds && <p className="hint">{t('rrSwapped', rounds[0], rounds[1])}</p>;
}

/** The settings only a round robin has: cycles, the swap and the draw. */
export function RoundRobinSettings({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const [drawing, setDrawing] = useState(false);
  const started = tournament.rounds.length > 0;
  const seed = tournament.numbering?.seed;
  return (
    <>
      <label>{t('cycles')}<input name="cycles" type="number" min={1} max={30} defaultValue={tournament.cycles} disabled={started} /></label>
      {!tournament.knockout && <label className="check"><input type="checkbox" checked={!!tournament.swapLast} disabled={started} onChange={(e) => void run('set_swap_last', { index, on: e.target.checked })} />{t('rrSwap')}</label>}
      <SwapHint t={t} tournament={tournament} />
      {!tournament.teams && <div className="toolbar"><Btn disabled={started || tournament.players.length < 2} onClick={() => setDrawing(true)}>{t('rrDraw')}</Btn></div>}
      {!!seed && <p className="hint">{t('rrSeed', seed)}</p>}
      {drawing && <Draw {...{ t, index, tournament, run }} onClose={() => setDrawing(false)} />}
    </>
  );
}

function Draw({ t, index, tournament, run, onClose }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'> & { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [numbers, setNumbers] = useState(() => tournament.players.map((_, i) => String(i + 1)));
  useEffect(() => dialog.current?.showModal(), []);
  const draw = async (given: number[], seed: number) => {
    if (await run('draw_numbers', { index, numbers: given, seed })) onClose();
  };
  return (
    <dialog ref={dialog} className="confirm" onClose={onClose}>
      <table>
        <tbody>
          {tournament.players.map((player, i) => (
            <tr key={i}>
              <td>{player.name}</td>
              <td><input type="number" min={1} max={numbers.length} aria-label={`${t('rrDrawNumber')} ${player.name}`} value={numbers[i]}
                onChange={(e) => setNumbers(numbers.map((n, at) => (at === i ? e.target.value : n)))} /></td>
            </tr>
          ))}
        </tbody>
      </table>
      <div>
        <Btn onClick={onClose}>{t('back')}</Btn>
        <Btn onClick={() => void draw([], crypto.getRandomValues(new Uint32Array(1))[0] || 1)}>{t('rrRandom')}</Btn>
        <Btn variant="primary" onClick={() => void draw(numbers.map((n) => Math.max(0, Math.trunc(Number(n)))), 0)}>{t('rrApply')}</Btn>
      </div>
    </dialog>
  );
}
