import { useState } from 'react';
import { invoke } from '../lib/api';
import type { Key } from '../lib/i18n';
import type { ViewProps } from './Players';
import { Btn } from '../components/ui';

interface Entry {
  fideId: number; name: string; federation: string; sex: string; title: string;
  standard: number | null; rapid: number | null; blitz: number | null; birth: string;
}
interface Change { player: string; field: string; before: string; after: string }
type Kind = 'standard' | 'rapid' | 'blitz';

/** Find players in the FIDE list, and bring those already entered up to date. */
export function RatingList({ t, index, tournament, run, fail }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'> & { fail: (message: string) => void }) {
  const [query, setQuery] = useState('');
  const [kind, setKind] = useState<Kind>('standard');
  const [found, setFound] = useState<Entry[] | null>(null);
  const [changes, setChanges] = useState<Change[] | null>(null);
  const [busy, setBusy] = useState(false);
  const ask = async <T,>(command: string, args?: Record<string, unknown>) => {
    setBusy(true);
    try {
      const answer = await invoke<T>(command, args);
      fail('');
      return answer;
    } catch (reason) {
      fail(String(reason));
      return undefined;
    } finally {
      setBusy(false);
    }
  };
  const entered = new Set(tournament.players.map((p) => p.fideId));
  return (
    <div className="ratings">
      <form className="toolbar" onSubmit={(event) => {
        event.preventDefault();
        setChanges(null);
        void ask<Entry[]>('search_ratings', { query }).then((list) => setFound(list ?? null));
      }}>
        <strong>{t('fideList')}</strong>
        <input value={query} placeholder={t('searchHint')} onChange={(e) => setQuery(e.target.value)} />
        <Btn type="submit" disabled={busy || !query.trim()}>{t('search')}</Btn>
        <select aria-label={t('rating')} value={kind} onChange={(e) => { setKind(e.target.value as Kind); setChanges(null); }}>
          {(['standard', 'rapid', 'blitz'] as const).map((k) => <option key={k} value={k}>{t(k)}</option>)}
        </select>
        <span className="spacer" />
        <Btn type="button" disabled={busy} onClick={() => {
          setFound(null);
          void ask<Change[]>('preview_ratings', { index, kind }).then((list) => setChanges(list ?? null));
        }}>{t('updateFromList')}</Btn>
        <Btn type="button" disabled={busy} onClick={() => void ask<boolean>('import_rating_list')}>{t('importList')}</Btn>
      </form>
      {found && (
        <table>
          <tbody>
            {found.map((entry) => (
              <tr key={entry.fideId}>
                <td>{entry.title && <b className="title">{entry.title}</b>}{entry.name}</td>
                <td>{entry.fideId}</td><td>{entry.federation}</td><td>{entry.birth}</td>
                <td>{entry[kind] ?? entry.standard ?? '—'}</td>
                <td><Btn disabled={entered.has(entry.fideId)} onClick={() => void run('add_rated', { index, entry, kind })}>{t('add')}</Btn></td>
              </tr>
            ))}
            {!found.length && <tr><td className="hint">{t('noneFound')}</td></tr>}
          </tbody>
        </table>
      )}
      {changes && (
        <>
          <table>
            <tbody>
              {changes.slice(0, 200).map((change, i) => (
                <tr key={i}>
                  <td>{change.player}</td><td>{t(change.field as Key)}</td>
                  <td>{change.before || '—'}</td><td>{change.after}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="toolbar">
            <span>{t('changeCount', changes.length)}</span>
            {changes.length > 0 && <Btn variant="primary" onClick={() => void run('apply_ratings', { index, kind }).then((ok) => { if (ok) setChanges(null); })}>{t('apply')}</Btn>}
            <Btn onClick={() => setChanges(null)}>{t('cancel')}</Btn>
          </div>
        </>
      )}
    </div>
  );
}
