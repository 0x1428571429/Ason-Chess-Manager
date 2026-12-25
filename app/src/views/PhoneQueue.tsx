// S28, section 4: the results waiting to be reviewed, beside the result entry.
import { useEffect, useState, useSyncExternalStore, type KeyboardEvent } from 'react';
import { Btn } from '../components/ui';
import { call, invoke, shownResult, type GameResult, type Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { KEYED, phoneInUse, type Action, type Report, type Row } from '../lib/phone';
import './phoneQueue.css';

type Props = { t: Translate; index: number; tournament: Tournament; onData: (all: Tournament[]) => void };

const online = (changed: () => void) => {
  window.addEventListener('online', changed);
  window.addEventListener('offline', changed);
  return () => { window.removeEventListener('online', changed); window.removeEventListener('offline', changed); };
};
const clock = (at: number) => new Date(at).toLocaleTimeString(document.documentElement.lang, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });

export function PhoneQueue({ t, index, tournament, onData }: Props) {
  const [rows, setRows] = useState<Row[]>([]);
  const [open, setOpen] = useState<boolean | null>(null);
  const [at, setAt] = useState(0);
  const [failed, setFailed] = useState('');
  const [local, setLocal] = useState(false);
  const connected = useSyncExternalStore(online, () => navigator.onLine);
  const used = phoneInUse(tournament.phone);
  useEffect(() => {
    if (!used) return;
    void invoke<Row[]>('phone_queue', { index }).then(setRows, (e) => setFailed(String(e)));
    void invoke<unknown>('lan_status', {}).then((status) => setLocal(!!status), () => setLocal(false));
  }, [index, tournament, used]);
  if (!used) return null;

  const shown = (result: GameResult | null) => (result ? shownResult(result, t('adjourned')) : '–');
  const name = (number: number) => tournament.players[number - 1]?.name ?? '';
  const act = (action: Action) => void call('phone_act', { index, action }).then((all) => { setFailed(''); onData(all); }, (e) => setFailed(String(e)));
  const selected = Math.min(at, rows.length - 1);
  const expanded = open ?? rows.length > 0;
  const who = { player: t('phPlayer'), deputy: t('phDeputy'), board: t('phBoard') };
  const source = (row: Row) => row.kind === 'agreed' ? t('phAgreed')
    : row.kind === 'oneSide' ? t(row.side === 'white' ? 'phOneWhite' : 'phOneBlack')
      : row.kind === 'disagree' ? t('phDisagree')
        : row.kind === 'conflict' ? t('phConflict')
          : `${who[row.reports[0].source]} ${row.reports[0].by}`;
  const recorded = (row: Row) => t('phLocal', shown(row.recorded), [t('phArbiter'), tournament.info.arbiter].filter(Boolean).join(' '), row.recordedAt ? clock(row.recordedAt) : '–');
  const sent = (report: Report) => t('phPhone', shown(report.result), `${who[report.source]} ${report.by}`.trim(), clock(report.at));
  const accept = (row: Row, result: GameResult | null) => act({ do: 'accept', round: row.round, board: row.board, result });
  const reject = (row: Row) => act({ do: 'reject', round: row.round, board: row.board });
  const hold = (row: Row) => act({ do: 'hold', round: row.round, board: row.board, held: !row.held });

  // The entry underneath listens on the window: what is typed here stays here.
  const keys = (event: KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey || event.key === 'Tab' || event.key === 'Escape' || /^F\d/.test(event.key)) return;
    event.stopPropagation();
    const row = rows[selected];
    if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
      event.preventDefault();
      setAt(Math.max(0, Math.min(rows.length - 1, selected + (event.key === 'ArrowUp' ? -1 : 1))));
    } else if (!row) return;
    else if (event.key === 'Enter') {
      if ((event.target as HTMLElement).tagName === 'BUTTON') return;
      event.preventDefault();
      // A conflict or a disagreement is never taken by a single key (S28 R2).
      if (row.kind === 'disagree') setFailed('needsCheck');
      else if (row.kind !== 'conflict') accept(row, null);
    } else if (event.key === 'Delete' || event.key === 'Backspace') { event.preventDefault(); reject(row); }
    else if (event.key.toLowerCase() === 'd') { event.preventDefault(); hold(row); }
    else if (KEYED[Number(event.key) - 1]) { event.preventDefault(); accept(row, KEYED[Number(event.key) - 1]); }
  };

  const agreed = rows.filter((r) => !r.held && r.kind === 'agreed').length;
  const clean = rows.filter((r) => !r.held && r.kind !== 'conflict' && r.kind !== 'disagree').length;
  return (
    <aside className={expanded ? 'phone-queue open' : 'phone-queue'} onKeyDown={keys} aria-label={t('phButton', rows.length)}>
      <Btn variant="ghost" className="phone-toggle" onClick={() => setOpen(!expanded)}>{t('phButton', rows.length)}</Btn>
      {expanded && (
        <div className="phone-body" tabIndex={0}>
          <h2>{t('phTitle', tournament.rounds.length, rows.length)}</h2>
          {!connected && !local && <p className="hint" role="status">{t('phOffline')}</p>}
          {failed && <p className="error" role="alert">{t(failed as 'needsCheck')}</p>}
          <div className="phone-all">
            <Btn disabled={!agreed} onClick={() => act({ do: 'acceptAll', agreed: true })}>{t('phAcceptAgreed', agreed)}</Btn>
            <Btn disabled={!clean} onClick={() => act({ do: 'acceptAll', agreed: false })}>{t('phAcceptClean', clean)}</Btn>
          </div>
          <table>
            <thead><tr>{(['phColTable', 'phColGame', 'phColReport', 'phColSource', 'phColRecorded'] as const).map((key) => <th key={key}>{t(key)}</th>)}</tr></thead>
            {rows.map((row, i) => (
              <tbody key={`${row.round}.${row.board}`} aria-selected={i === selected} data-board={row.number} data-kind={row.kind}
                className={[row.held && 'held', (row.kind === 'conflict' || row.kind === 'disagree') && 'clash'].filter(Boolean).join(' ')}
                onClick={(event) => { setAt(i); event.currentTarget.closest<HTMLElement>('.phone-body')?.focus(); }}>
                <tr>
                  <td>{row.number}</td>
                  <td>{name(row.white)} – {name(row.black)}</td>
                  <td>{[...new Set(row.reports.map((r) => shown(r.result)))].join(' / ')}</td>
                  <td className="source">{source(row)}{row.held && <span className="badge">{t('phHold')}</span>}</td>
                  <td>{shown(row.recorded)}</td>
                </tr>
                {row.kind === 'conflict' && row.reports.map((report) => (
                  <tr key={report.id} className="compare">
                    <td colSpan={5}>
                      <p>{recorded(row)}｜{sent(report)}</p>
                      <Btn onClick={() => reject(row)}>{t('phUseLocal')}</Btn>
                      <Btn onClick={() => accept(row, report.result)}>{t('phUsePhone')}</Btn>
                      <Btn variant="ghost" onClick={() => hold(row)}>{t('phHold')}</Btn>
                    </td>
                  </tr>
                ))}
                {row.kind === 'disagree' && row.reports.map((report) => <tr key={report.id} className="compare"><td colSpan={5}><p>{sent(report)}</p></td></tr>)}
                {row.kind !== 'conflict' && (
                  <tr className="do">
                    <td colSpan={5}>
                      {row.kind !== 'disagree' && <Btn onClick={() => accept(row, null)}>{t('phAccept')}</Btn>}
                      <Btn variant="ghost" onClick={() => reject(row)}>{t('phReject')}</Btn>
                      <Btn variant="ghost" onClick={() => hold(row)}>{t('phHold')}</Btn>
                    </td>
                  </tr>
                )}
              </tbody>
            ))}
          </table>
          <p className="hint">{t('phKeys')}</p>
        </div>
      )}
    </aside>
  );
}
