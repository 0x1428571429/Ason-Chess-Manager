import { RoundRobinSettings } from './RoundRobin';
import { FormatSetting } from './FormatSetting';
import { RoundsField } from './RoundsField';
import { RoundSettings } from './RoundSettings';
import { PgnImport } from './PgnImport';
import { RatingRules } from './rating/Rules';
import { points, type ByeRules, type Numbering, type Scoring, type Tournament } from '../lib/api';
import { isFide, presetOf, sameList, SCORINGS, chosenTies } from '../lib/ties';
import { TieBreaks } from './TieBreaks';
import { Forbid } from './Forbid';
import { Categories } from './Categories';
import { DisciplineSetting } from './DisciplineSetting';
import { Translated, type Asked } from '../components/Ask';
import type { Key, Translate } from '../lib/i18n';
import type { ViewProps } from './Players';
import { useState } from 'react';
import { LockIcon } from '../components/icons';
import { numbering, numbersLocked, numbersNote, orderText, SortNumbers } from './Numbers';
import { NO_PRIZES } from '../lib/prizes';
import { PrizeEditor } from './PrizeEditor';
import { Confirm, type Question } from '../components/Confirm';
import { Btn } from '../components/ui';

const INFO = ['organizer', 'arbiter', 'arbiterFideId', 'city', 'federation', 'startDate', 'endDate', 'roundDates', 'timeControl'] as const;

const DEFAULT_RULES: ByeRules = { pabPoints: 'win', halfAllowed: true, halfMax: 2, halfClosed: 2, fullAllowed: false, lateHalf: false, lateHalfMax: 1, reasons: [] };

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
      <details className="reasons" open={rules.reasons.length > 0}>
        <summary>{t('absenceReasons')}</summary>
        <input type="hidden" name="reasons" value={JSON.stringify(rules.reasons)} />
        {rules.reasons.map((reason, i) => (
          <div className="row" key={i}>
            <input aria-label={`${t('absenceReason')} ${i + 1}`} maxLength={60} value={reason.name}
              onChange={(e) => set({ reasons: rules.reasons.map((r, j) => (j === i ? { ...r, name: e.target.value } : r)) })} />
            <select aria-label={`${t('points')} ${i + 1}`} value={reason.kind}
              onChange={(e) => set({ reasons: rules.reasons.map((r, j) => (j === i ? { ...r, kind: e.target.value as typeof r.kind } : r)) })}>
              <option value="zero">{t('scoreLoss')}</option>
              <option value="half">{t('scoreDraw')}</option>
              <option value="full">{t('scoreWin')}</option>
            </select>
            <Btn label={`${t('remove')} ${i + 1}`} onClick={() => set({ reasons: rules.reasons.filter((_, j) => j !== i) })}>×</Btn>
          </div>
        ))}
        <Btn onClick={() => set({ reasons: [...rules.reasons, { name: '', kind: 'zero' }] })}>{t('addReason')}</Btn>
      </details>
    </fieldset>
  );
}

/** What a result is worth; values are typed in points and kept in halves. */
function ScoringSettings({ t, value, onChange }: { t: Translate; value: Scoring; onChange: (value: Scoring) => void }) {
  const [custom, setCustom] = useState(presetOf(value) === 'custom');
  const field = (key: keyof Scoring, label: Key, shown: number) => (
    <label key={key}>{t(label)}
      <input name={key} type="number" min={0} max={20} step={0.5} value={shown / 2} onChange={(e) => onChange({ ...value, [key]: Math.round(Number(e.target.value) * 2) })} />
    </label>
  );
  return (
    <fieldset>
      <legend>{t('scoringTitle')}</legend>
      <label>{t('scoringTitle')}
        <select name="scoring" value={custom ? 'custom' : presetOf(value)} onChange={(e) => {
          const preset = SCORINGS.find((s) => s.value === e.target.value);
          setCustom(!preset);
          if (preset) onChange(preset.scoring);
        }}>
          {SCORINGS.map((s) => <option key={s.value} value={s.value}>{[s.scoring.win, s.scoring.draw, s.scoring.loss].map((n) => points(n / 2)).join(' / ')}</option>)}
          <option value="custom">{t('scoringCustom')}</option>
        </select>
      </label>
      {custom && [
        field('win', 'scoreWin', value.win), field('draw', 'scoreDraw', value.draw), field('loss', 'scoreLoss', value.loss),
        field('forfeitWin', 'scoreForfeitWin', value.forfeitWin ?? value.win), field('forfeitLoss', 'scoreForfeitLoss', value.forfeitLoss ?? value.loss),
      ]}
    </fieldset>
  );
}

