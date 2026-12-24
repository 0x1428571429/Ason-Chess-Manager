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
      name: text('name'), latinName: text('latinName'), title: text('title'), federation: text('federation'), club: text('club'),
      birth: text('birth'), sex: text('sex'), rating: whole('rating'), fideId: whole('fideId'),
      rankCorrection: whole('rankCorrection'), playoffPoints: whole('playoffPoints'),
      tags: text('tags').split(/[,，;；]/).map((tag) => tag.trim()).filter(Boolean), fixedBoard: whole('fixedBoard') || null,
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
      <label>{t('latinName')}<input name="latinName" defaultValue={player.latinName ?? ''} /></label>
      <label>{t('avoidTags')}<input name="tags" defaultValue={(player.tags ?? []).join(', ')} /></label>
      <label>{t('fixedBoard')}<input name="fixedBoard" type="number" min={1} max={999} defaultValue={player.fixedBoard ?? ''} /></label>
      <label>{t('tieMANUAL')}<input name="rankCorrection" type="number" step={1} defaultValue={player.rankCorrection ?? ''} /></label>
      <label>{t('tiePLAYOFF')}<input name="playoffPoints" type="number" step={0.5} min={0} defaultValue={player.playoffPoints ?? ''} /></label>
      <div className="toolbar">
        <Btn type="submit" variant="primary">{t('save')}</Btn>
        <Btn type="button" onClick={onClose}>{t('cancel')}</Btn>
        <Btn type="button" onClick={onAbsences}>{t('absences')}</Btn>
      </div>
    </form>
  );
}
