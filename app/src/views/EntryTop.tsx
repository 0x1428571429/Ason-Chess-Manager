// Above the games: the buttons, what the round has come to, and the box that
// finds a game.
import type { Dispatch, RefObject, SetStateAction } from 'react';
import type { Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { boardNumber } from '../lib/seats';
import { keyOf } from '../lib/shortcuts';
import { Btn } from '../components/ui';
import type { Bindings, Find, Model } from './entryModel';

type HeaderProps = {
  t: Translate; tournament: Tournament; round: number; shownRound: number; model: Model; bindings: Bindings;
  beyond: boolean; last: boolean; checking: boolean; canCheck: boolean; complete: boolean; failed: string;
  entered: number; adjourned: number; total: number; toCheck: number[]; matched: number; held: number;
  toggle: RefObject<HTMLSpanElement | null>;
  showRound: (to: number) => void; flip: () => void; toggleCheck: () => void; open: () => void;
  setListing: (listing: boolean) => void; leave: (next?: 'standings' | 'pair') => void; onPair: () => void;
};

export function EntryHeader({
  t, tournament, round, shownRound, model, bindings, beyond, last, checking, canCheck, complete, failed,
  entered, adjourned, total, toCheck, matched, held, toggle, showRound, flip, toggleCheck, open, setListing, leave, onPair,
}: HeaderProps) {
  return (
    <>
      <header data-help-row>
        <Btn variant="ghost" label={t('round', Math.max(1, round))} disabled={round === 0 && !beyond} onClick={() => showRound(beyond ? round : round - 1)}>‹</Btn>
        <h2>{t('round', shownRound + 1)}</h2>
        <Btn variant="ghost" label={t('round', shownRound + 2)} disabled={beyond || (last && tournament.rounds.length >= tournament.roundsPlanned)} onClick={() => showRound(round + 1)}>›</Btn>
        {!beyond && (
          <output>
            {t('progress', entered, total)}
            {adjourned > 0 && ` · ${t('adjournedPending', adjourned)}`}
          </output>
        )}
        <span className="spacer" />
        <Btn selected={!model.missing} onClick={() => model.missing && flip()}>{t('viewAll')}</Btn>
        <span ref={toggle}><Btn selected={model.missing} onClick={() => !model.missing && flip()}>{t('viewMissing')}{keyOf(bindings, 'missing') && ` (${keyOf(bindings, 'missing')})`}</Btn></span>
        <Btn selected={checking} disabled={!checking && !canCheck} onClick={toggleCheck}>{t('verifyButton')}</Btn>
        <Btn onClick={open}>{t('jumpButton')}{keyOf(bindings, 'find') && ` (${keyOf(bindings, 'find')})`}</Btn>
        <span title={t('publishLater')}><Btn disabled>{t('publishRound')}</Btn></span>
        <Btn onClick={() => setListing(true)}>{t('undoList')}</Btn>
        <Btn onClick={() => leave()}>{t('close')}</Btn>
      </header>
      {failed && <p className="banner error" role="alert">{t('notSaved', failed)}</p>}
      {complete && !beyond && (
        <div className="banner" role="status">
          <b>{t('roundDone', round + 1)}</b>
          <span className="spacer" />
          <Btn variant="primary" onClick={() => leave('standings')}>{t('withKey', t('seeStandings'), keyOf(bindings, 'standings'))}</Btn>
          {last && tournament.rounds.length < tournament.roundsPlanned && (
            <Btn onClick={onPair}>{t('withKey', t('nextPairing', round + 2), keyOf(bindings, 'pair'))}</Btn>
          )}
        </div>
      )}
      {checking && toCheck.length > 0 && matched + held === toCheck.length && (
        <p className="banner" role="status"><b>{t('verifyDone', matched, held)}</b></p>
      )}
    </>
  );
}

type JumpProps = {
  t: Translate; find: Find; current: Tournament['rounds'][number]; name: (n: number) => string;
  setFind: Dispatch<SetStateAction<Find | null>>; jumpTo: (board: number) => void;
};

export function EntryJump({ t, find, current, name, setFind, jumpTo }: JumpProps) {
  return (
    <div className="jump">
      <input type="text" autoFocus aria-label={t('jumpButton')} placeholder={t('jumpHint')} value={find.text}
        onChange={(e) => setFind({ text: e.target.value, matches: [], at: 0, problem: '' })} />
      {find.problem && <p className="error">{find.problem}</p>}
      {find.matches.length > 0 && (
        <ul>
          {find.matches.map((board, i) => (
            <li key={board}>
              <Btn variant="ghost" className={i === find.at ? 'row current' : 'row'} onClick={() => jumpTo(board)}>
                {boardNumber(current, board)} · {name(current.boards[board].white)} · {name(current.boards[board].black)}
              </Btn>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
