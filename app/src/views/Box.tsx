import { type ReactNode, useEffect, useRef } from 'react';
import { Btn } from '../components/ui';

/** A question with fields in it: Esc cancels, Enter in a field takes the first answer. */
export function Box({ title, children, cancel, onCancel, choices }: {
  title: string; children?: ReactNode; cancel: string; onCancel: () => void;
  choices: { label: string; disabled?: boolean; run: () => void }[];
}) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { (box.current?.querySelector<HTMLElement>('input, select') ?? box.current?.querySelector<HTMLElement>('button'))?.focus(); }, []);
  return (
    <div className="ask arrange-box">
      <div ref={box} role="alertdialog" aria-modal="true" aria-label={title} onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === 'Escape') onCancel();
        else if (e.key === 'Enter' && e.target instanceof HTMLInputElement && e.target.type !== 'radio' && choices[0] && !choices[0].disabled) choices[0].run();
      }}>
        <h2>{title}</h2>
        {children}
        <div className="row">
          <span className="spacer" />
          <Btn onClick={onCancel}>{cancel}</Btn>
          {choices.map((c, i) => <Btn key={c.label} variant={i ? 'secondary' : 'primary'} disabled={c.disabled} onClick={c.run}>{c.label}</Btn>)}
        </div>
      </div>
    </div>
  );
}
