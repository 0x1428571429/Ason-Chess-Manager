import { Component, lazy, StrictMode, Suspense, useEffect, useState, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { NAMES, type Language } from '../../src/lib/languages';
import { pageLanguage, setDocumentLanguage } from '../shared/document';
import { RULE_WORDS, Rules } from './Rules';
import { STRINGS, type Strings } from './strings';
import './style.css';

// three.js is large: the text comes first.
const Laptop = lazy(() => import('./Laptop'));

const REPO = 'https://github.com/0x1428571429/Ason-Chess-Manager';
const STEPS = [0, 1, 2, 3, 4] as const;
const CARDS = [0, 1, 2, 3, 4, 5] as const;

/** Without WebGL the 3D picture fails; a screenshot stands in. */
class Fallback extends Component<{ shot: string; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() { return { failed: true }; }
  render() { return this.state.failed ? <img src={this.props.shot} alt="" /> : this.props.children; }
}

function Demo({ language, shot, T }: { language: Language; shot: string; T: Strings }) {
  const [using, setUsing] = useState(false);
  const src = `demo/index.html?lang=${language}`;
  return (
    <figure>
      {using ? <div className="window"><iframe key={src} src={src} title="Ason Chess Manager" /></div> : (
        <div className="stage">
          <Fallback shot={shot}>
            <Suspense fallback={<img src={shot} alt="" />}><Laptop key={src} src={src} /></Suspense>
          </Fallback>
        </div>
      )}
      <p className="actions">
        <button type="button" onClick={() => setUsing(!using)}>{using ? T.back : T.try}</button>
        <a href={src} target="_blank" rel="noopener">{T.full}</a>
      </p>
      <p className="center">{T.real}</p>
    </figure>
  );
}

function Site() {
  const [language, setLanguage] = useState<Language>(pageLanguage);
  const T = STRINGS[language];
  useEffect(() => setDocumentLanguage(language), [language]);
  // S24: the FIDE rules page is this page at #fide-rules.
  const [hash, setHash] = useState(location.hash);
  useEffect(() => {
    const moved = () => setHash(location.hash);
    addEventListener('hashchange', moved);
    return () => removeEventListener('hashchange', moved);
  }, []);
  // Screenshots exist in English and Chinese.
  const chinese = language.startsWith('zh');
  const shot = (name: string) => `img/${chinese ? 'zh' : 'en'}-${name}.png`;

  return (
    <>
      <nav>
        <b>Ason Chess Manager</b>
        <span>
          <a href="#fide-rules">{RULE_WORDS[language].abSiteTitle}</a>
          <a href={`${REPO}/blob/main/docs/whitepaper${chinese ? '.zh' : ''}.md`}>{T.paper}</a>
          <a href={REPO}>GitHub</a>
          <select id="lang" aria-label="Language" value={language} onChange={(e) => setLanguage(e.target.value as Language)}>
            {Object.entries(NAMES).map(([code, name]) => <option key={code} value={code}>{name}</option>)}
          </select>
        </span>
      </nav>

      {hash === '#fide-rules' ? <Rules language={language} /> : <>
      <header>
        <h1>{T.h1a}<br />{T.h1b}</h1>
        <p className="lead">{T.lead}</p>
        <a className="cta" href={`${REPO}/blob/main/BUILD.md`}>{T.build}</a>
        <a className="cta quiet" href={`${REPO}/releases`}>{T.releases}</a>
      </header>

      <Demo language={language} shot={shot('standings')} T={T} />

      <h2>{T.flow}</h2>
      <ol className="flow">
        {STEPS.map((i) => <li className="card" key={i}><h3>{T[`s${i}t`]}</h3><p>{T[`s${i}p`]}</p></li>)}
      </ol>

      <h2>{T.does}</h2>
      <div className="grid">
        {CARDS.map((i) => <div className="card" key={i}><h3>{T[`c${i}t`]}</h3><p>{T[`c${i}p`]}</p></div>)}
      </div>

      <h2>{T.hall}</h2>
      <div className="shots">
        <figure><img src={shot('screen')} alt="" /><figcaption>{T.screen}</figcaption></figure>
        <figure className="phone"><img src="img/zh-phone.png" alt="" /><figcaption>{T.phone}</figcaption></figure>
      </div>
      <div className="shots" style={{ marginTop: '1.5rem' }}>
        <figure><img src={shot('standings')} alt="" /></figure>
        <figure><img src={shot('checklist')} alt="" /></figure>
      </div>

      <h2 id="speed">{T.speed}</h2>
      <p className="note">{T.speedp}</p>
      <figure className="charts"><img src="charts/race.svg" alt="" /></figure>
      <div className="shots charts" style={{ marginTop: '1.5rem' }}>
        <figure><object type="image/svg+xml" data="charts/time.svg" aria-label="time" /></figure>
        <figure><object type="image/svg+xml" data="charts/memory.svg" aria-label="memory" /></figure>
      </div>

      <h2>{T.status}</h2>
      <div className="note"><p>{T.statusp}</p></div>

      </>}

      <footer>{T.foot}</footer>
    </>
  );
}

createRoot(document.getElementById('root')!).render(<StrictMode><Site /></StrictMode>);
