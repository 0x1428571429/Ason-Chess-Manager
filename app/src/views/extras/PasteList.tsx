import { useEffect, useRef, useState } from 'react';
import type { Translate } from '../../lib/i18n';
import { listCsv, readList } from '../../lib/pasteList';
import { Btn } from '../../components/ui';

/** Names typed or pasted a line each, shown as they will be added. */
export function PasteList({ t, entered, onAdd }: { t: Translate; entered: string[]; onAdd: (text: string) => Promise<boolean> }) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState('');
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => { if (open) dialog.current?.showModal(); }, [open]);
  const lines = readList(text, entered);
  const ready = lines.filter((l) => l.state === 'add').length;
  const add = async () => {
    if (await onAdd(listCsv(lines))) { setText(''); setOpen(false); }
  };
  return (
    <>
      <Btn onClick={() => setOpen(true)}>{t('psButton')}</Btn>
      {open && (
        <dialog ref={dialog} className="confirm" aria-label={t('psButton')} onClose={() => setOpen(false)}>
          <p>{t('psHint')}</p>
          <textarea rows={10} style={{ width: '100%' }} aria-label={t('psButton')} value={text} onChange={(e) => setText(e.target.value)} />
          <ul aria-live="polite" style={{ maxHeight: '30vh', overflow: 'auto' }}>
            {lines.map((l) => (
              <li key={l.line} data-state={l.state} style={{ color: l.state === 'bad' ? 'var(--danger)' : l.state === 'duplicate' ? 'var(--warning)' : undefined }}>
                {l.state === 'bad' ? `${t('psBad', l.line)}: ${l.name}` : [l.name, l.rating, l.club].filter(Boolean).join(' · ')}
                {l.state === 'duplicate' && ` — ${t('psDup')}`}
              </li>
            ))}
          </ul>
          <div>
            <Btn onClick={() => setOpen(false)}>{t('psCancel')}</Btn>
            <Btn variant="primary" disabled={!ready} onClick={() => void add()}>{t('psAdd', ready)}</Btn>
          </div>
        </dialog>
      )}
    </>
  );
}
