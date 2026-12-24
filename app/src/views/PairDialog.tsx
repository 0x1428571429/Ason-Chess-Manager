/** The window that asks how to pair the next round (S10, 1). */
import { useEffect, useState } from 'react';
import { invoke, type PairOptions, type PairPreview, type Tournament } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { Box } from './Box';

/** Above this a Dutch pairing can take more than ten seconds (S10, 9.3). */
const SLOW_FIELD = 300;
const AVOID_BY = [['club', 'condClub'], ['federation', 'federation'], ['group', 'playerGroup']] as const;
const COLOURS = [['draw', 'colourDraw'], ['white', 'white'], ['black', 'black']] as const;

export function PairDialog({ t, index, tournament, onPair, onClose }: {
  t: Translate; index: number; tournament: Tournament; onPair: (options: PairOptions) => void; onClose: () => void;
}) {
  const [preview, setPreview] = useState<PairPreview>();
  const [o, setOptions] = useState<PairOptions>();
  const [details, setDetails] = useState(false);
  useEffect(() => {
    void invoke<PairPreview>('pair_preview', { index }).then((p) => { setPreview(p); setOptions(p.options); });
  }, [index]);
  if (!preview || !o) return null;

  const started = tournament.rounds.length > 0;
  const size = o.groupSize || preview.defaultGroup;
  const odd = o.accelerated && !started && (size % 2 === 1 || size > tournament.players.length);
  const done = preview.rest ? tournament.rounds.at(-1)!.boards.length : 0;
  const invalid = odd || (o.tables > 0 && o.tables <= done);
  const set = (part: Partial<PairOptions>) => setOptions({ ...o, ...part });
  const pair = () => {
    const seed = crypto.getRandomValues(new Uint32Array(1))[0];
    onPair({ ...o, seed, tables: o.tables > done ? o.tables - done : 0 });
  };
  const check = (key: Key, on: boolean, change: (on: boolean) => void, disabled = false, label = t(key)) => (
    <label><input type="checkbox" checked={on} disabled={disabled} onChange={(e) => change(e.target.checked)} />{label}</label>
  );
  const number = (label: string, value: number, change: (value: number) => void, props: object = {}) => (
    <input type="number" min={0} aria-label={label} value={value || ''} onChange={(e) => change(Number(e.target.value))} {...props} />
  );

  return (
    <Box title={t(preview.rest ? 'pairRest' : 'pairNext', preview.round)} cancel={t('cancel')} onCancel={onClose}
      choices={[{ label: t('pairEnter'), disabled: invalid, run: pair }]}>
      <div className="pair-form" onKeyDown={(e) => {
        // Enter pairs from any field of the window.
        if (e.key === 'Enter' && !(e.target instanceof HTMLButtonElement)) { e.preventDefault(); e.stopPropagation(); if (!invalid) pair(); }
      }}>
        <label>{t('pairMethod')}<select defaultValue="dutch"><option value="dutch">{t('dutchMethod')}</option></select></label>
        <div className="row">
          {check('bakuAccel', o.accelerated, (accelerated) => set({ accelerated }), started && !o.accelerated && !preview.options.accelerated)}
          {o.accelerated && <>
            <span>{t('firstRounds', preview.acceleratedRounds)}</span>
            <label>{t('groupA')}{number(t('groupA'), size, (groupSize) => set({ groupSize }), { disabled: started, 'aria-invalid': odd })}</label>
            <button type="button" className="link" aria-expanded={details} onClick={() => setDetails(!details)}>{t('accelDetails')}</button>
          </>}
        </div>
        {details && o.accelerated && <p className="hint">{t('accelExplain')}</p>}
        <div className="row">
          {check('avoidSameUnit', o.avoid, (avoid) => set({ avoid }))}
          <label>{t('avoidFirst')}{number(t('avoidFirst'), o.avoidRounds, (avoidRounds) => set({ avoidRounds }))}{t('roundsUnit')}</label>
          <span role="radiogroup" aria-label={t('avoidBy')}>
            {t('avoidBy')}
            {AVOID_BY.map(([by, name]) => (
              <label key={by}><input type="radio" name="avoidBy" checked={o.avoidBy === by} onChange={() => set({ avoidBy: by })} />{t(name)}</label>
            ))}
          </span>
        </div>
        {check('useForbidden', o.useForbidden, (useForbidden) => set({ useForbidden }), false, t('useForbidden', preview.forbidden))}
        <div className="row">
          {check('partialPairing', o.tables > 0, (on) => set({ tables: on ? done + Math.max(1, Math.floor(preview.playing / 4)) : 0 }))}
          {o.tables > 0 && <label>{t('fromTable', done + 1)}{number(t('partialPairing'), o.tables, (tables) => set({ tables: Math.max(1, tables) }))}{t('tableUnit')}</label>}
        </div>
        {o.tables > 0 && <p className="hint" role="alert">{t('partialWarning')}</p>}
        {!started && (
          <div className="row" role="radiogroup" aria-label={t('firstColour')}>
            <span>{t('firstColour')}</span>
            {COLOURS.map(([colour, name]) => (
              <label key={colour}><input type="radio" name="colour" checked={o.colour === colour} onChange={() => set({ colour })} />{t(name)}</label>
            ))}
          </div>
        )}
        <p>{t('pairSummary', preview.playing, preview.byes, preview.absent)}</p>
        {preview.playing > SLOW_FIELD && <p className="hint" role="status">{t('bigDutch', preview.playing)}</p>}
      </div>
    </Box>
  );
}
