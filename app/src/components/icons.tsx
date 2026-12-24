import type { ReactNode } from 'react';

const Icon = ({ children }: { children: ReactNode }) => (
  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{children}</svg>
);
export const BoardIcon = () => <Icon><path d="M2.5 2.5h11v11h-11zM8 2.5v11M2.5 8h11" /><path d="M2.5 2.5H8V8H2.5zM8 8h5.5v5.5H8z" fill="currentColor" /></Icon>;
export const LockIcon = () => <Icon><rect x="3.5" y="7" width="9" height="6.5" rx="1.5" /><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" /></Icon>;
export const PlusIcon = () => <Icon><path d="M8 3v10M3 8h10" /></Icon>;
export const SidebarIcon = () => <Icon><rect x="2" y="3" width="12" height="10" rx="2" /><path d="M6 3v10" /></Icon>;
export const GearIcon = () => (
  <Icon><circle cx="8" cy="8" r="2.2" /><path d="M8 1.8v2M8 12.2v2M1.8 8h2M12.2 8h2M3.6 3.6 5 5M11 11l1.4 1.4M3.6 12.4 5 11M11 5l1.4-1.4" /></Icon>
);
export const UndoIcon = () => <Icon><path d="M6 3 3 6l3 3M3 6h6.5a3.5 3.5 0 0 1 0 7H7" /></Icon>;
export const RedoIcon = () => <Icon><path d="m10 3 3 3-3 3M13 6H6.5a3.5 3.5 0 0 0 0 7H9" /></Icon>;
