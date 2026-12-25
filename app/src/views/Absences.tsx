import { boardNumber } from '../lib/seats';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { Translated, type Asked } from '../components/Ask';
import { Btn } from '../components/ui';
import { call, points, shownResult, type ByeType, type Tournament } from '../lib/api';
import { entryOf, findPlayers, gamesPlayed } from '../lib/byes';
import { cells } from '../lib/cells';
import { LANGUAGES, type Key, type Translate } from '../lib/i18n';

type Choose = ByeType | null;
const CHOICES: Choose[] = [null, 'half', 'zero', 'full'];
/** The letters of the TRF codes. */
const LETTERS: Record<string, Choose> = { KeyP: null, KeyH: 'half', KeyZ: 'zero', KeyF: 'full' };
const CELL_KEYS: Record<ByeType, Key> = { pairing: 'bye', full: 'bye', half: 'cellHalf', zero: 'cellZero' };

interface Props {
  t: Translate;
  index: number;
  tournament: Tournament;
  /** The starting number; without one the player is asked for first. */
  number?: number;
  onData: (all: Tournament[]) => void;
  onClose: () => void;
}

export function Absences(props: Props) {
  const [number, setNumber] = useState(props.number);
  return number === undefined
    ? <Pick {...props} onPick={setNumber} />
    : <Sheet {...props} number={number} />;
}

/** "Which player?": part of a name or the starting number, then Enter. */
function Pick({ t, tournament, onPick, onClose }: Props & { onPick: (number: number) => void }) {
  const [text, setText] = useState('');
  const [at, setAt] = useState(0);
  const found = findPlayers(tournament.players, text);
  const scores = new Map(tournament.standings.map((s) => [s.number, s.points]));
  return (
    <div className="ask">
      <div data-help="withdraw" role="dialog" aria-modal="true" aria-label={t('absences')}>
        <h2>{t('absences')}</h2>
        <input autoFocus aria-label={t('pickPlayer')} placeholder={t('pickPlayer')} value={text}
          onChange={(e) => { setText(e.target.value); setAt(0); }}
          onKeyDown={(e) => {
            if (e.key === 'Escape') onClose();
            else if (e.key === 'ArrowUp') setAt(Math.max(0, at - 1));
            else if (e.key === 'ArrowDown') setAt(Math.min(found.length - 1, at + 1));
            else if (e.key === 'Enter' && !e.nativeEvent.isComposing && found[at]) onPick(found[at]);
            else return;
            // Not on to the window that this key opens.
            e.stopPropagation();
            e.preventDefault();
          }} />
        {text.trim() && !found.length && <p className="hint">{t('noMatch', text.trim())}</p>}
        <ul className="pick" role="listbox">
          {found.map((n, i) => (
            <li key={n} role="option" aria-selected={i === at} onClick={() => onPick(n)}>
              {n} · {tournament.players[n - 1].name} · {tournament.players[n - 1].rating ?? '—'} · {points(scores.get(n) ?? 0)}
            </li>
          ))}
        </ul>
        <div className="row"><Btn onClick={onClose}>{t('cancel')}</Btn></div>
      </div>
    </div>
  );
}

