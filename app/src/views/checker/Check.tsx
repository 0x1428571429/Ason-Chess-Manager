import { useState } from 'react';
import { absoluteLines, check, roundLine, saveText, seatLines, type Checked } from '../../lib/checker';
import type { Tournament } from '../../lib/api';
import { errorText, type Translate } from '../../lib/i18n';
import { whyNotText } from '../../lib/pairingTrace';
import { decodeText } from '../../lib/text';
import { Btn } from '../../components/ui';
import { Box } from '../Box';

/** Every round paired again and compared (S19 §1). Reads only. */
export function CheckDialog({ t, index, tournament, onClose }: {
  t: Translate; index: number; tournament?: Tournament; onClose: () => void;
}) {
  const [from, setFrom] = useState<'event' | 'trf'>(tournament ? 'event' : 'trf');
  const [file, setFile] = useState<{ name: string; text: string }>();
  const [checked, setChecked] = useState<Checked>();
  const [open, setOpen] = useState<number>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const ready = from === 'event' ? !!tournament : !!file;
  const clear = () => { setChecked(undefined); setError(''); };
  const run = () => {
    setBusy(true); clear();
    void check(index, from === 'trf' ? file?.text : undefined)
      .then(setChecked, (reason) => setError(errorText(t, String(reason))))
      .finally(() => setBusy(false));
  };

  const players = (checked?.names ?? []).map((name) => ({ name })) as Tournament['players'];
  const why = (n: number) => {
    const reason = checked?.report.rounds[n].reason;
    return reason ? t('ckReason', whyNotText(t, players, reason)) : '';
  };
  const lines = checked ? [
    ...checked.report.rounds.flatMap((r, i) => [roundLine(t, r), ...(why(i) ? [`　　${why(i)}`] : [])]),
    ...(checked.report.rounds.length ? [] : [t('ckNotSwiss')]),
    `${t('ckAbsolute')}: ${absoluteLines(t, checked.report.absolute).join('  ')}`,
    ...seatLines(t, checked.names, checked.report.seats),
  ] : [];

  return (
    <Box title={t('ckCheck')} cancel={t('ckClose')} onCancel={onClose} choices={[
      { label: t('ckRun'), disabled: !ready || busy, run },
      { label: t('ckExport'), disabled: !checked, run: () => void saveText(`${tournament?.name ?? 'TRF'}-${t('ckCheck')}`, 'txt', lines.join('\n')).catch((e) => setError(String(e))) },
    ]}>
      <fieldset>
        <legend>{t('ckSource')}</legend>
        <label><input type="radio" name="from" checked={from === 'event'} disabled={!tournament} onChange={() => { setFrom('event'); clear(); }} />{t('ckCurrent')}</label>
        <label><input type="radio" name="from" checked={from === 'trf'} onChange={() => { setFrom('trf'); clear(); }} />{t('ckTrfFile')}</label>
        {from === 'trf' && (
          <label className="file button button--sm button--secondary">{file?.name ?? t('ckChoose')}
            <input type="file" accept=".trf,.trfx,.txt" onChange={(e) => {
              const picked = e.target.files?.[0];
              clear();
              if (picked) void picked.arrayBuffer().then((bytes) => setFile({ name: picked.name, text: decodeText(bytes).text }));
            }} />
          </label>
        )}
      </fieldset>
      <p>{t('ckAgainst')}: {t('ckBuiltin')}</p>
      {checked && (
        <div className="check-report" role="status">
          <ul>
            {checked.report.rounds.map((r, i) => (
              <li key={r.round} data-status={r.status}>
                {roundLine(t, r)}
                {(r.reason || r.tables.length > 0) && <Btn variant="ghost" selected={open === i} onClick={() => setOpen(open === i ? undefined : i)}>{t('ckDetails')}</Btn>}
                {open === i && <p className="hint">{why(i) || roundLine(t, r)}</p>}
              </li>
            ))}
          </ul>
          {!checked.report.rounds.length && <p className="hint">{t('ckNotSwiss')}</p>}
          <p>{t('ckAbsolute')}: {absoluteLines(t, checked.report.absolute).map((line) => <span key={line} className="condition">{line} </span>)}</p>
          {seatLines(t, checked.names, checked.report.seats).map((line) => <p key={line} className="error">{line}</p>)}
        </div>
      )}
      {error && <p className="error" role="alert">{error}</p>}
    </Box>
  );
}
