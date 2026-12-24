// Fetching a rating list in the page. A site that does not allow it looks the
// same as no network; the list is then chosen as a file.
import type { Ask } from './webShared';

let running: { received: number; total: number; stop: AbortController } | undefined;

export const progress = () => (running ? { received: running.received, total: running.total } : null);
export const cancelDownload = () => running?.stop.abort();

const failed = (status: number) => `http${status}`;

export async function checkServer(url: string) {
  const response = await fetch(url, { method: 'HEAD', cache: 'no-store' }).catch(() => { throw 'offline'; });
  if (!response.ok) throw failed(response.status);
  return { etag: response.headers.get('etag') ?? '', lastModified: response.headers.get('last-modified') ?? '' };
}

export async function download(url: string, today: string, ask: Ask) {
  if (running) throw 'downloading';
  const stop = new AbortController();
  const state = running = { received: 0, total: 0, stop };
  try {
    const response = await fetch(url, { cache: 'no-store', signal: stop.signal });
    if (!response.ok) throw failed(response.status);
    state.total = Number(response.headers.get('content-length') ?? 0);
    const parts: Uint8Array[] = [];
    const reader = response.body!.getReader();
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      parts.push(value);
      state.received += value.length;
    }
    if (stop.signal.aborted) throw 'cancelled';
    const bytes = new Uint8Array(await new Blob(parts as BlobPart[]).arrayBuffer());
    const origin = {
      date: today, url,
      etag: response.headers.get('etag') ?? '', lastModified: response.headers.get('last-modified') ?? '',
    };
    return await ask('rating_import', { upload: { kind: 'fide', origin }, bytes });
  } catch (error) {
    if (stop.signal.aborted) throw 'cancelled';
    throw typeof error === 'string' ? error : 'offline';
  } finally {
    running = undefined;
  }
}
