import { useEffect, useState } from 'react';
import type { Tournament } from '../../lib/api';
import { errorText, type Key, type Translate } from '../../lib/i18n';
import { organize, organizeRead, type ImportChoice, type ImportField, type ImportLine, type ImportOptions, type ImportPreview, type ProblemCode } from '../../lib/organize';
import { Btn } from '../../components/ui';
import { Window } from './Window';

const FIELDS: Record<ImportField, Key> = {
  name: 'name', latinName: 'latinName', localName: 'chineseName', grade: 'schoolGrade', level: 'level', rating: 'rating', nationalRating: 'nationalRating', fideId: 'fideId',
  nationalId: 'fieldNationalId', birth: 'birth', sex: 'sex', club: 'club', federation: 'federation', title: 'title',
  contact: 'contact', type: 'fieldType', group: 'fieldGroup', uid: 'fieldUid',
};
const PROBLEMS: Record<ProblemCode, Key> = {
  emptyName: 'importNoName', badRating: 'importBadRating', badBirth: 'importBadBirth', ambiguousBirth: 'importAmbiguousBirth', badFideId: 'importBadFideId',
  otherPerson: 'importOtherPerson', repeated: 'importRepeated', nameKept: 'importNameKept',
};
/** The columns chosen last time for a file with these headings. */
const kept = (headings: string[]) => `import.columns.${headings.join('|').toLowerCase()}`;

interface Props { t: Translate; index: number; tournament: Tournament; onData: (all: Tournament[]) => void; onClose: () => void }