function Sheet({ t, index, tournament, number, onData, onClose }: Props & { number: number }) {
  const player = tournament.players[number - 1];
  const paired = tournament.rounds.length;
  const rounds = Array.from({ length: Math.max(tournament.roundsPlanned, paired) }, (_, i) => i + 1);
  const first = paired < rounds.length ? paired + 1 : 0;
  const saved = (round: number): Choose => entryOf(tournament, number, round) ?? null;
  const [picked, setPicked] = useState<Record<number, Choose>>({});
  const [note, setNote] = useState('');
  const [at, setAt] = useState(first || 1);
  const [menu, setMenu] = useState(0);
  const [from, setFrom] = useState(first);
  // The suggestion for a round robin: count the games once half are played.
  const [counts, setCounts] = useState(() => { const games = gamesPlayed(tournament, number); return games.played * 2 >= games.scheduled; });
  const [question, setQuestion] = useState<Asked | null>(null);
  const [error, setError] = useState('');
  const row = useRef<HTMLDivElement>(null);
  useEffect(() => { row.current?.querySelector<HTMLElement>(`[data-round="${at}"]`)?.focus(); }, [at, question]);

  const history = cells(tournament)[number - 1];
  // A game just paired and not played: the player can still drop out of it.
  const seat = tournament.system === 'swiss' && paired
    ? tournament.rounds[paired - 1].boards.findIndex((b) => !b.result && (b.white === number || b.black === number)) : -1;
  const leaving = (round: number) => round === paired && seat >= 0;
  const value = (round: number) => (round in picked ? picked[round] : saved(round));
  /** Played and allocated rounds are history; a paired bye moves between the three. */
  const allowed = (round: number): Choose[] => {
    if (round > paired || leaving(round)) return CHOICES;
    const kind = saved(round);
    return kind === null || kind === 'pairing' ? [] : CHOICES.filter((c) => c !== null);
  };
  const set = (round: number, choice: Choose, byReason = false) => {
    if (byReason || allowed(round).includes(choice)) setPicked({ ...picked, [round]: choice });
    setMenu(0);
    setError('');
  };
  const worth = (kind: ByeType) => {
    const score = kind === 'pairing' ? tournament.byeRules.pabPoints : kind === 'full' ? 'win' : kind === 'half' ? 'draw' : 'loss';
    return score === 'win' ? '1' : score === 'draw' ? '½' : '0';
  };
  const label = (round: number) => {
    const kind = value(round);
    if (kind) return tournament.system === 'swiss' ? `${t(CELL_KEYS[kind])} ${worth(kind)}` : t(CELL_KEYS[kind]);
    const game = history[round - 1];
    if (round <= paired && game?.opponent) {
      const result = tournament.rounds[round - 1].boards.find((b) => b.white === number || b.black === number)?.result;
      return `${game.color.toUpperCase()} ${game.opponent} ${result ? shownResult(result, t('adjournedMark')) : ''}`;
    }
    return t('plays');
  };

  const done = (all: Tournament[]) => { onData(all); onClose(); };
  const changes = () => Object.entries(picked).map(([r, kind]) => [Number(r), kind] as const).filter(([r, kind]) => kind !== saved(r));
  /** Asks how the round is put right, then takes the player out of it. */
  const dropOut = (kind: ByeType, withdraw: boolean, rest: ReturnType<typeof changes>) => {
    const apply = async (repair: 'board' | 'lone' | 'round', overrule: boolean): Promise<void> => {
      setQuestion(null);
      try {
        let all = await call('leave_paired_round', { index, number, kind, withdraw, repair, overrule });
        if (rest.length) all = await call('set_absences', { index, number, changes: rest, note, overrule });
        done(all);
      } catch (reason) {
        const code = String(reason);
        if (code !== 'halfLimit' && code !== 'halfClosed') { setError(code); return; }
        const rules = tournament.byeRules;
        setQuestion({
          title: code === 'halfLimit'
            ? ['halfLimit', rounds.filter((r) => value(r) === 'half').length, player.name, rules.halfMax]
            : ['halfClosed', paired, rules.halfClosed],
          choices: [{ label: 'saveAnyway', run: () => void apply(repair, true) }, { label: 'backToChange', run: () => setQuestion(null) }],
        });
      }
    };
    const round = tournament.rounds[paired - 1];
    const untouched = round.boards.every((b) => !b.result);
    const other = round.boards[seat].white === number ? round.boards[seat].black : round.boards[seat].white;
    const met = (a: number) => tournament.rounds.some((r) => r.boards.some((g) => (g.white === a && g.black === other) || (g.white === other && g.black === a)));
    const lone = round.byes.find((b) => b.kind === 'pairing' && !met(b.player))?.player;
    setQuestion({
      title: ['lateChange', paired, boardNumber(round, seat)],
      choices: [
        { label: 'onlyBoard', run: () => void apply('board', false) },
        ...(lone ? [{ label: 'seatLone' as const, k: tournament.players[lone - 1].name, run: () => void apply('lone', false) }] : []),
        ...(untouched ? [{ label: 'repairRound' as const, run: () => void apply('round', false) }] : []),
        { label: 'back', run: () => setQuestion(null) },
      ],
    });
  };
  const save = async (overrule: boolean, confirmed = false): Promise<void> => {
    const list = changes();
    setQuestion(null);
    if (!list.length) { onClose(); return; }
    const full = tournament.byeRules.fullAllowed && list.some(([r, kind]) => kind === 'full' && saved(r) !== 'full');
    if (full && !confirmed) {
      setQuestion({ title: ['fullConfirm'], choices: [{ label: 'ok', run: () => void save(overrule, true) }, { label: 'back', run: () => setQuestion(null) }] });
      return;
    }
    const out = list.find(([r]) => leaving(r));
    if (out?.[1]) { dropOut(out[1], false, list.filter((c) => c !== out)); return; }
    try {
      done(await call('set_absences', { index, number, changes: list, note, overrule }));
    } catch (reason) {
      const code = String(reason);
      if (code !== 'halfLimit' && code !== 'halfClosed') { setError(code); return; }
      const rules = tournament.byeRules;
      const halves = rounds.filter((r) => value(r) === 'half').length;
      const closed = list.find(([r, kind]) => kind === 'half' && r + rules.halfClosed > tournament.roundsPlanned)?.[0] ?? 0;
      setQuestion({
        title: code === 'halfLimit' ? ['halfLimit', halves, player.name, rules.halfMax] : ['halfClosed', closed, rules.halfClosed],
        choices: [{ label: 'saveAnyway', run: () => void save(true, confirmed) }, { label: 'backToChange', run: () => setQuestion(null) }],
      });
    }
  };
  const ask = (title: Asked['title'], run: () => Promise<Tournament[]>) => setQuestion({
    title,
    choices: [{ label: 'ok', run: () => void run().then(done, (reason) => { setQuestion(null); setError(String(reason)); }) }, { label: 'back', run: () => setQuestion(null) }],
  });
  const gone = player.withdrawnFromRound !== undefined;
  /** Says which rounds stay missed, if any have gone by. */
  const reinstate = () => {
    const out = player.withdrawnFromRound!;
    const kept = out < first - 1 ? `${out}–${first - 1}` : String(out);
    ask(out < first ? ['reinstateKept', first, player.name, kept] : ['reinstateConfirm', first, player.name], () => call('reinstate', { index, number }));
  };
  const { played, scheduled } = gamesPlayed(tournament, number);

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (question) return;
    const inRow = row.current?.contains(event.target as Node);
    if (event.key === 'Escape') { if (menu) setMenu(0); else onClose(); }
    else if ((event.ctrlKey || event.metaKey) && event.code === 'KeyS') { event.preventDefault(); void save(false); }
    else if (event.key === 'Enter' && !(event.target instanceof HTMLButtonElement && !inRow) && !event.isComposing) void save(false);
    else if (!inRow) return;
    else if (event.key === 'ArrowLeft') setAt(Math.max(1, at - 1));
    else if (event.key === 'ArrowRight') setAt(Math.min(rounds.length, at + 1));
    else if (event.code === 'Space') {
      const list = allowed(at);
      if (list.length) set(at, list[(list.indexOf(value(at)) + 1) % list.length]);
    } else if (event.code in LETTERS) set(at, LETTERS[event.code]);
    else return;
    event.preventDefault();
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);

  return (
    <>
      <div className="ask">
        <div className="absences" data-help="withdraw" role="dialog" aria-modal="true" aria-label={t('absences')}>
          <h2>{player.rating ? t('absencesTitle', number, player.name, player.rating) : t('absencesTitleUnrated', number, player.name)}</h2>
          {!first && <p className="hint">{t('noOpenRound')}</p>}
          <div className="rounds" ref={row} role="group">
            {rounds.map((round) => (
              <div key={round} className="slot">
                <span className="hint">{t('round', round)}</span>
                <button type="button" data-round={round} tabIndex={round === at ? 0 : -1}
                  className={`${value(round) ?? (round <= paired ? 'played' : 'plays')}${error ? ' bad' : ''}`}
                  aria-disabled={!allowed(round).length} onFocus={() => setAt(round)}
                  onClick={(e) => { setAt(round); if (e.detail && allowed(round).length) setMenu(menu === round ? 0 : round); }}>
                  {label(round)}
                </button>
                {menu === round && (
                  <ul role="menu">
                    {allowed(round).map((choice) => (
                      <li key={String(choice)} role="menuitem" onClick={() => set(round, choice)}>{choice ? `${t(CELL_KEYS[choice])} ${worth(choice)}` : t('plays')}</li>
                    ))}
                    {leaving(round) && <li role="menuitem" onClick={() => { setMenu(0); dropOut('zero', true, []); }}>{t('leaveNow', round)}</li>}
                  </ul>
                )}
              </div>
            ))}
          </div>
          {tournament.byeRules.reasons.length > 0 && (
            <label>{t('absenceReason')}
              <select value={tournament.byeRules.reasons.some((r) => r.name === note) ? note : ''} disabled={!allowed(at).length}
                onChange={(e) => {
                  const reason = tournament.byeRules.reasons.find((r) => r.name === e.target.value);
                  setNote(reason?.name ?? '');
                  if (reason) set(at, reason.kind, true);
                }}>
                <option value="">–</option>
                {tournament.byeRules.reasons.map((r) => <option key={r.name} value={r.name}>{r.name} · {worth(r.kind)}</option>)}
              </select>
            </label>
          )}
          <label>{t('note')}<input maxLength={200} value={note} onChange={(e) => setNote(e.target.value)} /></label>
          {/* A refusal of the rules names a key; anything else is the file failing. */}
          {error && <p className="error" role="alert">{error in LANGUAGES.en.text ? t(error as Key) : t('notSaved', error)}</p>}
          {first > 0 && tournament.system === 'roundRobin' && !gone && (
            <fieldset className="counting">
              <legend>{t('countGames')}</legend>
              {([true, false] as const).map((value) => (
                <label key={String(value)} className="check">
                  <input type="radio" name="counts" checked={counts === value} onChange={() => setCounts(value)} />
                  {t(value ? 'countIn' : 'countOut')}
                </label>
              ))}
            </fieldset>
          )}
          {first > 0 && tournament.system === 'roundRobin' && !gone && (
            <p className="hint">{t(played * 2 < scheduled ? 'rrFewPlayed' : 'rrMostPlayed', played, scheduled)}</p>
          )}
          <div className="row">
            {gone
              ? first > 0 && <Btn onClick={reinstate}>{t('reinstate')}</Btn>
              : <>
                  <select aria-label={t('withdrawOut')} value={from} disabled={!first} onChange={(e) => setFrom(Number(e.target.value))}>
                    {rounds.filter((r) => r >= first).map((r) => <option key={r} value={r}>{t('round', r)}</option>)}
                  </select>
                  <Btn disabled={!first} onClick={() => ask(['withdrawConfirm', from, player.name, rounds.length], () => call('withdraw', { index, number, from, counts }))}>
                    {t('withdrawFromAsk', first ? from : rounds.length)}
                  </Btn>
                </>}
            <span className="spacer" />
            <Btn onClick={onClose}>{t('cancel')}</Btn>
            <Btn variant="primary" onClick={() => void save(false)}>{t('ok')}</Btn>
          </div>
        </div>
      </div>
      {question && <Translated t={t} asked={question} />}
    </>
  );
}
