import { TIE_BREAKS, type ByeRules, type TieBreak, type Tournament } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import type { ViewProps } from './Players';
import { useState } from 'react';
import { Confirm, type Question } from '../components/Confirm';
import { Btn } from '../components/ui';

const INFO = ['organizer', 'arbiter', 'city', 'federation', 'startDate', 'endDate', 'timeControl'] as const;

const DEFAULT_RULES: ByeRules = { pabPoints: 'win', halfAllowed: true, halfMax: 2, halfClosed: 2, fullAllowed: false, lateHalf: false, lateHalfMax: 1 };

/** How a round without a game counts; anything unusual has to be announced. */
function ByeSettings({ t, tournament }: { t: Translate; tournament: Tournament }) {
  const [rules, setRules] = useState(tournament.byeRules);
  const given = tournament.rounds.some((r) => r.byes.some((b) => b.kind === 'pairing'));
  const set = (change: Partial<ByeRules>) => setRules({ ...rules, ...change });
  const note = (key: keyof ByeRules) => rules[key] !== DEFAULT_RULES[key] && <small className="hint">{t('inRegulations')}</small>;
  const whole = (key: 'halfMax' | 'halfClosed' | 'lateHalfMax', label: Key) => (
    <label>{t(label)}
      <input name={key} type="number" min={0} max={99} required value={rules[key]} onChange={(e) => set({ [key]: Number(e.target.value) })} />
      {note(key)}
    </label>
  );
  const check = (key: 'halfAllowed' | 'fullAllowed', label: Key) => (
    <label className="check"><input name={key} type="checkbox" checked={rules[key]} onChange={(e) => set({ [key]: e.target.checked })} />{t(label)} {note(key)}</label>
  );
  return (
    <fieldset>
      <legend>{t('byeRules')}</legend>
      <label>{t('pabPoints')}
        <select name="pabPoints" value={rules.pabPoints} disabled={given} onChange={(e) => set({ pabPoints: e.target.value as ByeRules['pabPoints'] })}>
          <option value="win">{t('scoreWin')}</option>
          <option value="draw">{t('scoreDraw')}</option>
          <option value="loss">{t('scoreLoss')}</option>
        </select>
        {note('pabPoints')}
      </label>
      {check('halfAllowed', 'halfAllowed')}
      {whole('halfMax', 'halfMax')}
      {whole('halfClosed', 'halfClosedRounds')}
      {check('fullAllowed', 'fullAllowed')}
      <label>{t('lateScore')}
        <select name="lateScore" value={rules.lateHalf ? 'half' : 'zero'} onChange={(e) => set({ lateHalf: e.target.value === 'half' })}>
          <option value="zero">0</option>
          <option value="half">½</option>
        </select>
        {note('lateHalf')}
      </label>
      {rules.lateHalf && whole('lateHalfMax', 'lateHalfMax')}
    </fieldset>
  );
}

