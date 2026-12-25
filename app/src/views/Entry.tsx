import { boardNumber } from '../lib/seats';
import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react';
import { call, invoke, points, shownResult, type ByeType, type GameResult, type Tournament } from '../lib/api';
import { changed, jump, listed, pastCase, nextMissing, readKey, SPECIAL, tally } from '../lib/entry';
import { entryOf } from '../lib/byes';
import { preference, type Key, type Translate } from '../lib/i18n';
import { actionOf, chordOf, digitOf, keyOf, loadBindings, type Action } from '../lib/shortcuts';
import { Ask, Translated, type Asked } from '../components/Ask';
import { Btn } from '../components/ui';
import { UndoList } from './UndoList';
import { beep } from '../lib/beep';
import { BYE_KEYS, BYE_ORDER, keyHint, opening, resultsOf, ROW, UNRATED, type Again, type Find, type Model, type Write } from './entryModel';
import { EntryGames } from './EntryGames';
import { EntryHeader, EntryJump } from './EntryTop';
import { PhoneQueue } from './PhoneQueue';

type Props = {
  t: Translate; index: number; tournament: Tournament; start?: { round: number; missing: boolean; board?: number };
  onData: (all: Tournament[]) => void; onClose: (next?: 'standings' | 'pair') => void;
  /** Pairs with this window left open; `blocked` while something is asked over it. */
  onPair: () => void; blocked: boolean;
};

