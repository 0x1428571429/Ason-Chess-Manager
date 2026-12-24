import { useState } from 'react';
import type { ViewProps } from './Players';
import { applyFormat, formatOf } from '../lib/knockout';
import { FormatSelect, type Choice } from './FormatSelect';

/** The format in the settings; greyed once round 1 is paired. */
export function FormatSetting({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const [choice, setChoice] = useState<Choice>(() => ({ format: formatOf(tournament), groups: tournament.knockout?.groups || 4, qualifiers: tournament.knockout?.qualifiers || 2 }));
  const change = (next: Choice) => {
    setChoice(next);
    void applyFormat((name, args) => run(name, args), index, next.format, next.groups, next.qualifiers);
  };
  return <FormatSelect t={t} choice={choice} disabled={tournament.rounds.length > 0 || !!tournament.teams} onChange={change} />;
}
