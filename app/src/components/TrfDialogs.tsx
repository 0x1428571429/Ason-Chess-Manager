import { useEffect, useState } from 'react';
import { invoke, points, type Scoring, type Tournament, type TrfCheck, type TrfImport, type TrfPoints } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from './ui';

export type ReportKind = 'trf16' | 'trf26';

function useEscape(close: () => void) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => { if (event.key === 'Escape') close(); };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [close]);
}

/** What should be put right before the report goes out. "✕" holds it back. */
export function TrfExport({ t, check, kind, onGenerate, onFix, onExport, onClose }: {
  t: Translate;
  check: TrfCheck;
  kind: ReportKind;
  onGenerate: () => void;
  onFix: () => void;
  onExport: (kind: string) => void;
  onClose: () => void;
}) {
  useEscape(onClose);
  const [include, setInclude] = useState(false);
  const blocked = check.missingLatin.length > 0 || check.mismatch !== null;
  const [round, open] = check.unfinished ?? [0, 0];
  const radio = (value: boolean, label: string) => (
    <label className="check"><input type="radio" name="trfRound" checked={include === value} onChange={() => setInclude(value)} />{label}</label>
  );
  const title = t('trfCheckTitle');
  return (
    <div className="ask wide">
      <div role="alertdialog" aria-modal="true" aria-label={title}>
        <h2>{title}</h2>
        {check.missingLatin.length > 0 && (
          <div className="finding">
            <p>✕ {t('latinMissing', check.missingLatin.length, check.missingLatin.slice(0, 8).join(t('noteSeparator')) + (check.missingLatin.length > 8 ? '…' : ''))}</p>
            <Btn autoFocus variant="primary" onClick={onGenerate}>{t('latinGenerate')}</Btn>
            <Btn onClick={onFix}>{t('latinFix')}</Btn>
          </div>
        )}
        {check.mismatch !== null && <p>✕ {t('trfMismatch', check.mismatch)}</p>}
        {check.unfinished && (
          <div className="finding">
            <p>! {!include && round > 1 ? t('trfUnfinishedOnly', round, open, round - 1) : t('trfUnfinished', round, open)}</p>
            {radio(false, t('trfUpTo', round - 1))}
            {radio(true, t('trfInclude', round))}
          </div>
        )}
        {check.noArbiterId && <p>! {t('trfNoArbiterId')}</p>}
        {check.noFederation > 0 && <p>! {t('trfNoFederation', check.noFederation)}</p>}
        {check.truncated.length > 0 && <p>! {t('trfTruncated', check.truncated.join('; '))}</p>}
        {!blocked && <p>✓ {t('trfConsistent')}</p>}
        <div className="row">
          <span className="spacer" />
          <Btn onClick={onClose}>{t('cancel')}</Btn>
          <Btn variant="primary" autoFocus={!blocked} disabled={blocked}
            onClick={() => onExport(check.unfinished && !include ? `${kind}@${round - 1}` : kind)}>{t('exportTitle')}</Btn>
        </div>
      </div>
    </div>
  );
}

const HALVES = [0, 1, 2, 3, 4, 5, 6];

