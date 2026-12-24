import type { Translate } from '../lib/i18n';
import { FORMATS, type Format } from '../lib/knockout';

const NAMES = { swiss: 'fmSwiss', doubleSwiss: 'fmDouble', roundRobin: 'fmRobin', groups: 'fmGroups', knockout: 'fmKnockout' } as const;
const ABOUT = { swiss: 'fmSwissAbout', doubleSwiss: 'fmDoubleAbout', roundRobin: 'fmRobinAbout', groups: 'fmGroupsAbout', knockout: 'fmKnockoutAbout' } as const;

export interface Choice { format: Format; groups: number; qualifiers: number }

/** The format of an event, with a line on what it is. */
export function FormatSelect({ t, choice, disabled, onChange }: { t: Translate; choice: Choice; disabled?: boolean; onChange: (choice: Choice) => void }) {
  const number = (key: 'groups' | 'qualifiers', label: 'fmGroupCount' | 'fmQualifiers', min: number) => (
    <label className="check">{t(label)}<input type="number" min={min} max={32} disabled={disabled} value={choice[key]}
      onChange={(e) => onChange({ ...choice, [key]: Math.max(min, Math.trunc(Number(e.target.value)) || min) })} /></label>
  );
  return (
    <>
      <label>{t('fmFormat')}
        <select value={choice.format} disabled={disabled} onChange={(e) => onChange({ ...choice, format: e.target.value as Format })}>
          {FORMATS.map((f) => <option key={f} value={f} title={t(ABOUT[f])}>{t(NAMES[f])}</option>)}
        </select>
      </label>
      <p className="hint">{t(ABOUT[choice.format])}</p>
      {choice.format === 'groups' && <>{number('groups', 'fmGroupCount', 1)}{number('qualifiers', 'fmQualifiers', 1)}</>}
    </>
  );
}
