import { useState } from 'react';
import { invoke, type Tournament } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import type { Explanation } from '../lib/pairingTrace';
import { Btn } from '../components/ui';
import { Box } from './Box';

/** The note in the top bar of a round that could not keep every quality criterion (S27). */
export function RelaxedNote({ t, index, tournament, round }: { t: Translate; index: number; tournament: Tournament; round: number }) {
  const [criteria, setCriteria] = useState<string[] | null>(null);
  const count = tournament.relaxedByRound?.[round - 1] ?? 0;
  if (!count) return null;
  const see = () => void invoke<Explanation>('pairing_explain', { index, round, board: 0, recompute: false }).then((told) => setCriteria(told.relaxed));
  return (
    <>
      <span className="hint relaxed">{t('xpRelaxed', count)} <Btn onClick={see}>{t('xpSee')}</Btn></span>
      {criteria && (
        <Box title={t('xpRelaxed', count)} cancel={t('close')} onCancel={() => setCriteria(null)} choices={[]}>
          <ul>{criteria.map((c) => <li key={c}>{t(`xp${c}` as Key)}</li>)}</ul>
        </Box>
      )}
    </>
  );
}
