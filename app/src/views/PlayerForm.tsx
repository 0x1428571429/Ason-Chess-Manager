import { useState } from 'react';
import type { ByeType, Player, Tournament } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from '../components/ui';

const FIELDS = [
  ['name', 'name'], ['title', 'title'], ['rating', 'rating'], ['fideId', 'fideId'],
  ['federation', 'federation'], ['club', 'club'], ['birth', 'birth'], ['sex', 'sex'],
] as const satisfies readonly (readonly [keyof Player, Key])[];

/** A player's details, and the coming rounds the player will miss. */
export function PlayerForm({ t, number, tournament, onSave, onClose }: {
  t: Translate;
  number: number;
  tournament: Tournament;
  onSave: (player: Player) => void;
  onClose: () => void;
}) {
  const player = tournament.players[number - 1];
  const [requested, setRequested] = useState(player.requested);
  const count = tournament.players.length;
  const rounds = tournament.system === 'swiss' || tournament.rounds.length
    ? tournament.roundsPlanned
    : (count - 1 + (count % 2)) * tournament.cycles;
  const coming = Array.from({ length: Math.max(0, rounds - tournament.rounds.length) }, (_, i) => tournament.rounds.length + i + 1);
  const save = (form: HTMLFormElement) => {
    const data = new FormData(form);
    const text = (key: string) => String(data.get(key)).trim();
    const whole = (key: string) => (text(key) ? Number(text(key)) : null);
    onSave({
      ...player,
      name: text('name'), title: text('title'), federation: text('federation'), club: text('club'),
      birth: text('birth'), sex: text('sex'), rating: whole('rating'), fideId: whole('fideId'), requested,
    });
  };
  const miss = (round: number, value: string) => {
    const next = { ...requested };
    delete next[String(round)];
    if (value) next[String(round)] = value as ByeType;
    setRequested(next);
  };
  return (
    <form className="settings editor" onSubmit={(event) => { event.preventDefault(); save(event.currentTarget); }}>
      <strong>{number}. {player.name}</strong>
      {FIELDS.map(([field, label]) => (
        <label key={field}>{t(label)}
          <input name={field} defaultValue={player[field] ?? ''} required={field === 'name'}
            {...(field === 'rating' || field === 'fideId' ? { type: 'number', min: 0 } : {})} />
        </label>
      ))}
      {coming.length > 0 && (
        <fieldset>
          <legend>{t('absences')}</legend>
          {coming.map((round) => (
            <label key={round}>{t('round', round)}
              <select value={requested[String(round)] ?? ''} onChange={(e) => miss(round, e.target.value)}>
                <option value="">{t('plays')}</option>
                {tournament.system === 'swiss' && <option value="half">{t('byeHalf')}</option>}
                {tournament.system === 'swiss' && <option value="full">{t('byeFull')}</option>}
                <option value="zero">{t('byeZero')}</option>
              </select>
            </label>
          ))}
          {Object.values(requested).includes('full') && <p>{t('fullByeNote')}</p>}
        </fieldset>
      )}
      <div className="toolbar">
        <Btn type="submit" variant="primary">{t('save')}</Btn>
        <Btn type="button" onClick={onClose}>{t('cancel')}</Btn>
      </div>
    </form>
  );
}
