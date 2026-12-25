import { StrictMode, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { NAMES, type Language } from '../../src/lib/languages';
import { pageLanguage, setDocumentLanguage } from '../shared/document';
import { USUAL, fromFragment, mapLinks, toCsv, toPlayer, web, withForm, type Spec } from './form';
import { Choices, Extras, Field, Row } from './parts';
import { Seekers } from './seekers';
import { ask, money, statusLink, type Receipt } from './server';
import { MORE, type More } from './signupStrings';
import { StatusPage } from './status';
import { STRINGS, type Strings } from './strings';
import './style.css';

const query = new URLSearchParams(location.search);
// The arbiter's computer serves this page at /register; anywhere else it only writes the text.
const live = location.pathname === '/register';
// Looking, not registering: the organizer's preview of this page.
const preview = !live && query.has('preview');

type Sent = { failure: string; reference: string; text: string; receipt?: Receipt };
type Entrant = ReturnType<typeof toPlayer> & { guardian: string; guardianConsent: boolean; extras: string[] };
// The secret link to one's own status.
const secret = live ? query.get('s') : null;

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

function Done({ sent, spec, T, M }: { sent: Sent; spec: Spec; T: Strings; M: More }) {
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
      <p id="message" role="status">{!live ? T.manual : sent.failure ? (M as Record<string, string>)[sent.failure] ?? failed : T.sent}</p>
      {sent.receipt?.players.map((p) => (
        <section className="card" key={p.number}>
          <p dir="auto"><b>{p.name}</b> · {M.number} <b>{p.number}</b></p>
          {p.already && <p>{M.already}</p>}
          {!!p.waiting && <p>{M.onWaitlist.replace('{n}', String(p.waiting))}</p>}
          {p.token && <p><a href={statusLink(p.token)}>{M.statusLink}</a></p>}
        </section>
      ))}
      {!!sent.receipt?.totalCents && (
        <section className="card">
          <p><strong>{M.total}</strong> {money(sent.receipt.totalCents)}</p>
          {spec.payNote && <p dir="auto">{spec.payNote}</p>}
          {web(spec.payLink) && <div className="buttons"><a href={spec.payLink} target="_blank" rel="noreferrer">{T.payNow}</a></div>}
        </section>
      )}
      {!sent.failure && spec.fee && !sent.receipt?.totalCents && (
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
  const M = MORE[language];
  const [others, setOthers] = useState<Entrant[]>([]);
  const [birth, setBirth] = useState('');
  const formElement = useRef<HTMLFormElement>(null);
  const summary = live ? spec.signup : undefined;
  useEffect(() => setDocumentLanguage(language), [language]);

  const name = spec.name ?? query.get('event')?.slice(0, 80);
  const { startDate, city, timeControl, organizer } = spec.info ?? {};
  const late = !!spec.deadline && (spec.deadline.includes('T') ? Date.now() >= Date.parse(spec.deadline) : new Date().toLocaleDateString('sv') > spec.deadline);
  const closed = !!spec.cancelled || (summary ? summary.closed : late);
  const noPlace = !!summary?.full && !summary.waitlist;
  const venue = spec.venue ?? '';

  function entrant(form: HTMLFormElement): Entrant {
    const values = Object.fromEntries(new FormData(form)) as Record<string, string>;
    const extras = (summary?.extras ?? []).filter((_, n) => values[`x${n}`]).map((e) => e.label);
    return { ...toPlayer(values, spec), guardian: (values.guardian ?? '').trim(), guardianConsent: !!values.guardianConsent, extras };
  }

  /** The same contact enters the next one. */
  function another() {
    const form = formElement.current;
    if (!form?.reportValidity()) return;
    const added = entrant(form);
    setOthers([...others, added]);
    form.reset();
    const contact = form.elements.namedItem('contact');
    if (contact instanceof HTMLInputElement) contact.value = added.contact;
    setBirth('');
  }

  /** The public list's name and rating for a FIDE ID, into what is still empty. */
  function fill(input: HTMLInputElement) {
    const form = input.form;
    if (!live || !form || !/^\d+$/.test(input.value)) return;
    void fetch(`register/lookup?fideId=${input.value}`).then((r) => (r.ok ? r.json() : null)).then((found: Record<string, string | number> | null) => {
      if (!found) return;
      const [last, first = ''] = String(found.name).split(/,\s*/);
      for (const [name, value] of Object.entries({ last, first, rating: found.rating, title: found.title, federation: found.federation, sex: found.sex })) {
        const field = form.elements.namedItem(name);
        if (value && field && 'value' in field && !field.value) field.value = String(value);
      }
    }, () => {});
  }

  async function submit(form: HTMLFormElement) {
    if (preview) return;
    const player = entrant(form);
    let failure = '';
    let receipt: Receipt | undefined;
    if (live) {
      const website = String(new FormData(form).get('website') ?? '');
      const reply = await ask<Receipt>({ do: 'register', players: [...others, player], website });
      if ('failure' in reply) failure = reply.failure;
      else receipt = reply.ok;
    }
    // A refusal the player can put right keeps the form open.
    setError(failure === 'missingField');
    if (failure !== 'missingField') setSent({ failure, reference: player.reference, text: live ? '' : toCsv(player), receipt });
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
      {secret ? <StatusPage token={secret} T={T} M={M} /> : sent ? <Done sent={sent} spec={spec} T={T} M={M} /> : !closed && (
        <form ref={formElement} onSubmit={(e) => { e.preventDefault(); void submit(e.currentTarget); }}
          onInput={(e) => { const input = e.target as HTMLInputElement; if (input.name === 'birth') setBirth(input.value); }}>
          {summary?.full && <p id="full" role="status">{summary.waitlist ? M.fullWait : T.full}</p>}
          {others.length > 0 && (
            <fieldset aria-label={M.added}>
              {others.map((o, n) => (
                <div className="row" key={n}><span dir="auto">{o.name}</span><button type="button" className="quiet" onClick={() => setOthers(others.filter((_, i) => i !== n))}>{M.remove}</button></div>
              ))}
            </fieldset>
          )}
          <fieldset>
            <Row label={T.last} required><input name="last" required maxLength={40} autoComplete="family-name" /></Row>
            <Row label={T.first} required><input name="first" required maxLength={40} autoComplete="given-name" /></Row>
          </fieldset>
          <fieldset>
            {Object.entries(spec.fields).filter(([, need]) => need !== 'hidden').map(([key, need]) => <Field key={key} name={key} T={T} M={M} required={need === 'required'} onLeave={fill} />)}
            {spec.questions.map((q, n) => (
              <Row key={`q${n}`} label={q.label} required={q.required}>
                {q.options.length ? <Choices name={`q${n}`} options={q.options} required={q.required} /> : <input name={`q${n}`} maxLength={80} required={q.required} />}
              </Row>
            ))}
          </fieldset>
          {live && <Extras summary={summary} birth={birth} minorName={spec.minorName} T={T} M={M} />}
          <fieldset><label className="row"><input type="checkbox" required /><span>{T.consent}</span></label></fieldset>
          <p className="note">{T.privacy}</p>
          <p id="error" role="alert">{error && T.missingField}</p>
          <button disabled={noPlace}>{T.send}</button>
          {live && <button type="button" className="quiet" onClick={another}>{M.addPlayer}</button>}
        </form>
      )}
      {!secret && summary?.teamSeekers && <Seekers T={T} M={M} />}
    </>
  );
}

createRoot(document.getElementById('root')!).render(<StrictMode><Registration /></StrictMode>);