export function Import({ t, index, tournament, onData, onClose }: Props) {
  const [bytes, setBytes] = useState<number[]>();
  const [options, setOptions] = useState<ImportOptions>({ fill: false, year: new Date().getFullYear(), choices: {} });
  const [preview, setPreview] = useState<ImportPreview>();
  const [error, setError] = useState('');
  useEffect(() => {
    if (!bytes) return;
    let current = true;
    void organizeRead<ImportPreview>({ call: 'importPreview', index, bytes, options }).then((made) => {
      if (!current) return;
      const saved = !options.mapping && made.headings.length ? localStorage.getItem(kept(made.headings)) : null;
      const mapping = saved ? JSON.parse(saved) as ImportOptions['mapping'] : undefined;
      if (mapping?.length === made.mapping.length && JSON.stringify(mapping) !== JSON.stringify(made.mapping)) setOptions({ ...options, mapping });
      setPreview(made);
      setError('');
    }, (e) => { if (current) { setPreview(undefined); setError(String(e)); } });
    return () => { current = false; };
  }, [index, bytes, options, tournament]);

  const take = async (file: File) => {
    setPreview(undefined);
    setOptions({ ...options, mapping: undefined, choices: {} });
    setBytes(Array.from(new Uint8Array(await file.arrayBuffer())));
  };
  // Dates that read two ways are asked about before anything is taken (S34 T-Q-15).
  const unsure = !!preview?.lines.some((l) => l.problems.some((p) => p.code === 'ambiguousBirth'));
  const ready = !!preview && !unsure && (preview.registration || preview.new + preview.updated > 0);
  const run = () => {
    if (!ready) return;
    if (preview.headings.length) localStorage.setItem(kept(preview.headings), JSON.stringify(preview.mapping));
    void organize({ call: 'import', index, bytes, options }).then((all) => { onData(all); onClose(); }, (e) => setError(String(e)));
  };
  const choose = (row: number, choice: ImportChoice) => setOptions({ ...options, choices: { ...options.choices, [row]: choice } });
  const problem = (line: ImportLine, p: ImportLine['problems'][number]) =>
    `${p.column ? `${t(FIELDS[p.column])}: ` : ''}${t(PROBLEMS[p.code], line.row)}`;
  const status = (line: ImportLine) => (line.status === 'match' ? t('importMatch', `${line.number}. ${line.oldName}`)
    : t(line.status === 'new' ? 'importNew' : line.status === 'confirm' ? 'importConfirm' : 'importError'));
  const choices = (line: ImportLine): [ImportChoice, Key][] => {
    if (line.status === 'match') return [['update', 'importUpdate'], ['add', 'importAdd'], ['skip', 'importSkip']];
    if (line.status === 'error') return line.problems.some((p) => p.code === 'otherPerson' || p.code === 'repeated') ? [['skip', 'importSkip'], ['add', 'importAdd']] : [['skip', 'importSkip']];
    return line.status === 'new' ? [['add', 'importAdd'], ['skip', 'importSkip']] : [];
  };
  // Every row worth a look, and of the rest the first ones.
  const listed = preview?.registration ? [] : preview?.lines.filter((l, i) => i < 20 || l.status !== 'new' || l.problems.length) ?? [];

  return (
    <Window title={t('importTitle')} onClose={onClose} onSubmit={run}>
      <p className="hint">{t('importFormats')} {t('importXml')}</p>
      <label className="file button button--sm button--secondary">{t('importChoose')}
        <input type="file" accept=".xlsx,.xls,.csv,.txt,.xml" onChange={(e) => { const file = e.target.files?.[0]; e.target.value = ''; if (file) void take(file); }} />
      </label>
      <label className="check"><input type="checkbox" checked={options.fill} onChange={(e) => setOptions({ ...options, fill: e.target.checked })} />{t('importFill')}</label>
      {error && <p className="error" role="alert">{errorText(t, error)}</p>}
      {(unsure || options.dayFirst !== undefined) && (
        <label>{t('importDateOrder')}
          <select value={options.dayFirst === undefined ? '' : String(options.dayFirst)} onChange={(e) => setOptions({ ...options, dayFirst: e.target.value === '' ? undefined : e.target.value === 'true' })}>
            <option value="">—</option>
            <option value="true">{t('importDayFirst')}</option>
            <option value="false">{t('importMonthFirst')}</option>
          </select>
        </label>
      )}
      {preview && (
        <>
          <div className="scroll">
            <table className="import-file" aria-label={t('importColumns')}>
              <thead>
                <tr>
                  {preview.mapping.map((field, i) => (
                    <th key={i}>
                      {preview.headings[i] || t('importColumn', i + 1)}
                      <select aria-label={`${t('importColumns')} ${preview.headings[i] || i + 1}`} value={field ?? ''}
                        onChange={(e) => setOptions({ ...options, mapping: preview.mapping.map((f, k) => (k === i ? (e.target.value || null) as ImportField | null : f)) })}>
                        <option value="">{t('importIgnore')}</option>
                        {(Object.keys(FIELDS) as ImportField[]).map((key) => <option key={key} value={key}>{t(FIELDS[key])}</option>)}
                      </select>
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {preview.cells.map((cells, i) => <tr key={i}>{preview.mapping.map((_, k) => <td key={k}>{cells[k]}</td>)}</tr>)}
              </tbody>
            </table>
          </div>
          <p role="status"><strong>{preview.registration ? t('importRegistration') : t('importSummary', preview.new, preview.updated, preview.skipped)}</strong></p>
          <div className="scroll">
            <table className="import-rows">
              <tbody>
                {listed.map((line) => (
                  <tr key={line.row} data-row={line.row} data-status={line.status}>
                    <td>{t('importRow', line.row)}</td>
                    <td>{line.name}</td>
                    <td>{status(line)}</td>
                    <td>
                      {line.problems.map((p) => <div key={p.code}>{problem(line, p)}</div>)}
                      {line.status === 'confirm' && (
                        <div role="group">
                          <p>{t('uidAsk', line.uid, line.oldName, line.name)}</p>
                          <Btn selected={options.choices[line.row] === 'takeNew'} onClick={() => choose(line.row, 'takeNew')}>{t('uidTakeNew')}</Btn>
                          <Btn selected={options.choices[line.row] !== 'takeNew'} onClick={() => choose(line.row, 'update')}>{t('uidKeepOld')}</Btn>
                        </div>
                      )}
                    </td>
                    <td>
                      {choices(line).length > 0 && (
                        <select aria-label={`${t('importRow', line.row)} ${line.name}`} value={options.choices[line.row] ?? choices(line)[0]![0]}
                          onChange={(e) => choose(line.row, e.target.value as ImportChoice)}>
                          {choices(line).map(([value, label]) => <option key={value} value={value}>{t(label)}</option>)}
                        </select>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
      <div className="actions">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn variant="primary" disabled={!ready} onClick={run}>{t('importRun')}</Btn>
      </div>
    </Window>
  );
}