export function Entry({ t, index, tournament, start, onData, onClose, onPair, blocked }: Props) {
  const [model, setModel] = useState<Model>(() => {
    const round = start?.round ?? tournament.rounds.length - 1;
    const missing = start?.missing ?? false;
    return { round, missing, pending: {}, focus: start?.board ?? opening(tournament, round, missing, {}) };
  });
  const [ask, setAsk] = useState<{ round: number; run: () => void } | null>(null);
  const [failed, setFailed] = useState('');
  const [find, setFind] = useState<Find | null>(null);
  const [menu, setMenu] = useState(-1);
  const [listing, setListing] = useState(false);
  /** Set to the number of rounds while the one after them is looked at. */
  const [beyondAt, setBeyondAt] = useState(-1);
  const beyond = beyondAt === tournament.rounds.length;
  /** The player whose line under the games has the keys. */
  const [byeAt, setByeAt] = useState<number | null>(null);
  const [byeAsk, setByeAsk] = useState<Asked | null>(null);
  /** Key 8 was pressed: the next 1, 2 or 3 picks one of the special results. */
  const [special, setSpecial] = useState(false);
  const [jumps] = useState(() => preference('jumpToMissing') === '1');
  const [confirms] = useState(() => preference('confirmOverwrite') === '1');
  /** A game already entered, waiting for the same key a second time. */
  const [again, setAgain] = useState<Again | null>(null);
  const [bindings] = useState(loadBindings);
  const [undone, setUndone] = useState<(Write & { was: GameResult | null }) | null>(null);
  const [scroll, setScroll] = useState({ top: 0, height: 600 });
  /** The blind check against the score sheets: what is entered stays hidden. */
  const [checking, setChecking] = useState(false);
  const [clash, setClash] = useState<{ board: number; value: GameResult } | null>(null);
  /** Checks made here and not yet read back, by "round:board". */
  const [marks, setMarks] = useState<Record<string, boolean>>({});
  const confirmed = useRef(new Set<number>());
  const queue = useRef(Promise.resolve());
  const refresh = useRef(0);
  const latest = useRef(tournament);
  const scroller = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLSpanElement>(null);
  const window_ = useRef<HTMLDivElement>(null);
  // Keys, and an input method, leave whatever they were in: underneath, or a closed box.
  const finding = !!find;
  useEffect(() => { if (!finding) window_.current?.focus(); }, [finding]);

  // Undo elsewhere can take rounds away.
  const round = Math.min(model.round, tournament.rounds.length - 1);
  const current = tournament.rounds[round];
  const results = current ? resultsOf(tournament, round, model.pending) : [];
  const rows = listed(results, model.missing, model.focus);
  const { entered, adjourned, total, complete } = tally(results);
  const last = round === tournament.rounds.length - 1;
  const names = tournament.players.map((p) => p.name);
  const name = (n: number) => names[n - 1];
  const before = (n: number) => points((tournament.roundPoints[n - 1] ?? []).slice(0, round).reduce((sum, p) => sum + p, 0));
  const shown = (result: GameResult | null) => (result ? shownResult(result, t('adjournedMark')) : '');


  // The keys as they are bound now, under the table.
  const [hinted] = useState(() => preference('keyHint') !== '0');
  const hint = hinted && keyHint(t, bindings, shown);
  const verifiedOf = (i: number): boolean | undefined => marks[`${round}:${i}`] ?? current?.boards[i]?.verified;
  // A game still being played has no result to check.
  const toCheck = results.map((r, i) => (r && r !== 'adjourned' ? i : -1)).filter((i) => i >= 0);
  const canCheck = results.length > 0 && results.every(Boolean) && toCheck.length > 0;
  const matched = toCheck.filter((i) => verifiedOf(i) === true).length;
  const held = toCheck.filter((i) => verifiedOf(i) === false).length;
  const unratedOf = (result: GameResult) => UNRATED.has(result) || (!tournament.rateSpecial && SPECIAL.includes(result));

  useEffect(() => { if (!current) onClose(); }, [current, onClose]);

  const fetchAll = async (command = 'list') => {
    const all = await call(command);
    latest.current = all[index];
    onData(all);
    setMarks((m) => Object.fromEntries(Object.entries(m).filter(([key, value]) => {
      const [r, board] = key.split(':').map(Number);
      return all[index]?.rounds[r]?.boards[board] && all[index].rounds[r].boards[board].verified !== value;
    })));
    // What the file now says need not be remembered here.
    setModel((m) => ({
      ...m,
      pending: Object.fromEntries(Object.entries(m.pending).filter(([key, value]) => {
        const [r, board] = key.split(':').map(Number);
        return all[index]?.rounds[r]?.boards[board] && all[index].rounds[r].boards[board].result !== value;
      })),
    }));
    return all;
  };
  /** After everything written so far; a failure shows in the banner. */
  const then = (run: () => Promise<unknown>) => {
    queue.current = queue.current.then(run).then(() => {}, (reason) => setFailed(String(reason)));
    return queue.current;
  };
  // Writes go one after another, so that the last key pressed is what stays.
  // The tables are worked out once the typing pauses.
  const write = ({ round, board, value }: Write) => {
    setModel((m) => ({ ...m, pending: { ...m.pending, [`${round}:${board}`]: value } }));
    clearTimeout(refresh.current);
    void then(async () => {
      await invoke('record_result', { index, round, board, result: value });
      setFailed('');
      clearTimeout(refresh.current);
      refresh.current = window.setTimeout(() => void then(fetchAll), 300);
    });
  };
  /** After one change more, the tables are worked out again. */
  const refreshSoon = () => {
    clearTimeout(refresh.current);
    refresh.current = window.setTimeout(() => void then(fetchAll), 300);
  };
  const mark = (board: number, ok: boolean) => {
    setMarks((m) => ({ ...m, [`${round}:${board}`]: ok }));
    clearTimeout(refresh.current);
    void then(async () => {
      await invoke('verify_result', { index, round, board, matched: ok });
      refreshSoon();
    });
  };
  const nextRow = (board: number) => setModel((m) => ({ ...m, focus: rows[rows.indexOf(board) + 1] ?? board }));
  /** A result typed from the score sheet, against the one already entered. */
  const check = (board: number, value: GameResult) => {
    if (!toCheck.includes(board)) return;
    if (results[board] !== value) { beep(); setClash({ board, value }); return; }
    mark(board, true);
    nextRow(board);
  };
  /** The sheet is right: one change, and so one step back. */
  const correct = (board: number, value: GameResult) => {
    const apply = () => {
      clearTimeout(refresh.current);
      void then(async () => {
        // What was typed is read back first, or it would go on hiding the new result.
        await fetchAll();
        await invoke('correct_result', { index, round, board, result: value });
        await fetchAll();
      });
      nextRow(board);
    };
    if (!last && !confirmed.current.has(round)) {
      setAsk({ round, run: () => { confirmed.current.add(round); apply(); } });
    } else apply();
  };
  const toggleCheck = () => {
    if (checking) { setChecking(false); return; }
    if (!canCheck) return;
    setChecking(true);
    setMenu(-1);
    setSpecial(false);
    setModel((m) => ({ ...m, missing: false, focus: 0 }));
  };

  /** Closes once the tables are up to date; `next` is what to do afterwards. */
  const leave = (next?: 'standings' | 'pair') => {
    // A result that is not on disk would be lost with the window.
    if (failed) return;
    clearTimeout(refresh.current);
    void then(async () => { await fetchAll(); onClose(next); });
  };

  /** Writes a result and moves on; asks first about a round already left behind. */
  const enter = (board: number, value: GameResult | null, move: boolean) => {
    if (checking) { if (value) check(board, value); return; }
    const apply = () => {
      const after = results.slice();
      after[board] = value;
      if (results[board] !== value) write({ round, board, value });
      // The next row, as in Swiss-Manager; or, by choice, the next game still to enter.
      const next = !move ? board : jumps ? nextMissing(after, board) : rows[rows.indexOf(board) + 1];
      setModel((m) => ({ ...m, focus: next === undefined || next < 0 ? board : next }));
      setUndone(null);
    };
    if (!last && results[board] !== value && !confirmed.current.has(round)) {
      setAsk({ round, run: () => { confirmed.current.add(round); apply(); } });
    } else apply();
  };

  const focusRow = (focus: number) => { setModel((m) => ({ ...m, focus })); setByeAt(null); setMenu(-1); setSpecial(false); setAgain(null); };
  /** A key typed over another result, when asked to be sure of that. */
  const typed = (value: GameResult, chord: string | null, label: string) => {
    const was = results[model.focus];
    if (confirms && !checking && was && was !== value) setAgain({ round, board: model.focus, value, chord, label });
    else enter(model.focus, value, true);
  };

  const byes = current ? [...current.byes].sort((a, b) => BYE_ORDER.indexOf(a.kind) - BYE_ORDER.indexOf(b.kind) || a.player - b.player) : [];
  const changeable = byes.filter((b) => b.kind !== 'pairing').map((b) => b.player);
  const worth = (kind: ByeType) => {
    const score = kind === 'pairing' ? tournament.byeRules.pabPoints : kind === 'full' ? 'win' : kind === 'half' ? 'draw' : 'loss';
    return score === 'win' ? 1 : score === 'draw' ? 0.5 : 0;
  };
  /** The same checks as the absences window; a rule overruled is asked about. */
  const changeBye = (number: number, kind: ByeType, overrule = false, sure = false) => {
    if (byes.find((b) => b.player === number)?.kind === kind) return;
    if (!last && !confirmed.current.has(round)) {
      setAsk({ round, run: () => { confirmed.current.add(round); changeBye(number, kind, overrule, sure); } });
      return;
    }
    const back = { label: 'back' as const, run: () => setByeAsk(null) };
    const rules = tournament.byeRules;
    if (kind === 'full' && rules.fullAllowed && !sure) {
      setByeAsk({ title: ['fullConfirm'], choices: [{ label: 'ok', run: () => { setByeAsk(null); changeBye(number, kind, overrule, true); } }, back] });
      return;
    }
    clearTimeout(refresh.current);
    void then(async () => {
      try {
        await call('set_absences', { index, number, changes: [[round + 1, kind]], note: '', overrule });
      } catch (reason) {
        const code = String(reason);
        if (code !== 'halfLimit' && code !== 'halfClosed') { setByeAsk({ title: [code as Key], choices: [back] }); return; }
        const halves = Array.from({ length: tournament.roundsPlanned }, (_, i) => i + 1)
          .filter((r) => r === round + 1 || entryOf(tournament, number, r) === 'half').length;
        setByeAsk({
          title: code === 'halfLimit' ? ['halfLimit', halves, name(number), rules.halfMax] : ['halfClosed', round + 1, rules.halfClosed],
          choices: [{ label: 'saveAnyway', run: () => { setByeAsk(null); changeBye(number, kind, true, sure); } }, back],
        });
        return;
      }
      await fetchAll();
    });
  };

  const move = (step: number) => {
    if (byeAt !== null) {
      const to = changeable[changeable.indexOf(byeAt) + step];
      if (to !== undefined) setByeAt(to);
      else if (step < 0 && rows.length) focusRow(rows[rows.length - 1]);
      return;
    }
    const at = rows.indexOf(model.focus);
    if (at < 0) { if (rows.length) focusRow(rows[step > 0 ? 0 : rows.length - 1]); else if (step > 0) setByeAt(changeable[0] ?? null); return; }
    const to = rows[at + step];
    if (to === undefined && step > 0 && changeable.length) { setByeAt(changeable[0]); return; }
    // Leaving the only entered game in the missing view lets it go.
    if (to !== undefined) focusRow(to);
    else if (model.missing && results[model.focus] && rows.length === 1) focusRow(-1);
  };

  const showRound = (to: number) => {
    // One past the last round says that it has not been paired.
    const more = tournament.rounds.length < tournament.roundsPlanned;
    const past = more && to >= tournament.rounds.length;
    setBeyondAt(past ? tournament.rounds.length : -1);
    const next = Math.max(0, Math.min(tournament.rounds.length - 1, to));
    if (past || next === round) return;
    setChecking(false);
    setModel((m) => ({ ...m, round: next, focus: opening(tournament, next, m.missing, m.pending) }));
    setMenu(-1);
    setSpecial(false);
    setAgain(null);
  };

  // The round looked at before it was paired is shown once it is.
  const arrive = useEffectEvent((paired: number) => showRound(paired));
  useEffect(() => { if (beyondAt >= 0 && tournament.rounds.length > beyondAt) arrive(beyondAt); }, [beyondAt, tournament.rounds.length]);

  const flip = () => {
    setSpecial(false);
    setAgain(null);
    setChecking(false);
    const missing = !model.missing;
    const keep = model.focus >= 0 && (!missing || !results[model.focus]);
    const focus = keep ? model.focus : missing ? nextMissing(results, model.focus) : opening(tournament, round, false, model.pending);
    setModel((m) => ({ ...m, missing, focus }));
    if (missing && focus < 0) toggle.current?.querySelector('button')?.focus();
  };

  const jumpTo = (board: number) => {
    setSpecial(false);
    setAgain(null);
    setModel((m) => ({ ...m, focus: board, missing: m.missing && !results[board] }));
    setFind(null);
  };
  const search = () => {
    if (!find) return;
    if (find.matches.length) { jumpTo(find.matches[find.at]); return; }
    const found = jump(find.text, current, names);
    if (!found) return;
    if ('board' in found) jumpTo(found.board);
    else if ('matches' in found) setFind({ ...find, matches: found.matches, at: 0, problem: '' });
    else {
      const problem = found.error === 'noSuchBoard' ? t('noSuchBoard', round + 1, found.value) : t(found.error, found.value);
      setFind({ ...find, problem });
    }
  };

  /** The players sat the other way round: their sides trade, with the result. */
  const flipColors = (board: number) => {
    clearTimeout(refresh.current);
    void then(async () => {
      // What was typed is read back first, or it would go on hiding the new result.
      await fetchAll();
      await invoke('flip_colors', { index, round, board });
      await fetchAll();
    });
  };

  const pickSpecial = (value: GameResult) => { setSpecial(false); enter(model.focus, value, true); };

  const step = (redo: boolean) => {
    clearTimeout(refresh.current);
    void then(async () => {
      await fetchAll();
      const rounds = latest.current.rounds;
      const all = await fetchAll(redo ? 'redo' : 'undo');
      const at = all[index] && changed(rounds, all[index].rounds);
      if (!at) return;
      setModel((m) => ({ ...m, round: at.round, focus: at.board, missing: m.missing && !all[index].rounds[at.round].boards[at.board].result }));
      const was = rounds[at.round].boards[at.board].result;
      setUndone({ ...at, was, value: all[index].rounds[at.round].boards[at.board].result });
    });
  };

  const open = () => setFind({ text: '', matches: [], at: 0, problem: '' });
  /** What the bound keys do besides entering a result. */
  const commands: Partial<Record<Action, () => void>> = {
    find: open,
    missing: flip,
    showAll: () => { if (model.missing) flip(); },
    showMissing: () => { if (!model.missing) flip(); },
    prevRound: () => showRound(round - 1),
    nextRound: () => showRound(round + 1),
    standings: () => leave('standings'),
    pair: () => leave('pair'),
    results: () => {},
    settings: () => {},
    undo: () => step(false),
    redo: () => step(true),
    swapColors: () => { if (model.focus >= 0 && !checking) flipColors(model.focus); },
    verify: toggleCheck,
  };
  const retry = () => {
    for (const [key, value] of Object.entries(model.pending)) {
      const [r, board] = key.split(':').map(Number);
      write({ round: r, board, value });
    }
  };

  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (ask || clash || byeAsk || listing || blocked || !current) return;
    const chord = chordOf(event);
    if (beyond) {
      const action = actionOf(bindings, chord);
      if (action === 'prevRound') setBeyondAt(-1);
      else if (action === 'pair') onPair();
      else if (event.key === 'Escape') leave();
      else return;
      event.preventDefault();
      return;
    }
    // Only the same key writes; any other one, Escape too, leaves the game as it was.
    if (again && again.round === round && again.board === model.focus) {
      // Shift, Ctrl and the like on their own are not a choice.
      if (chord === null && event.key !== 'Escape') return;
      event.preventDefault();
      if (event.repeat) return;
      setAgain(null);
      if (chord === again.chord) enter(again.board, again.value, true);
      return;
    }
    const action = actionOf(bindings, chord);
    if (special) {
      const n = digitOf(event);
      if (event.key === 'Escape') setSpecial(false);
      else if (n && SPECIAL[n - 1]) { setSpecial(false); typed(SPECIAL[n - 1], chord, String(n)); }
    } else if (action === 'retry') retry();
    else if (find) {
      if (event.isComposing) return;
      if (event.key === 'Escape') setFind(null);
      else if (event.key === 'Enter') search();
      else if (event.key === 'ArrowDown') setFind({ ...find, at: Math.min(find.matches.length - 1, find.at + 1) });
      else if (event.key === 'ArrowUp') setFind({ ...find, at: Math.max(0, find.at - 1) });
      else return;
    } else if (byeAt !== null && changeable.includes(byeAt) && event.code in BYE_KEYS && !event.ctrlKey && !event.metaKey && !event.altKey) {
      changeBye(byeAt, BYE_KEYS[event.code]);
    } else if (action && commands[action]) commands[action]();
    else if (event.key === 'Escape') {
      if (menu >= 0) setMenu(-1);
      else leave();
    } else if (event.key === 'ArrowUp') move(-1);
    else if (event.key === 'ArrowDown') move(1);
    else if (event.key === 'Home') { if (rows.length) focusRow(rows[0]); }
    else if (event.key === 'End') { if (rows.length) focusRow(rows[rows.length - 1]); }
    else {
      const press = readKey(event, bindings);
      // Unbound, Enter and Space do nothing in the table, and neither may reach a button.
      if (!press) {
        if (event.key !== 'Enter' && event.key !== ' ') return;
      } else if (model.focus >= 0 && byeAt === null) {
        setMenu(-1);
        if (press === 'skip') move(1);
        else if (press === 'special') setSpecial(true);
        // 0 as the habit that clears goes on to the next game, as 0 otherwise does.
        else if (press.result === null) enter(model.focus, null, chord === '0');
        else {
          const shifted = chord?.startsWith('Shift+') && !action;
          const bound = actionOf(bindings, shifted ? chord!.slice('Shift+'.length) : chord);
          typed(press.result, chord, `${shifted ? 'Shift+' : ''}${bound ? keyOf(bindings, bound) : ''}`);
        }
      }
    }
    event.preventDefault();
  });

  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);

  // The focused game stays in sight; one that was far away lands third.
  const at = rows.indexOf(model.focus);
  useLayoutEffect(() => {
    const box = scroller.current;
    if (!box) return;
    const head = ROW;
    const top = at * ROW;
    if (at >= 0 && (top < box.scrollTop || top + ROW > box.scrollTop + box.clientHeight - head)) {
      box.scrollTop = Math.max(0, (at - 2) * ROW);
    }
    setScroll((s) => (s.top === box.scrollTop && s.height === box.clientHeight ? s : { top: box.scrollTop, height: box.clientHeight }));
  }, [at, round, model.missing]);

  if (!current) return null;
  const shownRound = beyond ? tournament.rounds.length : round;
  // Only the rows in view are drawn: a round can have thousands.
  const first = Math.max(0, Math.floor(scroll.top / ROW) - 10);
  const end = Math.min(rows.length, Math.ceil((scroll.top + scroll.height) / ROW) + 10);
  return (
    <div className="entry" data-help="results" ref={window_} tabIndex={-1} role="dialog" aria-modal="true" aria-label={t('enterResults')}>
      <EntryHeader {...{ t, tournament, round, shownRound, model, bindings, beyond, last, checking, canCheck, complete, failed,
        entered, adjourned, total, toCheck, matched, held, toggle, showRound, flip, toggleCheck, open, setListing, leave, onPair }} />
      {find && <EntryJump {...{ t, find, current, name, setFind, jumpTo }} />}
      <EntryGames {...{ t, current, round, model, beyond, checking, rows, first, end, results, byes, again, menu, byeAt, scroller, setScroll,
        verifiedOf, unratedOf, name, before, shown, worth, focusRow, enter, flipColors, setFind, setMenu, setByeAt, setSpecial }} />
      {beyond && (
        <div className="not-paired">
          <p>{t('notYetPaired', shownRound + 1)}</p>
          <Btn variant="primary" onClick={onPair}>{t('withKey', t('nextPairing', shownRound + 1), keyOf(bindings, 'pair'))}</Btn>
        </div>
      )}
      <PhoneQueue {...{ t, index, tournament, onData }} />
      {listing && <UndoList {...{ t, index, tournament }} onClose={() => setListing(false)} />}
      {special && (
        <div className="banner special" role="menu" aria-label={t('result')}>
          <b>{t('board')} {boardNumber(current, model.focus)}</b>
          {SPECIAL.map((value, i) => <Btn key={value} onClick={() => pickSpecial(value)}>{i + 1} = {shown(value)}</Btn>)}
          <span className="spacer" />
          <Btn variant="ghost" onClick={() => setSpecial(false)}>Esc {t('cancel')}</Btn>
        </div>
      )}
      <footer className="hint">{undone && <b>↶ {t('round', undone.round + 1)} · {t('board')} {boardNumber(tournament.rounds[undone.round], undone.board)}: {shown(undone.was) || '–'} → {shown(undone.value) || '–'} </b>}{hint}</footer>
      {clash && (
        <Ask title={t('verifyTitle')} body={t('verifyClash', boardNumber(current, clash.board), shown(results[clash.board]), shown(clash.value))}
          choices={[
            { label: t('keepOriginal'), run: () => { setClash(null); mark(clash.board, true); nextRow(clash.board); } },
            { label: t('takeChecked'), run: () => { setClash(null); correct(clash.board, clash.value); } },
            { label: t('decideLater'), run: () => { setClash(null); mark(clash.board, false); nextRow(clash.board); } },
          ]} />
      )}
      {byeAsk && <Translated t={t} asked={byeAsk} />}
      {ask && (
        <Ask title={t('changePast', ask.round + 1)} body={(() => {
          const which = pastCase(tournament.rounds, ask.round);
          const latest = tournament.rounds.length;
          return t(`changePast${which}`, ask.round + 1, which === 2 ? latest + 1 : latest);
        })()}
          choices={[{ label: t('change'), run: () => { setAsk(null); ask.run(); } }, { label: t('cancel'), run: () => setAsk(null) }]} />
      )}
    </div>
  );
}
