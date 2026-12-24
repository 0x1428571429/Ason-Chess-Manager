import { useDeferredValue, useState } from 'react';
import { readText } from '../lib/text';
import { Cell } from '../components/Cell';
import { move, numberOf, typed, type At, type Field } from '../lib/edit';
import { arrange, type SortKey } from '../lib/arrange';
import type { Player, Tournament } from '../lib/api';
import { entryOf, stateOf } from '../lib/byes';
import { PlayerForm } from './PlayerForm';
import { RatingList } from './RatingList';
import type { Translate } from '../lib/i18n';
import { usePage } from '../components/Pager';
import { Btn } from '../components/ui';
import { Registrations } from './Registrations';
import { Translated, type Asked } from '../components/Ask';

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
  // Typing stays quick while a long list is filtered behind it.
  const { shown, pager } = usePage(arrange(tournament.players, useDeferredValue(find), sort, document.documentElement.lang || 'en').filter((row) => !only || only.includes(row.number)));
  const has = (key: 'fideId' | 'federation' | 'reference') => tournament.players.some((p) => p[key]);
  const [fide, federation, reference] = [has('fideId'), has('federation'), has('reference')];
  const tagged = tournament.desk?.avoidTags || tournament.players.some((p) => p.tags?.length);
  const head = (key: SortKey, label: string) => (
    <th aria-sort={sort === key ? 'other' : undefined}>
      <button type="button" className="sort" onClick={() => setSort(key)}>{label}{sort === key && ' ▾'}</button>
    </th>
  );
  const cell = (player: Player, number: number, field: Field, label: string) => (
    <Cell key={`${field}-${player.name}-${player.rating}-${player.club}`} value={String(player[field] ?? '')} label={`${label} ${player.name}`} numeric={field === 'rating'}
      open={at?.number === number && at.field === field} onOpen={() => setAt({ number, field })}
      onDone={(text, to) => {
        const changed = text === null ? null : typed(player, field, text);
        const target = to ? move(shown.map((row) => row.number), { number, field }, to) : null;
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
  const [split, setSplit] = useState<{ by: 'rating' | 'birth'; size: number } | null>(null);
  const add = async (value: string) => {
    if (value.trim() && (await run('add_players', { index, text: value }))) setText('');
  };
  return (
    <section>
      {canAdd && (
        <div className="paste">
          <textarea rows={4} value={text} placeholder={t('pasteHint')} onChange={(e) => setText(e.target.value)} />
          <div className="actions">
            <label className="file button button--sm button--secondary">{t('importCsv')}
              <input type="file" accept=".csv,.txt" onChange={(e) => {
                const file = e.target.files?.[0];
                if (file) void readText(file).then(add);
                e.target.value = '';
              }} />
            </label>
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
      {canAdd && <RatingList {...{ t, index, tournament, run, fail }} />}
      <div className="toolbar">
        <strong>{t('playerCount', tournament.players.length)}</strong>
        <input type="search" aria-label={t('findPlayer')} placeholder={t('findPlayer')} value={find} onChange={(e) => setFind(e.target.value)} />
        {only && <Btn selected onClick={onAll}>{t('onlyThese', only.length)} ×</Btn>}
        <span className="spacer" />
        {tournament.players.length > 0 && <Btn onClick={() => onAbsences()}>{t('absences')}</Btn>}
        {!tournament.rounds.length && tournament.players.some((p) => p.present) && (
          <Btn onClick={() => void run('bench_absent', { index })}>{t('benchAbsent')}</Btn>
        )}
        {!tournament.rounds.length && tournament.players.length >= 4 && (
          <Btn selected={split !== null} onClick={() => setSplit(split ? null : { by: 'rating', size: 2 })}>{t('splitGroups')}</Btn>
        )}
        <Btn onClick={() => exportFile('cards')}>{t('nameCards')}</Btn>
        <Btn onClick={() => exportFile('players')}>{t('exportCsv')}</Btn>
      </div>
      {split && !tournament.rounds.length && (
        <form className="toolbar" onSubmit={(e) => { e.preventDefault(); void run('split_tournament', { index, ...split }).then((ok) => { if (ok) setSplit(null); }); }}>
          <select aria-label={t('splitGroups')} value={split.by} onChange={(e) => setSplit(e.target.value === 'birth' ? { by: 'birth', size: 2 } : { by: 'rating', size: 2 })}>
            <option value="rating">{t('splitByRating')}</option>
            <option value="birth">{t('splitByBirth')}</option>
          </select>
          <label>{t(split.by === 'rating' ? 'splitCount' : 'splitYears')} <input type="number" className="number" min={split.by === 'rating' ? 2 : 1} max={26} value={split.size} onChange={(e) => setSplit({ ...split, size: Number(e.target.value) })} /></label>
          <button type="submit">{t('splitGroups')}</button>
          <span className="hint">{t('splitNote')}</span>
        </form>
      )}
      {editing !== null && tournament.players[editing - 1] && (
        <PlayerForm key={editing} t={t} number={editing} tournament={tournament} onClose={() => setEditing(null)} onAbsences={() => onAbsences(editing)}
          onSave={(player) => void run('update_player', { index, number: editing, player }).then((ok) => { if (ok) setEditing(null); })} />
      )}
      <div className="scroll">
      <table className="players">
        <thead>
          <tr>
            {head('number', '#')}{head('name', t('name'))}{head('rating', t('rating'))}{fide && <th>FIDE ID</th>}{federation && <th>{t('federation')}</th>}
            {head('club', t('club'))}{tagged && <th>{t('avoidTags')}</th>}{reference && <th>{t('reference')}</th>}<th>{t('paid')}</th><th>{t('present')}</th><th>{t('status')}</th><th />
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
                <td>{number}</td>
                <td><b className="title">{player.title}</b>{cell(player, number, 'name', t('name'))}{state === 'withdrawn' && <span className="mark">{t('outMark')}</span>}</td>
                <td>{cell(player, number, 'rating', t('rating'))}</td>
                {fide && <td>{player.fideId ?? '—'}</td>}
                {federation && <td>{player.federation}</td>}
                <td>{cell(player, number, 'club', t('club'))}</td>
                {tagged && <td>{(player.tags ?? []).join(', ')}</td>}
                {reference && <td><code>{player.reference}</code></td>}
                {(['paid', 'present'] as const).map((mark) => (
                  <td key={mark}>
                    <input type="checkbox" aria-label={`${t(mark)} ${player.name}`} checked={player[mark]}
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
      {blocked && <Translated t={t} asked={blocked} />}
      {menu && (
        <div className="context" onClick={() => setMenu(null)} onContextMenu={(e) => { e.preventDefault(); setMenu(null); }}>
          <ul role="menu" style={{ left: menu.x, top: menu.y }}>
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
