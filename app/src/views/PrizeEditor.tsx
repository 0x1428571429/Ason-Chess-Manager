import { useState, type KeyboardEvent } from 'react';
import type { Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { bulk, categoryChoices, categoryName, CURRENCIES, money, OVERALL, totalOf, type ConflictRule, type Prize, type PrizeTable, type SplitMode } from '../lib/prizes';
import { Btn } from '../components/ui';

/** Amounts are typed as text, so that "0." can be on its way to "0.5". */
function Amount({ value, onChange, ...rest }: { value: number; onChange: (value: number) => void; 'aria-label': string; 'data-cell': string }) {
  const [text, setText] = useState(value ? money(value) : '');
  const typed = Number(text) || 0;
  return (
    <input {...rest} inputMode="decimal" value={typed === value ? text : money(value)}
      onChange={(e) => { if (/^\d*\.?\d{0,2}$/.test(e.target.value)) { setText(e.target.value); onChange(Number(e.target.value) || 0); } }} />
  );
}

/** Enter goes down a row, Tab across as it always does, Esc takes the typing back. */
function useCells(addRow: () => void) {
  const [before, setBefore] = useState<{ cell: string; prizes: Prize[] }>();
  return {
    focus: (cell: string, prizes: Prize[]) => setBefore({ cell, prizes }),
    keys: (restore: (prizes: Prize[]) => void) => (e: KeyboardEvent<HTMLInputElement>) => {
      const input = e.currentTarget;
      if (e.key === 'Escape' && before && before.cell === input.dataset.cell) restore(before.prizes);
      if (e.key !== 'Enter') return;
      e.preventDefault();
      const [row, column] = input.dataset.cell!.split(':').map(Number);
      const next = () => input.closest('table')?.querySelector<HTMLInputElement>(`[data-cell="${row + 1}:${column}"]`);
      const found = next();
      if (found) found.focus();
      else {
        addRow();
        requestAnimationFrame(() => next()?.focus());
      }
    },
  };
}

export function PrizeEditor({ t, tournament, table, onChange, excluded, onExcluded }: {
  t: Translate; tournament: Tournament; table: PrizeTable; onChange: (table: PrizeTable) => void;
  excluded: number[]; onExcluded: (numbers: number[]) => void;
}) {
  const [category, setCategory] = useState(table.prizes[0]?.category ?? OVERALL);
  const [filling, setFilling] = useState<string>();
  const [wrong, setWrong] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const [find, setFind] = useState('');
  const set = (change: Partial<PrizeTable>) => onChange({ ...table, ...change });
  const rows = table.prizes.filter((p) => p.category === category);
  const nextId = () => Math.max(0, ...table.prizes.map((p) => p.id)) + 1;
  const add = () => set({ prizes: [...table.prizes, { id: nextId(), category, place: Math.max(0, ...rows.map((p) => p.place)) + 1, amount: 0, label: '', nonCash: false }] });
  const edit = (id: number, change: Partial<Prize>) => set({ prizes: table.prizes.map((p) => (p.id === id ? { ...p, ...change } : p)) });
  const cells = useCells(add);
  const cell = (row: number, column: number) => ({
    'data-cell': `${row}:${column}`,
    onFocus: () => cells.focus(`${row}:${column}`, table.prizes),
    onKeyDown: cells.keys((prizes) => set({ prizes })),
  });
  const fill = () => {
    const places = bulk(filling ?? '');
    setWrong(!places);
    if (!places) return;
    let id = nextId();
    const kept = table.prizes.filter((p) => p.category !== category || p.nonCash || !places.some((n) => n.place === p.place));
    set({ prizes: [...kept, ...places.map((n) => ({ id: id++, category, place: n.place, amount: n.amount, label: '', nonCash: false }))] });
    setFilling(undefined);
  };
  const found = find.trim().toLowerCase();
  // S33, youth events: places 1 to 3 in every school year that has none yet.
  const grades = [...new Set(tournament.players.map((p) => p.grade?.trim() ?? '').filter(Boolean))].sort().filter((g) => !table.prizes.some((p) => p.category === `grade:${g}`));
  const perGrade = () => {
    let id = nextId();
    set({ prizes: [...table.prizes, ...grades.flatMap((g) => [1, 2, 3].map((place) => ({ id: id++, category: `grade:${g}`, place, amount: 0, label: '', nonCash: true })))] });
  };
  return (
    <div className="prize-editor">
      <label>{t('prizeCurrency')}
        <select value={table.currency} onChange={(e) => set({ currency: e.target.value })}>
          {[...new Set([...CURRENCIES, table.currency])].map((code) => <option key={code}>{code}</option>)}
        </select>
      </label>
      <div className="prize-modes" role="radiogroup" aria-label={t('prizeSplitTitle')}>
        <span>{t('prizeSplitTitle')}</span>
        {(['noSplit', 'splitEqual', 'hort'] as SplitMode[]).map((mode) => (
          <label className="check" key={mode}>
            <input type="radio" name="prizeSplit" checked={table.splitMode === mode} onChange={() => set({ splitMode: mode })} />
            {mode === 'noSplit' ? t('prizeNoSplit') : mode === 'splitEqual' ? t('prizeSplitEqual') : t('prizeHortMode')}
          </label>
        ))}
      </div>
      {table.splitMode === 'hort' && (
        <label>{t('prizeHortShare')}
          <input type="number" min={0} max={100} value={Math.round(table.hortShare * 100)}
            onChange={(e) => set({ hortShare: Math.min(100, Math.max(0, Number(e.target.value))) / 100 })} />
        </label>
      )}
      <label className="check"><input type="checkbox" checked={table.onePrizePerPlayer} onChange={(e) => set({ onePrizePerPlayer: e.target.checked })} />{t('prizeOnePerPlayer')}</label>
      <label>{t('prizeConflict')}
        <select value={table.conflictRule} disabled={!table.onePrizePerPlayer} onChange={(e) => set({ conflictRule: e.target.value as ConflictRule })}>
          <option value="higherValue">{t('prizeHigher')}</option>
          <option value="mainFirst">{t('prizeMainFirst')}</option>
          <option value="categoryFirst">{t('prizeCategoryFirst')}</option>
        </select>
      </label>
      <label>{t('prizeRoundTo')}
        <select value={table.roundTo} onChange={(e) => set({ roundTo: Number(e.target.value) })}>
          {[10, 1, 0.01].map((unit) => <option key={unit} value={unit}>{unit}</option>)}
        </select>
      </label>
      <label>{t('prizeCategory')}
        <select value={category} onChange={(e) => setCategory(e.target.value)}>
          {categoryChoices(tournament, table).map((c) => <option key={c} value={c}>{categoryName(t, c)}</option>)}
        </select>
      </label>
      <table className="prize-rows">
        <thead><tr><th>{t('prizePlaceColumn')}</th><th>{t('colAmount')}</th><th>{t('colNote')}</th><th>{t('prizeNonCash')}</th><th /></tr></thead>
        <tbody>
          {rows.map((prize, row) => (
            <tr key={prize.id}>
              <td><input {...cell(row, 0)} inputMode="numeric" aria-label={`${t('prizePlaceColumn')} ${row + 1}`} value={prize.place || ''}
                onChange={(e) => edit(prize.id, { place: Math.min(9999, Number(e.target.value.replace(/\D/g, ''))) })} /></td>
              <td><Amount {...cell(row, 1)} aria-label={`${t('colAmount')} ${row + 1}`} value={prize.amount} onChange={(amount) => edit(prize.id, { amount })} /></td>
              <td><input {...cell(row, 2)} maxLength={60} aria-label={`${t('colNote')} ${row + 1}`} value={prize.label} onChange={(e) => edit(prize.id, { label: e.target.value })} /></td>
              <td><input type="checkbox" aria-label={`${t('prizeNonCash')} ${row + 1}`} checked={prize.nonCash} onChange={(e) => edit(prize.id, { nonCash: e.target.checked })} /></td>
              <td><Btn label={`${t('remove')} ${row + 1}`} onClick={() => set({ prizes: table.prizes.filter((p) => p.id !== prize.id) })}>×</Btn></td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="row">
        <Btn onClick={add}>{t('prizeAddRow')}</Btn>
        {grades.length > 0 && <Btn onClick={perGrade}>{t('prizePerGrade')}</Btn>}
        <Btn onClick={() => { setFilling(''); setWrong(false); }}>{t('prizeBulk')}</Btn>
      </div>
      {filling !== undefined && (
        <div className="row">
          <input autoFocus aria-label={t('prizeBulk')} placeholder="1-10: 8000 5000 3000 2000 1500 1000 800 600 500 400" value={filling}
            onChange={(e) => setFilling(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') { e.preventDefault(); fill(); }
              if (e.key === 'Escape') setFilling(undefined);
            }} />
          <Btn onClick={fill}>{t('prizeBulkApply')}</Btn>
          {wrong && <span className="note" role="alert">{t('prizeBulkBad')}</span>}
        </div>
      )}
      <p>{t('prizeTotal', money(totalOf(rows)), table.currency, money(totalOf(table.prizes)))}</p>
      <div className="row">
        <span>{t('prizeExcludedTitle')}</span>
        <Btn onClick={() => { setChoosing(true); setFind(''); }}>{t('prizeChoose')}</Btn>
        <span className="hint">{excluded.map((n) => tournament.players[n - 1]?.name).join(', ')}</span>
      </div>
      {choosing && (
        <div className="ask">
          <div role="dialog" aria-modal="true" aria-label={t('prizeExcludedTitle')} onKeyDown={(e) => { if (e.key === 'Escape') setChoosing(false); }}>
            <h2>{t('prizeExcludedTitle')}</h2>
            <input type="search" autoFocus aria-label={t('name')} value={find} onChange={(e) => setFind(e.target.value)}
              onKeyDown={(e) => { if (e.key === 'Enter') e.preventDefault(); }} />
            <div className="scroll">
              {tournament.players.map((p, i) => (!found || p.name.toLowerCase().includes(found)) && (
                <label className="check" key={i}>
                  <input type="checkbox" checked={excluded.includes(i + 1)}
                    onChange={(e) => onExcluded(e.target.checked ? [...excluded, i + 1].sort((a, b) => a - b) : excluded.filter((n) => n !== i + 1))} />
                  {i + 1}. {p.name}
                </label>
              ))}
            </div>
            <div className="row"><span className="spacer" /><Btn onClick={() => setChoosing(false)}>{t('back')}</Btn></div>
          </div>
        </div>
      )}
    </div>
  );
}
