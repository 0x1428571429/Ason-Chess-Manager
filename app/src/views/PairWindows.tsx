/** Everything that stands over the screen while a round is paired. */
import type { RefObject } from 'react';
import { invoke, type PairOptions, type Tournament } from '../lib/api';
import type { ViewProps } from './Players';
import type { Key, Translate } from '../lib/i18n';
import { Working } from '../components/Working';
import { PairDialog } from './PairDialog';
import { PairStuck } from './PairStuck';

export function PairWindows({ t, index, tournament, asking, stuck, busy, options, run, pair, pairNow, setAsking, setStuck, byHand, exportDiagnostics }: {
  t: Translate; index: number; tournament: Tournament;
  asking: boolean; stuck?: { code: Key; says: string }; busy: boolean; options: RefObject<PairOptions | undefined>;
  run: ViewProps['run'];
  pair: () => Promise<void>; pairNow: () => Promise<void>;
  setAsking: (asking: boolean) => void; setStuck: (stuck: undefined) => void;
  byHand: () => void; exportDiagnostics: () => void;
}) {
  const lift = async (lifted: [number, number]) => {
    const { casual, forbidden, avoidTags, tagRules, clubRounds } = tournament.desk;
    setStuck(undefined);
    const kept = forbidden.filter((p) => p[0] !== lifted[0] || p[1] !== lifted[1]);
    if (await run('set_pairing_desk', { index, casual, forbidden: kept, avoidTags, tagRules, clubRounds: clubRounds ?? 2 })) await pairNow();
  };
  return (
    <>
      {asking && <PairDialog {...{ t, index, tournament }} onClose={() => setAsking(false)}
        onPair={(chosen) => { setAsking(false); options.current = chosen; void pair(); }} />}
      {stuck && <PairStuck {...{ t, index, tournament, stuck }} onClose={() => setStuck(undefined)}
        onRetry={() => { setStuck(undefined); void pairNow(); }}
        onByHand={() => { setStuck(undefined); byHand(); }}
        onExport={exportDiagnostics} onLift={(p) => void lift(p)} />}
      {busy && <Working t={t} onCancel={() => void invoke('cancel_pair')} />}
    </>
  );
}
