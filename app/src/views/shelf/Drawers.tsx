import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import type { Organizing } from '../organize/Organizing';
import { change } from '../../lib/shelf';
import { Btn } from '../../components/ui';
import { Bin } from './Bin';
import { Files } from './Files';
import { History } from './History';

export type Drawer = 'history' | 'files' | 'bin';

interface Props {
  t: Translate; open?: Drawer; all: Tournament[]; index: number; tournament?: Tournament; readOnly: boolean;
  onData: (all: Tournament[]) => void; onOpened: (all: Tournament[]) => void; onClose: () => void;
  onOrganize: (open: Organizing) => void;
}

/** The windows of S14 that lie over the page. */
export function Drawers({ t, open, all, index, tournament, readOnly, onData, onOpened, onClose, onOrganize }: Props) {
  if (open === 'history' && tournament) return <History {...{ t, index, tournament, onData, onClose }} locked={readOnly || !!tournament.archived} />;
  if (open === 'files') {
    return <Files {...{ t, index, tournament, onData, onClose, onOrganize }} locked={readOnly} onOpened={(next) => { onClose(); onOpened(next); }} />;
  }
  if (open === 'bin') return <Bin {...{ t, all, onData, onClose }} locked={readOnly} />;
  return null;
}

/** The buttons of the top bar that belong to it. */
export function ShelfButtons({ t, index, tournament, onOpen, onData, fail }: {
  t: Translate; index: number; tournament: Tournament; onOpen: (drawer: Drawer) => void; onData: (all: Tournament[]) => void; fail: (reason: string) => void;
}) {
  return (
    <>
      <Btn variant="ghost" onClick={() => onOpen('history')}>{t('historyTitle')}</Btn>
      {!tournament.archived && (
        <Btn variant="ghost" onClick={() => void change({ archive: { index, archived: true } }).then(onData, (e) => fail(String(e)))}>{t('archive')}</Btn>
      )}
    </>
  );
}
