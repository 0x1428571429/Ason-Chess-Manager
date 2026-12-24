import { useEffect, useEffectEvent, type ReactNode } from 'react';

/** A window of the app's own over the page, closed by Escape. */
export function Modal({ title, onClose, onKey, children }: { title: string; onClose: () => void; onKey?: (event: KeyboardEvent) => boolean; children: ReactNode }) {
  const press = useEffectEvent((event: KeyboardEvent) => {
    if (onKey?.(event)) { event.preventDefault(); return; }
    if (event.key !== 'Escape') return;
    event.preventDefault();
    onClose();
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => press(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);
  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={title}>
        <h2>{title}</h2>
        {children}
      </div>
    </div>
  );
}
