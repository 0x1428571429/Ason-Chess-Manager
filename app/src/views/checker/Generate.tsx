import { useState } from 'react';
import { generate, generateTrf, saveText, USUAL, type Params } from '../../lib/checker';
import type { Tournament } from '../../lib/api';
import { errorText, type Key, type Translate } from '../../lib/i18n';
import { Box } from '../Box';

const FIELDS: [keyof Params, Key, number, number][] = [
  ['players', 'ckPlayers', 2, 20000], ['rounds', 'ckRounds', 1, 30], ['mean', 'ckMean', 100, 3500], ['deviation', 'ckDeviation', 0, 1000],
  ['unrated', 'ckUnrated', 0, 100], ['draws', 'ckDraws', 0, 100], ['forfeits', 'ckForfeits', 0, 100], ['byes', 'ckByeRate', 0, 100],
  ['withdrawals', 'ckWithdrawals', 0, 100], ['late', 'ckLate', 0, 20000],
];

/** A tournament of invented players, to try things on (S19 §2). */
export function GenerateDialog({ t, onMade, onClose }: {
  t: Translate; onMade: (all: Tournament[]) => void; onClose: () => void;
}) {
  const [values, setValues] = useState(() => Object.fromEntries(FIELDS.map(([key]) => [key, String(USUAL[key])])));
  const [seed, setSeed] = useState('');
  const [accelerated, setAccelerated] = useState(false);
  const [output, setOutput] = useState<'event' | 'trf'>('event');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const valid = FIELDS.every(([key, , low, high]) => /^\d+$/.test(values[key]) && Number(values[key]) >= low && Number(values[key]) <= high)
    && /^\d{0,15}$/.test(seed);
  const run = () => {
    const numbers = Object.fromEntries(FIELDS.map(([key]) => [key, Number(values[key])]));
    const params = { ...USUAL, ...numbers, accelerated, seed: seed ? Number(seed) : Date.now() };
    const name = `${t('ckTestTag')} ${params.players}×${params.rounds} #${params.seed}`;
    setBusy(true); setError('');
    const done = output === 'event' ? generate(params, name).then((all) => onMade(all))
      : generateTrf(params, name).then((text) => saveText(name, 'trf', text)).then(onClose);
    void done.catch((reason) => { setError(errorText(t, String(reason))); setBusy(false); });
  };
  return (
    <Box title={t('ckGenerate')} cancel={t('ckClose')} onCancel={onClose} choices={[{ label: t('ckMake'), disabled: !valid || busy, run }]}>
      <div className="generate-form">
      {FIELDS.map(([key, label, low, high]) => (
        <label key={key}>{t(label)}
          <input type="number" min={low} max={high} value={values[key]} onChange={(e) => setValues({ ...values, [key]: e.target.value })} />
        </label>
      ))}
      <label><input type="checkbox" checked={accelerated} onChange={(e) => setAccelerated(e.target.checked)} />{t('ckAccel')}</label>
      <label>{t('ckSeed')}<input inputMode="numeric" placeholder={t('ckSeedHint')} value={seed} onChange={(e) => setSeed(e.target.value)} /></label>
      <label>{t('ckOutput')}
        <select value={output} onChange={(e) => setOutput(e.target.value as 'event' | 'trf')}>
          <option value="event">{t('ckNewEvent')}</option>
          <option value="trf">{t('ckTrfFile')}</option>
        </select>
      </label>
      </div>
      {busy && <p role="status">{t('ckWorking')}</p>}
      {error && <p className="error" role="alert">{error}</p>}
    </Box>
  );
}
