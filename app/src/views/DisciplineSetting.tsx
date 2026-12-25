/** The game the event is played in (S33). Only chess has its rules built in;
 *  the others say so. */
import type { Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';

export type Discipline = NonNullable<Tournament['discipline']> | 'chess';

export function DisciplineSetting({ t, value, onChange }: { t: Translate; value: Discipline; onChange: (value: Discipline) => void }) {
  return (
    <>
      <label>{t('discipline')}
        <select value={value} onChange={(e) => onChange(e.target.value as Discipline)}>
          <option value="chess">{t('gameChess')}</option>
          <option value="xiangqi">{t('gameXiangqi')}</option>
          <option value="go">{t('gameGo')}</option>
        </select>
      </label>
      {value !== 'chess' && <p className="hint">{t('gameRulesPending')}</p>}
    </>
  );
}
