import { useCallback, useEffect, useState } from 'react';
import { Btn } from '../../components/ui';
import { ask, loadBook, type Book, type Change, type Overview, type Report } from '../../lib/federationStore';
import { filled } from '../../lib/filing';
import type { Key, Translate } from '../../lib/i18n';
import { saveText } from '../../lib/office';
import '../filing/filing.css';

const STATUS: Record<Report['status'], Key> = { pending: 'fdPending', accepted: 'fdAccepted', rejected: 'fdRejected', rated: 'fdRated' };
const thisMonth = () => new Date().toLocaleDateString('sv-SE').slice(0, 7);
const now = () => new Date().toLocaleString('sv-SE');

/** What a saved report holds: our own file with member numbers, or a bare TRF. */
function parts(text: string): { trf: string; ids: Record<string, string> } {
  if (!text.trimStart().startsWith('{')) return { trf: text, ids: {} };
  try {
    const file = JSON.parse(text) as { trf?: string; ids?: Record<string, string> };
    return { trf: file.trf ?? '', ids: file.ids ?? {} };
  } catch {
    return { trf: '', ids: {} };
  }
}

/** The federation's rating office (S22). */
export function FederationOffice({ t, onClose }: { t: Translate; onClose: () => void }) {
  const [book, setBook] = useState<Book>();
  const [period, setPeriod] = useState(thisMonth);
  const [seen, setSeen] = useState<Overview>();
  const [opened, setOpened] = useState<number>();
  const [changes, setChanges] = useState<Change[]>();
  const [computing, setComputing] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [error, setError] = useState('');
  const [note, setNote] = useState('');
  const [numbers, setNumbers] = useState<Record<number, string>>({});
  const [history, setHistory] = useState<{ period: string; rating: number | null }[]>([]);
  const [saved, setSaved] = useState('');

  const refresh = useCallback(async (at: string) => {
    setSeen(await ask<Overview>({ do: 'overview', period: at }));
    setBook(await loadBook());
  }, []);
  const show = (reason: unknown) => setError(String(reason));
  useEffect(() => { setChanges(undefined); setOpened(undefined); void refresh(period).catch(show); }, [period, refresh]);
  const act = (request: Record<string, unknown>) => { setError(''); return ask(request).then(() => refresh(period)).catch(show); };

  const reports = seen?.reports ?? [];
  const report = reports.find((r) => r.id === opened);
  const compute = () => {
    setComputing(true);
    setError('');
    void ask<Change[]>({ do: 'compute', period }).then(setChanges, show).finally(() => setComputing(false));
  };
  const list = () => void ask<string>({ do: 'list', period }).then((csv) => saveText(`${book?.code ?? 'federation'} ${period}`, 'csv', csv)).then(setSaved, show);
  const figures = seen?.changes ?? changes;

  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={t('fdTitle')} onKeyDown={(e) => { if (e.key === 'Escape') onClose(); }}>
        <h2>{t('fdTitle')}</h2>
        {book && (
          <form className="row" onSubmit={(e) => {
            e.preventDefault();
            const form = new FormData(e.currentTarget);
            void act({ do: 'setup', code: form.get('code'), name: form.get('name'), quarterly: form.get('quarterly') === 'on' });
          }}>
            <label>{t('fdCode')}<input name="code" defaultValue={book.code} size={4} /></label>
            <label>{t('fdName')}<input name="name" defaultValue={book.name} /></label>
            <label><input type="checkbox" name="quarterly" defaultChecked={book.quarterly} />{t('fdQuarterly')}</label>
            <Btn type="submit">{t('fdSave')}</Btn>
          </form>
        )}
        <label className="row">{t('fdPeriod')}<input value={period} onChange={(e) => setPeriod(e.target.value)} /></label>
        <h3>{filled(t, 'fdHeader', { n: book?.code || '—', m: period })}</h3>
        {(['fdMembers', 'fdUpload'] as const).map((kind) => (
          <label key={kind} className="row">{t(kind)}
            <span className="file button button--sm button--secondary">{t('openFile')}
            <input type="file" accept={kind === 'fdMembers' ? '.csv' : '.trf,.txt,.json'} onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = '';
              if (file) void file.text().then((text) => act(kind === 'fdMembers' ? { do: 'members', csv: text } : { do: 'upload', period, ...parts(text), by: '', at: now() }));
            }} />
            </span>
          </label>
        ))}
        <div className="row">
          <span>{filled(t, 'fdCounts', { n: seen?.pending ?? 0, m: seen?.accepted ?? 0, k: seen?.rejected ?? 0 })}</span>
          <Btn disabled={!reports.length || !!seen?.locked} onClick={compute}>{t('fdCompute')}</Btn>
          <Btn variant="primary" disabled={!reports.length || !!seen?.pending || !!seen?.locked} onClick={() => setConfirming(true)}>{t('fdPublish')}</Btn>
        </div>
        {!!seen?.pending && <p className="hint">{t('fdWaiting', seen.pending)}</p>}
        {computing && <p role="status">{t('fdComputing')}<progress /></p>}
        {error && <p role="alert">{t(error as Key)}</p>}
        {seen && !reports.length && <p>{t('fdEmpty')}</p>}
        {reports.length > 0 && (
          <table aria-label={t('fdEvent')}>
            <thead><tr><th>{t('fdEvent')}</th><th>{t('fdDate')}</th><th>{t('fdPlayers')}</th><th>{t('fdUnmatched')}</th><th>{t('fdTwice')}</th><th>{t('fdStatus')}</th><th /></tr></thead>
            <tbody>
              {reports.map((r) => (
                <tr key={r.id}>
                  <td>{r.name}</td><td>{r.endDate}</td><td>{r.players}</td><td>{r.unmatched.length}</td>
                  <td>{seen!.twice.filter((w) => w.submission === r.id).length}</td><td>{t(STATUS[r.status])}{r.note && ` · ${r.note}`}</td>
                  <td><Btn onClick={() => setOpened(r.id)}>{t('fdView')}</Btn></td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {report && (
          <section aria-label={report.name}>
            <h4>{report.name}</h4>
            <ul>
              {report.unmatched.map((p) => (
                <li key={p.number} className="row">
                  {p.number} {p.name}
                  <input aria-label={`${t('fdAssign')} ${p.name}`} value={numbers[p.number] ?? ''} onChange={(e) => setNumbers({ ...numbers, [p.number]: e.target.value })} />
                  <Btn onClick={() => void act({ do: 'assign', submission: report.id, number: p.number, nationalId: numbers[p.number] ?? '' })}>{t('fdAssign')}</Btn>
                  <Btn onClick={() => void act({ do: 'newMember', submission: report.id, number: p.number, nationalId: numbers[p.number] ?? '' })}>{t('fdNew')}</Btn>
                </li>
              ))}
            </ul>
            <ul>{seen!.twice.filter((w) => w.submission === report.id).map((w, i) => <li key={i}>{filled(t, 'fdTwiceLine', { n: w.round, m: w.white, k: w.black })}</li>)}</ul>
            {report.status !== 'rated' && (
              <div className="row">
                <Btn onClick={() => void act({ do: 'accept', submission: report.id })}>{t('fdAccept')}</Btn>
                <input aria-label={t('fdReason')} placeholder={t('fdReason')} value={note} onChange={(e) => setNote(e.target.value)} />
                <Btn onClick={() => void act({ do: 'return', submission: report.id, note })}>{t('fdReturn')}</Btn>
              </div>
            )}
          </section>
        )}
        {figures && (
          <table aria-label={t('fdCompute')}>
            <thead><tr><th>{t('flName')}</th><th>{t('fdBefore')}</th><th>{t('fdAfter')}</th><th>{t('fdGames')}</th></tr></thead>
            <tbody>{figures.slice(0, 500).map((c) => <tr key={c.nationalId}><td>{c.name}</td><td>{c.before ?? '—'}</td><td>{c.after ?? '—'}</td><td>{c.games}</td></tr>)}</tbody>
          </table>
        )}
        {seen?.locked && (
          <>
            <p>{t('fdLocked')}</p>
            <div className="row">
              <Btn onClick={list}>{t('fdList')}</Btn>
              <input aria-label={t('fdUnlockBy')} placeholder={t('fdUnlockBy')} value={note} onChange={(e) => setNote(e.target.value)} />
              <Btn onClick={() => void act({ do: 'unlock', period, by: note, at: now() })}>{t('fdUnlock')}</Btn>
            </div>
            {saved && <p role="status">{t('ofSaved', saved)}</p>}
          </>
        )}
        <label className="row">{t('fdHistory')}
          <input onBlur={(e) => void ask<typeof history>({ do: 'history', nationalId: e.target.value }).then(setHistory, show)} />
        </label>
        <ul>{history.map((h) => <li key={h.period}>{h.period}: {h.rating ?? '—'}</li>)}</ul>
        {confirming && (
          <div className="ask">
            <div role="alertdialog" aria-modal="true" aria-label={t('fdPublish')}>
              <p>{t('fdConfirm', period)}</p>
              <div className="row">
                <Btn onClick={() => setConfirming(false)}>{t('fdCancel')}</Btn>
                <Btn variant="primary" autoFocus onClick={() => { setConfirming(false); setChanges(undefined); void act({ do: 'publish', period, at: now() }); }}>{t('fdOk')}</Btn>
              </div>
            </div>
          </div>
        )}
        <div className="row"><Btn onClick={onClose}>{t('flClose')}</Btn></div>
      </div>
    </div>
  );
}
