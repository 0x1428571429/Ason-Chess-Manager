import { Fragment, useEffect, useState, type ReactNode } from 'react';
import type { Tournament } from '../lib/api';
import type { Language, Translate } from '../lib/i18n';
import { make, save, type List } from '../lib/print';
import { Btn } from '../components/ui';

/** What the core answers when asked for a list as JSON. */
interface Sheet { subtitle: string; columns: { key: string; label: string; numeric: boolean }[]; rows: (string | number)[][]; notes: string[]; empty: string | null }

const COLUMNS = ['rank', 'name', 'points', 'prize', 'amount', 'note', 'derivation'];

/** Who gets what after a round, with the reckoning behind each line. */
export function PrizeList({ t, index, tournament, language, after, rounds, toggle, onPrint, onSettings, fail }: {
  t: Translate; index: number; tournament: Tournament; language: Language; after: number; rounds: ReactNode; toggle: ReactNode;
  onPrint: (list: List, round?: number) => void; onSettings: () => void; fail: (code: string) => void;
}) {
  const [sheet, setSheet] = useState<Sheet>();
  const [opened, setOpened] = useState<number>();
  const [saved, setSaved] = useState('');
  useEffect(() => {
    let current = true;
    void make(index, tournament, t, language, [{ list: 'prizeList', round: after, columns: COLUMNS }], 'json')
      .then((made) => { if (current) { setSheet((JSON.parse(made.text) as Sheet[])[0]); setOpened(undefined); } })
      .catch((e) => fail(String(e)));
    return () => { current = false; };
    // `t` is made anew on every render; the language stands for it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [after, index, tournament, language]);
  const excel = () => void make(index, tournament, t, language, [{ list: 'prizeList', round: after }], 'xlsx')
    .then((made) => save(`${tournament.name} ${t('listPrizeList')}`, made))
    .then(setSaved)
    .catch((e) => fail(String(e)));
  const shown = sheet?.columns.filter((c) => c.key !== 'derivation') ?? [];
  const at = (key: string) => sheet!.columns.findIndex((c) => c.key === key);
  const provisional = after < Math.max(1, tournament.roundsPlanned);
  return (
    <>
      <div className="toolbar">
        {toggle}
        {rounds}
        <span className="spacer" />
        <Btn onClick={() => onPrint('prizeList', after)}>{t('print')}</Btn>
        <Btn onClick={excel}>{t('prizeExport')}</Btn>
      </div>
      {saved && <p className="hint" role="status">{saved}</p>}
      {sheet?.empty && (
        <div className="row">
          <p>{sheet.empty}</p>
          <Btn variant="primary" onClick={onSettings}>{t('prizeGoSet')}</Btn>
        </div>
      )}
      {sheet && !sheet.empty && (
        <>
          <p className={provisional ? 'hint' : undefined}>{sheet.subtitle}</p>
          <table>
            <thead><tr>{shown.map((c) => <th key={c.key}>{c.label}</th>)}</tr></thead>
            <tbody>
              {sheet.rows.map((row, i) => (
                <Fragment key={i}>
                  <tr>
                    {shown.map((c) => (
                      <td key={c.key}>
                        {c.key === 'note'
                          ? <button type="button" className="value" aria-expanded={opened === i} onClick={() => setOpened(opened === i ? undefined : i)}>{row[at('note')] || '…'}</button>
                          : row[at(c.key)]}
                      </td>
                    ))}
                  </tr>
                  {opened === i && <tr><td colSpan={shown.length} className="derivation">{row[at('derivation')]}</td></tr>}
                </Fragment>
              ))}
            </tbody>
          </table>
          {sheet.notes.map((note) => <p className="hint" key={note}>{note}</p>)}
        </>
      )}
    </>
  );
}
