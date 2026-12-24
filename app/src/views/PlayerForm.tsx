import type { Player, Tournament } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from '../components/ui';

const FIELDS = [
  ['name', 'name'], ['title', 'title'], ['rating', 'rating'], ['fideId', 'fideId'],
  ['federation', 'federation'], ['club', 'club'], ['birth', 'birth'], ['sex', 'sex'],
] as const satisfies readonly (readonly [keyof Player, Key])[];

/** A player's details; rounds missed are set in their own window. */
export function PlayerForm({ t, number, tournament, onSave, onClose, onAbsences }: {
  t: Translate;
  number: number;
  tournament: Tournament;
  onSave: (player: Player) => void;
  onClose: () => void;
  onAbsences: () => void;
}) {
  const player = tournament.players[number - 1];
  const save = (form: HTMLFormElement) => {
    const data = new FormData(form);
    const text = (key: string) => String(data.get(key)).trim();
    const whole = (key: string) => (text(key) ? Number(text(key)) : null);
    onSave({
      ...player,
      name: text('name'), title: text('title'), federation: text('federation'), club: text('club'),
      birth: text('birth'), sex: text('sex'), rating: whole('rating'), fideId: whole('fideId'),
    });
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
      <div className="toolbar">
        <Btn type="submit" variant="primary">{t('save')}</Btn>
        <Btn type="button" onClick={onClose}>{t('cancel')}</Btn>
        <Btn type="button" onClick={onAbsences}>{t('absences')}</Btn>
      </div>
    </form>
  );
}
