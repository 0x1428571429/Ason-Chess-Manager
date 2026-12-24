import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { Copy } from './Copy';
import { Merge } from './Merge';
import { Split } from './Split';
import { SaveTemplate, Templates } from './Templates';

export type Organizing = 'copy' | 'split' | 'merge' | 'templates' | 'saveTemplate';

interface Props {
  t: Translate; open?: Organizing; all: Tournament[]; index: number;
  onData: (all: Tournament[]) => void; onOpened: (all: Tournament[]) => void; onSaved: () => void; onClose: () => void;
}

/** The windows of S11 that the menu and the settings open. */
export function OrganizeWindows({ t, open, all, index, onData, onOpened, onSaved, onClose }: Props) {
  const tournament = all[index];
  const opened = (next: Tournament[]) => { onClose(); onOpened(next); };
  if (open === 'copy') return <Copy {...{ t, index, all, onClose }} onOpened={opened} />;
  if (open === 'merge') return <Merge {...{ t, all, onClose }} onOpened={opened} />;
  if (open === 'templates') return <Templates {...{ t, onClose }} />;
  if (!tournament) return null;
  if (open === 'split') return <Split {...{ t, index, tournament, onData, onClose }} />;
  if (open === 'saveTemplate') return <SaveTemplate {...{ t, index, tournament, onSaved, onClose }} />;
  return null;
}
