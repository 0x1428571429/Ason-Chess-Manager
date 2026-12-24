// The tournaments of the web app, kept in the browser's own database.
const DATABASE = 'ason-chess-manager';
const STORE = 'state';
const KEY = 'all';

function done<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

/** `journal` is the steps, `index` the list of snapshots, `snapshots` their copies (S14). */
const LOGS = ['journal', 'index'] as const;

function open() {
  // Version 1 had only the events: what is missing is added, nothing is touched.
  const request = indexedDB.open(DATABASE, 2);
  request.onupgradeneeded = () => {
    const database = request.result;
    const make = (name: string, options?: IDBObjectStoreParameters) => {
      if (!database.objectStoreNames.contains(name)) database.createObjectStore(name, options);
    };
    make(STORE);
    for (const name of LOGS) make(name, { autoIncrement: true });
    make('snapshots');
  };
  return done(request).then((database) => {
    // A newer version of the app in another tab is not held up.
    database.onversionchange = () => database.close();
    return database;
  });
}

async function get<T>(name: string, ask: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const database = await open();
  try {
    return await done(ask(database.transaction(name).objectStore(name)));
  } finally {
    database.close();
  }
}

export const readLog = (name: (typeof LOGS)[number]) => get<string[]>(name, (store) => store.getAll() as IDBRequest<string[]>);
export const readCopy = (id: string) => get<string | undefined>('snapshots', (store) => store.get(id) as IDBRequest<string | undefined>);
/** When the events were last written. */
export const savedAt = async () => (await readAt('at') as number | undefined) ?? 0;

/** What the core has to have stored beside the events. */
export interface Out {
  lines: string[];
  copies: string[];
  blobs: [string, string][];
  dropped: string[];
}

/** The events and what goes with them, all or none. */
export async function commit(all: unknown, out: Out): Promise<void> {
  await transaction([STORE, ...LOGS, 'snapshots'], (of) => {
    of(STORE).put(all, KEY);
    of(STORE).put(Date.now(), 'at');
    for (const line of out.lines) of('journal').add(line);
    for (const line of out.copies) of('index').add(line);
    for (const [id, data] of out.blobs) of('snapshots').put(data, id);
    for (const id of out.dropped) of('snapshots').delete(id);
  });
}

async function transaction(names: string[], put: (of: (name: string) => IDBObjectStore) => void) {
  const database = await open();
  try {
    const transaction = database.transaction(names, 'readwrite', { durability: 'strict' });
    put((name) => transaction.objectStore(name));
    await new Promise<void>((resolve, reject) => {
      transaction.oncomplete = () => resolve();
      transaction.onabort = transaction.onerror = () => reject(transaction.error);
    });
  } finally {
    database.close();
  }
}

export async function read(): Promise<object[]> {
  return (await readAt(KEY) as object[] | undefined) ?? [];
}

export const readAt = (key: string) => get<unknown>(STORE, (store) => store.get(key));

/** Resolves once the browser has committed the data. */
export const write = (all: unknown, key = KEY) => transaction([STORE], (of) => void of(STORE).put(all, key));
