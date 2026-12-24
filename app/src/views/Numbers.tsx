import { useEffect, useRef, useState, type ReactNode } from 'react';
import { invoke, NUMBERING, type NumberKey, type Numbering, type RatingSource, type Tournament } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from '../components/ui';
import type { ViewProps } from './Players';

const SOURCES: Record<RatingSource, Key> = { fideThenNational: 'sourceFideFirst', nationalThenFide: 'sourceNationalFirst', fide: 'sourceFide', national: 'sourceNational' };
const KEYS: Record<NumberKey, Key> = { rating: 'keyRating', title: 'title', name: 'keyName', national: 'nationalRating', fide: 'keyFide', birth: 'keyBirth', random: 'keyRandom' };

export const numbering = (tournament: Tournament) => tournament.numbering ?? NUMBERING;
export const numbersLocked = (tournament: Tournament) => tournament.rounds.length >= numbering(tournament).lockedAfter;
/** The numbers of a round robin are its timetable once it has begun. */
export const canNumber = (tournament: Tournament) => tournament.system === 'swiss' || !tournament.rounds.length;
export const orderText = (t: Translate, { source, keys }: Numbering) => [t(SOURCES[source]), ...keys.map((key) => t(KEYS[key]))].join(' · ');

/** What holds for the numbers at this point of the event (C.04.2, article 2). */
export function numbersNote(t: Translate, tournament: Tournament): string {
  if (numbersLocked(tournament)) return t('numbersLockedAfter', numbering(tournament).lockedAfter);
  return tournament.rounds.length ? t('numbersLater', tournament.rounds.length + 1) : t('numbersFree');
}

function preview(t: Translate, tournament: Tournament, changes: [number, number][]): string {
  if (!changes.length) return t('numbersSame');
  const comma = document.documentElement.lang.startsWith('zh') ? '，' : ', ';
  const some = changes.slice(0, 5).map(([from, to]) => `${tournament.players[from - 1]?.name} ${from}→${to}`).join(comma);
  return t('numberPreview', changes.length > 5 ? `${some} …` : some, changes.length);
}

function Dialog({ title, onClose, onSubmit, children }: { title: string; onClose: () => void; onSubmit: () => void; children: ReactNode }) {
  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={title} onKeyDown={(e) => {
        // The window behind has keys of its own.
        e.stopPropagation();
        if (e.key === 'Escape') onClose();
      }}>
        <h2>{title}</h2>
        <form className="settings" onSubmit={(e) => { e.preventDefault(); onSubmit(); }}>{children}</form>
      </div>
    </div>
  );
}

type Common = Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'> & { onClose: () => void };

/** The rules the starting numbers follow, and whom they would move. */
export function SortNumbers({ t, index, tournament, run, onClose }: Common) {
  const [rules, setRules] = useState(numbering(tournament));
  const [keep, setKeep] = useState(true);
  const [reason, setReason] = useState('');
  const [at, setAt] = useState(0);
  const [dragged, setDragged] = useState<number | null>(null);
  const [changes, setChanges] = useState<[number, number][] | null>(null);
  const started = tournament.rounds.length > 0;
  const { keys } = rules;
  const byHand = tournament.players.filter((p) => p.manualOrder).length;
  useEffect(() => {
    let current = true;
    void invoke<[number, number][]>('number_changes', { index, rules, keep }).then((made) => { if (current) setChanges(made); }, () => {});
    return () => { current = false; };
  }, [index, rules, keep]);
  const change = (next: NumberKey[], marked: number) => { setRules({ ...rules, keys: next }); setAt(Math.max(0, Math.min(marked, next.length - 1))); };
  const moveTo = (from: number, to: number) => {
    if (to < 0 || to >= keys.length || from === to) return;
    const next = keys.filter((_, i) => i !== from);
    next.splice(to, 0, keys[from]);
    change(next, to);
  };
  const drop = (i: number) => { if (keys.length > 1) change(keys.filter((_, k) => k !== i), i); };
  const left = (Object.keys(KEYS) as NumberKey[]).filter((key) => !keys.includes(key));
  const sort = () => void run('sort_numbers', { index, rules, keep, reason, at: new Date().toISOString() }).then((ok) => { if (ok) onClose(); });
  return (
    <Dialog title={t('sortNumbers')} onClose={onClose} onSubmit={sort}>
      <label>{t('ratingSource')}
        <select autoFocus value={rules.source} onChange={(e) => setRules({ ...rules, source: e.target.value as RatingSource })}>
          {(Object.keys(SOURCES) as RatingSource[]).map((source) => <option key={source} value={source}>{t(SOURCES[source])}</option>)}
        </select>
      </label>
      <strong>{t('sortKeys')}</strong>
      <ol className="sort-keys" role="listbox" tabIndex={0} aria-label={t('sortKeys')} aria-activedescendant={`sort-key-${at}`} onKeyDown={(e) => {
        const step = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
        if (step && e.altKey) moveTo(at, at + step);
        else if (step) setAt(Math.max(0, Math.min(at + step, keys.length - 1)));
        else if (e.key === 'Delete' || e.key === 'Backspace') drop(at);
        else return;
        e.preventDefault();
      }}>
        {keys.map((key, i) => (
          <li key={key} id={`sort-key-${i}`} role="option" aria-selected={i === at} draggable onClick={() => setAt(i)}
            onDragStart={() => setDragged(i)} onDragOver={(e) => e.preventDefault()}
            onDrop={(e) => { e.preventDefault(); if (dragged !== null) moveTo(dragged, i); setDragged(null); }}>
            <span aria-hidden="true">≡</span> {i + 1}. {t(KEYS[key])}
            <span className="spacer" />
            <button type="button" tabIndex={-1} aria-label={`${t('remove')} ${t(KEYS[key])}`} disabled={keys.length === 1} onClick={(e) => { e.stopPropagation(); drop(i); }}>✕</button>
          </li>
        ))}
      </ol>
      {left.length > 0 && (
        <select aria-label={t('addKey')} value="" onChange={(e) => change([...keys, e.target.value as NumberKey], keys.length)}>
          <option value="" disabled>{t('addKey')}</option>
          {left.map((key) => <option key={key} value={key}>{t(KEYS[key])}</option>)}
        </select>
      )}
      {keys.includes('random') && (
        <label>{t('lotSeed')}<input type="number" min={0} max={4294967295} required value={rules.seed} onChange={(e) => setRules({ ...rules, seed: Number(e.target.value) })} /></label>
      )}
      <label className="check"><input type="checkbox" checked={keep} disabled={!byHand} onChange={(e) => setKeep(e.target.checked)} />{t('keepManual', byHand)}</label>
      {started && <p className="note">{numbersNote(t, tournament)}</p>}
      {started && <label>{t('changeReason')}<input required value={reason} onChange={(e) => setReason(e.target.value)} /></label>}
      <p role="status">{changes && preview(t, tournament, changes)}</p>
      <div className="toolbar">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn type="submit" variant="primary" disabled={started && !reason.trim()}>{t('sortNow')}</Btn>
      </div>
    </Dialog>
  );
}

