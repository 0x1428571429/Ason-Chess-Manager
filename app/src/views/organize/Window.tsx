import type { ReactNode } from 'react';

/** A window in the middle of the page; Escape closes it. */
export function Window({ title, onClose, onSubmit, children }: { title: string; onClose: () => void; onSubmit: () => void; children: ReactNode }) {
  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={title} onKeyDown={(e) => {
        // The page behind has keys of its own.
        e.stopPropagation();
        if (e.key === 'Escape') onClose();
      }}>
        <h2>{title}</h2>
        <form className="settings" onSubmit={(e) => { e.preventDefault(); onSubmit(); }}>{children}</form>
      </div>
    </div>
  );
}