export function Settings({ t, index, tournament, run, exportFile, onDelete, onImport, onKeepTemplate }: ViewProps & { onDelete: () => void; onImport: (file: File) => void; onKeepTemplate: () => void }) {
  const [prizes, setPrizes] = useState(() => tournament.prizeTable ?? NO_PRIZES);
  const setAside = () => tournament.players.flatMap((p, i) => (p.noPrize ? [i + 1] : []));
  const [excluded, setExcluded] = useState(setAside);
  const [sorting, setSorting] = useState(false);
  const order = numbering(tournament);
  const [importing, setImporting] = useState(false);
  const [pgnRound, setPgnRound] = useState('');
  const [forfeits, setForfeits] = useState(false);
  const [retag, setRetag] = useState(false);
  const [question, setQuestion] = useState<Question>();
  const [ties, setTies] = useState(chosenTies(tournament));
  const [scoring, setScoring] = useState(tournament.scoring);
  const [asked, setAsked] = useState<Asked>();
  const cancel = (cancelled: boolean) => void run('set_cancelled', { index, cancelled });
  /** Asks before a change that moves places already published. */
  const confirmed = (title: Key) => new Promise<boolean>((done) => {
    const answer = (yes: boolean) => () => { setAsked(undefined); done(yes); };
    setAsked({ title: [title], choices: [{ label: 'confirmChange', run: answer(true) }, { label: 'back', run: answer(false) }] });
  });
  const save = async (form: HTMLFormElement) => {
    const data = new FormData(form);
    const text = (key: string) => String(data.get(key) ?? '');
    const shown = chosenTies(tournament);
    const tiesChanged = !sameList(ties, shown);
    const scoringChanged = JSON.stringify(scoring) !== JSON.stringify(tournament.scoring);
    const played = tournament.rounds.some((r) => r.boards.some((b) => b.result !== null));
    if (tiesChanged && played && !await confirmed('tieChangeWarning')) return;
    if (scoringChanged && tournament.rounds.length && !await confirmed('scoringChangeWarning')) return;
    const ranking = {
      sharedPlaces: text('levelPlayers') === 'shared', unrated: text('unrated') === 'value' ? Number(text('unratedValue') || 1000) : null,
      noTieBreaks: tiesChanged ? ties.length === 0 : !!tournament.ranking.noTieBreaks,
    };
    if (scoringChanged || ranking.sharedPlaces !== tournament.ranking.sharedPlaces || ranking.unrated !== tournament.ranking.unrated || ranking.noTieBreaks !== !!tournament.ranking.noTieBreaks) {
      if (!await run('set_ranking', { index, scoring, ranking })) return;
    }
    if (text('name') !== tournament.name && !await run('rename_tournament', { index, name: text('name') })) return;
    void run('set_options', {
      index,
      info: Object.fromEntries([...INFO, 'deputyArbiters', 'prizes'].map((key) => [key, text(key)])),
      rounds: Number(data.get('rounds') ?? tournament.roundsPlanned),
      cycles: Number(data.get('cycles') ?? tournament.cycles),
      protectClub: tournament.protectClub,
      accelerated: tournament.rounds.length > 0 ? tournament.accelerated : data.get('accelerated') === 'on',
      rateSpecial: data.get('rateSpecial') === 'on',
      // Untouched, the list stays the system's own.
      tieBreaks: tiesChanged ? ties : tournament.tieBreaks,
    });
    if (tournament.system !== 'swiss') return;
    const numbers = { ...order, lockedAfter: Number(text('lockedAfter')), lastEntry: Number(text('lastEntry')), insertLate: data.get('insertLate') === 'on', checkIn: data.get('checkIn') === 'on' };
    if ((Object.keys(numbers) as (keyof Numbering)[]).some((key) => numbers[key] !== order[key])) void run('set_numbering', { index, rules: numbers });
    const rules: ByeRules = {
      pabPoints: (text('pabPoints') || tournament.byeRules.pabPoints) as ByeRules['pabPoints'],
      halfAllowed: data.get('halfAllowed') === 'on', halfMax: Number(text('halfMax')), halfClosed: Number(text('halfClosed')),
      fullAllowed: data.get('fullAllowed') === 'on',
      lateHalf: text('lateScore') === 'half', lateHalfMax: Number(text('lateHalfMax') || tournament.byeRules.lateHalfMax),
      reasons: JSON.parse(text('reasons') || '[]') as ByeRules['reasons'],
    };
    if ((Object.keys(rules) as (keyof ByeRules)[]).some((key) => JSON.stringify(rules[key]) !== JSON.stringify(tournament.byeRules[key]))) void run('set_bye_rules', { index, rules });
    const before = tournament.prizeTable ?? NO_PRIZES;
    if (JSON.stringify(prizes) !== JSON.stringify(before) || excluded.join() !== setAside().join()) void run('set_prize_table', { index, table: prizes, excluded });
  };
  return (
    <section>
      <form className="settings" onSubmit={(e) => { e.preventDefault(); void save(e.currentTarget); }}>
        <label>{t('tournamentName')}<input name="name" required defaultValue={tournament.name} /></label>
        <DisciplineSetting t={t} value={tournament.discipline ?? 'chess'} onChange={(discipline) => void run('set_discipline', { index, discipline })} />
        {INFO.map((key) => (
          <label key={key}>{t(key)}
            <input name={key} type={key.endsWith('Date') ? 'date' : 'text'} defaultValue={tournament.info[key]}
              // S34 P04: the end before the start is marked in the field.
              aria-invalid={key === 'endDate' && !!tournament.info.endDate && tournament.info.endDate < tournament.info.startDate} />
          </label>
        ))}
        <label className="tall">{t('deputyArbiters')}<textarea name="deputyArbiters" rows={2} defaultValue={tournament.info.deputyArbiters} /></label>
        <FormatSetting key={index} {...{ t, index, tournament, run }} />
        {tournament.system === 'swiss' ? (
          <>
            <RoundsField {...{ t, index, tournament, run }} />
            <label className="check"><input name="accelerated" type="checkbox" defaultChecked={tournament.accelerated} disabled={tournament.rounds.length > 0} />{t('accelerated')}</label>
            {tournament.twoGames && <p className="hint">{t('dsRoundsHint')}</p>}
          </>
        ) : (
          <RoundRobinSettings {...{ t, index, tournament, run }} />
        )}
        {tournament.system === 'swiss' && (
          <fieldset>
            <legend>{t('numberRules')}</legend>
            <div className="toolbar initial-order">
              <span>{t('initialOrder')}</span>
              <Btn onClick={() => setSorting(true)}>{orderText(t, order)}</Btn>
              <small className="hint">{numbersLocked(tournament) && <LockIcon />} {numbersNote(t, tournament)}</small>
            </div>
            <label>{t('lockedAfter')}<input name="lockedAfter" type="number" min={1} max={99} required defaultValue={order.lockedAfter} /></label>
            <label>{t('lastEntry')}<span><input name="lastEntry" type="number" min={0} max={99} required defaultValue={order.lastEntry} /> <small className="hint">{t('noLimitHint')}</small></span></label>
            <label className="check"><input name="insertLate" type="checkbox" defaultChecked={order.insertLate} />{t('insertLate')}</label>
            <label className="check"><input name="checkIn" type="checkbox" defaultChecked={order.checkIn} />{t('checkIn')} <small className="hint">{t('checkInHint')}</small></label>
          </fieldset>
        )}
        {tournament.system === 'swiss' && <ByeSettings t={t} tournament={tournament} />}
        <fieldset>
          <legend>{t('prizeTab')}</legend>
          <label className="tall">{t('prizeNote')}<textarea name="prizes" rows={4} maxLength={500} placeholder={t('prizesHint')} defaultValue={tournament.info.prizes} /></label>
          <PrizeEditor t={t} tournament={tournament} table={prizes} onChange={setPrizes} excluded={excluded} onExcluded={setExcluded} />
        </fieldset>
        <label className="check"><input name="rateSpecial" type="checkbox" defaultChecked={tournament.rateSpecial} />{t('rateSpecial')}</label>
        <RatingRules {...{ t, index, tournament, run }} />
        <ScoringSettings t={t} value={scoring} onChange={setScoring} />
        <TieBreaks t={t} system={tournament.system} list={ties} onChange={setTies} />
        <fieldset>
          <legend>{t('rankingTitle')}</legend>
          <label>{t('levelPlayers')}
            <select name="levelPlayers" defaultValue={tournament.ranking.sharedPlaces ? 'shared' : 'lots'}>
              <option value="lots">{t('drawLots')}</option>
              <option value="shared">{t('sharedPlace')}</option>
            </select>
          </label>
          <label>{t('unratedPlayers')}
            <select name="unrated" defaultValue={tournament.ranking.unrated === null ? 'drop' : 'value'}>
              <option value="drop">{t('dropRating')}</option>
              <option value="value">{t('countAs')}</option>
            </select>
          </label>
          <label>{t('rating')}<input name="unratedValue" type="number" min={1} max={3000} defaultValue={tournament.ranking.unrated ?? 1000} /></label>
        </fieldset>
        {!isFide(scoring) && <p className="note">{t('notFideScoring')}</p>}
        <Btn variant="primary" type="submit">{t('save')}</Btn>
      </form>
      <RoundSettings {...{ t, index, tournament, run }} />
      {sorting && <SortNumbers {...{ t, index, tournament, run }} onClose={() => setSorting(false)} />}
      {tournament.system === 'swiss' && <Forbid {...{ t, index, tournament, run }} />}
      {/* No checker ships with the app yet (S10, 6). */}
      {tournament.system === 'swiss' && <p className="hint">{t('checkerMissing')}</p>}
      <Categories {...{ t, index, tournament, run }} />
      <h2>{t('exportTitle')}</h2>
      <div className="toolbar">
        <Btn onClick={() => exportFile('trf26')}>{t('trfDraft')}</Btn>
        <Btn onClick={() => exportFile('trf16')}>TRF16</Btn>
        <Btn onClick={() => exportFile('json')}>JSON</Btn>
        <Btn onClick={() => exportFile('players')}>{t('players')} CSV</Btn>
        <Btn onClick={() => exportFile('standings')}>{t('standings')} CSV</Btn>
        <label className="file button button--sm button--secondary">{t('trfImport')}
          <input type="file" accept=".trf,.trfx,.txt" onChange={(e) => { const file = e.target.files?.[0]; e.target.value = ''; if (file) onImport(file); }} />
        </label>
      </div>
      <h2>PGN</h2>
      <div className="toolbar">
        <Btn onClick={() => setImporting(true)}>{t('pgnImport')}</Btn>
        <select aria-label={t('pgnExportRound')} value={pgnRound} onChange={(e) => setPgnRound(e.target.value)}>
          <option value="">{t('pgnAllRounds')}</option>
          {tournament.rounds.map((_, r) => <option key={r} value={`:${r + 1}`}>{t('round', r + 1)}</option>)}
        </select>
        <label><input type="checkbox" checked={forfeits} onChange={(e) => setForfeits(e.target.checked)} /> {t('pgnForfeits')}</label>
        <label><input type="checkbox" checked={retag} onChange={(e) => setRetag(e.target.checked)} /> {t('pgnReplaceTags')}</label>
        <Btn onClick={() => exportFile(`pgn${pgnRound}${forfeits ? '+forfeits' : ''}${retag ? '+tags' : ''}`)}>{t('pgnExport')}</Btn>
      </div>
      {importing && <PgnImport {...{ t, index, tournament, run }} onClose={() => setImporting(false)} />}
      <h2>{t('manage')}</h2>
      <div className="toolbar">
        {tournament.cancelled
          ? <Btn onClick={() => cancel(false)}>{t('restoreTournament')}</Btn>
          : <Btn onClick={() => setQuestion({ text: 'confirmCancel', n: tournament.name, action: 'cancelTournament', run: () => cancel(true) })}>{t('cancelTournament')}</Btn>}
        <Btn onClick={onKeepTemplate}>{t('keepTemplateAs')}</Btn>
        <Btn variant="danger-soft" onClick={() => setQuestion({ text: 'confirmDelete', n: tournament.name, action: 'deleteTournament', run: onDelete })}>{t('deleteTournament')}</Btn>
      </div>
      {question && <Confirm t={t} question={question} onClose={() => setQuestion(undefined)} />}
      {asked && <Translated t={t} asked={asked} />}
    </section>
  );
}
