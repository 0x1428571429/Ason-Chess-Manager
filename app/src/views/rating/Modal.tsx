import { useEffect, useRef, type ReactNode } from 'react';
import './rating.css';

/** The window the rating list screens open. */
export function Modal({ label, onClose, children }: { label: string; onClose: () => void; children: ReactNode }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => { if (!dialog.current?.open) dialog.current?.showModal(); }, []);
  return (
    <dialog ref={dialog} className="rating-window" data-help="ratings" aria-label={label} onClose={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <h2>{label}</h2>
      {children}
    </dialog>
  );
}

/** A button that asks for a file. */
export function FileButton({ label, accept, onFile }: { label: string; accept: string; onFile: (file: File) => void }) {
  return (
    <label className="file button button--sm button--secondary">{label}
      <input type="file" accept={accept} onChange={(e) => {
        const file = e.target.files?.[0];
        if (file) onFile(file);
        e.target.value = '';
      }} />
    </label>
  );
}
