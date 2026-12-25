import { useCallback, useEffect, useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import { Btn } from '../../components/ui';
import { alreadyText, deadlineText, filingView, filled, makePack, nextPeriod, overrideText, problemText, type FilingView, type Refused } from '../../lib/filing';
import { refreshConfig } from '../../lib/filingConfig';
import type { Translate } from '../../lib/i18n';
import { saveText } from '../../lib/office';
import './filing.css';

/** Reporting an event to a federation (S22): check, make the file, mark it sent. */
export function FilingWindow({ t, index, tournament, onData, onGo, onClose, fail }: {
  t: Translate; index: number; tournament: Tournament; onData: (all: Tournament[]) => void;
  onGo: (players: number[]) => void; onClose: () => void; fail: (reason: string) => void;
}) {
  const [view, setView] = useState<FilingView>();
  const [others, setOthers] = useState<string[]>([]);
  const [sections, setSections] = useState<number[]>([]);
  const [period, setPeriod] = useState(nextPeriod);
  const [range, setRange] = useState({ from: '', to: '' });
  const [refused, setRefused] = useState<Refused>();
  const [saved, setSaved] = useState('');
  const [leftOut, setLeftOut] = useState(0);
  const [converting, setConverting] = useState(false);
  const [version, setVersion] = useState(0);
  const filing = tournament.filing;
  const federation = filing?.federation ?? '';
  const profile = view?.profiles.find((p) => p.code === federation);
  const load = useCallback(() => filingView(index).then(setView, (reason) => fail(String(reason))), [index, fail]);
  useEffect(() => { void load(); }, [load, tournament, version]);
  useEffect(() => { void refreshConfig().then((fetched) => fetched && setVersion((v) => v + 1)); }, []);
  useEffect(() => { void invoke<Tournament[]>('list').then((all) => setOthers(all.map((e) => e.name))); }, []);

  const change = (what: Record<string, unknown>) => invoke<Tournament[]>('filing', { index, change: what }).then(onData, (reason) => fail(String(reason)));
  const choose = (next: Partial<{ federation: string; eventId: string; state: string }>) =>
    change({ do: 'choose', federation, eventId: filing?.eventId ?? '', state: filing?.state ?? '', ...next });

  const make = async (anyway: boolean) => {
    const ask = { from: Number(range.from) || 0, to: Number(range.to) || 0, period, now: new Date().toLocaleString('sv-SE').replace(' ', 'T'), anyway };
    setSaved('');
    const made = await makePack(index, sections, ask);
    if (made.refused) return setRefused(made.refused);
    const pack = made.pack!;
    const path = await invoke<string>('save_file', { name: pack.name.replace(/\.zip$/, ''), extension: 'zip', bytes: pack.bytes }).catch(() => '');
    if (!path) return;
    if (anyway && view?.problems.length) await change({ do: 'override', federation, problems: view.problems.length, at: ask.now });
    setRefused(undefined);
    setSaved(path);
    setLeftOut(pack.leftOut);
    await change({ do: 'record', sent: pack.sent });
  };
  const exportNow = () => void make(false).catch((reason) => fail(String(reason)));

  const problems = view?.problems ?? [];
  // Only values left empty: the arbiter may still send the file.
  const overridable = refused?.why === 'problems' && refused.problems.every((p) => !p.blocking);
  const lines = (list: typeof problems) => (
    <ul className="filing-problems">
      {list.map((p, i) => (
        <li key={i}>
          <button type="button" className="statusbar-link" onClick={() => (p.number ? onGo([p.number]) : undefined)}>{problemText(t, federation, p)}</button>
          {p.line !== null && <span className="hint"> {t('flLine', p.line)}</span>}
        </li>
      ))}
    </ul>
  );

  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={t('flReportButton')} onKeyDown={(e) => { if (e.key === 'Escape') onClose(); }}>
        <h2>{t('flReportButton')}</h2>
        <label className="row">{t('flTitle')}
          <select value={federation} onChange={(e) => { setRefused(undefined); void choose({ federation: e.target.value }); }}>
            <option value="">{t('flNone')}</option>
            {view?.profiles.map((p) => <option key={p.code} value={p.code}>{p.name}</option>)}
          </select>
        </label>
        {profile && view && (
          <>
            <p className="row">
              <strong>{t(profile.verified ? 'flSupported' : 'flNotChecked')}</strong>
              {!profile.verified && <span className="hint">{t('flAwaitSample')}</span>}
            </p>
            <dl className="filing-rules">
              <dt>{t('flPlaceholderRule')}</dt><dd>{profile.placeholder ?? t('flUnknown')}</dd>
              <dt>{t('flClubRule')}</dt><dd>{t(profile.required.includes('club') ? 'flYes' : 'flUnknown')}</dd>
            </dl>
            {profile.placeholder && <Btn onClick={() => void change({ do: 'placeholders' })}>{t('flPlaceholder')}</Btn>}
            {federation === 'USCF' && (
              <>
                {(['eventId', 'state'] as const).map((key) => (
                  <label key={key} className="row">{t(key === 'eventId' ? 'flEventId' : 'flState')}
                    <input defaultValue={filing?.[key] ?? ''} onBlur={(e) => void choose({ [key]: e.target.value })} />
                  </label>
                ))}
                {others.length > 1 && (
                  <fieldset>
                    <legend>{t('flSections')}</legend>
                    {others.map((name, i) => i !== index && (
                      <label key={i} className="row">
                        <input type="checkbox" checked={sections.includes(i)} onChange={(e) => setSections(e.target.checked ? [...sections, i] : sections.filter((s) => s !== i))} />
                        {name}
                      </label>
                    ))}
                  </fieldset>
                )}
              </>
            )}
            <p role="status">
              {view.daysLeft !== null ? <span className={view.daysLeft < 0 ? 'overdue' : ''}>{deadlineText(t, federation, view.daysLeft)}</span>
                : !view.due && t('flNoRule')}
            </p>
            {!profile.deadline && (
              <label className="row">{t('flRule')}
                <select value={filing?.deadline ? Object.keys(filing.deadline)[0] : ''}
                  onChange={(e) => void change({ do: 'deadline', rule: e.target.value ? { [e.target.value]: 7 } : null })}>
                  <option value="">{t('flNone')}</option>
                  <option value="daysAfter">{t('flAfterDays', 'N')}</option>
                  <option value="dayOfMonth">{t('flDayOfMonth')}</option>
                </select>
                {filing?.deadline && (
                  <input type="number" min={1} aria-label={t('flNumber')} defaultValue={Object.values(filing.deadline)[0]}
                    onBlur={(e) => void change({ do: 'deadline', rule: { [Object.keys(filing.deadline!)[0]!]: Number(e.target.value) || 1 } })} />
                )}
              </label>
            )}
            <label className="row">{t('flPeriod')}<input value={period} onChange={(e) => setPeriod(e.target.value)} /></label>
            <div className="row">
              {(['from', 'to'] as const).map((key) => (
                <label key={key} className="row">{t(key === 'from' ? 'flFrom' : 'flTo')}
                  <input type="number" min={1} value={range[key]} placeholder={String(key === 'from' ? view.from : view.complete)}
                    onChange={(e) => { setRefused(undefined); setRange({ ...range, [key]: e.target.value }); }} />
                </label>
              ))}
              <Btn variant="primary" onClick={exportNow}>{t('flExport')}</Btn>
            </div>
            {view.complete < view.paired && <p role="alert">{filled(t('flLeftOut'), { n: view.paired - view.complete, m: view.complete })}</p>}
            {view.plain.length > 0 && problems.some((p) => p.kind === 'letters') && (
              converting ? (
                <div>
                  <p>{t('flConvertNote')}</p>
                  <ul>{view.plain.map(([n, from, to]) => <li key={n}>{from} → {to}</li>)}</ul>
                  <Btn onClick={() => { setConverting(false); setRefused(undefined); void change({ do: 'deaccent' }); }}>{t('flApply')}</Btn>
                </div>
              ) : <Btn onClick={() => setConverting(true)}>{t('flConvert')}</Btn>
            )}
            {lines(problems)}
            {refused?.why === 'already' && <p role="alert" className="overdue">{alreadyText(t, federation, refused)}</p>}
            {refused?.why === 'nothing' && <p role="alert">{t('flNothing')}</p>}
            {refused?.why === 'report' && <p role="alert">{refused.message}</p>}
            {refused?.why === 'problems' && !overridable && <p role="alert">{t('flBlocked', refused.problems.filter((p) => p.blocking).length)}</p>}
            {refused && overridable && (
              <div className="ask">
                <div role="alertdialog" aria-modal="true" aria-label={t('flExport')}>
                  <p>{overrideText(t, federation, problems.length)}</p>
                  <div className="row">
                    <Btn onClick={() => void make(true).catch((reason) => fail(String(reason)))}>{t('flAnyway')}</Btn>
                    <Btn variant="primary" autoFocus onClick={() => { setRefused(undefined); if (problems[0]?.number) onGo(problems.map((p) => p.number).filter(Boolean)); }}>{t('flFix')}</Btn>
                  </div>
                </div>
              </div>
            )}
            {saved && <p role="status">{t('ofSaved', saved)}</p>}
            {saved && leftOut > 0 && <p role="alert">{filled(t('flLeftOut'), { n: leftOut, m: view.complete })}</p>}
            {!!filing?.log.length && (
              <div className="scroll">
                <table aria-label={t('flLog')}>
                  <thead><tr><th>{t('flFederation')}</th><th>{t('flPeriod')}</th><th>{t('flRounds')}</th><th>{t('flMadeAt')}</th><th>{t('flHash')}</th><th /></tr></thead>
                  <tbody>
                    {filing.log.map((sent, i) => (
                      <tr key={i}>
                        <td>{sent.federation}</td><td>{sent.period}</td><td>{sent.from}–{sent.to}</td><td>{sent.generatedAt.replace('T', ' ')}</td>
                        <td title={sent.hash}>{sent.hash.slice(0, 12)}</td>
                        <td>{sent.submittedAt ? t('flSubmittedOn', sent.submittedAt.slice(0, 10))
                          : <Btn onClick={() => void change({ do: 'submitted', index: i, at: new Date().toLocaleDateString('sv-SE') })}>{t('flMark')}</Btn>}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </>
        )}
        <label className="row">{t('flExpiryLoad')}
          <span className="file button button--sm button--secondary">{t('openFile')}
          <input type="file" accept=".csv,text/csv" onChange={(e) => { const file = e.target.files?.[0]; if (file) void file.text().then((csv) => change({ do: 'expiry', csv })); }} />
          </span>
        </label>
        <h3>{t('flReport')}</h3>
        <Btn onClick={() => { if (view?.submission) void saveText(`${tournament.name} report`, 'json', JSON.stringify(view.submission)).then(setSaved, () => {}); else fail('badFile'); }}>{t('flSendFile')}</Btn>
        <div className="row"><Btn onClick={onClose}>{t('flClose')}</Btn></div>
      </div>
    </div>
  );
}
