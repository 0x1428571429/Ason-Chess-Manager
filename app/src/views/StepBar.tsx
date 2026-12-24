import type { Tournament } from '../lib/api';
import { missingResults, stateOf } from '../lib/cycle';
import { type Key, type Translate } from '../lib/i18n';

export interface StepActions { checkIn: () => void; absences: () => void; pair: () => void; review: () => void; publish: () => void; results: () => void }

interface Step { key: keyof StepActions; label: Key; detail: string; done: boolean; off?: boolean }

/** The six steps of one round (S26 2). It only shows: nothing is enforced. */
export function stepsOf(t: Tournament, round: number): Step[] {
  const paired = t.rounds[round - 1];
  const state = stateOf(t, round);
  const seen = state === 'published' || state === 'complete';
  const present = t.players.filter((p) => p.present).length;
  const checkIn = !!t.numbering?.checkIn;
  const absent = paired ? paired.byes.filter((b) => b.source !== 'pairing').length
    : t.players.filter((p) => p.requested[String(round)]).length;
  const boards = paired?.boards.length ?? 0;
  return [
    { key: 'checkIn', label: 'cyStepCheckIn', detail: checkIn ? `${present}/${t.players.length}` : '', done: !!paired || present === t.players.length, off: !checkIn },
    { key: 'absences', label: 'cyStepAbsent', detail: String(absent), done: !!paired },
    { key: 'pair', label: 'cyStepPair', detail: '', done: !!paired },
    { key: 'review', label: 'cyStepReview', detail: '', done: state !== 'draft' && state !== 'notPaired', off: !t.desk.reviewBeforePublish },
    { key: 'publish', label: 'cyStepPublish', detail: '', done: seen },
    { key: 'results', label: 'cyStepResults', detail: paired ? `${boards - missingResults(t, round)}/${boards}` : '', done: state === 'complete' },
  ];
}

const CIRCLED = '①②③④⑤⑥';

/** Kept on this computer, not in the event. */
export const HIDE_STEPS = 'hideSteps';

export function StepBar({ t, tournament, round, go }: { t: Translate; tournament: Tournament; round: number; go: StepActions }) {
  if (localStorage.getItem(HIDE_STEPS)) return null;
  const steps = stepsOf(tournament, round);
  const current = steps.find((s) => !s.done && !s.off)?.key;
  return (
    <nav className="stepbar" aria-label={t('cyStepsLabel')}>
      <strong>{t('cyRoundN', round)}</strong>
      <ol>
        {steps.map((step, i) => (
          <li key={step.key}>
            {/* A link, so that its name is not taken for the buttons that act. */}
            <a href={`#${step.key}`} className={step.off ? 'off' : step.key === current ? 'current' : ''} aria-current={step.key === current ? 'step' : undefined}
              onClick={(e) => { e.preventDefault(); go[step.key](); }}>
              {CIRCLED[i]}{t(step.label)}{step.off ? ' —' : `${step.detail ? ` ${step.detail}` : ''}${step.done ? ' ✓' : step.key === current ? ' ●' : ''}`}
            </a>
          </li>
        ))}
      </ol>
    </nav>
  );
}
