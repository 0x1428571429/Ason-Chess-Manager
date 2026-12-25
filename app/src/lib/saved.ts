// Every command that makes a file answers with where it went (S32 T-C-20).
/** The commands that write a file. */
export const SAVES = ['export', 'save_file', 'save_card'];

type Listener = (path: string) => void;
const listeners = new Set<Listener>();
export function onSaved(listener: Listener) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}
export function saved(command: string, path: unknown) {
  if (SAVES.includes(command) && typeof path === 'string') listeners.forEach((tell) => tell(path));
}
