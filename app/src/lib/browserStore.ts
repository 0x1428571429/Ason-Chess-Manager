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

function open() {
  const request = indexedDB.open(DATABASE, 1);
  request.onupgradeneeded = () => request.result.createObjectStore(STORE);
  return done(request);
}

export async function read(): Promise<object[]> {
  const database = await open();
  try {
    return (await done(database.transaction(STORE).objectStore(STORE).get(KEY)) as object[] | undefined) ?? [];
  } finally {
    database.close();
  }
}

/** Resolves once the browser has committed the data. */
export async function write(all: unknown): Promise<void> {
  const database = await open();
  try {
    const transaction = database.transaction(STORE, 'readwrite', { durability: 'strict' });
    transaction.objectStore(STORE).put(all, KEY);
    await new Promise<void>((resolve, reject) => {
      transaction.oncomplete = () => resolve();
      transaction.onabort = transaction.onerror = () => reject(transaction.error);
    });
  } finally {
    database.close();
  }
}
