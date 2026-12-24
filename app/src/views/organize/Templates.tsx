import { useState } from 'react';
import type { Tournament } from '../../lib/api';
import { errorText, type Key, type Translate } from '../../lib/i18n';
import { parseTemplate, savedTemplates, shareTemplate, storeTemplates, takeTemplate, type Parts, type Template } from '../../lib/templates';
import { Btn } from '../../components/ui';
import { Window } from './Window';

const PARTS: [keyof Parts, Key][] = [['event', 'partEvent'], ['pairing', 'partPairing'], ['ties', 'partTies'], ['print', 'partPrint']];

/** 另存为模板: the settings of this event under a name. */
export function SaveTemplate({ t, index, tournament, onSaved, onClose }: { t: Translate; index: number; tournament: Tournament; onSaved: () => void; onClose: () => void }) {
  const [name, setName] = useState(tournament.name);
  const [parts, setParts] = useState<Parts>({ event: true, pairing: true, ties: true, print: true });
  const [error, setError] = useState('');
  const run = () => {
    if (!name.trim()) { setError('emptyName'); return; }
    void takeTemplate(index, name.trim(), parts).then((made) => {
      storeTemplates([...savedTemplates().filter((item) => item.name !== made.name), made]);
      onSaved();
    }, (e) => setError(String(e)));
  };
  return (
    <Window title={t('saveTemplateTitle')} onClose={onClose} onSubmit={run}>
      <label>{t('name')}<input autoFocus value={name} onChange={(e) => setName(e.target.value)} /></label>
      {PARTS.map(([part, label]) => (
        <label key={part} className="check"><input type="checkbox" checked={parts[part]} onChange={(e) => setParts({ ...parts, [part]: e.target.checked })} />{t(label)}</label>
      ))}
      {error && <p className="error" role="alert">{errorText(t, error)}</p>}
      <div className="actions">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn variant="primary" onClick={run}>{t('save')}</Btn>
      </div>
    </Window>
  );
}

/** 模板管理: the saved ones, in and out as .osmtpl files. */
export function Templates({ t, onClose }: { t: Translate; onClose: () => void }) {
  const [list, setList] = useState(savedTemplates);
  const [error, setError] = useState('');
  const keep = (next: Template[]) => { storeTemplates(next); setList(next); };
  const take = async (file: File) => {
    const found = parseTemplate(await file.text());
    if (!found) return setError('badFile');
    setError('');
    keep([...list.filter((item) => item.name !== found.name), found]);
  };
  return (
    <Window title={t('menuTemplates')} onClose={onClose} onSubmit={onClose}>
      <ul className="templates">
        {list.map((template) => (
          <li key={template.name}>
            <span>{template.name}</span>
            <Btn label={`${t('exportTemplate')} ${template.name}`} onClick={() => void shareTemplate(template).catch((e) => setError(String(e)))}>{t('exportTemplate')}</Btn>
            <Btn label={`${t('remove')} ${template.name}`} onClick={() => keep(list.filter((item) => item !== template))}>{t('remove')}</Btn>
          </li>
        ))}
      </ul>
      {error && <p className="error" role="alert">{errorText(t, error)}</p>}
      <div className="actions">
        <label className="file button button--sm button--secondary">{t('importTemplate')}
          <input type="file" accept=".osmtpl,.json" onChange={(e) => { const file = e.target.files?.[0]; e.target.value = ''; if (file) void take(file); }} />
        </label>
        <Btn variant="primary" onClick={onClose}>{t('cancel')}</Btn>
      </div>
    </Window>
  );
}
