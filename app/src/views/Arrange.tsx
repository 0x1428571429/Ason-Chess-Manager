import { errorText } from '../lib/i18n';
import { saveEngineInput } from '../lib/checker';
/** The pairing table and what an arbiter does to it by hand (S04). */
import { PublishButtons, RoundStateLabel } from './RoundStateLabel';
import { Candidates } from './Candidates';
import { ExplainWindow } from './ExplainWindow';
import { RelaxedNote } from './RelaxedNote';
import { type DragEvent, type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from 'react';
import { invoke, type Difference, type Mark, type Op, type Verdict } from '../lib/api';
import { ACTIONS, markSign, markText, nameOf, REASONS, stamp } from '../lib/adjust';
import type { Key } from '../lib/i18n';
import { boardNumber } from '../lib/seats';
import { Btn } from '../components/ui';
import { Box } from './Box';
import type { ViewProps } from './Players';

type Ask =
  | { kind: 'refused'; lines: string[] }
  | { kind: 'deviation'; go: () => void }
  | { kind: 'force'; lines: string[]; go: (reason: string) => void }
  | { kind: 'published'; go: (reason: string) => void }
  | { kind: 'republish' }
  | { kind: 'replace'; from: number; to: number }
  | { kind: 'repair' }
  | { kind: 'swapRounds' }
  | { kind: 'verify'; differences: Difference[] };

export interface ArrangeProps extends Omit<ViewProps, 'exportFile'> {
  /** From 0; the number of rounds paired for the one still to be paired. */
  round: number;
  setRound: (round: number) => void;
  /** Places in the list to show, in order. */
  shown: number[];
  /** The result cell and the other buttons of a board. */
  result?: (board: number) => ReactNode;
  extra?: (board: number, flip?: () => void) => ReactNode;
  byeNote: (player: number) => ReactNode;
  hideByes?: boolean;
  onPair: () => void;
  onForbid: () => void;
}

export function Arrange({ t, index, tournament, run, round, setRound, shown, result, extra, byeNote, onPair, onForbid, hideByes }: ArrangeProps) {
  const { players, desk, rounds, arrangement } = tournament;
  const number = round + 1;
  const preset = round === rounds.length;
  const last = round === rounds.length - 1;
  const current = rounds[round];
  const set = desk.presets[String(number)];
  const boards = preset ? (set?.boards ?? []).map(([white, black]) => ({ white, black, result: null })) : current.boards;
  const byes = preset ? (set?.byes ?? []).map((player) => ({ player, kind: 'pairing' as const })) : current.byes;
  const waiting = preset ? arrangement.nextWaiting : last ? arrangement.waiting : [];
  const open = (preset || last) && tournament.system === 'swiss';

  const [ask, setAsk] = useState<Ask | null>(null);
  const [picked, setPicked] = useState<number | null>(null);
  const [marked, setMarked] = useState<number | null>(null);
  const [checked, setChecked] = useState<number[]>([]);
  const [editing, setEditing] = useState<number | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number; board?: number; player: number } | null>(null);
  const [compare, setCompare] = useState(false);
  const [byHand, setByHand] = useState(false);
  const [folded, setFolded] = useState(false);
  const [reason, setReason] = useState('');
  const [article, setArticle] = useState<string | null>(null);
  const [typed, setTyped] = useState('');
  const [rounds2, setRounds2] = useState<[number, number]>([Math.max(1, rounds.length - 1), rounds.length]);
  const [refusal, setRefusal] = useState('');
  const [first, setFirst] = useState('');
  const [second, setSecond] = useState('');
  /** The board whose pairing is being explained. */
  const [why, setWhy] = useState<number | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const focusNext = useRef<string | null>(null);
  // Leaving the round ends the hand mode and whatever was half done.
  const [seen, setSeen] = useState(round);
  if (seen !== round) {
    setSeen(round);
    setByHand(false); setMarked(null); setPicked(null); setChecked([]); setAsk(null); setRefusal(''); setWhy(null);
  }
  useEffect(() => {
    if (!focusNext.current) return;
    root.current?.querySelector<HTMLElement>(focusNext.current)?.focus();
    focusNext.current = null;
  }, [tournament]);

  const name = (n: number) => `${n}. ${nameOf(players, n)}`;
  const points = (n: number) => (tournament.roundPoints[n - 1] ?? []).slice(0, round).reduce((a, b) => a + b, 0);
  /** "(+1)" beside the score in an accelerated round; standings do not count it. */
  const virtual = (n: number) => {
    const extra = (tournament.accelerationPoints?.[n - 1]?.[round] ?? 0) / 2;
    return extra ? <span title={t('virtualPointsHint', extra)}> (+{extra})</span> : null;
  };
  const tables = boards.length ? Math.max(...boards.map((_, i) => (preset ? i + 1 : boardNumber(current, i)))) : 0;
  const code = (error: string) => (error === 'badTable' ? t('tableRange', tables) : t(error as Key));
  const words = (marks: Mark[]) => marks.map((mark) => markText(t, players, mark));
  const show = (next: Ask | null) => { setReason(''); setArticle(null); setTyped(''); setRefusal(''); setAsk(next); };

  /** Asks what has to be asked, then does it. `force`: Shift was held. */
  const act = async (op: Op, force = false) => {
    setMarked(null);
    let verdict: Verdict;
    try {
      verdict = await invoke<Verdict>('check_adjust', { index, round: number, op });
    } catch (error) {
      show({ kind: 'refused', lines: [code(String(error))] });
      return;
    }
    const send = async (why = '', forced = false) => {
      const done = await run('adjust', { index, round: number, op, consent: { force: forced, reason: why, at: stamp() } });
      if (done) setChecked([]);
      return done;
    };
    const lines = words(verdict.marks);
    if (verdict.severity === 'illegal') {
      show(force ? { kind: 'force', lines, go: (why) => void send(why, true) } : { kind: 'refused', lines });
    } else if (verdict.published) {
      show({ kind: 'published', go: (why) => void send(why).then((done) => { if (done) show({ kind: 'republish' }); }) });
    } else if (verdict.severity === 'deviation' && !byHand) {
      show({ kind: 'deviation', go: () => { setByHand(true); void send(); } });
    } else await send();
  };

  const move = (board: number, down: boolean, seat: string) => {
    if (preset || board + (down ? 1 : -1) < 0 || board + (down ? 1 : -1) >= boards.length) return;
    focusNext.current = `[data-seat="${board + (down ? 1 : -1)}-${seat}"]`;
    void act({ op: 'move', board, down });
  };
  const swapWith = (player: number, force: boolean) => {
    if (marked !== null && marked !== player) void act({ op: 'swap', a: marked, b: player }, force);
    else setMarked(player);
  };
  const pairChecked = (force: boolean) => { if (checked.length === 2) void act({ op: 'pair', a: checked[0], b: checked[1] }, force); };
  const bye = (player: number | undefined, force: boolean) => { if (player) void act({ op: 'bye', player }, force); };
  const resort = () => { if (!preset && last) void act({ op: 'resort' }); };

  const plain = (e: KeyboardEvent) => !e.ctrlKey && !e.metaKey && !(e.target instanceof HTMLInputElement && e.target.type === 'text');
  const seatKey = (e: KeyboardEvent<HTMLButtonElement>, board: number, side: 'w' | 'b', player: number) => {
    if (!plain(e)) return;
    const key = e.key.toLowerCase();
    const to = (b: number, s: string) => root.current?.querySelector<HTMLElement>(`[data-seat="${b}-${s}"]`)?.focus();
    if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) move(board, e.key === 'ArrowDown', side);
    else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      const at = shown.indexOf(board) + (e.key === 'ArrowDown' ? 1 : -1);
      if (shown[at] !== undefined) to(shown[at], side);
      else if (preset && boards[board + (e.key === 'ArrowDown' ? 1 : -1)]) to(board + (e.key === 'ArrowDown' ? 1 : -1), side);
    } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') to(board, side === 'w' ? 'b' : 'w');
    else if (key === 'e' && !preset) setWhy(board);
    else if (!open) return;
    else if (key === 's' || (e.key === 'Enter' && marked !== null)) swapWith(player, e.shiftKey);
    else if (e.key === 'Escape') setMarked(null);
    else if (key === 'c') void act({ op: 'flip', board }, e.shiftKey);
    else if (key === 'u') void act({ op: 'unpair', board }, e.shiftKey);
    else if (e.key === 'F2' && !preset) setEditing(board);
    else if (key === 'r') resort();
    else return;
    e.preventDefault();
  };

  const drop = (e: DragEvent, player: number) => {
    e.preventDefault();
    const [what, value] = e.dataTransfer.getData('text/plain').split(':');
    const from = Number(value);
    if (!open || !from || from === player) return;
    if (what === 'seat') void act({ op: 'swap', a: from, b: player }, e.shiftKey);
    else if (what === 'waiting') show({ kind: 'replace', from, to: player });
  };

  const seat = (board: number, side: 'w' | 'b', player: number) => (
    <td>
      <button type="button" data-seat={`${board}-${side}`} draggable={open}
        className={`seat${marked === player ? ' marked' : ''}${picked === player ? ' picked' : ''}`}
        onClick={(e) => { setPicked(player); if (marked !== null && marked !== player && e.shiftKey) swapWith(player, true); }}
        onKeyDown={(e) => seatKey(e, board, side, player)}
        onContextMenu={(e) => { if (preset && !open) return; e.preventDefault(); setMenu({ x: e.clientX, y: e.clientY, board, player }); }}
        onDragStart={(e) => e.dataTransfer.setData('text/plain', `seat:${player}`)}
        onDragOver={(e) => e.preventDefault()} onDrop={(e) => drop(e, player)}>
        {name(player)}
      </button>
      <span className="points screen-only">{points(player)}{virtual(player)}</span>
    </td>
  );

  const tableCell = (i: number) => {
    const n = preset ? i + 1 : boardNumber(current, i);
    if (editing === i) {
      return (
        <td>
          <input className="number" aria-label={t('tableNumber')} autoFocus defaultValue={n} inputMode="numeric"
            onBlur={() => setEditing(null)}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === 'Escape') setEditing(null);
              if (e.key !== 'Enter') return;
              setEditing(null);
              const wanted = Number(e.currentTarget.value.trim());
              if (wanted !== n) void act({ op: 'number', board: i, number: Number.isInteger(wanted) && wanted > 0 ? wanted : 0 });
            }} />
        </td>
      );
    }
    return (
      <td className="table-number" draggable={open && !preset}
        onDoubleClick={() => { if (open && !preset) setEditing(i); }}
        onDragStart={(e) => e.dataTransfer.setData('text/plain', `table:${i}`)}
        onDragOver={(e) => e.preventDefault()}
        onDrop={(e) => {
          e.preventDefault();
          const [what, from] = e.dataTransfer.getData('text/plain').split(':');
          if (what === 'table' && Number(from) !== i) void act({ op: 'number', board: Number(from), number: n });
        }}>{n}</td>
    );
  };

  const log = desk.log.filter((c) => c.round === number);
  const pab = !preset && last ? current.byes.find((b) => b.kind === 'pairing') : undefined;
  const results = preset ? 0 : current.boards.filter((b) => b.result).length;
  const kept = desk.presets[String(number)];
  const keptCount = kept ? kept.boards.length + kept.byes.length : 0;
  const repair = (keep: boolean) => { setAsk(null); void run('repair_round', { index, round: number, keepPresets: keep, discardResults: results > 0, at: stamp() }); };
  const verify = () => void invoke<Difference[]>('verify_round', { index, round: number })
    .then((differences) => show({ kind: 'verify', differences }), (error) => show({ kind: 'refused', lines: [code(String(error))] }));
  const pairText = (w: number, b: number) => (w ? `${nameOf(players, w)} – ${b ? nameOf(players, b) : t('bye')}` : '—');

  return (
    <div ref={root} className="arrange" onKeyDown={(e) => { if (open && plain(e) && !e.altKey && e.key.toLowerCase() === 'r' && !e.defaultPrevented) resort(); }}>
      <div className="toolbar">
        {!preset && <RoundStateLabel {...{ t, tournament }} round={number} />}
        {byHand && <span className="round-state warn">{t('manualMode')}</span>}
        {!preset && <RelaxedNote {...{ t, index, tournament }} round={number} />}
        <span className="spacer" />
        {preset && <Btn variant="primary" onClick={onPair}>{t('pairRoundN', number)}</Btn>}
        {!preset && tournament.system === 'swiss' && <>
          <Btn onClick={() => (last ? show({ kind: 'repair' }) : show({ kind: 'refused', lines: [t('laterFirst', number + 1)] }))}>{t('pairAgain')}</Btn>
          {last && <Btn onClick={resort}>{t('resortTables')}</Btn>}
          <Btn selected={compare} onClick={() => setCompare(!compare)}>{t('compareEngine')}</Btn>
          <Btn onClick={verify}>{t('verifyRound')}</Btn>
        </>}
        {!preset && <PublishButtons {...{ t, index, tournament, run }} round={number} />}
        {rounds.length > 1 && !preset && <Btn onClick={() => show({ kind: 'swapRounds' })}>{t('swapRounds')}</Btn>}
        {tournament.system === 'swiss' && <Btn onClick={onForbid}>{t('forbidMenu')}</Btn>}
      </div>
      {arrangement.clubsOver && (preset || last) && <p className="hint">{t('clubsOver', desk.clubRounds ?? 2)}</p>}
      {preset && <p className="hint">{t('emptyRound')}</p>}
      <div className="arrange-main">
        <div className="arrange-table">
          <table>
            <thead><tr><th>{t('board')}</th><th>{t('white')}</th>{!preset && <th>{t('result')}</th>}<th>{t('black')}</th><th className="screen-only">{t('status')}</th><th /></tr></thead>
            <tbody>
              {(preset ? boards.map((_, i) => i) : shown).map((i) => {
                const board = boards[i];
                const marks = preset ? [{ kind: 'manual' } as Mark] : (last ? arrangement.marks[i] ?? [] : current.boards[i].manual ? [{ kind: 'manual' } as Mark] : []);
                const engine = marks.find((m) => m.kind === 'engine');
                return [
                  <tr key={i}>
                    {tableCell(i)}
                    {seat(i, 'w', board.white)}
                    {!preset && <td>{result?.(i)}</td>}
                    {seat(i, 'b', board.black)}
                    <td className="marks screen-only">
                      {marks.map((mark, k) => {
                        const { sign, tone } = markSign(mark);
                        const text = markText(t, players, mark);
                        return <span key={k} className={`mark ${tone}`} role="img" aria-label={text} title={text}>{sign}</span>;
                      })}
                    </td>
                    <td>{!preset && extra?.(i, open && !board.result ? () => void act({ op: 'flip', board: i }) : undefined)}</td>
                  </tr>,
                  compare && engine?.kind === 'engine' && (
                    <tr key={`engine-${i}`} className="engine-line"><td /><td colSpan={5}>{markText(t, players, engine)}</td></tr>
                  ),
                ];
              })}
              {!hideByes && byes.map((b) => (
                <tr key={`bye-${b.player}`}><td>—</td><td>{name(b.player)}</td><td colSpan={preset ? 4 : 5}>{byeNote(b.player)}</td></tr>
              ))}
            </tbody>
          </table>
        </div>
        {open && (
          <aside className={`unpaired${waiting.length && !folded ? '' : ' folded'}`} aria-label={t('unpaired', waiting.length)}>
            <button type="button" className="unpaired-title" aria-expanded={waiting.length > 0 && !folded} onClick={() => setFolded(!folded)}>{t('unpaired', waiting.length)}</button>
            {waiting.length > 0 && !folded && <>
              {pab && <Btn onClick={() => void act({ op: 'pair', a: waiting[0], b: pab.player })}>{t('pairWithBye', pab.player)}</Btn>}
              <ul onKeyDown={(e) => {
                if (!plain(e)) return;
                const boxes = [...e.currentTarget.querySelectorAll<HTMLInputElement>('input')];
                const at = boxes.indexOf(e.target as HTMLInputElement);
                const key = e.key.toLowerCase();
                if (e.key === 'ArrowDown' || e.key === 'ArrowUp') boxes[at + (e.key === 'ArrowDown' ? 1 : -1)]?.focus();
                else if (key === 'p') pairChecked(e.shiftKey);
                else if (key === 'b') bye(checked.length === 1 ? checked[0] : waiting[at], e.shiftKey);
                else return;
                e.preventDefault();
              }}>
                {waiting.map((n) => (
                  <li key={n} draggable onDragStart={(e) => e.dataTransfer.setData('text/plain', `waiting:${n}`)}
                    onContextMenu={(e) => { e.preventDefault(); setMenu({ x: e.clientX, y: e.clientY, player: n }); }}>
                    <label>
                      <input type="checkbox" checked={checked.includes(n)}
                        onChange={(e) => setChecked(e.target.checked ? [...checked, n].slice(-2) : checked.filter((c) => c !== n))} />
                      {name(n)} <span className="points">{points(n)}{virtual(n)}</span>
                    </label>
                  </li>
                ))}
              </ul>
              <div className="toolbar">
                <Btn disabled={checked.length !== 2} onClick={() => pairChecked(false)}>{t('pairTwo')}</Btn>
                <Btn disabled={checked.length !== 1} onClick={() => bye(checked[0], false)}>{t('giveBye')}</Btn>
                {!preset && waiting.length > 1 && <Btn onClick={() => void act({ op: 'pairWaiting' })}>{t('pairLate')}</Btn>}
              </div>
              {!preset && waiting.length === 1 && !pab && <p className="hint">{t('lateLeft')}</p>}
              {checked.length === 1 && (
                <Candidates {...{ t, index, tournament }} round={number} player={checked[0]} among={waiting}
                  pick={(other, barred) => void act({ op: 'pair', a: checked[0], b: other }, barred)} />
              )}
            </>}
          </aside>
        )}
      </div>
      {!preset && tournament.system === 'swiss' && !tournament.teams && <p> <Btn onClick={() => void saveEngineInput(t, index, number).catch((e) => show({ kind: 'refused', lines: [errorText(t, String(e))] }))}>{t('ckExportInput')}</Btn></p>}
      {open && !preset && (
        <div className="toolbar">
          <span className="hint">{t('swapPlayers')}</span>
          <input className="number" aria-label={`${t('swapPlayers')} 1`} inputMode="numeric" value={first} onChange={(e) => setFirst(e.target.value)} />
          <input className="number" aria-label={`${t('swapPlayers')} 2`} inputMode="numeric" value={second} onChange={(e) => setSecond(e.target.value)} />
          <Btn onClick={() => void act({ op: 'swap', a: Number(first) || 0, b: Number(second) || 0 })}>{t('swap')}</Btn>
        </div>
      )}
      <details className="change-log">
        <summary>{t('changeLog', log.length)}</summary>
        <ul>
          {log.map((change, i) => (
            <li key={i}>{[change.at, t(ACTIONS[change.action]), change.board ? `B${change.board}` : '', change.players.map(name).join(' ↔ '), change.reason].filter(Boolean).join(' · ')}</li>
          ))}
        </ul>
      </details>
      {open && <p className="hint">{t('adjustKeys')}</p>}

      {menu && (
        <div className="context" onClick={() => setMenu(null)} onContextMenu={(e) => { e.preventDefault(); setMenu(null); }}>
          <ul role="menu" style={{ left: menu.x, top: menu.y }}>
            {menu.board !== undefined ? <>
              {open && <li role="menuitem" onClick={(e) => void act({ op: 'flip', board: menu.board! }, e.shiftKey)}>{t('flip')}</li>}
              {open && <li role="menuitem" onClick={(e) => void act({ op: 'unpair', board: menu.board! }, e.shiftKey)}>{t('unpair')}</li>}
              {!preset && <li role="menuitem" onClick={() => setWhy(menu.board!)}>{t('xpWhy')}</li>}
            </> : <li role="menuitem" onClick={(e) => bye(menu.player, e.shiftKey)}>{t('giveBye')}</li>}
          </ul>
        </div>
      )}

      {why !== null && !preset && <ExplainWindow {...{ t, index, tournament }} round={number} board={why} onClose={() => setWhy(null)} />}

      {ask?.kind === 'refused' && (
        <Box title={t('refusedTitle')} cancel={t('gotIt')} onCancel={() => setAsk(null)} choices={[]}>
          {ask.lines.map((line) => <p key={line}>{line}</p>)}
        </Box>
      )}
      {ask?.kind === 'deviation' && (
        <Box title={t('deviationTitle')} cancel={t('cancel')} onCancel={() => setAsk(null)} choices={[{ label: t('goOn'), run: () => { setAsk(null); ask.go(); } }]}>
          <p>{t('deviationAsk', number)}</p>
        </Box>
      )}
      {ask?.kind === 'force' && (
        <Box title={t('forceTitle')} cancel={t('cancel')} onCancel={() => setAsk(null)}
          choices={[{ label: t('ok'), disabled: [...reason.trim()].length < 5, run: () => { setAsk(null); ask.go(reason.trim()); } }]}>
          {ask.lines.map((line) => <p key={line}>{line}</p>)}
          <label>{t('forceReason')}<input value={reason} onChange={(e) => setReason(e.target.value)} /></label>
        </Box>
      )}
      {ask?.kind === 'published' && (
        <Box title={t('publishedTitle')} cancel={t('cancel')} onCancel={() => setAsk(null)}
          choices={[{ label: t('ok'), disabled: article === null || (article === '' && !reason.trim()), run: () => { setAsk(null); ask.go(article || reason.trim()); } }]}>
          <p>{t('publishedNote')}</p>
          <fieldset>
            {REASONS.map(([value, key]) => (
              <label key={key} className="radio"><input type="radio" name="reason" checked={article === value} onChange={() => setArticle(value)} />{t(key)}</label>
            ))}
          </fieldset>
          {article === '' && <label>{t('reasonText')}<input value={reason} onChange={(e) => setReason(e.target.value)} /></label>}
        </Box>
      )}
      {ask?.kind === 'republish' && (
        <Box title={t('republishAsk')} cancel={t('notNow')} onCancel={() => setAsk(null)}
          choices={[{ label: t('republish'), run: () => { setAsk(null); void run('publish_round', { index, round: number }); } }]} />
      )}
      {ask?.kind === 'replace' && (
        <Box title={t('replaceAsk', nameOf(players, ask.from), nameOf(players, ask.to))} cancel={t('cancel')} onCancel={() => setAsk(null)}
          choices={[{ label: t('replace'), run: () => { setAsk(null); void act({ op: 'swap', a: ask.from, b: ask.to }); } }]} />
      )}
      {ask?.kind === 'repair' && (results === 0 ? (
        <Box title={t('pairAgain')} cancel={t('cancel')} onCancel={() => setAsk(null)}
          choices={[{ label: t('pairAgain'), run: () => repair(true) }, ...(keptCount ? [{ label: t('repairBoth'), run: () => repair(false) }] : [])]}>
          <p>{t('repairAsk', number)}{keptCount ? t('repairKeeps', keptCount) : ''}</p>
        </Box>
      ) : (
        <Box title={t('repairResults', number, results)} cancel={t('cancel')} onCancel={() => setAsk(null)}
          choices={[{ label: t('ok'), disabled: typed.trim() !== String(number), run: () => repair(true) }]}>
          <label>{t('typeRound', number)}<input inputMode="numeric" value={typed} onChange={(e) => setTyped(e.target.value)} /></label>
        </Box>
      ))}
      {ask?.kind === 'swapRounds' && (
        <Box title={t('swapRounds')} cancel={t('cancel')} onCancel={() => setAsk(null)}
          choices={[{
            label: t('swapRoundsGo', rounds2[0], rounds2[1]), disabled: rounds2[0] === rounds2[1],
            run: () => void invoke('swap_rounds', { index, a: rounds2[0], b: rounds2[1], at: stamp() })
              .then(() => { setAsk(null); void run('list'); }, (error) => setRefusal(code(String(error)))),
          }]}>
          <p>{t('swapRoundsAsk', rounds2[0], rounds2[1])}</p>
          <div className="row">
            {([0, 1] as const).map((side) => (
              <select key={side} aria-label={t('round', side + 1)} value={rounds2[side]}
                onChange={(e) => setRounds2(side ? [rounds2[0], Number(e.target.value)] : [Number(e.target.value), rounds2[1]])}>
                {rounds.map((_, i) => <option key={i} value={i + 1}>{t('round', i + 1)}</option>)}
              </select>
            ))}
          </div>
          <p className="hint">{t(tournament.system === 'swiss' ? 'swapRoundsSwiss' : 'swapRoundsNote')}</p>
          {refusal && <p className="error" role="alert">{refusal}</p>}
        </Box>
      )}
      {ask?.kind === 'verify' && (
        <Box title={t('verifyRound')} cancel={t('close')} onCancel={() => setAsk(null)} choices={[]}>
          {ask.differences.length === 0 ? <p>{t('verifySame')}</p> : (
            <ul className="pick">{ask.differences.map((d, i) => <li key={i}>{t('verifyLine', pairText(d.white, d.black), pairText(d.engineWhite, d.engineBlack))}</li>)}</ul>
          )}
        </Box>
      )}
    </div>
  );
}
