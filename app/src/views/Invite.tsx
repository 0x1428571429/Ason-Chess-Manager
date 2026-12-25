import { useEffect, useMemo, useState } from 'react';
import { FIELDS, invoke, type CardStyle, type Form, type Need, type Question, type Tournament } from '../lib/api';
import { dataUrl, drawCard, png, template, TEMPLATES, type TemplateName } from '../lib/card';
import { FormPreview } from './FormPreview';
import { FORM_PAGE, fragment } from '../lib/formLink';
import { LANGUAGES, materialsLanguage, translator, type Language } from '../lib/i18n';
import type { ViewProps } from './Players';
import { Btn } from '../components/ui';
import { SignupSettings } from './SignupSettings';

const NEEDS: Need[] = ['hidden', 'optional', 'required'];
interface Props extends ViewProps { language: Language }

export function Invite({ t, index, tournament, run, fail, language }: Props) {
  const [form, setFormState] = useState<Form>(tournament.form);
  const [card, setCard] = useState<CardStyle>(tournament.card);
  const [qr, setQr] = useState('');
  // A translation key, or the path a picture was saved to.
  const [done, setDone] = useState<{ key: 'copied' } | { path: string }>();
  const need = (field: keyof typeof FIELDS) => form.fields[field] ?? FIELDS[field];
  // The card travels, so its code leads to the public page, which carries the
  // form in the link. Only what differs from the usual goes in, to keep the code
  // easy to scan.
  const link = `${FORM_PAGE}${fragment(tournament, form)}`;
  const [tooLong, setTooLong] = useState(false);
  const [previewing, setPreviewing] = useState(false);
  useEffect(() => {
    let current = true;
    void invoke<string>('qr_code', { text: link }).then((code) => { if (current) { setQr(code); setTooLong(false); } }, () => { if (current) { setQr(''); setTooLong(true); } });
    return () => { current = false; };
  }, [link]);

  // The card speaks its own language: its own choice, else the app's setting.
  const cardLanguage = (card.language || materialsLanguage(language)) as Language;
  const heading = translator(cardLanguage)('heading');
  const { rtl } = LANGUAGES[cardLanguage];
  const chosen = (card.template in TEMPLATES ? card.template : 'board') as TemplateName;
  const svg = drawCard(card, tournament, heading, qr, rtl);
  // The registration page shows the card without a code: the reader is already there.
  const saved = { ...card, template: chosen, svg: drawCard(card, tournament, heading, '', rtl) };
  // Saved at once, so that leaving the tab loses nothing; merely opening it saves nothing.
  const [touched, setTouched] = useState(false);
  useEffect(() => {
    if (touched) void run('set_form', { index, form, card: saved });
  }, [form, card, touched]);
  const setForm = (next: Form) => { setTouched(true); setFormState(next); };
  const change = (part: Partial<CardStyle>) => { setTouched(true); setCard((old) => ({ ...old, ...part })); };
  const question = (at: number, part: Partial<Question>) =>
    setForm({ ...form, questions: form.questions.map((q, i) => (i === at ? { ...q, ...part } : q)) });
  const save = async (asTemplate: boolean) => {
    try {
      const bytes = asTemplate ? new TextEncoder().encode(template(card)) : await png(svg);
      setDone({ path: await invoke<string>('save_card', { name: tournament.name, extension: asTemplate ? 'svg' : 'png', bytes }) });
    } catch (e) { fail(String(e)); }
  };
  const copy = () => void navigator.clipboard.writeText(link).then(() => setDone({ key: 'copied' }));
  const thumbnails = useMemo(() => (Object.keys(TEMPLATES) as TemplateName[]).map((name) => ({
    name, src: dataUrl(drawCard({ ...card, template: name, accent: '', custom: '' }, tournament, heading, '', rtl)),
  })), [card.headline, card.note, tournament, heading, rtl]);

  return (
    <div className="invite">
      <div className="invite-controls">
        <section className="settings">
          <h2>{t('cardDesign')}</h2>
          <div className="templates">
            {thumbnails.map(({ name, src }) => (
              <button key={name} type="button" aria-label={name} aria-pressed={!card.custom && chosen === name}
                onClick={() => change({ template: name, accent: '', custom: '' })}><img src={src} alt="" /></button>
            ))}
            {card.custom && <button type="button" aria-pressed aria-label={t('ownTemplate')}><img src={dataUrl(svg)} alt="" /></button>}
          </div>
          <label>{t('cardLanguage')}
            <select value={card.language ?? ''} onChange={(e) => change({ language: e.target.value })}>
              <option value="">{t('followApp')}</option>
              {Object.entries(LANGUAGES).map(([code, entry]) => <option key={code} value={code}>{entry.name}</option>)}
            </select>
          </label>
          <label>{t('headline')}<input value={card.headline} maxLength={40} placeholder={heading} onChange={(e) => change({ headline: e.target.value })} /></label>
          <label>{t('cardNote')}<input value={card.note} maxLength={80} onChange={(e) => change({ note: e.target.value })} /></label>
          <label>{t('accent')}<input type="color" value={card.accent || TEMPLATES[chosen].accent} onChange={(e) => change({ accent: e.target.value })} /></label>
          <label>{t('ownTemplate')}<span className="file button button--sm button--secondary">{t('importTemplate')}<input type="file" accept=".svg,image/svg+xml" onChange={(e) => void e.target.files?.[0]?.text().then((text) => {
            if (text.length <= 200_000 && /^\s*(<\?xml|<svg)/.test(text)) change({ custom: text });
            else fail('badTemplate');
          })} /></span></label>
          <p className="hint">{t('templateHint')}</p>
        </section>

        <section className="settings">
          <h2>{t('formFields')}</h2>
          {(Object.keys(FIELDS) as (keyof typeof FIELDS)[]).map((field) => (
            <div className="need" key={field} role="group" aria-label={t(field)}>
              <span>{t(field)}</span>
              <span className="segmented">
                {NEEDS.map((value) => (
                  <button key={value} type="button" aria-pressed={need(field) === value}
                    onClick={() => setForm({ ...form, fields: { ...form.fields, [field]: value } })}>{t(value)}</button>
                ))}
              </span>
            </div>
          ))}
          <h2>{t('ownQuestions')}</h2>
          {form.questions.map((q, at) => (
            <fieldset key={at}>
              <label>{t('question')}<input value={q.label} maxLength={80} onChange={(e) => question(at, { label: e.target.value })} /></label>
              <label>{t('options')}<input defaultValue={q.options.join(', ')} placeholder="S, M, L"
                onChange={(e) => question(at, { options: e.target.value.split(/[,，、]/).map((o) => o.trim()).filter(Boolean) })} /></label>
              <label className="check"><input type="checkbox" checked={q.required} onChange={(e) => question(at, { required: e.target.checked })} />{t('required')}</label>
              <Btn onClick={() => setForm({ ...form, questions: form.questions.filter((_, i) => i !== at) })}>{t('remove')}</Btn>
            </fieldset>
          ))}
          <Btn disabled={form.questions.length >= 5} onClick={() => setForm({ ...form, questions: [...form.questions, { label: '', options: [], required: false }] })}>{t('addQuestion')}</Btn>
          <label>{t('fee')}<input value={form.fee} maxLength={40} onChange={(e) => setForm({ ...form, fee: e.target.value })} /></label>
          <label>{t('deadline')}<input type="datetime-local" value={form.deadline && !form.deadline.includes('T') ? `${form.deadline}T23:59` : form.deadline} onChange={(e) => setForm({ ...form, deadline: e.target.value })} /></label>
          <label>{t('payLink')}<input type="url" dir="ltr" value={form.payLink} placeholder="https://paypal.me/…" onChange={(e) => setForm({ ...form, payLink: e.target.value.trim() })} /></label>
          <label>{t('payNote')}<input value={form.payNote} maxLength={80} onChange={(e) => setForm({ ...form, payNote: e.target.value })} /></label>
          <p className="hint">{t('payHint')}</p>
          <label>{t('venue')}<input value={form.venue} maxLength={80} onChange={(e) => setForm({ ...form, venue: e.target.value })} /></label>
          <label>{t('mapLink')}<input type="url" dir="ltr" value={form.mapLink} placeholder="https://…" onChange={(e) => setForm({ ...form, mapLink: e.target.value.trim() })} /></label>
          <label>{t('places')}<input type="number" min={0} value={form.cap || ''} placeholder="∞" onChange={(e) => setForm({ ...form, cap: Math.max(0, Math.floor(+e.target.value)) || 0 })} /></label>
        </section>
        <SignupSettings {...{ t, form, setForm }} team={!!tournament.teams} />
      </div>

      <div className="invite-preview">
        {previewing
          ? <FormPreview tournament={tournament} form={form} language={cardLanguage} title={t('previewForm')} />
          : <img className="invite-card" src={dataUrl(svg)} alt={t('cardDesign')} />}
        <Btn selected={previewing} onClick={() => setPreviewing(!previewing)}>{t('previewForm')}</Btn>
        {tooLong && <p className="error" role="alert">{t('qrTooLong')}</p>}
        <p className="hint">{t('codeHint')}</p>
        <Btn variant="primary" onClick={() => void save(false)}>{t('saveImage')}</Btn>
        <Btn onClick={copy}>{t('copyLink')}</Btn>
        <Btn variant="ghost" onClick={() => void save(true)}>{t('saveTemplate')}</Btn>
        {done && <p className="hint" role="status">{'key' in done ? t(done.key) : done.path}</p>}
      </div>
    </div>
  );
}
