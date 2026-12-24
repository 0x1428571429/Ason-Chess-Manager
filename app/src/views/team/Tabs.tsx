// The tabs of an event: a team event has its own three.
import type { ComponentProps } from 'react';
import { Players as Individuals } from '../Players';
import { Rounds as Games } from '../Rounds';
import { Standings as Ranking } from '../Standings';
import { TeamMatches } from './Matches';
import { TeamRanking } from './Standings';
import { Teams } from './Teams';

export function Players(props: ComponentProps<typeof Individuals>) {
  return props.tournament.teams ? <Teams {...props} /> : <Individuals {...props} />;
}

export function Rounds(props: ComponentProps<typeof Games>) {
  return props.tournament.teams ? <TeamMatches {...props} /> : <Games {...props} />;
}

export function Standings(props: ComponentProps<typeof Ranking>) {
  return props.tournament.teams ? <TeamRanking {...props} /> : <Ranking {...props} />;
}
