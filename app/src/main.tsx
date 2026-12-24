import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { Screen } from './views/Screen';
import './styles.css';
import './views/shelf/shelf.css';

declare global {
  interface Window { __SCREEN__?: number }
}

const screen = window.__SCREEN__;

// The app follows the system appearance and has no switch of its own.
const dark = window.matchMedia('(prefers-color-scheme: dark)');
const appearance = () => document.documentElement.classList.toggle('dark', dark.matches);
dark.addEventListener('change', appearance);
appearance();

// The desktop window on a Mac draws under its title bar, over the system's glass.
if (screen === undefined && '__TAURI_INTERNALS__' in window && navigator.userAgent.includes('Mac')) document.documentElement.classList.add('mac');

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {screen === undefined ? <App /> : <Screen index={screen} />}
  </StrictMode>,
);
