// The file just made: its name, and on the desktop the way to its folder.
import { useEffect, useState } from 'react';
import { Btn } from '../components/ui';
import { invoke } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { onSaved } from '../lib/saved';

export function Saved({ t }: { t: Translate }) {
  const [path, setPath] = useState('');
  useEffect(() => onSaved(setPath), []);
  if (!path) return null;
  return (
    // Over an open window too, which would otherwise make it inert.
    <div className="saved" role="status" data-react-aria-top-layer="true">
      <span>{t('saved')} {path}</span>
      {'__TAURI_INTERNALS__' in window && <Btn onClick={() => void invoke('reveal_file', { path }).catch(() => {})}>{t('openFolder')}</Btn>}
      <Btn aria-label={`${t('close')}: ${t('saved')}`} onClick={() => setPath('')}>×</Btn>
    </div>
  );
}
