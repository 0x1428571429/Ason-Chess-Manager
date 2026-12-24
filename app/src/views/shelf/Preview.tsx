import type { Translate } from '../../lib/i18n';
import { differenceText, type Preview as Looked } from '../../lib/shelf';
import { Btn } from '../../components/ui';

const SHOWN = 100;

/** An earlier state beside the present one; looking changes nothing. */
export function Preview({ t, at, looked, onBack }: { t: Translate; at: string; looked: Looked; onBack: () => void }) {
  return (
    <section className="shelf-preview" aria-label={t('previewing', at)}>
      <p role="status">{t('previewing', at)}</p>
      <Btn onClick={onBack}>{t('backToCurrent')}</Btn>
      <h3>{t('differencesTitle')}</h3>
      {looked.differences.length === 0 && <p className="hint">{t('noDifferences')}</p>}
      <ul>
        {looked.differences.slice(0, SHOWN).map((d) => <li key={d.key}>{differenceText(t, d)}</li>)}
      </ul>
    </section>
  );
}
