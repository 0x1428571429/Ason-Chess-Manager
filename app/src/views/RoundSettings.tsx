import { useState } from 'react';
import { HIDE_STEPS } from './StepBar';
import type { ViewProps } from './Players';

/** What each round goes through; these take effect at once. */
export function RoundSettings({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const [hidden, setHidden] = useState(!!localStorage.getItem(HIDE_STEPS));
  const review = !!tournament.desk.reviewBeforePublish;
  const explain = !!tournament.desk.publicExplanations;
  const set = (reviewBeforePublish: boolean, publicExplanations: boolean) => void run('set_round_options', { index, reviewBeforePublish, publicExplanations });
  return (
    <fieldset className="round-options">
      <legend>{t('cyRoundOptions')}</legend>
      <label className="check"><input type="checkbox" checked={review} onChange={(e) => set(e.target.checked, explain)} />{t('cyReviewSetting')}</label>
      <label className="check"><input type="checkbox" checked={!hidden} onChange={(e) => { localStorage.setItem(HIDE_STEPS, e.target.checked ? '' : '1'); setHidden(!e.target.checked); }} />{t('cyShowSteps')}</label>
      <label className="check"><input type="checkbox" checked={explain} onChange={(e) => set(review, e.target.checked)} />{t('xpPublic')}</label>
    </fieldset>
  );
}
