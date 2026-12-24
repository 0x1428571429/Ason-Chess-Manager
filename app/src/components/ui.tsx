import { Button } from '@heroui/react';
import type { ReactNode } from 'react';

/** The one button of the app: HeroUI's, in the size a desktop window wants. */
export function Btn({ children, variant = 'secondary', selected, disabled, type = 'button', label, className, autoFocus, onClick }: {
  children: ReactNode;
  variant?: 'primary' | 'secondary' | 'tertiary' | 'ghost' | 'danger-soft';
  selected?: boolean;
  disabled?: boolean;
  type?: 'button' | 'submit';
  /** Spoken name, for a button that only shows a symbol. */
  label?: string;
  className?: string;
  /** Takes the keys when its window opens. */
  autoFocus?: boolean;
  onClick?: () => void;
}) {
  return (
    <Button size="sm" type={type} isDisabled={disabled} aria-label={label} aria-pressed={selected}
      variant={selected ? 'primary' : variant} className={className} autoFocus={autoFocus} onPress={onClick}>
      {children}
    </Button>
  );
}
