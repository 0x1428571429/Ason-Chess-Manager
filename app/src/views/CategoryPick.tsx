/** Whom a list is printed for: everyone, one group, or for a ranking several categories at once. */
import type { Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import type { Catalog, List } from '../lib/print';

export function CategoryPick({ t, tournament, list, known, groupName, asked, value, onChange }: {
  t: Translate; tournament: Tournament; list: List; known?: Catalog; groupName: (value: string) => string;
  asked?: string; value: string; onChange: (value: string) => void;
}) {
  const categories = tournament.categories?.list ?? [];
  // A ranking prints its categories together, each under its name.
  const several = list === 'standings' && categories.length > 0;
  const ids = value.startsWith('category:') ? value.slice(9).split(',').filter(Boolean).map(Number) : [];
  const all = `category:${categories.map((c) => c.id).join(',')}`;
  const groups = (known?.groups ?? []).filter((g) => !several || !g.startsWith('category:'));
  const picking = several && value.startsWith('category:');
  return (
    <>
      <label>{t('category')}
        <select aria-label={t('category')} value={picking ? 'category:' : value}
          onChange={(e) => onChange(e.target.value === 'category:' ? all : e.target.value)}>
          <option value="">{t('everyone')}</option>
          {several && <option value="category:">{t('printCategories')}</option>}
          {!several && asked && !groups.includes(asked) && <option value={asked}>{groupName(asked)}</option>}
          {groups.map((g) => <option key={g} value={g}>{groupName(g)}</option>)}
        </select>
      </label>
      {picking && (
        <fieldset>
          <legend>{t('printCategories')}</legend>
          {categories.map((c) => (
            <label key={c.id}>
              <input type="checkbox" checked={ids.includes(c.id)}
                onChange={(e) => onChange(`category:${categories.filter((other) => (other.id === c.id ? e.target.checked : ids.includes(other.id))).map((other) => other.id).join(',')}`)} />
              {c.name}
            </label>
          ))}
        </fieldset>
      )}
    </>
  );
}
