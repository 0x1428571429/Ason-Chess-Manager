import { useState } from 'react';
import { points, type Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { halves } from '../lib/team';
import type { ViewProps } from './Players';
import { Btn } from '../components/ui';
import './knockout.css';

const letter = (group: number) => String.fromCharCode(65 + group);
const nameOf = (tournament: Tournament, n: number) => (n ? tournament.players[n - 1]!.name : '');

/** The matches of the bracket, a column a stage. */
export function Bracket({ t, tournament }: { t: Translate; tournament: Tournament }) {
  const stages = tournament.knockoutView?.stages ?? [];
  if (!stages.length) return null;
  return (
    <div className="bracket">
      {stages.map((matches, stage) => (
        <ol key={stage} aria-label={t('koStage', stage + 1)}>
          <li className="hint">{t('koStage', stage + 1)}</li>
          {matches.map((m) => (
            <li key={`${m.a}-${m.b}`} className="match">
              {([[m.a, m.score[0]], [m.b, m.score[1]]] as const).map(([n, score], side) => (
                <div key={side} className={m.winner === n && n ? 'won' : ''}>
                  <span>{n ? nameOf(tournament, n) : t('bye')}</span><span>{m.b ? halves(score) : ''}</span>
                </div>
              ))}
              {m.playoffs > 0 && <small>{t('koPlayoff', m.playoffs)}</small>}
            </li>
          ))}
        </ol>
      ))}
    </div>
  );
}

/** A tab a group, and one for the bracket. */
export function GroupTables({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const view = tournament.knockoutView;
  const [tab, setTab] = useState(0);
  if (!view?.groups.length) return null;
  const rows = view.groups[tab];
  return (
    <>
      <div className="toolbar" role="tablist">
        {[...view.groups.map((_, g) => t('koGroup', letter(g))), t('koBracket')].map((label, at) => (
          <button key={label} type="button" role="tab" aria-selected={tab === at} onClick={() => setTab(at)}>{label}</button>
        ))}
      </div>
      {rows ? (
        <table>
          <tbody>
            {rows.map((row) => (
              <tr key={row.number}><td>{row.rank}</td><td>{nameOf(tournament, row.number)}</td><td>{points(row.points)}</td></tr>
            ))}
          </tbody>
        </table>
      ) : <Bracket t={t} tournament={tournament} />}
      <Blocked {...{ t, index, tournament, run }} />
    </>
  );
}

/** Says which places are level and takes the order the arbiter decides. */
export function Blocked({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const blocked = tournament.knockoutView?.blocked;
  if (!blocked) return null;
  const [group, from, to] = blocked;
  const rows = tournament.knockoutView!.groups[group]!;
  return <Places key={group} {...{ t, index, run, group }} message={to === from + 1 ? t('koTie', letter(group), from, to) : t('koTies', letter(group), Array.from({ length: to - from + 1 }, (_, i) => from + i).join(t('koJoin')))} names={rows.map((r) => [r.number, nameOf(tournament, r.number)])} />;
}

function Places({ t, index, run, group, message, names }: Pick<ViewProps, 't' | 'index' | 'run'> & { group: number; message: string; names: [number, string][] }) {
  const [order, setOrder] = useState(() => names.map(([n]) => n));
  const place = (at: number, number: number) => {
    // The two trade places, so that the list stays one of each.
    const next = [...order];
    next[next.indexOf(number)] = next[at]!;
    next[at] = number;
    setOrder(next);
  };
  return (
    <div className="places">
      <p className="error" role="alert">{message}</p>
      {order.map((number, at) => (
        <label key={at} className="check">{t('koPlace', at + 1)}
          <select value={number} onChange={(e) => place(at, Number(e.target.value))}>
            {names.map(([n, name]) => <option key={n} value={n}>{name}</option>)}
          </select>
        </label>
      ))}
      <Btn onClick={() => void run('set_group_places', { index, group, order })}>{t('koSavePlaces')}</Btn>
    </div>
  );
}
