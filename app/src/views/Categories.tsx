/** Age groups and categories (S09). Each change is put away at once. */
import { useState } from 'react';
import type { Categories as Settings, Category } from '../lib/api';
import { blankCategory, NO_CATEGORIES, useCategoryView } from '../lib/categories';
import type { Translate } from '../lib/i18n';
import { Btn } from '../components/ui';
import { CategoryBox } from './CategoryBox';
import type { ViewProps } from './Players';

/** A category's conditions, shortly. */
function rules(t: Translate, c: Category) {
  const range = (from: number | null, to: number | null) => `${from ?? ''}–${to ?? ''}`;
  return [
    (c.ageFrom !== null || c.ageTo !== null) && `${t('colAgeGroup')} ${range(c.ageFrom, c.ageTo)}`,
    (c.ratingFrom !== null || c.ratingTo !== null) && `${t('rating')} ${range(c.ratingFrom, c.ratingTo)}`,
    c.sex && t(c.sex === 'f' ? 'femaleOnly' : 'maleOnly'),
    c.types.join(', '), c.groups.join(', '), c.federations.join(', '), c.clubs.join(', '), (c.levels ?? []).join(', '), (c.grades ?? []).join(', '),
    c.unratedOnly && t('condUnrated'),
  ].filter(Boolean).join(' · ');
}

export function Categories({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const settings: Settings = { ...NO_CATEGORIES, ...tournament.categories };
  const view = useCategoryView(index, tournament.rounds.length, tournament);
  const [editing, setEditing] = useState<{ at: number; category: Category }>();
  const [listed, setListed] = useState(false);

  const put = (part: Partial<Settings>) => void run('set_categories', { index, categories: { ...settings, ...part } });
  const move = (at: number, by: number) => {
    const list = [...settings.list];
    [list[at], list[at + by]] = [list[at + by], list[at]];
    put({ list });
  };
  const generate = (made: Category[] = []) => {
    const had = new Set(settings.list.map((c) => c.name));
    put({ list: [...settings.list, ...made.filter((c) => !had.has(c.name))] });
  };
  const byAge = <Btn disabled={!view} onClick={() => generate(view?.generated)}>{t('generateByAge')}</Btn>;
  const missing = view?.missingBirth ?? [];

  return (
    <div className="settings categories" id="categories">
      <fieldset>
        <legend>{t('category')}</legend>
        <label>{t('ageReferenceDate')}
          <input type="date" key={view?.referenceDate} defaultValue={view?.referenceDate ?? ''}
            onBlur={(e) => { if (e.target.value !== (view?.referenceDate ?? '')) put({ referenceDate: e.target.value }); }} />
        </label>
        <label className="check"><input type="checkbox" checked={!settings.manualTypes} onChange={(e) => put({ manualTypes: !e.target.checked })} />{t('autoAgeGroups')}</label>
        {view && <p className="hint">{t('ageExample').replace('{date}', view.exampleBirth).replace('{group}', view.exampleGroup)}</p>}
        {!!missing.length && settings.list.some((c) => c.ageFrom !== null || c.ageTo !== null) && (
          <div className="row" role="status">
            <span>{t('missingBirthYear', missing.length)}</span>
            <Btn selected={listed} onClick={() => setListed(!listed)}>{t('viewList')}</Btn>
          </div>
        )}
        {listed && (
          <ul className="pick" aria-label={t('viewList')}>
            {missing.map((n) => <li key={n}>{n}. {tournament.players[n - 1]?.name}</li>)}
          </ul>
        )}
        {settings.list.length ? (
          <table>
            <thead><tr><th /><th>{t('name')}</th><th>{t('categoryRules')}</th><th>{t('categoryPeople')}</th><th /></tr></thead>
            <tbody>
              {settings.list.map((c, at) => {
                const count = view?.members[at]?.length;
                return (
                  <tr key={c.id}>
                    <td>
                      <Btn label={`${t('moveUp')} ${c.name}`} disabled={!at} onClick={() => move(at, -1)}>↑</Btn>
                      <Btn label={`${t('moveDown')} ${c.name}`} disabled={at === settings.list.length - 1} onClick={() => move(at, 1)}>↓</Btn>
                    </td>
                    <td>{c.name}{count === 0 && <span className="hint"> {t('nobody')}</span>}</td>
                    <td>{rules(t, c)}</td>
                    <td>{count ?? ''}</td>
                    <td>
                      <Btn label={`${t('edit')} ${c.name}`} onClick={() => setEditing({ at, category: c })}>{t('edit')}</Btn>
                      <Btn label={`${t('categoryDelete')} ${c.name}`} onClick={() => put({ list: settings.list.filter((other) => other.id !== c.id) })}>{t('categoryDelete')}</Btn>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        ) : <p>{t('noCategories')}</p>}
        <div className="row">
          <Btn onClick={() => setEditing({ at: settings.list.length, category: blankCategory() })}>{t('newCategory')}</Btn>
          {byAge}
          {!!view?.byGrade.length && <Btn onClick={() => generate(view.byGrade)}>{t('generateByGrade')}</Btn>}
        </div>
        <label>{t('levelList')}
          <input key={(settings.levelList ?? []).join()} defaultValue={(settings.levelList ?? []).join(', ')} placeholder={t('commaHint')}
            onBlur={(e) => put({ levelList: e.target.value.split(/[,，;；]/).map((level) => level.trim()).filter(Boolean) })} />
        </label>
      </fieldset>
      {editing && (
        <CategoryBox {...{ t, index, tournament, settings }} {...editing} onClose={() => setEditing(undefined)}
          onSave={(list) => { put({ list }); setEditing(undefined); }} />
      )}
    </div>
  );
}
