// S34 4.4: the data checks in the event's settings. A prompt can only be made
// stricter; what already bars the way is not offered.
import { invoke, type Tournament } from '../../lib/api';
import type { Key, Translate } from '../../lib/i18n';
import { Btn } from '../../components/ui';

export const RAISABLE = ['p05', 'p08', 'p10', 'p11', 'p13', 'p15', 'p16', 'p20', 'p21', 'p22', 'p26', 'p27', 'p28', 'p30', 'p32', 'p33', 'p34', 'p35', 'p36', 'p37', 'p41', 'p46', 'p47', 'p48', 'p49', 'p50', 'p51'] as const;

const CODE = /^[A-Z]{1,4}$/;

export function QualitySettings({ t, index, tournament, onData }: { t: Translate; index: number; tournament: Tournament; onData: (all: Tournament[]) => void }) {
  const kept = tournament.office?.quality ?? {};
  const act = (value: Record<string, unknown>) => void invoke<Tournament[]>('quality_act', { index, act: value }).then(onData);
  const codes = [...new Set([...Object.keys(kept.groupNotes ?? {}), ...tournament.players.map((p) => p.group ?? '').filter((g) => CODE.test(g))])].sort();
  return (
    <fieldset className="settings quality-settings">
      <legend>{t('qcTitle')}</legend>
      <label>{t('qcKind')}
        <select value={kept.kind ?? ''} onChange={(e) => act({ do: 'kind', kind: e.target.value })}>
          <option value="">{t('qcKindReal')}</option>
          <option value="practice">{t('qcKindPractice')}</option>
          <option value="class">{t('qcKindClass')}</option>
          <option value="test">{t('qcKindTest')}</option>
        </select>
      </label>
      <label><input type="checkbox" checked={!!kept.pairs} onChange={(e) => act({ do: 'pairs', on: e.target.checked })} /> {t('qcPairs')}</label>
      <details>
        <summary>{t('qcLevels')}</summary>
        {RAISABLE.map((id) => (
          <label key={id}>
            <input type="checkbox" checked={kept.raised?.[id] === 'must'} onChange={(e) => act({ do: 'raise', id, level: e.target.checked ? 'must' : null })} /> {t(`qcN${id.slice(1)}` as Key)}
          </label>
        ))}
      </details>
      {codes.length > 0 && (
        <details open>
          <summary>{t('qcCodes')}</summary>
          {codes.map((code) => (
            <label key={code}>{code}
              <input aria-label={`${t('qcCodes')} ${code}`} defaultValue={kept.groupNotes?.[code] ?? ''} key={kept.groupNotes?.[code] ?? ''}
                onBlur={(e) => { if (e.target.value !== (kept.groupNotes?.[code] ?? '')) act({ do: 'groupNote', code, text: e.target.value }); }} />
            </label>
          ))}
        </details>
      )}
      <Btn type="button" onClick={() => act({ do: 'resetIgnored' })}>{t('qcReset')}</Btn>
    </fieldset>
  );
}
