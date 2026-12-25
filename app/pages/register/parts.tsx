// The rows of the registration form.
import { useState, type ReactNode } from 'react';
import { minor, money, type Summary } from './server';
import type { More } from './signupStrings';
import type { Strings } from './strings';

const TITLES = ['GM', 'IM', 'FM', 'CM', 'WGM', 'WIM', 'WFM', 'WCM'];

export function Row({ label, required, group, children }: { label: string; required?: boolean; group?: boolean; children: ReactNode }) {
  const content = <><span>{label}{required && <em aria-hidden="true"> *</em>}</span>{children}</>;
  // A group of radios cannot sit inside one label, so its row is a plain box.
  return group ? <div className="row">{content}</div> : <label className="row">{content}</label>;
}

export function Choices({ name, options, required }: { name: string; options: string[]; required?: boolean }) {
  return (
    <select name={name} required={required}>
      <option value="">–</option>
      {options.map((o) => <option key={o} value={o}>{o}</option>)}
    </select>
  );
}

export function Field({ name, T, M, required, onLeave }: { name: string; T: Strings; M: More; required: boolean; onLeave?: (input: HTMLInputElement) => void }) {
  const text = { name, required, maxLength: 80 };
  const digits = { inputMode: 'numeric', pattern: '[0-9]*' } as const;
  switch (name) {
    case 'sex':
      return (
        <Row label={T.sex} required={required} group>
          <span className="seg" role="radiogroup" aria-label={T.sex}>
            {([['m', T.male], ['f', T.female]] as const).map(([value, label]) => (
              <label key={value}><input type="radio" name="sex" value={value} required={required} /><span>{label}</span></label>
            ))}
          </span>
        </Row>
      );
    case 'birth':
      return <Row label={T.birth} required={required}><input {...text} maxLength={10} placeholder="YYYY-MM-DD" inputMode="numeric" dir="ltr" /></Row>;
    case 'federation':
      return <Row label={T.federation} required={required}><input {...text} maxLength={3} placeholder="FIDE" autoCapitalize="characters" /></Row>;
    case 'fideId':
      return <Row label="FIDE ID" required={required}><input {...text} {...digits} maxLength={10} onBlur={(e) => onLeave?.(e.currentTarget)} /></Row>;
    case 'rating':
      return <Row label={T.rating} required={required}><input {...text} {...digits} maxLength={4} /></Row>;
    case 'title':
      return <Row label={T.title} required={required}><Choices name="title" options={TITLES} required={required} /></Row>;
    case 'club':
    case 'contact':
      return <Row label={T[name]} required={required}><input {...text} /></Row>;
    case 'group':
      return <Row label={M.group} required={required}><input {...text} /></Row>;
    default:
      return null;
  }
}

/** What only the arbiter's computer takes: a guardian for a minor, extras, and
 *  a field people do not see, which robots fill. */
export function Extras({ summary, birth, minorName, T, M }: { summary?: Summary; birth: string; minorName?: 'full' | 'initials'; T: Strings; M: More }) {
  const [picked, setPicked] = useState<string[]>([]);
  return (
    <>
      {minor(birth) && (
        <fieldset>
          <Row label={M.guardian} required><input name="guardian" required maxLength={80} /></Row>
          <label className="row"><input type="checkbox" name="guardianConsent" required /><span>{M.guardianConsent}</span></label>
          {minorName && <p className="hint">{minorName === 'initials' ? M.minorInitials : M.minorFull}</p>}
        </fieldset>
      )}
      {!!summary?.extras.length && (
        <fieldset>
          {summary.extras.map((e, n) => (
            <label className="row" key={e.label}>
              <input type="checkbox" name={`x${n}`} checked={picked.includes(e.label)}
                onChange={(event) => setPicked(event.target.checked ? [...picked, e.label] : picked.filter((p) => p !== e.label))} />
              <span>{e.label} · {money(e.cents)}</span>
            </label>
          ))}
        </fieldset>
      )}
      {!!summary?.feeCents && <p className="note">{T.fee}: {money(summary.feeCents)}</p>}
      <input className="away" name="website" tabIndex={-1} autoComplete="off" aria-hidden="true" />
    </>
  );
}
