import { useEffect, useState } from 'react';
import { invoke, type Categories, type Category, type CategoryView } from './api';

export const NO_CATEGORIES: Categories = { referenceDate: '', manualTypes: false, list: [] };

export const blankCategory = (): Category => ({
  id: 0, name: '', ageFrom: null, ageTo: null, ratingFrom: null, ratingTo: null,
  sex: '', types: [], groups: [], federations: [], clubs: [], levels: [], grades: [], unratedOnly: false,
});

/** Who is in each category after `rounds`; asked anew whenever `changed` does. */
export function useCategoryView(index: number, rounds: number, changed: unknown, draft?: Categories) {
  const [view, setView] = useState<CategoryView>();
  const asked = JSON.stringify(draft ?? null);
  useEffect(() => {
    let current = true;
    void invoke<CategoryView>('category_view', { index, draft: JSON.parse(asked) as Categories | null, rounds, year: new Date().getFullYear() })
      .then((made) => { if (current) setView(made); });
    return () => { current = false; };
  }, [index, rounds, changed, asked]);
  return view;
}
