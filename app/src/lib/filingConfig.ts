// What each federation asks for and where its list is: a file that can be
// fetched anew without a new version of the program (S22 T-F21).
import { invoke } from './api';

export const DEFAULT_CONFIG_URL = 'https://raw.githubusercontent.com/0x1428571429/Ason-Chess-Manager/main/crates/core/data/federations.json';
const URL_KEY = 'filingConfigUrl';
const TEXT_KEY = 'filingConfig';

interface Listed { code: string; listUrl?: string }

export const configUrl = () => localStorage.getItem(URL_KEY) || DEFAULT_CONFIG_URL;
export const cachedConfig = () => localStorage.getItem(TEXT_KEY) || '';

function profiles(text: string): Listed[] {
  try {
    const found = (JSON.parse(text) as { profiles?: Listed[] }).profiles;
    return Array.isArray(found) ? found : [];
  } catch {
    return [];
  }
}

export const configListUrl = (code = 'FIDE') => profiles(cachedConfig()).find((p) => p.code === code)?.listUrl || '';

/** True when a readable file was fetched and kept. */
export async function refreshConfig(): Promise<boolean> {
  try {
    const text = await invoke<string>('filing_config', { url: configUrl() });
    if (!profiles(text).length) return false;
    localStorage.setItem(TEXT_KEY, text);
    return true;
  } catch {
    return false;
  }
}
