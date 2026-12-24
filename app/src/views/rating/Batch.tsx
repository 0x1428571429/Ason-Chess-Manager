import { useState, type ReactNode } from 'react';
import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { byIds, edit, filtered, similar, type Entry, type Filter } from '../../lib/ratings';
import { Btn } from '../../components/ui';
import { Modal } from './Modal';
import { useSimilar } from './Similar';
import { rowOf } from './rows';

const EMPTY: Filter = { federation: '', club: '', min: null, max: null, sex: '', bornFrom: null, bornTo: null };

/** Many at once: by federation, club, rating, sex and birth year, or by a
 *  pasted column of FIDE IDs. */
export function Batch({ t, index, tournament, onData, onClose }: {
  t: Translate; index: number; tournament: Tournament; onData: () => Promise<unknown>; onClose: () => void;
}) {
  const [filter, setFilter] = useState(EMPTY);
  const [ids, setIds] = useState('');
  const [list, setList] = useState<{ found: Entry[]; total: number; unknown: string[] } | null>(null);
  const [picked, setPicked] = useState<number[]>([]);
  const [error, setError] = useState('');
  const asking = useSimilar(t);
  const kind = tournament.ratingRules?.kind ?? 'standard';
  const free = (entries: Entry[]) => entries.flatMap((entry, i) => (rowOf(tournament, entry) ? [] : [i]));
  const field = (key: keyof Filter, label: ReactNode, numeric?: boolean) => (
    <label>{label} <input size={numeric ? 6 : 10} inputMode={numeric ? 'numeric' : undefined} value={filter[key] ?? ''}
      onChange={(e) => setFilter({ ...filter, [key]: numeric ? (Number(e.target.value) || null) : e.target.value })} /></label>
  );
  const add = async () => {
    if (!list) return;
    const entries = picked.map((i) => list.found[i]);
    const skip = await asking.confirm(await similar(index, entries.map(({ name, birth }) => ({ name, birth }))));
    if (!skip) return;
    const chosen = entries.filter((_, i) => !skip.includes(i));
    try {
      if (chosen.length) await edit(index, { kind: 'addMany', entries: chosen });
      await onData();
      onClose();
    } catch (reason) {
      setError(String(reason));
    }
  };
  return (
    <Modal label={t('ratingBatch')} onClose={onClose}>
      <form className="toolbar" onSubmit={(e) => {
        e.preventDefault();
        void filtered(filter, kind).then((result) => { setList({ ...result, unknown: [] }); setPicked([]); });
      }}>
        {field('federation', t('federation'))}{field('club', t('club'))}
        {field('min', t('ratingFrom'), true)}{field('max', t('ratingTo'), true)}
        <label>{t('sex')} <select value={filter.sex} onChange={(e) => setFilter({ ...filter, sex: e.target.value })}>
          <option value="">{t('ratingAny')}</option><option value="M">M</option><option value="F">F</option>
        </select></label>
        {field('bornFrom', t('ratingBornFrom'), true)}{field('bornTo', t('ratingBornTo'), true)}
        <Btn type="submit">{t('ratingFind')}</Btn>
      </form>
      <textarea rows={4} aria-label={t('ratingPasteIds')} placeholder={t('ratingPasteIds')} value={ids} onChange={(e) => setIds(e.target.value)} />
      <Btn disabled={!ids.trim()} onClick={() => void byIds(ids).then(({ found, unknown }) => { setList({ found, unknown, total: found.length }); setPicked(free(found)); })}>{t('ratingById')}</Btn>
      {list && (
        <>
          {!!list.unknown.length && <p className="note">{t('ratingUnknownIds', list.unknown.join(', '))}</p>}
          {list.total > list.found.length && <p className="hint">{t('ratingShown', list.found.length, list.total)}</p>}
          <label><input type="checkbox" checked={!!picked.length && picked.length === free(list.found).length}
            onChange={(e) => setPicked(e.target.checked ? free(list.found) : [])} /> {t('ratingAll')}</label>
          <div className="scroll">
            <table aria-label={t('ratingBatch')}>
              <tbody>
                {list.found.map((entry, i) => (
                  <tr key={i}>
                    <td><input type="checkbox" aria-label={entry.name} disabled={!!rowOf(tournament, entry)} checked={picked.includes(i)}
                      onChange={(e) => setPicked(e.target.checked ? [...picked, i] : picked.filter((p) => p !== i))} /></td>
                    <td>{entry.name}</td><td>{entry.fideId ?? entry.nationalId}</td><td>{entry.federation}</td><td>{entry.club}</td>
                    <td>{entry.birth}</td><td>{entry[kind] ?? '—'}</td><td>{rowOf(tournament, entry) ? t('ratingRegistered') : entry.source}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
      {error && <p className="error" role="alert">{t(error as never)}</p>}
      <div className="actions">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn variant="primary" disabled={!picked.length} onClick={() => void add()}>{t('ratingAddPicked', picked.length)}</Btn>
      </div>
      {asking.window}
    </Modal>
  );
}
