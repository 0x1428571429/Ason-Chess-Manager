import type { Tournament } from '../../lib/api';
import type { Language, Translate } from '../../lib/i18n';
import { Collab } from './Collab';
import { Notify } from './Notify';

export function SettingsExtras(props: { t: Translate; language: Language; index: number; tournament: Tournament; onData: (all: Tournament[]) => void }) {
  return (
    <>
      <Notify {...props} />
      <Collab t={props.t} index={props.index} />
    </>
  );
}
