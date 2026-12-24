/** No round came out of the engine: what can be done about it (S10, 6). */
import { useState } from 'react';
import { invoke, type Conflict, type Tournament } from '../lib/api';
import { Ask } from '../components/Ask';
import type { Key, Translate } from '../lib/i18n';
import { Box } from './Box';

export function PairStuck({ t, index, tournament, stuck, onRetry, onByHand, onExport, onLift, onClose }: {
  t: Translate; index: number; tournament: Tournament; stuck: { code: Key; says: string };
  onRetry: () => void; onByHand: () => void; onExport: () => void;
  /** Takes the pair off the forbidden list and pairs again. */
  onLift: (pair: [number, number]) => void; onClose: () => void;
}) {
  const [conflicts, setConflicts] = useState<Conflict[]>();
  const barred = stuck.code === 'noValidPairing' && tournament.desk.forbidden.length > 0 && !tournament.desk.forbiddenOff;
  const engine = () => t('pairFailedBody', stuck.says || t(stuck.code).replace(/[.。।]$/, ''));
  const name = (n: number) => `${n} ${tournament.players[n - 1]?.name ?? ''}`;
  if (conflicts) {
    return (
      <Box title={t('viewConflicts')} cancel={t('close')} onCancel={onClose} choices={[{ label: t('stuckByHand'), run: onByHand }]}>
        <div className="scroll">
          {conflicts.map((c) => (
            <section key={c.player}>
              {c.player > 0 && <p>{t('nobodyFor', name(c.player))}</p>}
              <ul>
                {c.pairs.map((pair) => (
                  <li key={pair.join('-')}>
                    {name(pair[0])} – {name(pair[1])}
                    <button type="button" className="link" onClick={() => onLift(pair)}>{t('removeRetry')}</button>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      </Box>
    );
  }
  if (barred) {
    return (
      <Ask title={t('pairFailed')} body={`${t('noLegalForbidden')}\n${engine()}`} choices={[
        { label: t('viewConflicts'), run: () => void invoke<Conflict[]>('pair_conflicts', { index }).then(setConflicts) },
        { label: t('stuckByHand'), run: onByHand },
        { label: t('retry'), run: onRetry },
        { label: t('exportDiagnostics'), run: onExport },
        { label: t('close'), run: onClose },
      ]} />
    );
  }
  return (
    <Ask title={t('pairFailed')} body={engine()} choices={[
      { label: t('retry'), run: onRetry },
      { label: t('stuckByHand'), run: onByHand },
      { label: t('exportDiagnostics'), run: onExport },
      { label: t('close'), run: onClose },
    ]} />
  );
}
