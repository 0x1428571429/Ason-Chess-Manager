import { useEffect, useRef, useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { read, type Answer } from '../../lib/office';
import { pictures, toPng, type Row } from '../../lib/shareImage';
import { Btn } from '../../components/ui';

type Status = Answer & { link?: string; remote?: { round: number } | null };

/** The published round as pictures with its public link. */
export function Share({ t, index, tournament, onClose }: { t: Translate; index: number; tournament: Tournament; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [made, setMade] = useState<{ rows: Row[]; round: number; qr: string; link: string } | null>();
  const [saved, setSaved] = useState<string[]>([]);
  useEffect(() => {
    dialog.current?.showModal();
    void (async () => {
      const status = await read<Status>(index, { op: 'status' });
      const round = status.remote?.round ?? 0;
      const link = status.link;
      if (!round || !link || !tournament.rounds[round - 1]) return setMade(null);
      const name = (n: number | null) => (n ? tournament.players[n - 1]?.name ?? '' : '');
      const rows = tournament.rounds[round - 1]!.boards.map((b, i) => ({ board: i + 1, white: name(b.white), black: name(b.black) }));
      const qr = await invoke<string>('qr_code', { text: link });
      setMade({ link, rows, round, qr });
    })().catch(() => setMade(null));
  }, [index, tournament]);
  const shown = made ? pictures(tournament.name, t('nfRound', made.round), made.rows, made.link, made.qr) : [];
  const save = async () => {
    const paths: string[] = [];
    for (const [i, picture] of shown.entries()) {
      const bytes = Array.from(await toPng(picture));
      paths.push(await invoke<string>('save_card', { name: `${tournament.name}-${i + 1}`, extension: 'png', bytes }));
    }
    setSaved(paths.filter(Boolean));
  };
  return (
    <dialog ref={dialog} className="confirm" aria-label={t('shareRound')} onClose={onClose}>
      <h2>{t('shareRound')}</h2>
      {made === null && <p>{t('nfNeedPublish')}</p>}
      {made && (
        <>
          <p><a href={made.link}>{made.link}</a></p>
          <div style={{ maxHeight: '50vh', overflow: 'auto' }}>
            {shown.map((p, i) => <img key={i} alt={`${i + 1}/${shown.length}`} width="100%" src={`data:image/svg+xml;utf8,${encodeURIComponent(p.svg)}`} />)}
          </div>
          {saved.map((path) => <p key={path}>{path}</p>)}
        </>
      )}
      <div>
        <Btn onClick={onClose}>{t('psCancel')}</Btn>
        {made && <Btn variant="primary" onClick={() => void save()}>{t('shareSave', shown.length)}</Btn>}
      </div>
    </dialog>
  );
}
