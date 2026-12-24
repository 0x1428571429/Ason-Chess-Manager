// Teams and their board order.
import { useState, type ComponentProps } from 'react';
import { useTeamView, type TeamRules } from '../../lib/team';
import { Btn } from '../../components/ui';
import { Confirm, type Question } from '../../components/Confirm';
import { Players } from '../Players';
import './team.css';

export function Teams(props: ComponentProps<typeof Players>) {
  const { t, index, tournament, run, fail } = props;
  const event = tournament.teams!;
  const view = useTeamView(index, tournament, fail);
  const [at, setAt] = useState(0);
  const [individuals, setIndividuals] = useState(false);
  const [newTeam, setNewTeam] = useState('');
  const [member, setMember] = useState({ name: '', rating: '' });
  const [question, setQuestion] = useState<Question | null>(null);
  const started = tournament.rounds.length > 0;
  const locked = started && event.rules.lineupLocked;
  const change = (c: unknown) => run('team_change', { index, change: c });
  const chosen = Math.min(at, event.teams.length - 1);
  const team = event.teams[chosen];
  const info = view?.teams[chosen];
  const number = chosen + 1;

  const addTeam = async () => {
    const name = newTeam.trim();
    if (!name) return;
    const all = await change({ add_team: { name, players: [] } });
    if (!all) return;
    setNewTeam('');
    setAt(all[index].teams!.teams.length - 1);
  };
  const addMember = async () => {
    if (!member.name.trim()) return;
    const player = { name: member.name.trim(), rating: Number(member.rating) || null };
    if (await change({ add_member: { team: number, player } })) setMember({ name: '', rating: '' });
  };
  const move = (from: number, to: number) => {
    if (to >= 0 && to < team.members.length) void change({ move_member: { team: number, from, to } });
  };
  const rules = (part: Partial<TeamRules>) => void change({ rules: { rules: { ...event.rules, ...part } } });
  const amount = (label: 'tmByeGp' | 'tmForfeitGp' | 'tmMinGames', value: number | null, shown: number, save: (n: number | null) => void, step = 1) => (
    <label>{t(label)}<input type="number" min={0} step={step} defaultValue={value ?? ''} key={String(value)} placeholder={String(shown)}
      onBlur={(e) => save(e.target.value === '' ? null : Number(e.target.value))} /></label>
  );

  const toggle = <Btn selected={individuals} onClick={() => setIndividuals(!individuals)}>{t('tmPlayers')}</Btn>;
  if (individuals) return <><div className="toolbar">{toggle}</div><Players {...props} /></>;
  return (
    <section>
      <div className="toolbar">
        <input aria-label={t('tmTeamName')} placeholder={t('tmTeamName')} value={newTeam} onChange={(e) => setNewTeam(e.target.value)}
          onKeyDown={(e) => { if (e.key === 'Enter') void addTeam(); }} />
        <Btn variant="primary" onClick={() => void addTeam()}>{t('tmAddTeam')}</Btn>
        <span className="spacer" />
        {toggle}
      </div>
      <details className="team-rules">
        <summary>{t('tmRules')} · {t('tmBoards')} {event.rules.boards}</summary>
        <div className="actions">
          <label>{t('tmPrimary')}
            <select value={event.rules.primary} onChange={(e) => rules({ primary: e.target.value as 'mp', pairBy: e.target.value as 'mp' })}>
              <option value="mp">{t('tmMp')}</option>
              <option value="gp">{t('tmGp')}</option>
            </select>
          </label>
          {amount('tmByeGp', event.rules.byeGp === null ? null : event.rules.byeGp / 2, event.rules.boards / 2, (n) => rules({ byeGp: n === null ? null : Math.round(n * 2) }), 0.5)}
          {amount('tmForfeitGp', event.rules.forfeitGp === null ? null : event.rules.forfeitGp / 2, event.rules.boards, (n) => rules({ forfeitGp: n === null ? null : Math.round(n * 2) }), 0.5)}
          {amount('tmMinGames', event.rules.minGames, view?.minGames ?? 0, (n) => rules({ minGames: n }))}
          <label className="check"><input type="checkbox" checked={event.rules.boardsByPerformance} onChange={(e) => rules({ boardsByPerformance: e.target.checked })} />{t('tmByPerf')}</label>
        </div>
        <p className="hint">{t('tmPairByNote')}</p>
      </details>
      {!team ? <p className="hint">{t('tmNoTeams')}</p> : (
        <div className="team-split">
          <ul className="team-list" aria-label={t('tmTeams')}>
            {event.teams.map((item, i) => (
              <li key={item.name}>
                <button type="button" aria-pressed={i === chosen} onClick={() => setAt(i)}>
                  {item.name}
                  {view?.teams[i].short && <span className="team-dot" role="img" aria-label={t('tmShort', event.rules.boards)} title={t('tmShort', event.rules.boards)} />}
                </button>
              </li>
            ))}
          </ul>
          <div>
            <h3>{team.name}{info ? ` · ${info.rating}` : ''}{team.withdrawnFromRound ? ` · ${t('tmWithdrawn', team.withdrawnFromRound)}` : ''}</h3>
            {info?.short && <p className="error">{t('tmShort', event.rules.boards)}</p>}
            <table>
              <thead><tr><th>{t('tmBoard')}</th><th>{t('tmName')}</th><th>{t('tmRating')}</th><th>{t('tmPlayed')}</th><th>{t('tmPoints')}</th><th /></tr></thead>
              <tbody>
                {team.members.map((n, i) => (
                  <tr key={n} tabIndex={0} onKeyDown={(e) => {
                    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
                    e.preventDefault();
                    move(i, e.key === 'ArrowUp' ? i - 1 : i + 1);
                  }}>
                    <td>{i < event.rules.boards ? i + 1 : t('tmReserve', i + 1 - event.rules.boards)}</td>
                    <td>{tournament.players[n - 1]?.name}</td>
                    <td>{tournament.players[n - 1]?.rating ?? ''}</td>
                    <td>{info?.members[i]?.games}</td>
                    <td>{info?.members[i]?.points}</td>
                    <td>
                      {!locked && <>
                        <Btn label={t('tmMoveUp')} disabled={i === 0} onClick={() => move(i, i - 1)}>↑</Btn>
                        <Btn label={t('tmMoveDown')} disabled={i === team.members.length - 1} onClick={() => move(i, i + 1)}>↓</Btn>
                      </>}
                      {!started && <Btn onClick={() => void change({ remove_member: { team: number, number: n } })}>{t('remove')}</Btn>}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="hint">{t('tmOrderHint')}</p>
            <div className="toolbar">
              <input aria-label={t('tmName')} placeholder={t('tmName')} value={member.name} onChange={(e) => setMember({ ...member, name: e.target.value })}
                onKeyDown={(e) => { if (e.key === 'Enter') void addMember(); }} />
              <input aria-label={t('tmRating')} placeholder={t('tmRating')} inputMode="numeric" value={member.rating} onChange={(e) => setMember({ ...member, rating: e.target.value })}
                onKeyDown={(e) => { if (e.key === 'Enter') void addMember(); }} />
              <Btn onClick={() => void addMember()}>{t('tmAddMember')}</Btn>
              <span className="spacer" />
              {started
                ? <Btn onClick={() => void change({ withdraw: { team: number, from: team.withdrawnFromRound ? null : tournament.rounds.length + 1 } })}>{t(team.withdrawnFromRound ? 'tmRejoin' : 'tmWithdraw')}</Btn>
                : <Btn onClick={() => setQuestion({ text: 'tmRemoveTeamAsk', n: team.name, action: 'tmRemoveTeam', run: () => void change({ remove_team: { team: number } }) })}>{t('tmRemoveTeam')}</Btn>}
            </div>
          </div>
        </div>
      )}
      {question && <Confirm t={t} question={question} onClose={() => setQuestion(null)} />}
    </section>
  );
}
