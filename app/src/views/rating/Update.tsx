import { useEffect, useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Key, Translate } from '../../lib/i18n';
import { edit, refreshPreview, type Choice, type Doubt, type Refresh } from '../../lib/ratings';
import { Btn } from '../../components/ui';
import { numbersLocked } from '../Numbers';
import { Modal } from './Modal';

const FIELDS: [string, Key][] = [
  ['rating', 'rating'], ['k', 'ratingK'], ['fideId', 'fideId'], ['name', 'name'], ['title', 'title'],
  ['federation', 'federation'], ['sex', 'sex'], ['birth', 'birth'], ['nationalId', 'ratingNationalId'],
];

function reason(t: Translate, doubt: Doubt) {
  switch (doubt.kind) {
    case 'namesakes': return t('ratingNamesakes', doubt.count, doubt.name, doubt.year);
    case 'ambiguous': return t('ratingAmbiguous', doubt.count);
    case 'nameOnly': return t('ratingNameOnly');
    case 'idConflict': return t('ratingIdConflict', doubt.own, doubt.other);
    case 'idGone': return t('ratingIdGone');
    default: return t('ratingNotFound');
  }
}

/** What updating from the lists would change, and the choices it needs. */
export function Update({ t, index, tournament, onData, onClose }: {
  t: Translate; index: number; tournament: Tournament; onData: () => Promise<unknown>; onClose: () => void;
}) {
  const [found, setFound] = useState<Refresh | null>(null);
  const [error, setError] = useState('');
  const [fields, setFields] = useState(FIELDS.map(([key]) => key));
  const [resort, setResort] = useState(!tournament.rounds.length);
  // The chosen candidate by starting number; -1 is "leave as is".
  const [picked, setPicked] = useState<Record<number, number>>({});
  useEffect(() => void refreshPreview(index).then(setFound, (e) => setError(String(e))), [index]);
  const locked = numbersLocked(tournament);
  const open = found?.confirm.filter((d) => picked[d.number] === undefined).length ?? 0;
  const apply = async () => {
    if (!found) return;
    const choices: Record<string, Choice> = {};
    for (const doubt of found.confirm) {
      const entry = doubt.candidates[picked[doubt.number]];
      choices[doubt.number] = { fideId: entry?.fideId ?? null, nationalId: entry?.nationalId ?? '' };
    }
    try {
      await edit(index, { kind: 'refresh', choices, fields, resort: resort && !locked, at: new Date().toLocaleString() });
      await onData();
      onClose();
    } catch (reason) {
      setError(String(reason));
    }
  };
  return (
    <Modal label={t('ratingUpdate')} onClose={onClose}>
      <fieldset className="fields">
        {FIELDS.map(([key, label]) => (
          <label key={key}>
            <input type="checkbox" checked={fields.includes(key)}
              onChange={(e) => setFields(e.target.checked ? [...fields, key] : fields.filter((f) => f !== key))} /> {t(label)}
          </label>
        ))}
      </fieldset>
      {found && (
        <>
          <p>{t('ratingCounts', found.updates.length, found.confirm.length, found.unchanged + found.missing.length)}</p>
          {!!found.updates.length && (
            <table aria-label={t('ratingChanges')}>
              <tbody>
                {found.updates.flatMap((row) => row.changes.filter((c) => fields.includes(c.field)).map((change) => (
                  <tr key={`${row.number}-${change.field}`}>
                    <td>{row.number}</td><td>{row.name}</td><td>{t(FIELDS.find(([key]) => key === change.field)![1])}</td>
                    <td>{change.before || '—'} → {change.after}</td>
                  </tr>
                )))}
              </tbody>
            </table>
          )}
          {!!found.confirm.length && (
            <section aria-label={t('ratingNeedConfirm')}>
              <h3>{t('ratingNeedConfirm')}</h3>
              {found.confirm.map((doubt) => (
                <fieldset key={doubt.number}>
                  <legend>#{doubt.number} {doubt.name}</legend>
                  <p>{reason(t, doubt)}</p>
                  {doubt.candidates.map((entry, i) => (
                    <label key={i}>
                      <input type="radio" name={`doubt-${doubt.number}`} checked={picked[doubt.number] === i} onChange={() => setPicked({ ...picked, [doubt.number]: i })} />
                      {' '}{[entry.name, entry.federation, entry[tournament.ratingRules?.kind ?? 'standard'] ?? '—', entry.fideId ?? entry.nationalId].join(' · ')}
                    </label>
                  ))}
                  <label><input type="radio" name={`doubt-${doubt.number}`} checked={picked[doubt.number] === -1} onChange={() => setPicked({ ...picked, [doubt.number]: -1 })} /> {t('ratingLeave')}</label>
                </fieldset>
              ))}
            </section>
          )}
          {!!found.missing.length && (
            <section aria-label={t('ratingMissing')}>
              <h3>{t('ratingMissing')}</h3>
              <ul>{found.missing.map((doubt) => <li key={doubt.number}>#{doubt.number} {doubt.name}: {reason(t, doubt)}</li>)}</ul>
            </section>
          )}
          {!!open && <p className="note" role="status">{t('ratingOpen', open)}</p>}
        </>
      )}
      {error && <p className="error" role="alert">{t(error as Key)}</p>}
      <label><input type="checkbox" disabled={locked} checked={resort && !locked} onChange={(e) => setResort(e.target.checked)} /> {t('ratingResort')}</label>
      <div className="actions">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn variant="primary" disabled={!found || !!open} onClick={() => void apply()}>{t('ratingApply')}</Btn>
      </div>
    </Modal>
  );
}
