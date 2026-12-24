import { useState } from 'react';
import type { Key, Translate } from '../../lib/i18n';
import { FIELDS, importNational, previewFile, type Field, type Preview } from '../../lib/ratings';
import { reload } from '../../lib/ratingStore';
import { Btn } from '../../components/ui';
import { FileButton, Modal } from './Modal';

export const FIELD_NAMES: Record<Field, Key> = {
  nationalId: 'ratingNationalId', fideId: 'fideId', name: 'name', latinName: 'ratingLatinName', federation: 'federation', sex: 'sex',
  title: 'title', standard: 'standard', rapid: 'rapid', blitz: 'blitz', birth: 'birth', club: 'club', k: 'ratingK',
};

/** A national table: choose the file, say what its columns are, import. */
export function National({ t }: { t: Translate }) {
  const [file, setFile] = useState<{ name: string; bytes: Uint8Array; preview: Preview } | null>(null);
  const [name, setName] = useState('');
  const [mapping, setMapping] = useState<Record<string, Field>>({});
  const [error, setError] = useState('');
  const open = async (chosen: File) => {
    setError('');
    const bytes = new Uint8Array(await chosen.arrayBuffer());
    try {
      const preview = await previewFile(bytes);
      setName(chosen.name.replace(/\.[^.]*$/, ''));
      setMapping(preview.mapping);
      setFile({ name: chosen.name, bytes, preview });
    } catch (reason) {
      setError(String(reason));
    }
  };
  const save = async () => {
    if (!file) return;
    try {
      await importNational(name.trim(), mapping, file.bytes);
      setFile(null);
      await reload();
    } catch (reason) {
      setError(String(reason));
    }
  };
  return (
    <>
      <FileButton label={t('ratingImportNational')} accept=".csv,.txt,.tsv" onFile={(chosen) => void open(chosen)} />
      {error && !file && <span className="error" role="alert">{t(error as Key)}</span>}
      {file && (
        <Modal label={t('ratingImportNational')} onClose={() => setFile(null)}>
          <label>{t('ratingListName')} <input value={name} onChange={(e) => setName(e.target.value)} /></label>
          {file.preview.known && <p className="hint">{t('ratingTemplate')}</p>}
          <div className="scroll">
            <table aria-label={t('ratingMapping')}>
              <thead>
                <tr>{file.preview.headings.map((heading, i) => (
                  <th key={i}>
                    <div>{heading}</div>
                    <select aria-label={`${t('ratingMapping')} ${heading}`} value={mapping[i] ?? ''} onChange={(e) => {
                      const next = { ...mapping };
                      if (e.target.value) next[i] = e.target.value as Field; else delete next[i];
                      setMapping(next);
                    }}>
                      <option value="">{t('ratingIgnore')}</option>
                      {FIELDS.map((field) => <option key={field} value={field}>{t(FIELD_NAMES[field])}</option>)}
                    </select>
                  </th>
                ))}</tr>
              </thead>
              <tbody>{file.preview.rows.map((row, r) => <tr key={r}>{row.map((value, i) => <td key={i}>{value}</td>)}</tr>)}</tbody>
            </table>
          </div>
          {error && <p className="error" role="alert">{t(error as Key)}</p>}
          <div className="actions">
            <Btn onClick={() => setFile(null)}>{t('cancel')}</Btn>
            <Btn variant="primary" disabled={!name.trim()} onClick={() => void save()}>{t('ratingImport')}</Btn>
          </div>
        </Modal>
      )}
    </>
  );
}