/** One player's number, typed in the list: who else moves is shown first. */
export function MoveNumber({ t, index, tournament, run, onClose, number, to }: Common & { number: number; to: number }) {
  const [target, setTarget] = useState(String(to));
  const [reason, setReason] = useState('');
  const started = tournament.rounds.length > 0;
  const last = tournament.players.length;
  const place = Number(target);
  const valid = Number.isInteger(place) && place >= 1 && place <= last;
  const shift = place > number ? -1 : 1;
  const changes = tournament.players.map((_, i): [number, number] => [i + 1, i + 1 === number ? place : i + 1 + shift])
    .filter(([from]) => from >= Math.min(number, place) && from <= Math.max(number, place));
  const save = () => void run('move_number', { index, number, to: place, reason, at: new Date().toISOString() }).then((ok) => { if (ok) onClose(); });
  return (
    <Dialog title={`${t('startingNumber')}: ${tournament.players[number - 1].name}`} onClose={onClose} onSubmit={save}>
      {started && <p className="note">{numbersNote(t, tournament)}</p>}
      <label>{t('newNumber')}<input type="number" min={1} max={last} required value={target} autoFocus={!started || to === number} onChange={(e) => setTarget(e.target.value)} /></label>
      {started && <label>{t('changeReason')}<input required autoFocus={to !== number} value={reason} onChange={(e) => setReason(e.target.value)} /></label>}
      <p role="status">{valid && preview(t, tournament, place === number ? [] : changes)}</p>
      <div className="toolbar">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn type="submit" variant="primary" disabled={!valid || place === number || (started && !reason.trim())}>{t('ok')}</Btn>
      </div>
    </Dialog>
  );
}

/** From which round someone who comes after the start plays. */
export function LateEntry({ t, tournament, names, onClose, onEnter }: Pick<Common, 't' | 'tournament' | 'onClose'> & { names: string[]; onEnter: (late: { from: number; half?: boolean }) => void }) {
  const next = tournament.rounds.length + 1;
  const end = Math.min(numbering(tournament).lastEntry || tournament.roundsPlanned, tournament.roundsPlanned);
  const [from, setFrom] = useState(next);
  const [half, setHalf] = useState(tournament.byeRules.lateHalf);
  const question = names.length === 1 ? t('lateQuestion', names[0]) : t('lateQuestionMany', names.length);
  // A second Enter must not enter the player twice.
  const sent = useRef(false);
  return (
    <Dialog title={question} onClose={onClose} onSubmit={() => { if (!sent.current) { sent.current = true; onEnter({ from, half: half === tournament.byeRules.lateHalf ? undefined : half }); } }}>
      <label>{t('fromRound')}
        <select autoFocus value={from} onChange={(e) => setFrom(Number(e.target.value))}>
          {Array.from({ length: end - next + 1 }, (_, i) => <option key={i} value={next + i}>{t('round', next + i)}</option>)}
        </select>
      </label>
      <fieldset>
        <legend>{t('missedScore')}</legend>
        {([[false, 'zeroPoints'], [true, 'halfEach']] as const).map(([value, label]) => (
          <label key={label} className="check"><input type="radio" name="missed" checked={half === value} onChange={() => setHalf(value)} />{t(label)}</label>
        ))}
      </fieldset>
      <div className="toolbar">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn type="submit" variant="primary">{t('add')}</Btn>
      </div>
    </Dialog>
  );
}
