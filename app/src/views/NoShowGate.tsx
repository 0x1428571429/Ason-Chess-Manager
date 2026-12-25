// Before round 1: who has not checked in, and what to do about them (S21, 5).
import type { RefObject } from 'react';
import { invoke, type PairOptions } from '../lib/api';
import type { translator } from '../lib/i18n';
import { Ask } from '../components/Ask';

type Props = {
  t: ReturnType<typeof translator>; index: number; missing: number; options: RefObject<PairOptions | undefined>;
  close: () => void; proceed: () => Promise<void>; toPlayers: () => void;
};

export function NoShowGate({ t, index, missing, options, close, proceed, toPlayers }: Props) {
  const then = (run: () => void) => () => { close(); run(); };
  return <Ask title={t('suUnseen', missing)} choices={[
    { label: t('suAllAbsent'), run: then(() => void invoke('signup', { index, action: { do: 'noShow', half: false } }).then(proceed)) },
    { label: t('suOneByOne'), run: then(toPlayers) },
    { label: t('suAnyway'), run: then(() => { options.current = { ...options.current, pairUnseen: true } as PairOptions; void proceed(); }) },
    { label: t('cancel'), run: close },
  ]} />;
}
