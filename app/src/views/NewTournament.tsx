import { call } from '../lib/api';
import { samples } from '../lib/samples';
import { useState } from 'react';
import type { Tournament } from '../lib/api';
import { dataUrl, drawCard } from '../lib/card';
import { FormPreview } from './FormPreview';
import { LANGUAGES, materialsLanguage, translator, type Language, type Translate } from '../lib/i18n';
import { BUILT_IN, createFrom, described, fromTournament, parseTemplate, savedTemplates, storeTemplates, type Template } from '../lib/templates';
import { Btn } from '../components/ui';
import { invoke } from '../lib/api';

interface Choice { id: string; name: string; template: Template; own?: number }

interface Props {
  t: Translate;
  language: Language;
  tournaments: Tournament[];
  onCreated: (all: Tournament[]) => void;
  onClose?: () => void;
  onOpenFile: (file: File) => void;
  fail: (message: string) => void;
}

/** The template chooser, laid out the way Pages and Keynote open a new file:
 *  sections of thumbnails, one of them chosen, and Create. */
export function NewTournament({ t, language, tournaments, onCreated, onClose, onOpenFile, fail }: Props) {
  const [mine, setMine] = useState(savedTemplates);
  const sections: { title: string; choices: Choice[] }[] = [
    { title: t('builtIn'), choices: BUILT_IN.map(({ key, template }) => ({ id: key, name: t(key), template })) },
    { title: t('myTemplates'), choices: mine.map((template, own) => ({ id: `own${own}`, name: template.name, template, own })) },
    { title: t('fromPast'), choices: tournaments.map((item, i) => ({ id: `past${i}`, name: item.name, template: fromTournament(item) })).reverse().slice(0, 6) },
  ];
  const all = sections.flatMap((s) => s.choices);
  const [id, setId] = useState(all[0].id);
  const chosen = all.find((c) => c.id === id) ?? all[0];
  const [typed, setTyped] = useState('');
  const [preview, setPreview] = useState<'card' | 'form'>('card');
  const [busy, setBusy] = useState(false);
  const name = typed.trim() || chosen.name;
  const cards = (template: Template) => (template.card.language || materialsLanguage(language)) as Language;
  const art = (template: Template, title: string) => dataUrl(drawCard(template.card, described(template, title) as Tournament,
    translator(cards(template))('heading'), '', LANGUAGES[cards(template)].rtl));
  const { template } = chosen;

  const create = async (choice = chosen) => {
    setBusy(true);
    try {
      onCreated(await createFrom(choice.template, typed.trim() || choice.name, cards(choice.template)));
    } catch (e) { fail(String(e)); }
    setBusy(false);
  };
  const keep = (next: Template[]) => { storeTemplates(next); setMine(next); };
  const take = async (file: File) => {
    const found = parseTemplate(await file.text());
    if (!found) return fail('badFile');
    setId(`own${mine.length}`);
    keep([...mine, found]);
  };
  const share = async () => {
    try {
      const bytes = new TextEncoder().encode(JSON.stringify({ ...template, name: chosen.name }, null, 1));
      await invoke('save_card', { name: chosen.name, extension: 'json', bytes });
    } catch (e) { fail(String(e)); }
  };

  const loadSamples = async () => {
    let all;
    for (const sample of samples(language)) all = await call('import_tournament', { text: JSON.stringify(sample) });
    if (all) onCreated(all);
  };
  return (
    <div className="chooser" role="dialog" aria-label={t('newTournament')}>
      <div className="chooser-gallery">
        <h1>{t('newTournament')}</h1>
        {sections.filter((s) => s.choices.length).map((section) => (
          <section key={section.title}>
            <h2>{section.title}</h2>
            <div className="chooser-grid">
              {section.choices.map((choice) => (
                <button key={choice.id} type="button" aria-pressed={choice.id === chosen.id}
                  onClick={() => setId(choice.id)} onDoubleClick={() => void create(choice)}>
                  <img src={art(choice.template, choice.name)} alt="" />
                  <span>{choice.name}</span>
                  <small>{t(choice.template.system)} · {choice.template.rounds} · {choice.template.info.timeControl}</small>
                </button>
              ))}
            </div>
          </section>
        ))}
      </div>
      <div className="chooser-preview">
        <span className="segmented">
          {(['card', 'form'] as const).map((key) => (
            <button key={key} type="button" aria-pressed={preview === key} onClick={() => setPreview(key)}>{t(key === 'card' ? 'invite' : 'formFields')}</button>
          ))}
        </span>
        {preview === 'card'
          ? <img className="invite-card" src={art(template, name)} alt={t('cardDesign')} />
          : <FormPreview tournament={described(template, name)} form={template.form} language={cards(template)} title={t('previewForm')} />}
        <input aria-label={t('name')} placeholder={chosen.name} value={typed} onChange={(e) => setTyped(e.target.value)}
          onKeyDown={(e) => { if (e.key === 'Enter') void create(); }} />
        <div className="actions">
          <Btn onClick={() => void share()}>{t('exportTemplate')}</Btn>
          {chosen.own !== undefined && <Btn onClick={() => { keep(mine.filter((_, i) => i !== chosen.own)); setId(all[0].id); }}>{t('remove')}</Btn>}
          <label className="file button button--sm button--secondary">{t('importTemplate')}
            <input type="file" accept=".json" onChange={(e) => { const file = e.target.files?.[0]; e.target.value = ''; if (file) void take(file); }} />
          </label>
        </div>
        <div className="actions">
          <Btn onClick={() => void loadSamples()}>{t('loadSamples')}</Btn>
          <label className="file button button--sm button--secondary">{t('openFile')}
            <input type="file" accept=".trf,.trfx,.json,.txt" onChange={(e) => { const file = e.target.files?.[0]; e.target.value = ''; if (file) onOpenFile(file); }} />
          </label>
        </div>
        <div className="actions">
          {onClose && <Btn onClick={onClose}>{t('cancel')}</Btn>}
          <Btn variant="primary" disabled={busy} onClick={() => void create()}>{t('create')}</Btn>
        </div>
      </div>
    </div>
  );
}
