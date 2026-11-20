/* MIT. See LICENSE. */
(() => {
  'use strict';
  const workerURL = new URL('isolation-worker.js', document.currentScript.src);
  const reloadKey = 'rascal-wasm-isolation-reload';
  window.rascalIsolation = (async () => {
    if (crossOriginIsolated) {
      sessionStorage.removeItem(reloadKey);
      if (navigator.serviceWorker?.controller?.scriptURL === workerURL.href) {
        await navigator.serviceWorker.register(workerURL, {updateViaCache:'none'});
      }
      return;
    }
    if (!isSecureContext || !('serviceWorker' in navigator)) {
      throw new Error('Browser isolation requires HTTPS or localhost and service worker support.');
    }
    await navigator.serviceWorker.register(workerURL, {updateViaCache:'none'});
    await navigator.serviceWorker.ready;
    if (!navigator.serviceWorker.controller) {
      await new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
          navigator.serviceWorker.removeEventListener('controllerchange', controlled);
          reject(new Error('The isolation service worker did not take control. Reload the page.'));
        }, 15000);
        function controlled() {
          clearTimeout(timer);
          navigator.serviceWorker.removeEventListener('controllerchange', controlled);
          resolve();
        }
        navigator.serviceWorker.addEventListener('controllerchange', controlled);
      });
    }
    if (sessionStorage.getItem(reloadKey)) {
      throw new Error('The browser did not enable isolation after reload. Allow service workers and reload the page.');
    }
    sessionStorage.setItem(reloadKey, '1');
    location.reload();
    await new Promise(() => {});
  })();
  // The page displays startup failures after the document loads.
  window.rascalIsolation.catch(() => {});
})();
