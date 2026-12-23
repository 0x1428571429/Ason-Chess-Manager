import { TIE_BREAKS, type TieBreak } from '../lib/api';
import type { ViewProps } from './Players';
import { useState } from 'react';
import { Confirm, type Question } from '../components/Confirm';
import { Btn } from '../components/ui';

const INFO = ['organizer', 'arbiter', 'city', 'federation', 'startDate', 'endDate', 'timeControl'] as const;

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
