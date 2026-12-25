import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import type { ReportKind } from '../../components/TrfDialogs';
import { BlockedEntry, Saved, type useEntry } from './Entry';
import { QualityGate } from './Gate';
import type { Hands } from './Items';
import { QualityNotes } from './Notes';

/** Everything S34 shows over the main window: the small notes, what may not be
 *  saved, and the panel before pairing and before the TRF file. */
export function QualityExits({ t, index, tournament, tab, entry, guard, onData, fail, undo, go, ratings, pair, report, cancel }: {
  t: Translate; index: number; tournament: Tournament; tab: string; entry: ReturnType<typeof useEntry>; guard?: 'pairing' | ReportKind;
  onData: (all: Tournament[]) => void; fail: (reason: string) => void; undo: () => void; go: Hands['go']; ratings: () => void;
  pair: () => void; report: (kind: ReportKind) => void; cancel: () => void;
}) {
  const hands: Hands = { index, onData, go, ratings, fail };
  return (
    <>
      <div className="quality-foot">
        <Saved {...{ t, undo }} saved={entry.saved} forget={entry.forget} />
        <QualityNotes {...{ t, tournament, tab, hands }} />
      </div>
      <BlockedEntry t={t} blocked={entry.blocked} />
      {guard && (
        <QualityGate {...{ t, tournament, hands }} exit={guard === 'pairing' ? 'pairing' : 'export'} label={t('qcContinue')}
          onContinue={() => (guard === 'pairing' ? pair() : report(guard))} onCancel={cancel} />
      )}
    </>
  );
}
