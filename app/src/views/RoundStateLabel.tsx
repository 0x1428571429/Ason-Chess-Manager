import type { Tournament } from '../lib/api';
import { stateOf } from '../lib/cycle';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from '../components/ui';
import './cycle.css';

const LABELS = { notPaired: 'draft', draft: 'draft', reviewed: 'cyReviewed', published: 'published', complete: 'cyComplete' } as const satisfies Record<string, Key>;
const HOW = { button: 'cyHowButton', print: 'cyHowPrint', results: 'cyHowResults', import: 'cyHowImport' } as const satisfies Record<string, Key>;

/** Draft, reviewed, published or complete, and how it got public (S26 6). */
export function RoundStateLabel({ t, tournament, round }: { t: Translate; tournament: Tournament; round: number }) {
  const state = stateOf(tournament, round);
  const publication = tournament.desk.publication?.[String(round)];
  const when = publication?.at ? new Date(publication.at).toLocaleString() : '';
  const hint = state === 'published' && publication ? (when ? t('cyPublishedHow', when, t(HOW[publication.how])) : t(HOW[publication.how])) : undefined;
  return <span className={`round-state ${state}`} title={hint}>{t(LABELS[state])}</span>;
}

/** The review and publish buttons of one paired round. */
export function PublishButtons({ t, index, tournament, round, run }: { t: Translate; index: number; tournament: Tournament; round: number; run: (command: string, args: Record<string, unknown>) => unknown }) {
  const state = stateOf(tournament, round);
  const reviewing = !!tournament.desk.reviewBeforePublish;
  // A change after publication is published again, so the mark decides, not the state.
  const published = tournament.desk.published.includes(round) || state === 'published' || state === 'complete';
  return (
    <>
      {reviewing && state === 'draft' && <Btn onClick={() => void run('review_round', { index, round })}>{t('cyReviewOk')}</Btn>}
      {/* A draft still to be reviewed says so when asked, rather than sit greyed out. */}
      <Btn disabled={published} onClick={() => void run('publish_round', { index, round })}>{t('publish')}</Btn>
    </>
  );
}
