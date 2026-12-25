/** The two name columns of the players table and the mark on a spelling that
 *  could be read two ways (S33 1). */
import type { ReactNode } from 'react';
import type { Player } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { chineseName, latinSpelling } from '../lib/names';

export function doubtText(t: Translate, player: Player) {
  return (player.latinDoubt ?? []).map((d) => t('pinyinDoubt', d.hanzi, d.readings.join(t('pinyinOr')))).join(t('noteSeparator'));
}

/** `local` and `latin` are the cells' editors. */
export function NameCells({ t, player, local, latin, onSave }: {
  t: Translate; player: Player; local: (value: string) => ReactNode; latin: (value: string) => ReactNode; onSave: (player: Player) => void;
}) {
  const doubts = player.latinDoubt ?? [];
  return (
    <>
      <td>{local(chineseName(player))}</td>
      <td className={doubts.length ? 'unsure' : undefined} title={doubts.length ? doubtText(t, player) : undefined}>
        {latin(latinSpelling(player))}
        {doubts.map((doubt, i) => (
          <select key={doubt.hanzi} aria-label={`${t('pinyinPick', doubt.hanzi)} ${player.name}`} value="" title={doubtText(t, player)}
            onChange={(e) => onSave({ ...player, latinDoubt: doubts.map((d, j) => (j === i ? { ...d, chosen: e.target.value } : d)) })}>
            <option value="" disabled>{t('pinyinPick', doubt.hanzi)}</option>
            {doubt.readings.map((r) => <option key={r} value={r}>{r}</option>)}
          </select>
        ))}
      </td>
    </>
  );
}
