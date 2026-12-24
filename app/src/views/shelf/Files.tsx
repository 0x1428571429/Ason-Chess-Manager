import { useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import { errorText, type Translate } from '../../lib/i18n';
import { change, differenceText, look, type Difference, type Report } from '../../lib/shelf';
import { Btn } from '../../components/ui';
import { Modal } from './Modal';
import type { Organizing } from '../organize/Organizing';

interface Props {
  t: Translate; index: number; tournament?: Tournament; locked: boolean;
  onData: (all: Tournament[]) => void; onOpened: (all: Tournament[], index: number) => void; onClose: () => void;
  onOrganize: (open: Organizing) => void;
}
interface Peek { name: string; same: number | null; newer: boolean }

const read = async (file: File) => Array.from(new Uint8Array(await file.arrayBuffer()));
const save = (name: string, extension: string, bytes: number[]) => invoke<string>('save_file', { name, extension, bytes });

/** 赛事文件: taking one out, bringing one in, and telling two apart (S14). */
export function Files({ t, index, tournament, locked, onData, onOpened, onClose, onOrganize }: Props) {
  const [contacts, setContacts] = useState(false);
  const [error, setError] = useState('');
  const [done, setDone] = useState('');
  const [same, setSame] = useState<{ bytes: number[]; name: string }>();
  const [other, setOther] = useState<{ bytes: number[]; report: Report }>();
  const [picked, setPicked] = useState<string[]>([]);
  const [doubted, setDoubted] = useState(false);
  const fail = (reason: unknown) => setError(String(reason));

  const taken = (extension: 'osm' | 'event.json') => void (async () => {
    // The package is the tournament as it stands, without its history.
    const bytes = extension === 'osm'
      ? await look<number[]>({ export: { index, contacts } })
      : Array.from(new TextEncoder().encode(JSON.stringify(tournament)));
    setDone(await save(tournament?.name ?? '', extension, bytes));
    setError('');
  })().catch(fail);

  const bring = async (bytes: number[], over: boolean) => {
    const all = await change({ import: { bytes, over } });
    setSame(undefined);
    onOpened(all, all.length - 1);
  };
  const imported = (file: File) => void (async () => {
    const bytes = await read(file);
    const peek = await look<Peek>({ import_peek: { bytes } });
    setError('');
    if (peek.same !== null) setSame({ bytes, name: peek.name });
    else await bring(bytes, false);
  })().catch(fail);

  const compared = (file: File) => void (async () => {
    const bytes = await read(file);
    const report = await look<Report>({ compare: { index, bytes } });
    setOther({ bytes, report });
    setPicked([]);
    setDoubted(!report.sameEvent);
    setError('');
  })().catch(fail);

  const merge = () => void change({ merge: { index, bytes: other?.bytes, picks: picked } }).then(
    (all) => { onData(all); setOther(undefined); setError(''); }, fail);
  const report = (differences: Difference[]) => void save(`${tournament?.name}-diff`, 'txt',
    Array.from(new TextEncoder().encode(differences.map((d) => differenceText(t, d)).join('\n') + '\n'))).then(setDone, fail);

  const file = (label: string, take: (file: File) => void) => (
    <label className="file button button--sm button--secondary">{label}
      <input type="file" accept=".osm,.json" onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ''; if (f) take(f); }} />
    </label>
  );
  return (
    <Modal title={t('fileMenu')} onClose={onClose}>
      {error && <p className="error" role="alert">{errorText(t, error)}</p>}
      {done && <p className="hint" role="status">{t('saved')} {done}</p>}
      {tournament && (
        <div className="row-end">
          <Btn onClick={() => taken('osm')}>{t('exportEvent')}</Btn>
          <label><input type="checkbox" checked={contacts} onChange={(e) => setContacts(e.target.checked)} />{t('exportContacts')}</label>
          <Btn onClick={() => taken('event.json')}>{t('exportData')}</Btn>
        </div>
      )}
      <div className="row-end">
        {file(t('importEvent'), imported)}
        {tournament && file(t('compareFiles'), compared)}
      </div>
      {same && (
        <div className="warnings" role="alertdialog" aria-label={t('importEvent')}>
          <p>{t('importSame', same.name)}</p>
          <div className="row-end">
            <Btn variant="danger-soft" disabled={locked} onClick={() => void bring(same.bytes, true).catch(fail)}>{t('importOver')}</Btn>
            <Btn onClick={() => void bring(same.bytes, false).catch(fail)}>{t('importCopy')}</Btn>
            <Btn autoFocus onClick={() => setSame(undefined)}>{t('cancel')}</Btn>
          </div>
        </div>
      )}
      {other && doubted && (
        <div className="warnings" role="alertdialog" aria-label={t('compareFiles')}>
          <p>{t('notSameConfirm')}</p>
          <div className="row-end">
            <Btn onClick={() => setDoubted(false)}>{t('compareAnyway')}</Btn>
            <Btn autoFocus onClick={() => setOther(undefined)}>{t('cancel')}</Btn>
          </div>
        </div>
      )}
      {other && !doubted && (
        <section aria-label={t('differencesTitle')}>
          {other.report.pairing !== null && <p className="error" role="alert">{t('mergePairingError', other.report.pairing)}</p>}
          {other.report.differences.length === 0 && <p className="hint">{t('noDifferences')}</p>}
          <ul>
            {other.report.differences.map((d) => (
              <li key={d.key}>
                <label>
                  <input type="checkbox" checked={picked.includes(d.key)} disabled={locked || other.report.pairing !== null || d.field === 'removed' || d.group === 'pairing'}
                    onChange={(e) => setPicked(e.target.checked ? [...picked, d.key] : picked.filter((k) => k !== d.key))} />
                  {differenceText(t, d)}
                </label>
              </li>
            ))}
          </ul>
          <div className="row-end">
            <Btn variant="primary" disabled={!picked.length} onClick={merge}>{t('mergeSelected', picked.length)}</Btn>
            {other.report.differences.length > 0 && <Btn onClick={() => report(other.report.differences)}>{t('exportDiff')}</Btn>}
          </div>
        </section>
      )}
      <div className="row-end">
        <Btn disabled={locked || !tournament} onClick={() => onOrganize('copy')}>{t('menuCopy')}</Btn>
        {/* Refused once paired, and the reason is worth saying. */}
        <span title={tournament?.rounds.length ? t('splitStarted') : undefined}>
          <Btn disabled={locked || !tournament || tournament.rounds.length > 0} onClick={() => onOrganize('split')}>{t('menuSplit')}</Btn>
        </span>
        <Btn disabled={locked} onClick={() => onOrganize('merge')}>{t('menuMerge')}</Btn>
        <Btn onClick={() => onOrganize('templates')}>{t('menuTemplates')}</Btn>
      </div>
      <div className="column"><Btn onClick={onClose}>{t('close')}</Btn></div>
    </Modal>
  );
}
