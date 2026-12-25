import { useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { change, clock, type Status } from '../../lib/shelf';
import { stale } from '../../lib/shelfState';
import { Btn } from '../../components/ui';
import { seatLines } from '../../lib/checker';
import type { Said } from './useShelf';

/** The copy of the format this program writes. */
const FORMAT = 1;

interface Props {
  t: Translate; index: number; tournament?: Tournament; status?: Status; said?: Said; redoKey: string;
  onRedo: () => void; onData: (all: Tournament[]) => void; onSettings: () => void; fail: (reason: string) => void;
}

/** What has to be known before working on: nothing here can be clicked away
 *  except the offer to archive. */
export function Banners({ t, index, tournament, status, said, redoKey, onRedo, onData, onSettings, fail }: Props) {
  const [later, setLater] = useState<string[]>([]);
  const [backupSeen, setBackupSeen] = useState(false);
  const act = (made: Promise<Tournament[]>) => void made.then(onData, (reason) => fail(String(reason)));
  const id = tournament?.id ?? '';
  const offer = tournament && !status?.readOnly && stale(tournament) && !later.includes(id);
  return (
    <>
      {tournament?.seats && (
        <div className="banner error seats" role="alert">
          {t('ckSeats')} {seatLines(t, tournament.players.map((p) => p.name), tournament.seats).join('; ')}
        </div>
      )}
      {tournament?.test && <p className="hint">{t('ckTestHint')}</p>}
      {status?.damaged && (
        <div className="banner error" role="alert">
          {t('damagedError', clock(status.damaged))}
          <Btn disabled={status.readOnly} onClick={() => act(invoke<Tournament[]>('recover'))}>{t('recoverSnapshot')}</Btn>
        </div>
      )}
      {status?.readOnly && (
        <div className="banner" role="status">
          <span>{t('readOnlyBanner')}</span>
          {status.savedAt > 0 && <small>{t('updatedAt', clock(status.savedAt))}</small>}
          <Btn onClick={() => void invoke('focus_other').catch(() => {})}>{t('switchWindow')}</Btn>
        </div>
      )}
      {tournament?.archived && (
        <div className="banner" role="status">
          {t('archivedBanner')}
          <Btn disabled={status?.readOnly} onClick={() => act(change({ archive: { index, archived: false } }))}>{t('unarchive')}</Btn>
        </div>
      )}
      {(tournament?.format ?? 0) > FORMAT && (
        <div className="banner" role="status">
          {t('newerBanner')}
          <Btn onClick={() => window.open('https://asonchess.com')}>{t('upgradeApp')}</Btn>
        </div>
      )}
      {offer && (
        <div className="banner" role="status">
          {t('archiveSuggestion')}
          <Btn onClick={() => act(change({ archive: { index, archived: true } }))}>{t('archive')}</Btn>
          <Btn variant="ghost" onClick={() => setLater([...later, id])}>{t('close')}</Btn>
        </div>
      )}
      {status?.backupFailed && !backupSeen && (
        <div className="banner" role="status">
          <Btn variant="ghost" onClick={() => { setBackupSeen(true); onSettings(); }}>{t('backupError')}</Btn>
        </div>
      )}
      {status?.unsaved && <p className="save-error" role="alert">{t('saveError')}</p>}
      {said && (
        <p className="said" role="status">
          {said.text}
          {said.redo && <Btn variant="ghost" onClick={onRedo}>{t('redoKey', redoKey)}</Btn>}
        </p>
      )}
    </>
  );
}

