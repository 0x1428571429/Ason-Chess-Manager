// Keeps the app's own files; the data is in IndexedDB and never passes here.
const CACHE = __CACHE__;
const FILES = __FILES__;

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(FILES)));
});

// The new version takes over once every tab of the old one is closed, so that
// a round being entered is never changed under the arbiter.
self.addEventListener('activate', (event) => {
  event.waitUntil(caches.keys().then((names) => Promise.all(names.filter((n) => n.startsWith('app-') && n !== CACHE).map((n) => caches.delete(n)))));
});

self.addEventListener('fetch', (event) => {
  if (event.request.method !== 'GET') return;
  event.respondWith(caches.match(event.request, { ignoreSearch: true, ignoreVary: true, cacheName: CACHE }).then((kept) => kept ?? fetch(event.request).then((got) => {
    // The print fonts are large: each is kept from the first time a page needs it, not before.
    if (got.ok && new URL(event.request.url).pathname.includes('/fonts/')) {
      const copy = got.clone();
      event.waitUntil(caches.open(CACHE).then((cache) => cache.put(event.request, copy)));
    }
    return got;
  })));
});
