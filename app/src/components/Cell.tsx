import { useRef } from 'react';

export type Move = 'down' | 'left' | 'right';

/** A table value edited where it stands, as in a spreadsheet: Enter saves and
 *  goes down, Tab goes sideways, Escape leaves it as it was. */
export function Cell({ value, label, numeric, open, onOpen, onDone }: {
  value: string;
  label: string;
  numeric?: boolean;
  open: boolean;
  onOpen: () => void;
  /** `next` is null when nothing is to be saved. */
  onDone: (next: string | null, move?: Move) => void;
}) {
  // Enter closes the field and then the browser reports it blurred.
  const closed = useRef(false);
  if (!open) {
    return <button type="button" className="cell" title={label} onClick={() => { closed.current = false; onOpen(); }}>{value || '—'}</button>;
  }
  const done = (next: string | null, move?: Move) => {
    if (closed.current) return;
    closed.current = true;
    onDone(next === value ? null : next, move);
  };
  return (
    <input className="cell" autoFocus aria-label={label} defaultValue={value} inputMode={numeric ? 'numeric' : undefined}
      size={Math.max(value.replace(/[\u2E80-\u9FFF]/g, "xx").length + 1, 5)}
      onFocus={(e) => { closed.current = false; e.target.select(); }}
      onBlur={(e) => done(e.target.value)}
      onKeyDown={(e) => {
        // The Enter that accepts an input method's candidate is not ours.
        if (e.nativeEvent.isComposing) return;
        const move = e.key === 'Enter' ? 'down' : e.key === 'Tab' ? (e.shiftKey ? 'left' : 'right') : undefined;
        if (move) { e.preventDefault(); done(e.currentTarget.value, move); }
        else if (e.key === 'Escape') done(null);
      }} />
  );
}
