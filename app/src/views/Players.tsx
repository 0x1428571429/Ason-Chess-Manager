import { useDeferredValue, useRef, useState, type KeyboardEvent } from 'react';
import { Cell } from '../components/Cell';
import { move, numberOf, typed, type At, type Field } from '../lib/edit';
import { arrange, type SortKey } from '../lib/arrange';
import { PasteList } from './extras/PasteList';
import { invoke, type Player, type Tournament } from '../lib/api';
import { LockIcon } from '../components/icons';
import { canNumber, LateEntry, MoveNumber, numbering, numbersLocked, SortNumbers } from './Numbers';
import { entryOf, stateOf } from '../lib/byes';
import { PlayerForm } from './PlayerForm';
import { Search } from './rating/Search';
import { Notices } from './rating/Notices';
import { useSimilar } from './rating/Similar';
import { RatingWindow, type Window } from './rating/Panel';
import { similar, without, type Entry } from '../lib/ratings';
import type { Key, Translate } from '../lib/i18n';
import { usePage } from '../components/Pager';
import { Btn } from '../components/ui';
import { Registrations } from './Registrations';
import { CodeScan } from './CodeScan';
import { Translated, type Asked } from '../components/Ask';
import { Import } from './organize/Import';
import { Split } from './organize/Split';
import { NameCells } from './NameCells';
import { chineseName, chineseScreen } from '../lib/names';
import { FilingBanner, PlayerMarks, useFiling } from './filing/marks';

export interface ViewProps {
  t: Translate;
  index: number;
  tournament: Tournament;
  run: (command: string, args?: Record<string, unknown>) => Promise<Tournament[] | undefined>;
  exportFile: (kind: string) => void;
  /** Shows a command's error code, or clears it. */
  fail: (message: string) => void;
}

