// What both web builds answer themselves, in the page: files, printer, big screen.

import { cancelDownload, checkServer, download as downloadList, progress } from './webDownload';

const query = new URLSearchParams(location.search);
const screen = query.get('screen');
if (screen !== null) Object.assign(window, { __SCREEN__: Number(screen) });

export function download(blob: Blob, name: string) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = name;
  link.click();
  return name;
}

/** Sends a command to whatever holds the core. */
export type Ask = <T>(command: string, args: Record<string, unknown>) => Promise<T>;

export async function answer<T>(command: string, args: Record<string, unknown>, ask: Ask): Promise<T> {
  switch (command) {
    case 'sharing': return null as T;
    // Needs the desktop app, so it is not offered here.
    case 'event_code': return null as T;
    case 'online': return null as T;
    case 'withdrawn': case 'set_withdrawn': return null as T;
    case 'hidden_players': case 'set_hidden': return [] as T;
    case 'relay': return null as T;
    case 'set_relay': throw 'webDemo';
    case 'rating_check': return checkServer(args.url as string) as Promise<T>;
    case 'rating_progress': return progress() as T;
    case 'rating_cancel': return cancelDownload() as T;
    case 'rating_download': return downloadList(args.url as string, args.today as string, ask) as Promise<T>;
    case 'save_card':
      return download(new Blob([new Uint8Array(args.bytes as Uint8Array)]), `${args.name}.${args.extension === 'json' ? 'template' : 'card'}.${args.extension}`) as T;
    case 'set_sharing':
      if (args.index === null) return null as T;
      throw 'webDemo';
    case 'save_file':
      return download(new Blob([new Uint8Array(args.bytes as number[])]), `${args.name}.${args.extension === 'json' ? 'print.json' : args.extension}`) as T;
    case 'has_printer': return !('__NO_PRINTER__' in window) as T;
    case 'open_screen':
      window.open(`?screen=${args.index}`);
      return undefined as T;
    case 'export': {
      const { name, text } = await ask<{ name: string; text: string }>('export', args);
      return download(new Blob([text]), name) as T;
    }
    default: return ask<T>(command, args);
  }
}