/** What the report holds, before any of it is taken in. */
export function TrfImportDialog({ t, text, legacy, current, onDone, onError, onClose }: {
  t: Translate;
  text: string;
  /** The file was not UTF-8 and has been read as Windows-1252. */
  legacy: boolean;
  /** The event players can be added to, when one is open. */
  current?: { index: number; name: string };
  onDone: (all: Tournament[], added: boolean) => void;
  onError: (message: string) => void;
  onClose: () => void;
}) {
  useEscape(onClose);
  const [told, setTold] = useState<TrfPoints | null>(null);
  const [found, setFound] = useState<TrfImport>();
  const [playersOnly, setPlayersOnly] = useState(false);
  useEffect(() => {
    let live = true;
    void invoke<TrfImport>('preview_trf', { text, points: told }).then((reply) => {
      if (!live) return;
      if (!reply.error) return setFound(reply);
      const { kind, line, round, player, opponent, other } = reply.error;
      if (kind === 'file') onError(t('badFile'));
      else {
        const what: Record<Exclude<typeof kind, 'file'>, Key> = {
          opponent: other ? 'trfOpponent' : 'trfNoOpponent', number: 'trfNumber', colour: 'trfColour', result: 'trfResult',
        };
        onError(t('trfAt', line, round) + t(what[kind], player, opponent, other));
      }
      onClose();
    }, (reason) => { onError(String(reason)); onClose(); });
    return () => { live = false; };
    // The report and what was told about it are all that matter.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [text, told]);

  const preview = found?.preview;
  if (!preview) return null;
  const take = async () => {
    try {
      const all = playersOnly && current
        ? await invoke<Tournament[]>('import_trf_players', { index: current.index, text })
        : await invoke<Tournament[]>('import_trf', { text, points: told });
      onDone(all, playersOnly);
    } catch (reason) {
      onError(String(reason));
      onClose();
    }
  };
  const worth = (scoring: Scoring) => [scoring.win, scoring.draw, scoring.loss].map((n) => points(n / 2)).join(' / ');
  const byeKey = { win: 'scoreWin', draw: 'scoreDraw', loss: 'scoreLoss' } as const;
  const ask = (change: Partial<TrfPoints>) => setTold({ ...preview.scoring, pab: preview.pab, ...told, ...change });
  const warnings = [
    ...(legacy ? [t('trfNotUtf8')] : []),
    ...preview.warnings.map((w) => w.kind === 'unknownRecords' ? t('trfUnknown', w.codes)
      : w.kind === 'teams' ? t('trfTeams')
        : w.kind === 'forbidden' ? t('trfForbidden')
          : t('trfPoints', `${w.number} ${w.name}`, points(w.file), points(w.computed))),
  ];
  const title = t('trfPreviewTitle', preview.name);
  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={title}>
        <h2>{title}</h2>
        <p>{preview.version} · {[preview.startDate, preview.endDate].filter(Boolean).join(' – ')}</p>
        <p>{t('trfSize', preview.players, preview.rounds)}</p>
        <p>{t('trfScoring', worth(preview.scoring), t(byeKey[preview.pab]))}</p>
        {preview.scoringUnknown || told ? (
          <fieldset>
            <legend>{t('trfWhich')}</legend>
            {(['win', 'draw', 'loss'] as const).map((key) => (
              <label key={key}>{t(byeKey[key])}
                <select value={preview.scoring[key]} onChange={(e) => ask({ [key]: Number(e.target.value) })}>
                  {HALVES.map((n) => <option key={n} value={n}>{points(n / 2)}</option>)}
                </select>
              </label>
            ))}
            <label>{t('pabPoints')}
              <select value={preview.pab} onChange={(e) => ask({ pab: e.target.value as TrfPoints['pab'] })}>
                {(['win', 'draw', 'loss'] as const).map((key) => <option key={key} value={key}>{t(byeKey[key])}</option>)}
              </select>
            </label>
          </fieldset>
        ) : null}
        <div className="scroll">
          <table>
            <thead><tr><th>#</th><th>{t('name')}</th><th>{t('rating')}</th><th>{t('federation')}</th><th>{t('points')}</th></tr></thead>
            <tbody>
              {preview.head.map((row) => (
                <tr key={row.number}><td>{row.number}</td><td>{row.name}</td><td>{row.rating}</td><td>{row.federation}</td><td>{points(row.points)}</td></tr>
              ))}
            </tbody>
          </table>
        </div>
        {warnings.length > 0 && (
          <details>
            <summary>⚠ {t('trfWarnings', warnings.length)}</summary>
            <ul>{warnings.map((warning) => <li key={warning}>{warning}</li>)}</ul>
          </details>
        )}
        <label className="check"><input type="radio" name="trfAs" checked={!playersOnly} onChange={() => setPlayersOnly(false)} />{t('trfAsNew')}</label>
        {current && <label className="check"><input type="radio" name="trfAs" checked={playersOnly} onChange={() => setPlayersOnly(true)} />{t('trfPlayersOnly', current.name)}</label>}
        <div className="row">
          <span className="spacer" />
          <Btn onClick={onClose}>{t('cancel')}</Btn>
          <Btn variant="primary" autoFocus onClick={() => void take()}>{t('trfTake')}</Btn>
        </div>
      </div>
    </div>
  );
}
