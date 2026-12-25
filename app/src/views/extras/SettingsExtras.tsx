import type { Tournament } from '../../lib/api';
import type { Language, Translate } from '../../lib/i18n';
import { Collab } from './Collab';
import { Notify } from './Notify';
import { QualitySettings } from '../quality/Settings';

export function SettingsExtras(props: { t: Translate; language: Language; index: number; tournament: Tournament; onData: (all: Tournament[]) => void }) {
  return (
    <>
      <QualitySettings {...props} />
      <Notify {...props} />
      <Collab t={props.t} index={props.index} />
    </>
  );
}
