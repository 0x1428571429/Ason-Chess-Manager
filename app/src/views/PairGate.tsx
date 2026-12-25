// What stands between F6 and the next round, asked about before it is paired.
import type { RefObject } from 'react';
import type { PairOptions, Tournament } from '../lib/api';
import { NoShowGate } from './NoShowGate';
import { say, type Finding } from '../lib/checks';
import type { Key, Language, translator } from '../lib/i18n';
import { keyOf, loadBindings } from '../lib/shortcuts';
import { boardNumber } from '../lib/seats';
import { TAB_LISTS } from '../lib/print';
import { Ask, type Choice } from '../components/Ask';
import { PairChecks } from './PairChecks';
import type { Ask as CenterAsk } from './PrintCenter';

/** Why F6 is held back: what `pairingBlock` found, or a ranking not yet put out. */
export type Gate = { adjourned: { round: number; board: number } } | { findings: Finding[] } | { print: true } | { unchecked: number } | { presets: number } | { unseen: number };

type Props = {
  index: number; options: RefObject<PairOptions | undefined>;
  t: ReturnType<typeof translator>; language: Language; tournament: Tournament; gate: Gate; ignored: RefObject<string[]>;
  setGate: (gate: undefined) => void; pair: (anyway?: boolean, past?: boolean) => Promise<void>;
  pairNow: () => Promise<void>; proceed: () => Promise<void>; putOut: () => void;
  enterResults: (start?: { round: number; missing: boolean }) => void;
  setTab: (tab: 'players' | 'pairings' | 'standings' | 'settings') => void; setCenter: (ask: CenterAsk) => void;
  setAbsent: (absent: { number?: number }) => void; setOnly: (players: number[]) => void;
};

export function PairGate({
  t, index, options, language, tournament, gate, ignored, setGate, pair, pairNow, proceed, putOut, enterResults, setTab, setCenter, setAbsent, setOnly,
}: Props) {
  const n = tournament.rounds.length;
  const then = (run?: () => void) => () => { setGate(undefined); run?.(); };
  const close: Choice = { label: t('close'), run: then() };
  if ('unseen' in gate) {
    return <NoShowGate {...{ t, index, options, proceed }} missing={gate.unseen} close={then()} toPlayers={() => setTab('players')} />;
  }
  if ('unchecked' in gate) {
    return <Ask title={t('nextPairing', n + 1)} body={t('unchecked', n, gate.unchecked)} choices={[
      { label: t('goVerify'), run: then(() => enterResults({ round: n - 1, missing: false })) },
      { label: t('pairAnyway'), run: then(() => void pair(true)) },
      { label: t('cancel'), run: then() },
    ]} />;
  }
  if ('presets' in gate) {
    return <Ask title={t('nextPairing', n + 1)} body={t('presetAsk', gate.presets)} choices={[
      { label: t('pairRound'), run: then(() => void pairNow()) },
      { label: t('cancel'), run: then() },
    ]} />;
  }
  if ('print' in gate) {
    return <Ask title={t('nextPairing', n + 1)} body={t('printFirst', n + 1, n)} choices={[
      { label: t('printBefore'), run: then(() => { setTab('standings'); setCenter({ lists: TAB_LISTS.standings, list: 'standings' }); }) },
      { label: t('pairAnyway'), run: then(() => { putOut(); void proceed(); }) },
      { label: t('cancel'), run: then() },
    ]} />;
  }
  if ('findings' in gate) {
    const { findings } = gate;
    return <PairChecks {...{ t, language, tournament, findings }} onBack={then()}
      onFix={(f) => then(() => {
        if (f.id === 'missing_result') enterResults({ round: f.round - 1, missing: true });
        else if (f.id === 'unknown_absence') setAbsent({ number: f.players[0] });
        else if (f.id === 'forbidden_conflict') setTab('settings');
        else if (f.id === 'unprinted_prev') { setTab('pairings'); setCenter({ lists: TAB_LISTS.pairings, list: 'pairings', round: f.round }); }
        else { setOnly(f.players); setTab('players'); }
      })()}
      onPair={then(() => {
        ignored.current = findings.filter((f) => f.level === 'warn').map((f) => say(f, t, tournament, language));
        void pair(false, true);
      })} />;
  }
  const { round, board } = gate.adjourned;
  const body = t('cannotPairAdjourned', round + 1, boardNumber(tournament.rounds[round], board), n + 1);
  return <Ask title={t('nextPairing', n + 1)} body={body}
    choices={[{ label: t('withKey', t('goEnter'), keyOf(loadBindings(), 'results')), run: then(() => enterResults({ round, missing: false })) }, close]} />;
}