export function Players({ t, index, tournament, run, exportFile, fail, onAbsences, only, onAll }: ViewProps & { onAbsences: (number?: number) => void; only?: number[]; onAll: () => void }) {
  const [menu, setMenu] = useState<{ number: number; x: number; y: number } | null>(null);
  const [text, setText] = useState('');
  const [editing, setEditing] = useState<number | null>(null);
  const started = tournament.rounds.length > 0;
  const canAdd = !started || tournament.system === 'swiss';
  const next = tournament.rounds.length + 1;
  const [find, setFind] = useState('');
  const [sort, setSort] = useState<SortKey>('number');
  const [at, setAt] = useState<At | null>(null);
  const filing = useFiling(index, tournament);
  const federationCode = tournament.filing?.federation ?? '';
  const [lacking, setLacking] = useState<number[]>();
  const picked = only ?? lacking;
  // Typing stays quick while a long list is filtered behind it.
  const listed = arrange(tournament.players, useDeferredValue(find), sort, document.documentElement.lang || 'en').filter((row) => !picked || picked.includes(row.number));
  const { shown, pager, reveal } = usePage(listed);
  const box = useRef<HTMLInputElement>(null);
  // The player just added from the search box: closing their club goes back there.
  const [fromSearch, setFromSearch] = useState<number | null>(null);
  const [refused, setRefused] = useState('');
  const [window_, setWindow] = useState<Window | null>(null);
  const asking = useSimilar(t);
  const [sorting, setSorting] = useState(false);
  // S33: two name columns on a Chinese screen or event; grades only when asked.
  const split = chineseScreen(tournament, document.documentElement.lang);
  const [grades, setGrades] = useState(() => localStorage.getItem('playerGrades') === '1');
  const columns: At['field'][] = ['number', ...(split ? ['localName', 'latinName'] as const : ['name'] as const), 'rating', 'club', ...(grades ? ['level', 'grade'] as const : [])];
  const [moving, setMoving] = useState<{ number: number; to: number } | null>(null);
  const [entering, setEntering] = useState<{ text: string; names: string[] } | null>(null);
  const [note, setNote] = useState<Key | null>(null);
  // Rows marked with Ctrl+A in the check-in column, for the next space.
  const [marked, setMarked] = useState<number[]>([]);
  const locked = numbersLocked(tournament);
  const late = tournament.players.some((p) => (p.enteredAtRound ?? 0) > 1);
  const has = (key: 'fideId' | 'federation' | 'reference') => tournament.players.some((p) => p[key]);
  const [fide, federation, reference] = [has('fideId'), has('federation'), has('reference')];
  const tagged = tournament.desk?.avoidTags || tournament.players.some((p) => p.tags?.length);
  const head = (key: SortKey, label: string) => (
    <th aria-sort={sort === key ? 'other' : undefined}>
      <button type="button" className="sort" onClick={() => setSort(key)}>{label}{sort === key && ' ▾'}</button>
    </th>
  );
  const startingNumber = (player: Player, number: number) => {
    const label = `${t('startingNumber')} ${player.name}`;
    if (!canNumber(tournament)) return number;
    if (locked) return <button type="button" className="cell" title={label} onClick={() => setMoving({ number, to: number })}><LockIcon /> {number}</button>;
    return (
      <Cell value={String(number)} label={label} numeric open={at?.number === number && at.field === 'number'} onOpen={() => setAt({ number, field: 'number' })}
        onDone={(text, to) => {
          const place = Number(text);
          setAt(text === null && to ? move(shown.map((row) => row.number), { number, field: 'number' }, to, columns) : null);
          if (text !== null && Number.isInteger(place) && place >= 1 && place <= tournament.players.length) setMoving({ number, to: place });
        }} />
    );
  };
  const cell = (player: Player, number: number, field: Field, label: string, value = String(player[field] ?? '')) => (
    <Cell key={`${field}-${player.name}-${player.rating}-${player.club}-${value}`} value={value} label={`${label} ${player.name}`} numeric={field === 'rating'}
      open={at?.number === number && at.field === field} onOpen={() => setAt({ number, field })}
      onDone={(text, to) => {
        const changed = text === null ? null : typed(player, field, text);
        if (field === 'club' && fromSearch === number && to !== 'left' && to !== 'right') {
          setFromSearch(null);
          setAt(null);
          box.current?.focus();
          if (changed) void run('update_player', { index, number, player: changed });
          return;
        }
        const target = to ? move(shown.map((row) => row.number), { number, field }, to, columns) : null;
        if (!changed) { setAt(target); return; }
        setAt(null);
        const who = target && (target.number === number ? changed : tournament.players[target.number - 1]);
        void run('update_player', { index, number, player: changed }).then((all) => {
          const moved = all && who ? numberOf(all[index].players, who) : 0;
          if (target && moved) setAt({ ...target, number: moved });
        });
      }} />
  );
  const [blocked, setBlocked] = useState<Asked | null>(null);
  /** Someone who is in a round stays: taking them out would break the opponents' games. */
  const remove = (number: number, name: string) => {
    const games = tournament.rounds.filter((r) => r.boards.some((b) => b.white === number || b.black === number)).length;
    const played = tournament.rounds.filter((r) => r.boards.some((b) => b.result && (b.white === number || b.black === number))).length;
    if (started) {
      setBlocked({
        title: played ? ['removePlayed', played, undefined, name] : ['removeBlocked', games, undefined, name],
        choices: [{ label: 'withdrawInstead', run: () => { setBlocked(null); onAbsences(number); } }, { label: 'cancel', run: () => setBlocked(null) }],
      });
      return;
    }
    setEditing(null); setAt(null); void run('remove_player', { index, number });
  };
  const [statement, setStatement] = useState('');
  const [organizing, setOrganizing] = useState<'split' | 'import' | null>(null);
  const addRated = async (entry: Entry) => {
    const skip = await asking.confirm(await similar(index, [{ name: entry.name, birth: entry.birth }]));
    if (!skip || skip.length) { box.current?.focus(); return false; }
    const all = await run('rating_edit', { index, edit: { kind: 'add', entry } });
    if (!all) return false;
    const players = all[index].players;
    const number = players.findIndex((p) => (entry.fideId != null ? p.fideId === entry.fideId : p.nationalId === entry.nationalId)) + 1;
    setFind('');
    reveal(arrange(players, '', sort, document.documentElement.lang || 'en').findIndex((row) => row.number === number));
    setFromSearch(number);
    setAt({ number, field: 'club' });
    return true;
  };
  const add = async (given: string) => {
    let value = given;
    if (!value.trim()) return;
    setNote(null);
    // Someone who looks like a player already entered is asked about first.
    const alike = await similar(index, [], value).catch(() => []);
    if (alike.length) {
      const skip = await asking.confirm(alike);
      if (!skip) return;
      if (skip.length) value = await without(value, skip);
      // Nothing but headings left: there is nobody to add.
      if (!value.split('\n').some((line) => line.trim() && !/(^|,)\s*(name|姓名)\s*(,|$)/i.test(line))) { setText(''); return; }
    }
    const names = started ? await invoke<string[]>('entered_names', { text: value }).catch(() => []) : [];
    const { lastEntry } = numbering(tournament);
    // Once entries have closed the core says so.
    if (names.length && next <= tournament.roundsPlanned && (!lastEntry || next <= lastEntry)) { setEntering({ text: value, names }); return; }
    if (await run('add_players', { index, text: value })) {
      setText('');
      if (names.length) setNote('allPaired');
    }
  };
  const enter = async (late: { from: number; half?: boolean }) => {
    if (entering && (await run('add_players', { index, text: entering.text, late, at: new Date().toISOString() }))) setText('');
    setEntering(null);
  };
  /** The check-in column: ↑↓ move, space ticks, Ctrl+A then space ticks everyone listed. */
  const checkingIn = (e: KeyboardEvent<HTMLInputElement>, number: number) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') setMarked(listed.map((row) => row.number));
    else if (e.key === ' ' && marked.length) {
      void run('check_in', { index, numbers: marked, present: !marked.every((n) => tournament.players[n - 1]?.present) });
      setMarked([]);
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const to = shown[shown.findIndex((row) => row.number === number) + (e.key === 'ArrowDown' ? 1 : -1)];
      setMarked([]);
      if (to) e.currentTarget.closest('tbody')?.querySelector<HTMLInputElement>(`tr[data-player="${to.number}"] input[data-mark="present"]`)?.focus();
    } else return;
    e.preventDefault();
  };
  return (
    <section>
      {canAdd && (
        <>
          <div className="toolbar">
            <Search {...{ t, index, tournament, box }} onPick={addRated} onTyped={add} onRefused={setRefused} />
            <Btn onClick={() => setWindow('batch')}>{t('ratingBatch')}</Btn>
            <Btn disabled={!tournament.players.length} onClick={() => setWindow('update')}>{t('ratingUpdate')}</Btn>
            <Btn onClick={() => setWindow('library')}>{t('ratingLibrary')}</Btn>
          </div>
          {refused && <p className="note" role="status">{refused}</p>}
          <Notices t={t} />
        </>
      )}
      {window_ && <RatingWindow {...{ t, index, tournament }} open={window_} onData={() => run('list')} onClose={() => setWindow(null)} />}
      {asking.window}
      {canAdd && (
        <div className="paste">
          <textarea rows={4} value={text} placeholder={t('pasteHint')} onChange={(e) => setText(e.target.value)} />
          <div className="actions">
            <Btn onClick={() => setOrganizing('import')}>{t('importOpen')}</Btn>
            <PasteList t={t} entered={tournament.players.map((p) => p.name)} onAdd={async (text) => !!(await run('add_players', { index, text }))} />
            <Btn variant="primary" onClick={() => void add(text)}>{t('add')}</Btn>
          </div>
        </div>
      )}
      <Registrations {...{ t, index, tournament, run }} />
      {[...tournament.players, ...tournament.registrations].some((p) => p.reference && !p.paid) && (
        <details className="match">
          <summary>{t('matchPayments')}</summary>
          <p className="hint">{t('matchHint')}</p>
          <textarea rows={4} value={statement} onChange={(e) => setStatement(e.target.value)} />
          <Btn onClick={() => void run('mark_paid', { index, text: statement }).then((ok) => { if (ok) setStatement(''); })}>{t('matchPayments')}</Btn>
        </details>
      )}
      <div className="toolbar">
        <strong>{t('playerCount', tournament.players.length)}</strong>
        {numbering(tournament).checkIn && <span>{t('checkedIn', tournament.players.filter((p) => p.present).length, tournament.players.length)}</span>}
        {numbering(tournament).checkIn && <CodeScan {...{ t, index, tournament, run }} />}
        <input type="search" aria-label={t('findPlayer')} placeholder={t('findPlayer')} value={find} onChange={(e) => setFind(e.target.value)} />
        {picked && <Btn selected onClick={() => { setLacking(undefined); onAll(); }}>{t('onlyThese', picked.length)} ×</Btn>}
        <span className="spacer" />
        {canNumber(tournament) && <span title={tournament.players.length ? undefined : t('playersFirst')}><Btn disabled={!tournament.players.length} onClick={() => setSorting(true)}>{t('sortNumbers')}</Btn></span>}
        {tournament.players.length > 0 && <Btn onClick={() => onAbsences()}>{t('absences')}</Btn>}
        {!tournament.rounds.length && tournament.players.some((p) => p.present) && (
          <Btn onClick={() => void run('bench_absent', { index })}>{t('benchAbsent')}</Btn>
        )}
        {tournament.players.length >= 4 && (
          <span title={started ? t('splitStarted') : undefined}><Btn disabled={started} onClick={() => setOrganizing('split')}>{t('splitGroups')}</Btn></span>
        )}
        {split && (
          <Btn disabled={!tournament.players.some((p) => chineseName(p) && !p.latinName)} onClick={() => void run('generate_latin', { index })}>{t('latinGenerate')}</Btn>
        )}
        <label className="check"><input type="checkbox" checked={grades} onChange={(e) => { setGrades(e.target.checked); localStorage.setItem('playerGrades', e.target.checked ? '1' : ''); }} />{t('gradeColumns')}</label>
        <Btn onClick={() => exportFile('cards')}>{t('nameCards')}</Btn>
        <Btn onClick={() => exportFile('players')}>{t('exportCsv')}</Btn>
      </div>
      {organizing === 'split' && <Split {...{ t, index, tournament }} onData={() => void run('list')} onClose={() => setOrganizing(null)} />}
      {organizing === 'import' && <Import {...{ t, index, tournament }} onData={() => void run('list')} onClose={() => setOrganizing(null)} />}
      {editing !== null && tournament.players[editing - 1] && (
        <PlayerForm key={editing} t={t} number={editing} tournament={tournament} onClose={() => setEditing(null)} onAbsences={() => onAbsences(editing)}
          onSave={(player) => void run('update_player', { index, number: editing, player }).then((ok) => { if (ok) setEditing(null); })} />
      )}
      {note && <p className="note" role="status">{t(note)}</p>}
      <FilingBanner t={t} view={filing} federation={federationCode} onOnly={setLacking} />
      <div className="scroll">
      <table className="players">
        <thead>
          <tr>
            {head('number', '#')}{split ? <>{head('name', t('chineseName'))}<th>{t('pinyinName')}</th></> : head('name', t('name'))}{head('rating', t('rating'))}{fide && <th>FIDE ID</th>}{federation && <th>{t('federation')}</th>}
            {head('club', t('club'))}{grades && <>{head('level', t('level'))}{head('grade', t('schoolGrade'))}</>}{tagged && <th>{t('avoidTags')}</th>}{reference && <th>{t('reference')}</th>}{late && <th>{t('fromRound')}</th>}<th>{t('paid')}</th><th>{t('present')}</th><th>{t('status')}</th><th />
          </tr>
        </thead>
        <tbody>
          {shown.map(({ player, number }) => {
            const state = stateOf(tournament, player);
            const absent = next <= tournament.roundsPlanned && state !== 'withdrawn' ? entryOf(tournament, number, next) : undefined;
            // Entered ahead for rounds further on: marked until it is taken back.
            const later = Object.keys(player.requested).map(Number).filter((r) => r > next).sort((a, b) => a - b);
            return (
              <tr key={number} data-player={number} className={state === 'withdrawn' ? 'out' : ''}
                onContextMenu={(e) => { e.preventDefault(); setMenu({ number, x: e.clientX, y: e.clientY }); }}>
                <td className={filing?.problems.some((p) => p.number === number) ? 'lacking' : undefined}>
                  {startingNumber(player, number)}<PlayerMarks t={t} view={filing} federation={federationCode} number={number} />
                </td>
                {split ? (
                  <NameCells t={t} player={player} onSave={(changed) => void run('update_player', { index, number, player: changed })}
                    local={(value) => <><b className="title">{player.title}</b>{cell(player, number, 'localName', t('chineseName'), value)}{state === 'withdrawn' && <span className="mark">{t('outMark')}</span>}</>}
                    latin={(value) => cell(player, number, 'latinName', t('pinyinName'), value)} />
                ) : <td><b className="title">{player.title}</b>{cell(player, number, 'name', t('name'))}{state === 'withdrawn' && <span className="mark">{t('outMark')}</span>}</td>}
                <td>{cell(player, number, 'rating', t('rating'))}
                  {player.rating == null && tournament.ratingRules?.standardFallback && !!player.standardRating
                    && <span className="mark">{player.standardRating} {t('ratingStandardMark')}</span>}</td>
                {fide && <td>{player.fideId ?? '—'}</td>}
                {federation && <td>{player.federation}</td>}
                <td>{cell(player, number, 'club', t('club'))}</td>
                {grades && <><td>{cell(player, number, 'level', t('level'))}</td><td>{cell(player, number, 'grade', t('schoolGrade'))}</td></>}
                {tagged && <td>{(player.tags ?? []).join(', ')}</td>}
                {reference && <td><code>{player.reference}</code></td>}
                {late && <td>{(player.enteredAtRound ?? 0) > 1 ? player.enteredAtRound : ''}</td>}
                {(['paid', 'present'] as const).map((mark) => (
                  <td key={mark} className={mark === 'present' && marked.includes(number) ? 'marked' : undefined}>
                    <input type="checkbox" data-mark={mark} onKeyDown={mark === 'present' ? (e) => checkingIn(e, number) : undefined} aria-label={`${t(mark)} ${player.name}`} checked={player[mark]}
                      onChange={(e) => void run('update_player', { index, number, player: { ...player, [mark]: e.target.checked } })} />
                  </td>
                ))}
                <td>
                  <Btn variant="ghost" label={`${t('absences')} ${player.name}`} onClick={() => onAbsences(number)}>
                    {t(state === 'withdrawn' ? 'withdrawn' : state === 'late' ? 'late' : 'plays')}
                    {absent && ` · ${t(absent === 'half' ? 'cellHalf' : absent === 'zero' ? 'cellZero' : 'bye')}`}
                    {later.length > 0 && ` · ${later.map((r) => t('round', r)).join(' ')} ${t('preEntered')}`}
                  </Btn>
                </td>
                <td>
                  <Btn onClick={() => setEditing(number)}>{t('edit')}</Btn>
                  <Btn onClick={() => remove(number, player.name)}>{t('remove')}</Btn>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      </div>
      {pager}
      {sorting && <SortNumbers {...{ t, index, tournament, run }} onClose={() => setSorting(false)} />}
      {moving && <MoveNumber {...{ t, index, tournament, run }} {...moving} onClose={() => setMoving(null)} />}
      {entering && <LateEntry {...{ t, tournament }} names={entering.names} onClose={() => setEntering(null)} onEnter={(late) => void enter(late)} />}
      {blocked && <Translated t={t} asked={blocked} />}
      {menu && (
        <div className="context" onClick={() => setMenu(null)} onContextMenu={(e) => { e.preventDefault(); setMenu(null); }}>
          <ul role="menu" style={{ left: menu.x, top: menu.y }} ref={(list) => {
            // Right-clicked near an edge, the menu stays inside the window.
            if (!list) return;
            list.style.left = `${Math.max(0, Math.min(menu.x, innerWidth - list.offsetWidth - 4))}px`;
            list.style.top = `${Math.max(0, Math.min(menu.y, innerHeight - list.offsetHeight - 4))}px`;
          }}>
            {(['absences', stateOf(tournament, tournament.players[menu.number - 1]) === 'withdrawn' ? 'reinstate' : 'withdrawMenu'] as const).map((key) => (
              <li key={key} role="menuitem" onClick={() => onAbsences(menu.number)}>{t(key)}</li>
            ))}
            <li role="menuitem" onClick={() => remove(menu.number, tournament.players[menu.number - 1].name)}>{t('deletePlayer')}</li>
          </ul>
        </div>
      )}
    </section>
  );
}
