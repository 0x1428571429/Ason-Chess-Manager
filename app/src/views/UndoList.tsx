import { useEffect, useEffectEvent, useState } from 'react';
import { invoke, shownResult, type GameResult, type Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { boardNumber } from '../lib/seats';
import { Btn } from '../components/ui';

type Bye = 'half' | 'zero' | 'full' | 'pairing';
type Item =
  | { kind: 'result'; round: number; board: number; was: GameResult | null; now: GameResult | null }
  | { kind: 'entry'; number: number; round: number; was: Bye | null; now: Bye | null }
  | { kind: 'withdrawal'; number: number; from: number | null }
  | { kind: 'ratings'; version: string; players: number }
  | { kind: 'other' };
interface Step { undone: boolean; items: Item[] }

const ENTRIES = { zero: 'cellZero', full: 'byeFull', pairing: 'bye' } as const;

/** What the steps of this event did, the latest first; those taken back are marked. */
export function UndoList({ t, index, tournament, onClose }: { t: Translate; index: number; tournament: Tournament; onClose: () => void }) {
  const [steps, setSteps] = useState<Step[]>();
  useEffect(() => { void invoke<Step[]>('changes', { index }).then(setSteps); }, [index, tournament]);
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    onClose();
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);

  const result = (value: GameResult | null) => (value ? shownResult(value, t('adjournedMark')) : t('emptyResult'));
  const entry = (value: Bye | null) => (!value ? t('plays') : value === 'half' ? `${t('cellHalf')} ½` : t(ENTRIES[value]));
  const line = (item: Item) => {
    if (item.kind === 'result') {
      const round = tournament.rounds[item.round];
      return t('stepResult', item.round + 1, round ? boardNumber(round, item.board) : item.board + 1, `${result(item.was)} → ${result(item.now)}`);
    }
    if (item.kind === 'entry') {
      return t('stepEntry', item.number, tournament.players[item.number - 1]?.name ?? '', `${t('round', item.round)} ${entry(item.was)} → ${entry(item.now)}`);
    }
    if (item.kind === 'withdrawal') {
      return t('stepEntry', item.number, tournament.players[item.number - 1]?.name ?? '', item.from ? t('withdrawFrom', item.from) : t('reinstate'));
    }
    if (item.kind === 'ratings') return t('stepRatings', item.version, item.players);
    return t('stepOther');
  };
  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={t('undoList')}>
        <h2>{t('undoList')}</h2>
        {steps?.length === 0 && <p className="hint">{t('noSteps')}</p>}
        <ol className="steps">
          {steps?.map((step, i) => (
            <li key={i} className={step.undone ? 'hint' : undefined}>
              <span>{step.items.map(line).join('；')}</span>
              {step.undone && <small> {t('stepUndone')}</small>}
            </li>
          ))}
        </ol>
        <div className="column"><Btn onClick={onClose}>{t('close')}</Btn></div>
      </div>
    </div>
  );
}
