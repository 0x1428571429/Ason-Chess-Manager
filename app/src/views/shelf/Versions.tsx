import { useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Key, Translate } from '../../lib/i18n';
import { moment, stepText, type Group, type Step } from '../../lib/shelf';
import { Btn } from '../../components/ui';

const GROUPS: Record<Group, Key> = {
  results: 'groupResults', players: 'groupPlayers', pairing: 'groupPairing', adjust: 'groupAdjust', settings: 'groupSettings', restore: 'groupRestore',
};

export interface Actions {
  look: (step: Step, before: boolean) => void;
  goTo: (step: Step, before: boolean) => void;
  revert: (step: Step) => void;
  name: (step: Step, name: string) => void;
}

/** Why a step cannot be withdrawn by itself: the round it paired has results. */
function entered(tournament: Tournament, step: Step) {
  for (const item of step.items) {
    if (item.kind !== 'paired') continue;
    const results = tournament.rounds[item.round - 1]?.boards.filter((b) => b.result).length ?? 0;
    if (results) return { round: item.round, results };
  }
  return undefined;
}

/** Every step of the event, the latest first, with who made it and when. */
export function Versions({ t, tournament, steps, locked, actions }: { t: Translate; tournament: Tournament; steps: Step[]; locked: boolean; actions: Actions }) {
  const [person, setPerson] = useState('');
  const [round, setRound] = useState('');
  const [group, setGroup] = useState('');
  const [named, setNamed] = useState(false);
  const [find, setFind] = useState('');
  const [selected, setSelected] = useState<number>();
  const [naming, setNaming] = useState<string>();
  if (!steps.length) return <p className="hint">{t('noOperations')}</p>;
  const people = [...new Set(steps.map((s) => s.who).filter(Boolean))];
  const rounds = [...new Set(steps.flatMap((s) => s.rounds))].sort((a, b) => a - b);
  const rows = steps.map((step) => ({ step, text: stepText(t, tournament, step.items) })).filter(({ step, text }) =>
    (!person || step.who === person) && (!round || step.rounds.includes(Number(round))) && (!group || step.groups.includes(group as Group))
    && (!named || !!step.label) && `${step.label} ${text}`.toLowerCase().includes(find.trim().toLowerCase()));
  // A round ended just before the next one was paired.
  const ends = steps.flatMap((step) => step.items.flatMap((item) => (item.kind === 'paired' && item.round > 1 && !step.undone ? [{ step, round: item.round }] : [])));
  const picker = (label: Key, value: string, set: (v: string) => void, options: [string, string][]) => (
    <label>{t(label)}
      <select value={value} onChange={(e) => set(e.target.value)}>
        <option value="">{t('filterAll')}</option>
        {options.map(([code, name]) => <option key={code} value={code}>{name}</option>)}
      </select>
    </label>
  );
  return (
    <>
      <div className="filters">
        {picker('filterPerson', person, setPerson, people.map((p) => [p, p]))}
        {picker('filterRound', round, setRound, rounds.map((r) => [String(r), t('round', r)]))}
        {picker('filterType', group, setGroup, (Object.keys(GROUPS) as Group[]).map((g) => [g, t(GROUPS[g])]))}
        <label><input type="checkbox" checked={named} onChange={(e) => setNamed(e.target.checked)} />{t('onlyNamed')}</label>
        <input type="search" aria-label={t('searchSteps')} placeholder={t('searchSteps')} value={find} onChange={(e) => setFind(e.target.value)} />
      </div>
      <ol className="steps shelf-steps" aria-label={t('versionsTab')}>
        {rows.map(({ step, text }) => {
          const held = entered(tournament, step);
          const open = selected === step.seq;
          return (
            <li key={step.seq} className={step.undone ? 'hint' : undefined} tabIndex={0} aria-current={step.current || undefined}
              onClick={() => { if (!open) { setSelected(step.seq); setNaming(undefined); actions.look(step, false); } }}
              onKeyDown={(e) => { if (e.key === 'Enter' && e.target === e.currentTarget) { setSelected(step.seq); actions.look(step, false); } }}>
              <span>{step.label && <b>{step.label} </b>}{text}</span>
              <small> {[moment(step.at), step.who, step.device].filter(Boolean).join(' · ')}</small>
              {step.current && <small> · {t('currentStep')}</small>}
              {step.undone && <small> {t('stepUndone')}</small>}
              {open && (
                <div className="row-end">
                  {naming === undefined ? <Btn onClick={() => setNaming(step.label)}>{t('nameVersion')}</Btn> : (
                    <form onSubmit={(e) => { e.preventDefault(); actions.name(step, naming); setNaming(undefined); }}>
                      <input autoFocus aria-label={t('versionName')} value={naming} onChange={(e) => setNaming(e.target.value)} />
                      <Btn type="submit">{t('save')}</Btn>
                    </form>
                  )}
                  <Btn disabled={locked || !!held || step.undone} onClick={() => actions.revert(step)}>{t('revertOne')}</Btn>
                  <Btn disabled={locked} onClick={() => actions.goTo(step, true)}>{t('beforeStep')}</Btn>
                  <Btn disabled={locked} onClick={() => actions.goTo(step, false)}>{t('restoreVersion')}</Btn>
                  {held && <p className="hint">{t('warnEntered', held.round, held.results)}</p>}
                </div>
              )}
            </li>
          );
        })}
      </ol>
      {ends.length > 0 && (
        <div className="row-end">
          {ends.map(({ step, round }) => <Btn key={step.seq} disabled={locked} onClick={() => actions.goTo(step, true)}>{t('returnRound', round - 1)}</Btn>)}
        </div>
      )}
    </>
  );
}
