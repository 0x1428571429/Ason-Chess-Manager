// Team standings, board prizes and each member's games.
import { useState, type ComponentProps } from 'react';
import { shownResult } from '../../lib/api';
import { useTeamView, type TeamBreak } from '../../lib/team';
import type { Key } from '../../lib/i18n';
import { Btn } from '../../components/ui';
import { Standings } from '../Standings';
import './team.css';

const BREAKS: Record<TeamBreak, Key> = {
  mp: 'tmMp', gp: 'tmGp', direct: 'tmTbDirect', sbMpGp: 'tmTbSbMpGp', sbMpMp: 'tmTbSbMpMp', sbGpGp: 'tmTbSbGpGp',
  buchholzMp: 'tmTbBuchholzMp', buchholzGp: 'tmTbBuchholzGp', wins: 'tmTbWins', boardCount: 'tmTbBoardCount',
};
const SECTIONS = ['tmStandTeams', 'tmStandBoards', 'tmStandPlayers', 'tmStandIndividual'] as const;

export function TeamRanking(props: ComponentProps<typeof Standings>) {
  const { t, index, tournament, fail } = props;
  const event = tournament.teams!;
  const view = useTeamView(index, tournament, fail);
  const [section, setSection] = useState<(typeof SECTIONS)[number]>('tmStandTeams');
  if (!view) return <section />;
  const team = (n: number) => event.teams[n - 1].name;
  const name = (n: number) => tournament.players[n - 1]?.name ?? '';
  const primary = event.rules.primary;
  // The score ranked on first is not listed again among the tie-breaks.
  const columns = view.breaks.map((code, i) => [code, i] as const).filter(([code]) => code !== 'mp' && code !== 'gp');
  const boards = [...new Set(view.boards.map((r) => r.board))];

  return (
    <section>
      <div className="toolbar">
        {SECTIONS.map((key) => <Btn key={key} selected={section === key} onClick={() => setSection(key)}>{t(key)}</Btn>)}
      </div>
      {section === 'tmStandIndividual' && <Standings {...props} />}
      {section === 'tmStandTeams' && (
        <table>
          <thead><tr><th>{t('tmRank')}</th><th>{t('tmTeam')}</th><th>{t('tmMatches')}</th><th>{t(primary === 'mp' ? 'tmMp' : 'tmGp')}</th><th>{t(primary === 'mp' ? 'tmGp' : 'tmMp')}</th>{columns.map(([code]) => <th key={code}>{t(BREAKS[code])}</th>)}</tr></thead>
          <tbody>
            {view.standings.map((row) => (
              <tr key={row.team}>
                <td>{row.rank}</td><td>{team(row.team)}</td><td>{row.played}</td>
                <td>{primary === 'mp' ? row.mp : row.gp}</td><td>{primary === 'mp' ? row.gp : row.mp}</td>
                {columns.map(([code, i]) => <td key={code}>{row.values[i]}</td>)}
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {section === 'tmStandBoards' && (
        <>
          <p className="hint">{t('tmMinGames')}: {view.minGames}</p>
          {boards.map((board) => (
            <table key={board} aria-label={board ? t('tmBoardN', board) : t('tmReserves')}>
              <caption>{board ? t('tmBoardN', board) : t('tmReserves')}</caption>
              <thead><tr><th>{t('tmRank')}</th><th>{t('tmName')}</th><th>{t('tmTeam')}</th><th>{t('tmPlayed')}</th><th>{t('tmPoints')}</th><th>{t('tmPercent')}</th><th>{t('tmPerformance')}</th></tr></thead>
              <tbody>
                {view.boards.filter((r) => r.board === board).map((row) => (
                  <tr key={row.player}><td>{row.rank}</td><td>{name(row.player)}</td><td>{team(row.team)}</td><td>{row.games}</td><td>{row.points}</td><td>{Math.round(row.percent * 100)}%</td><td>{row.performance ?? ''}</td></tr>
                ))}
              </tbody>
            </table>
          ))}
        </>
      )}
      {section === 'tmStandPlayers' && event.teams.map((item) => (
        <table key={item.name} aria-label={item.name}>
          <caption>{item.name}</caption>
          <thead><tr><th>{t('tmName')}</th><th>{t('tmRound')}</th><th>{t('tmBoard')}</th><th>{t('tmOpponent')}</th><th>{t('tmResult')}</th></tr></thead>
          <tbody>
            {item.members.flatMap((n) => view.rounds.flatMap((matches, round) => matches.flatMap((match) => match.seats.flatMap((seat, board) => {
              const side = seat.players.indexOf(n);
              if (side < 0) return [];
              const other = seat.players[1 - side];
              return [(
                <tr key={`${n}-${round}`}><td>{name(n)}</td><td>{round + 1}</td><td>{board + 1}</td><td>{other === null ? t('tmSeatEmpty') : name(other)}</td>
                  <td>{seat.result ? shownResult(seat.result, t('adjournedMark')) : other === null ? t('tmForfeitWin') : ''}</td></tr>
              )];
            }))))}
          </tbody>
        </table>
      ))}
    </section>
  );
}
