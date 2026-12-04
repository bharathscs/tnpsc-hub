const CACHE_NAME = 'tnpschub-shell-v1';
const APP_SHELL = [
  '/',
  '/offline.html',
  '/manifest.webmanifest',
  '/icon-192.png',
  '/icon-512.png',
  '/api/questions/summary'
];

self.addEventListener('install', event => {
  event.waitUntil(
    caches.open(CACHE_NAME).then(cache => cache.addAll(APP_SHELL)).catch(() => {})
  );
  self.skipWaiting();
});

self.addEventListener('activate', event => {
  event.waitUntil(
    caches.keys().then(keys =>
      Promise.all(keys.filter(k => k !== CACHE_NAME).map(k => caches.delete(k)))
    ).then(() => self.clients.claim())
  );
});

self.addEventListener('fetch', event => {
  const req = event.request;
  if (req.method !== 'GET') return;

  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;

  // Never cache authentication or private account endpoints
  if (url.pathname.startsWith('/api/auth') || url.pathname.startsWith('/api/me')) {
    return;
  }

  // Public question bank & summary: network-first, cache fallback for offline study
  if (url.pathname.startsWith('/api/questions')) {
    event.respondWith(
      fetch(req)
        .then(res => {
          if (res.ok) {
            const copy = res.clone();
            caches.open(CACHE_NAME).then(cache => cache.put(req, copy));
          }
          return res;
        })
        .catch(() => caches.match(req))
    );
    return;
  }

  // Page navigations: network-first, falling back to cached home shell or offline fallback page
  if (req.mode === 'navigate') {
    event.respondWith(
      fetch(req)
        .then(res => {
          if (res.ok && (url.pathname === '/' || url.pathname.startsWith('/exams/'))) {
            const copy = res.clone();
            caches.open(CACHE_NAME).then(cache => cache.put(req, copy));
          }
          return res;
        })
        .catch(() =>
          caches.match(req).then(hit => hit || caches.match('/').then(root => root || caches.match('/offline.html')))
        )
    );
    return;
  }

  // Static icons, manifest, etc.: cache-first
  event.respondWith(
    caches.match(req).then(hit => hit || fetch(req))
  );
});
