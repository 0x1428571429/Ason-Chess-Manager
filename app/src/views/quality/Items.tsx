import { useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { buttons, sentence, type Do, type Finding } from '../../lib/quality';
import { Btn } from '../../components/ui';

/** What the buttons of a finding need from the window around them. */
export interface Hands {
  index: number;
  onData: (all: Tournament[]) => void;
  go: (tab: 'settings' | 'players' | 'pairings', players?: number[]) => void;
  ratings: () => void;
  fail: (reason: string) => void;
  adopt?: (number: string) => void;
  retitle?: () => void;
}

export async function perform(what: Do, { index, onData, go, ratings, adopt, retitle }: Hands) {
  if ('act' in what) onData(await invoke<Tournament[]>('quality_act', { index, act: what.act }));
  else if ('sections' in what) onData(await invoke<Tournament[]>('quality_sections', { index, names: what.sections }));
  else if ('command' in what) onData(await invoke<Tournament[]>(what.command, what.command === 'undo' ? {} : { index, ...what.args }));
  else if ('go' in what) go(what.go, what.players);
  else if ('adopt' in what) adopt?.(what.adopt);
  else if ('retitle' in what) retitle?.();
  else ratings();
}

const MARKS = { must: ['✕', 'qcMust'], should: ['!', 'qcShould'], note: ['i', 'qcNote'] } as const;

/** One finding a line: what it is, and its buttons. */
export function Items({ t, tournament, list, hands, focus, done }: {
  t: Translate; tournament: Tournament; list: Finding[]; hands: Hands; focus?: boolean; done: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const press = (what: Do) => {
    setBusy(true);
    void perform(what, hands).catch((reason) => hands.fail(String(reason))).finally(() => { setBusy(false); done(); });
  };
  return (
    <ul className="quality-list">
      {list.map((f, place) => (
        <li key={`${f.id} ${f.keys.join()} ${f.players.join()} ${place}`} data-finding={f.id} className={f.level}>
          <span aria-label={t(MARKS[f.level][1])} role="img">{MARKS[f.level][0]}</span>
          <span>{sentence(t, f, tournament)}</span>
          {buttons(t, f, tournament).map((b, i) => (
            <Btn key={b.label} autoFocus={focus && place === 0 && i === 0} disabled={busy} onClick={() => press(b.do)}>{b.label}</Btn>
          ))}
        </li>
      ))}
    </ul>
  );
}
