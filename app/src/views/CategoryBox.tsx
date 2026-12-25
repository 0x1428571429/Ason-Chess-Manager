/** One category being written (S09): its conditions, and how many meet them now. */
import { useState } from 'react';
import type { Categories, Category, Tournament } from '../lib/api';
import { useCategoryView } from '../lib/categories';
import type { Key, Translate } from '../lib/i18n';
import { Box } from './Box';

const NUMBERS = [['ageFrom', 'condAgeFrom'], ['ageTo', 'condAgeTo'], ['ratingFrom', 'condRatingFrom'], ['ratingTo', 'condRatingTo']] as const;
const LISTS = [['types', 'smType'], ['groups', 'playerGroup'], ['federations', 'federation'], ['clubs', 'condClub'], ['levels', 'level'], ['grades', 'schoolGrade']] as const;

const split = (text: string) => text.split(/[,，;；]/).map((part) => part.trim()).filter(Boolean);

export function CategoryBox({ t, index, tournament, settings, at, category, onSave, onClose }: {
  t: Translate; index: number; tournament: Tournament; settings: Categories;
  /** Which one is being changed; one past the end for a new one. */
  at: number;
  category: Category;
  onSave: (list: Category[]) => void;
  onClose: () => void;
}) {
  const [draft, setDraft] = useState(category);
  // The text as typed, so that a comma can be typed at all.
  const [typed, setTyped] = useState(() => Object.fromEntries(LISTS.map(([field]) => [field, (category[field] ?? []).join(', ')])));
  const list = [...settings.list.slice(0, at), draft, ...settings.list.slice(at + 1)];
  const view = useCategoryView(index, tournament.rounds.length, tournament, { ...settings, list });
  const set = (part: Partial<Category>) => setDraft({ ...draft, ...part });
  const select = (label: Key, value: string, change: (value: string) => void, options: [string, Key][]) => (
    <label>{t(label)}
      <select value={value} onChange={(e) => change(e.target.value)}>
        {options.map(([option, name]) => <option key={option} value={option}>{t(name)}</option>)}
      </select>
    </label>
  );
  return (
    <Box title={category.id ? category.name : t('newCategory')} cancel={t('cancel')} onCancel={onClose}
      choices={[{ label: t('save'), disabled: !draft.name.trim(), run: () => onSave(list) }]}>
      <div className="settings">
        <label>{t('name')}<input value={draft.name} maxLength={60} onChange={(e) => set({ name: e.target.value })} /></label>
        {NUMBERS.map(([field, label]) => (
          <label key={field}>{t(label)}
            <input type="number" min={0} value={draft[field] ?? ''} onChange={(e) => set({ [field]: e.target.value === '' ? null : Number(e.target.value) })} />
          </label>
        ))}
        {select('sex', draft.sex, (sex) => set({ sex }), [['', 'anySex'], ['m', 'maleOnly'], ['f', 'femaleOnly']])}
        {LISTS.map(([field, label]) => (
          <label key={field}>{t(label)}
            <input value={typed[field]} placeholder={t('commaHint')}
              onChange={(e) => { setTyped({ ...typed, [field]: e.target.value }); set({ [field]: split(e.target.value) }); }} />
          </label>
        ))}
        <label className="check"><input type="checkbox" checked={draft.unratedOnly} onChange={(e) => set({ unratedOnly: e.target.checked })} />{t('condUnrated')}</label>
        <p className="hint" role="status">{view ? t('condPeople', view.members[at]?.length ?? 0) : t('updating')}</p>
      </div>
    </Box>
  );
}
