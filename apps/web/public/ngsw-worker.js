/**
 * Self-cleaning replacement for the retired Angular ngsw-worker.js service worker.
 *
 * Existing browsers that previously installed ngsw-worker.js will fetch this script on
 * update check, immediately activate it, purge all stale CacheStorage entries, unregister
 * the service worker, and reload open tabs so normal refreshes always serve live assets.
 * Intentionally registers NO fetch handler.
 */
self.addEventListener('install', () => {
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    (async () => {
      try {
        if (typeof caches !== 'undefined') {
          const keys = await caches.keys();
          await Promise.all(keys.map((key) => caches.delete(key)));
        }
      } catch {
        // Ignore cache API failures during cleanup.
      }

      try {
        await self.registration.unregister();
      } catch {
        // Ignore unregister failures.
      }

      try {
        const windowClients = await self.clients.matchAll({
          type: 'window',
          includeUncontrolled: true,
        });
        for (const client of windowClients) {
          if ('navigate' in client && typeof client.navigate === 'function') {
            await client.navigate(client.url);
          }
        }
      } catch {
        // Clients will fetch fresh content on next navigation/refresh.
      }
    })(),
  );
});
