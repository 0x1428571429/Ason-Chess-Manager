import { StrictMode, useEffect, useState, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { NAMES, type Language } from '../../src/lib/languages';
import { pageLanguage, setDocumentLanguage } from '../shared/document';
import { USUAL, fromFragment, mapLinks, toCsv, toPlayer, web, withForm, type Spec } from './form';
import { STRINGS, type Strings } from './strings';
import './style.css';

const query = new URLSearchParams(location.search);
// The arbiter's computer serves this page at /register; anywhere else it only writes the text.
const live = location.pathname === '/register';
// Looking, not registering: the organizer's preview of this page.
const preview = !live && query.has('preview');
const TITLES = ['GM', 'IM', 'FM', 'CM', 'WGM', 'WIM', 'WFM', 'WCM'];

type Sent = { failure: string; reference: string; text: string };

function Row({ label, required, group, children }: { label: string; required?: boolean; group?: boolean; children: ReactNode }) {
  const content = <><span>{label}{required && <em aria-hidden="true"> *</em>}</span>{children}</>;
  // A group of radios cannot sit inside one label, so its row is a plain box.
  return group ? <div className="row">{content}</div> : <label className="row">{content}</label>;
}

function Choices({ name, options, required }: { name: string; options: string[]; required?: boolean }) {
  return (
    <select name={name} required={required}>
      <option value="">–</option>
      {options.map((o) => <option key={o} value={o}>{o}</option>)}
    </select>
  );
}

function Field({ name, T, required }: { name: string; T: Strings; required: boolean }) {
  const text = { name, required, maxLength: 80 };
  const digits = { inputMode: 'numeric', pattern: '[0-9]*' } as const;
  switch (name) {
    case 'sex':
      return (
        <Row label={T.sex} required={required} group>
          <span className="seg" role="radiogroup" aria-label={T.sex}>
            {([['m', T.male], ['f', T.female]] as const).map(([value, label]) => (
              <label key={value}><input type="radio" name="sex" value={value} required={required} /><span>{label}</span></label>
            ))}
          </span>
        </Row>
      );
    case 'birth':
      return <Row label={T.birth} required={required}><input {...text} maxLength={10} placeholder="YYYY-MM-DD" inputMode="numeric" dir="ltr" /></Row>;
    case 'federation':
      return <Row label={T.federation} required={required}><input {...text} maxLength={3} placeholder="FIDE" autoCapitalize="characters" /></Row>;
    case 'fideId':
      return <Row label="FIDE ID" required={required}><input {...text} {...digits} maxLength={10} /></Row>;
    case 'rating':
      return <Row label={T.rating} required={required}><input {...text} {...digits} maxLength={4} /></Row>;
    case 'title':
      return <Row label={T.title} required={required}><Choices name="title" options={TITLES} required={required} /></Row>;
    case 'club':
    case 'contact':
      return <Row label={T[name]} required={required}><input {...text} /></Row>;
    default:
      return null;
  }
}

function useSpec() {
  const [spec, setSpec] = useState<Spec>(() => (live ? USUAL : fromFragment(location.hash)));
  useEffect(() => {
    // The organizer's form: from their computer, or carried in the link itself.
    if (live) {
      void fetch('register/form.json').then((r) => r.json()).then((form) => setSpec(withForm(form)), () => {});
      return;
    }
    const changed = () => setSpec(fromFragment(location.hash));
    addEventListener('hashchange', changed);
    return () => removeEventListener('hashchange', changed);
  }, []);
  return spec;
}

function Done({ sent, spec, T }: { sent: Sent; spec: Spec; T: Strings }) {
  const [copied, setCopied] = useState(false);
  const copy = () => {
    const line = document.getElementById('line') as HTMLTextAreaElement;
    line.select();
    (navigator.clipboard?.writeText(sent.text) ?? Promise.reject()).catch(() => document.execCommand('copy'));
    setCopied(true);
  };
  const failed = (T as Record<string, string>)[sent.failure] ?? T.failed;
  return (
    <div id="done">
      {!sent.failure && <div id="mark" aria-hidden="true">✓</div>}
      <p id="message" role="status">{!live ? T.manual : sent.failure ? failed : T.sent}</p>
      {!sent.failure && spec.fee && (
        <section id="pay">
          <p><strong>{T.pay}</strong> <span id="amount" dir="auto">{spec.fee}</span></p>
          <p>{T.refHint}</p>
          <p id="code" dir="ltr">{sent.reference}</p>
          <p id="paynote" dir="auto">{spec.payNote}</p>
          {web(spec.payLink) && <div className="buttons"><a href={spec.payLink} target="_blank" rel="noreferrer">{T.payNow}</a></div>}
        </section>
      )}
      {!live && (
        <>
          <textarea id="line" rows={4} readOnly value={sent.text} />
          <button id="copy" type="button" onClick={copy}>{copied ? T.copied : T.copy}</button>
          {!!navigator.share && <button id="share" type="button" onClick={() => void navigator.share({ text: sent.text }).catch(() => {})}>{T.share}</button>}
        </>
      )}
    </div>
  );
}

function Registration() {
  const [language, setLanguage] = useState<Language>(pageLanguage);
  const [sent, setSent] = useState<Sent | null>(null);
  const [error, setError] = useState(false);
  const spec = useSpec();
  const T = STRINGS[language];
  useEffect(() => setDocumentLanguage(language), [language]);

  const name = spec.name ?? query.get('event')?.slice(0, 80);
  const { startDate, city, timeControl, organizer } = spec.info ?? {};
  const closed = !!spec.cancelled || !!spec.deadline && new Date().toLocaleDateString('sv') > spec.deadline;
  const venue = spec.venue ?? '';

  async function submit(form: HTMLFormElement) {
    if (preview) return;
    const player = toPlayer(Object.fromEntries(new FormData(form)) as Record<string, string>, spec);
    let failure = '';
    if (live) {
      failure = await fetch('register', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(player) })
        .then(async (r) => (r.ok ? '' : (await r.text()) || 'failed'), () => 'failed');
    }
    // A refusal the player can put right keeps the form open.
    setError(failure === 'missingField');
    if (failure !== 'missingField') setSent({ failure, reference: player.reference, text: live ? '' : toCsv(player) });
  }

  return (
    <>
      <header>
        <select id="language" aria-label="Language" value={language} onChange={(e) => setLanguage(e.target.value as Language)}>
          {Object.entries(NAMES).map(([code, label]) => <option key={code} value={code}>{label}</option>)}
        </select>
      </header>
      {spec.card && <img id="card" alt={name ?? ''} src={`data:image/svg+xml;utf8,${encodeURIComponent(spec.card)}`} />}
      <h1 dir="auto">{name || T.heading}</h1>
      <p id="about">{[name && T.heading, startDate, city, timeControl, organizer].filter(Boolean).join(' · ')}</p>
      <p id="terms" className="note">{[spec.fee && `${T.fee}: ${spec.fee}`, spec.deadline && `${T.deadline}: ${spec.deadline}`, closed && (spec.cancelled ? T.cancelled : T.closed)].filter(Boolean).join(' · ')}</p>
      {spec.info?.prizes && <p className="note prizes" dir="auto"><b>{T.prizes}</b>{`\n${spec.info.prizes}`}</p>}
      <p id="venue" className="note" dir="auto">{venue}</p>
      <nav className="buttons">
        {mapLinks(venue, language.startsWith('zh'), spec.mapLink, T.map).map(([label, href]) => (
          <a key={label} href={href} target="_blank" rel="noreferrer">{label}</a>
        ))}
      </nav>
      {sent ? <Done sent={sent} spec={spec} T={T} /> : (
        <form onSubmit={(e) => { e.preventDefault(); void submit(e.currentTarget); }}>
          <fieldset>
            <Row label={T.last} required><input name="last" required maxLength={40} autoComplete="family-name" /></Row>
            <Row label={T.first} required><input name="first" required maxLength={40} autoComplete="given-name" /></Row>
          </fieldset>
          <fieldset>
            {Object.entries(spec.fields).filter(([, need]) => need !== 'hidden').map(([key, need]) => <Field key={key} name={key} T={T} required={need === 'required'} />)}
            {spec.questions.map((q, n) => (
              <Row key={`q${n}`} label={q.label} required={q.required}>
                {q.options.length ? <Choices name={`q${n}`} options={q.options} required={q.required} /> : <input name={`q${n}`} maxLength={80} required={q.required} />}
              </Row>
            ))}
          </fieldset>
          <fieldset><label className="row"><input type="checkbox" required /><span>{T.consent}</span></label></fieldset>
          <p className="note">{T.privacy}</p>
          <p id="error" role="alert">{error && T.missingField}</p>
          <button disabled={closed}>{T.send}</button>
        </form>
      )}
    </>
  );
}

createRoot(document.getElementById('root')!).render(<StrictMode><Registration /></StrictMode>);
