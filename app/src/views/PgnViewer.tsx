import { useEffect, useRef, useState } from 'react';
import { invoke } from '../lib/api';
import type { Translate } from '../lib/i18n';
import type { Score } from '../lib/replay';
import { Replay } from '../components/Replay';
import { Btn } from '../components/ui';

export function PgnViewer({ t, index, round, board, onClose }: { t: Translate; index: number; round: number; board: number; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [game, setGame] = useState<Score | null>(null);
  useEffect(() => dialog.current?.showModal(), []);
  useEffect(() => { void invoke<Score | null>('pgn_view', { index, round, board }).then(setGame); }, [index, round, board]);
  return (
    <dialog ref={dialog} className="confirm pgn-dialog" aria-label={t('pgnView')} onClose={onClose}>
      {game && (
        <>
          <h2>{game.white} – {game.black}</h2>
          <Replay game={game} labels={{ first: t('pgnFirst'), previous: t('pgnPrevious'), next: t('pgnNext'), last: t('pgnLast') }} />
        </>
      )}
      <div><Btn onClick={onClose}>{t('close')}</Btn></div>
    </dialog>
  );
}
