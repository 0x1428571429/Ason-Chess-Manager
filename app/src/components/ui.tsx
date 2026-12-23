import { Button } from '@heroui/react';
import type { ReactNode } from 'react';

/** The one button of the app: HeroUI's, in the size a desktop window wants. */
export function Btn({ children, variant = 'secondary', selected, disabled, type = 'button', label, className, onClick }: {
  children: ReactNode;
  variant?: 'primary' | 'secondary' | 'tertiary' | 'ghost' | 'danger-soft';
  selected?: boolean;
  disabled?: boolean;
  type?: 'button' | 'submit';
  /** Spoken name, for a button that only shows a symbol. */
  label?: string;
  className?: string;
  onClick?: () => void;
}) {
  return (
    <Button size="sm" type={type} isDisabled={disabled} aria-label={label} aria-pressed={selected}
      variant={selected ? 'primary' : variant} className={className} onPress={onClick}>
      {children}
    </Button>
  );
}
