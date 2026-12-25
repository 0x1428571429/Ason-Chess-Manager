import type { Player, Tournament } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { Btn } from '../components/ui';

const TITLES = ['GM', 'IM', 'FM', 'CM', 'WGM', 'WIM', 'WFM', 'WCM'];

const FIELDS = [
  ['name', 'name', 'helpName'], ['rating', 'rating', 'helpRating'], ['nationalRating', 'nationalRating', 'helpNational'], ['fideId', 'fideId', 'helpFideId'],
  ['federation', 'federation', 'helpFederation'], ['club', 'club', 'helpClub'], ['birth', 'birth', 'helpBirth'], ['sex', 'sex', 'helpSex'],
  ['type', 'smType', 'helpType'], ['group', 'playerGroup', 'helpGroup'],
] as const satisfies readonly (readonly [keyof Player, Key, Key])[];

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
      // A rating typed here is a correction, and the one entered with.
      entryRating: whole('rating') === player.rating ? player.entryRating : null,
      name: text('name'), latinName: text('latinName'), title: text('title'), federation: text('federation'), club: text('club'),
      birth: text('birth'), sex: text('sex'), type: text('type'), group: text('group'), rating: whole('rating'), nationalRating: whole('nationalRating'), fideId: whole('fideId'),
      rankCorrection: whole('rankCorrection'), playoffPoints: whole('playoffPoints'),
      localName: text('chineseName'), level: text('level'), grade: text('grade'), mark: text('mark'), region: text('region'),
      tags: text('tags').split(/[,，;；]/).map((tag) => tag.trim()).filter(Boolean), fixedBoard: whole('fixedBoard') || null,
    });
  };
  // What a field is for shows on its question mark, and is read out with it.
  const named = (label: Key, help: Key) => <span>{t(label)} <span className="help" title={t(help)} /></span>;
  return (
    <form className="settings editor" onSubmit={(event) => { event.preventDefault(); save(event.currentTarget); }}>
      <strong>{number}. {player.name}</strong>
      {/* Only FIDE titles (S34 T-Q-16); a national category has its own field. */}
      <label>{named('title', 'helpTitle')}
        <select name="title" aria-description={t('helpTitle')} defaultValue={player.title}>
          {[...new Set(['', ...TITLES, player.title])].map((title) => <option key={title} value={title}>{title}</option>)}
        </select>
      </label>
      {FIELDS.map(([field, label, help]) => (
        <label key={field}>{named(label, help)}
          <input name={field} aria-description={t(help)} defaultValue={player[field] ?? ''} required={field === 'name'}
            {...(field === 'rating' || field === 'nationalRating' || field === 'fideId' ? { type: 'number', min: 0 } : {})}
              // A rating out of range is marked as it is typed (S34 P29).
              onChange={field === 'rating' || field === 'nationalRating' ? (e) => { const n = Number(e.target.value); e.target.setAttribute('aria-invalid', String(n !== 0 && (n < 100 || n > 3500))); } : undefined} />
        </label>
      ))}
      <label>{named('latinName', 'helpLatinName')}<input name="latinName" aria-description={t('helpLatinName')} defaultValue={player.latinName ?? ''} /></label>
      <label>{named('chineseName', 'helpChineseName')}<input name="chineseName" aria-description={t('helpChineseName')} defaultValue={player.localName ?? ''} /></label>
      <label>{named('level', 'helpLevel')}<input name="level" list="levels" aria-description={t('helpLevel')} defaultValue={player.level ?? ''} /></label>
      <label>{named('qcMark', 'qcMarkHelp')}<input name="mark" aria-description={t('qcMarkHelp')} defaultValue={player.mark ?? ''} /></label>
      <label>{named('qcRegion', 'qcRegionHelp')}<input name="region" aria-description={t('qcRegionHelp')} defaultValue={player.region ?? ''} /></label>
      <datalist id="levels">{(tournament.categories?.levelList ?? []).map((level) => <option key={level} value={level} />)}</datalist>
      <label>{named('schoolGrade', 'helpGrade')}<input name="grade" aria-description={t('helpGrade')} defaultValue={player.grade ?? ''} /></label>
      <label>{named('avoidTags', 'helpTags')}<input name="tags" aria-description={t('helpTags')} defaultValue={(player.tags ?? []).join(', ')} /></label>
      <label>{named('fixedBoard', 'helpFixedBoard')}<input name="fixedBoard" aria-description={t('helpFixedBoard')} type="number" min={1} max={999} defaultValue={player.fixedBoard ?? ''} /></label>
      <label>{named('tieMANUAL', 'helpCorrection')}<input name="rankCorrection" aria-description={t('helpCorrection')} type="number" step={1} defaultValue={player.rankCorrection ?? ''} /></label>
      <label>{named('tiePLAYOFF', 'helpPlayoff')}<input name="playoffPoints" aria-description={t('helpPlayoff')} type="number" step={0.5} min={0} defaultValue={player.playoffPoints ?? ''} /></label>
      <div className="toolbar">
        <Btn type="submit" variant="primary">{t('save')}</Btn>
        <Btn type="button" onClick={onClose}>{t('cancel')}</Btn>
        <Btn type="button" onClick={onAbsences}>{t('absences')}</Btn>
      </div>
    </form>
  );
}