export function Settings({ t, index, tournament, run, exportFile, onDelete }: ViewProps & { onDelete: () => void }) {
  const [question, setQuestion] = useState<Question>();
  const cancel = (cancelled: boolean) => void run('set_cancelled', { index, cancelled });
  const save = async (form: HTMLFormElement) => {
    const data = new FormData(form);
    const text = (key: string) => String(data.get(key) ?? '');
    if (text('name') !== tournament.name && !await run('rename_tournament', { index, name: text('name') })) return;
    void run('set_options', {
      index,
      info: Object.fromEntries([...INFO, 'prizes'].map((key) => [key, text(key)])),
      rounds: Number(data.get('rounds') ?? tournament.roundsPlanned),
      cycles: Number(data.get('cycles') ?? tournament.cycles),
      protectClub: data.get('protectClub') === 'on',
      accelerated: tournament.rounds.length > 0 ? tournament.accelerated : data.get('accelerated') === 'on',
      rateSpecial: data.get('rateSpecial') === 'on',
      tieBreaks: [0, 1, 2, 3, 4, 5].map((i) => text(`tie${i}`) as TieBreak).filter(Boolean),
    });
    if (tournament.system !== 'swiss') return;
    const rules: ByeRules = {
      pabPoints: (text('pabPoints') || tournament.byeRules.pabPoints) as ByeRules['pabPoints'],
      halfAllowed: data.get('halfAllowed') === 'on', halfMax: Number(text('halfMax')), halfClosed: Number(text('halfClosed')),
      fullAllowed: data.get('fullAllowed') === 'on',
      lateHalf: text('lateScore') === 'half', lateHalfMax: Number(text('lateHalfMax') || tournament.byeRules.lateHalfMax),
    };
    if ((Object.keys(rules) as (keyof ByeRules)[]).some((key) => rules[key] !== tournament.byeRules[key])) void run('set_bye_rules', { index, rules });
  };
  return (
    <section>
      <form className="settings" onSubmit={(e) => { e.preventDefault(); void save(e.currentTarget); }}>
        <label>{t('tournamentName')}<input name="name" required defaultValue={tournament.name} /></label>
        {INFO.map((key) => (
          <label key={key}>{t(key)}
            <input name={key} type={key.endsWith('Date') ? 'date' : 'text'} defaultValue={tournament.info[key]} />
          </label>
        ))}
        <label className="tall">{t('prizes')}<textarea name="prizes" rows={4} maxLength={500} placeholder={t('prizesHint')} defaultValue={tournament.info.prizes} /></label>
        {tournament.system === 'swiss' ? (
          <>
            <label>{t('rounds')}<input name="rounds" type="number" min={1} max={30} defaultValue={tournament.roundsPlanned} /></label>
            <label className="check"><input name="protectClub" type="checkbox" defaultChecked={tournament.protectClub} />{t('protectClub')}</label>
            <label className="check"><input name="accelerated" type="checkbox" defaultChecked={tournament.accelerated} disabled={tournament.rounds.length > 0} />{t('accelerated')}</label>
          </>
        ) : (
          <label>{t('cycles')}<input name="cycles" type="number" min={1} max={4} defaultValue={tournament.cycles} disabled={tournament.rounds.length > 0} /></label>
        )}
        {tournament.system === 'swiss' && <ByeSettings t={t} tournament={tournament} />}
        <label className="check"><input name="rateSpecial" type="checkbox" defaultChecked={tournament.rateSpecial} />{t('rateSpecial')}</label>
        <fieldset>
          <legend>{t('tieBreakOrder')}</legend>
          {[0, 1, 2, 3, 4, 5].map((i) => (
            <label key={i}>{i + 1}
              <select name={`tie${i}`} defaultValue={tournament.tieBreakList[i] ?? ''}>
                <option value="">–</option>
                {TIE_BREAKS.map((key) => <option key={key} value={key}>{t(key)}</option>)}
              </select>
            </label>
          ))}
        </fieldset>
        <Btn variant="primary" type="submit">{t('save')}</Btn>
      </form>
      <h2>{t('exportTitle')}</h2>
      <div className="toolbar">
        <Btn onClick={() => exportFile('trf')}>TRF (FIDE)</Btn>
        <Btn onClick={() => exportFile('json')}>JSON</Btn>
        <Btn onClick={() => exportFile('players')}>{t('players')} CSV</Btn>
        <Btn onClick={() => exportFile('standings')}>{t('standings')} CSV</Btn>
      </div>
      <h2>{t('manage')}</h2>
      <div className="toolbar">
        {tournament.cancelled
          ? <Btn onClick={() => cancel(false)}>{t('restoreTournament')}</Btn>
          : <Btn onClick={() => setQuestion({ text: 'confirmCancel', n: tournament.name, action: 'cancelTournament', run: () => cancel(true) })}>{t('cancelTournament')}</Btn>}
        <Btn variant="danger-soft" onClick={() => setQuestion({ text: 'confirmDelete', n: tournament.name, action: 'deleteTournament', run: onDelete })}>{t('deleteTournament')}</Btn>
      </div>
      {question && <Confirm t={t} question={question} onClose={() => setQuestion(undefined)} />}
    </section>
  );
}
