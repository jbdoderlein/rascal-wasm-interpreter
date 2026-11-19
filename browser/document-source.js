import { frameBootstrap } from './frame-bootstrap.js';

/** Resolve declared document assets. Nested asset requests follow browser URL rules. */
export function applicationDocument(html, { nonce, applicationId, assetBaseURL = document.baseURI, assetRoots = {} }) {
  const base = new URL(assetBaseURL, document.baseURI);
  if (!['http:','https:'].includes(base.protocol)) throw new Error('The application asset base must use HTTP or HTTPS.');
  const entries = Object.entries(assetRoots).map(([prefix, root]) => {
    let source = prefix;
    if (!prefix.startsWith('/')) {
      const url = new URL(prefix);
      if (!['http:','https:'].includes(url.protocol) || url.search || url.hash) throw new Error('Asset roots must use HTTP or HTTPS directories.');
      source = url.href;
    }
    if (!source.endsWith('/')) throw new Error('An asset prefix must end with a slash.');
    const target = new URL(root, base);
    if (!['http:','https:'].includes(target.protocol) || target.search || target.hash) throw new Error('Asset roots must use HTTP or HTTPS directories.');
    if (!target.pathname.endsWith('/')) target.pathname += '/';
    return [source, target.href];
  }).sort((a,b) => b[0].length-a[0].length);
  const parsed = new DOMParser().parseFromString(html, 'text/html');
  const baseElement = parsed.querySelector('base[href]') || parsed.createElement('base');
  const documentBase = new URL(baseElement.getAttribute('href') || base.href, base);
  if (!['http:','https:'].includes(documentBase.protocol)) throw new Error('The document base must use HTTP or HTTPS.');
  baseElement.href = documentBase.href;
  for (const element of parsed.querySelectorAll('[src],link[href]')) {
    // Opaque application frames need CORS requests under COEP require-corp.
    if (!element.hasAttribute('crossorigin') && (element.localName === 'script' || element.localName === 'link' && element.rel === 'stylesheet')) {
      element.setAttribute('crossorigin', 'anonymous');
    }
    for (const name of ['src','href']) {
      if (!element.hasAttribute(name) || name === 'href' && element.localName !== 'link') continue;
      const url = new URL(element.getAttribute(name), documentBase);
      for (const [source,target] of entries) {
        if (source.startsWith('/') && url.origin === documentBase.origin && url.pathname.startsWith(source)) {
          element.setAttribute(name, target + url.pathname.slice(source.length) + url.search + url.hash); break;
        }
        if (!source.startsWith('/') && url.href.startsWith(source)) {
          element.setAttribute(name, target + url.href.slice(source.length)); break;
        }
      }
    }
  }
  const bootstrap = parsed.createElement('script');
  const config = { nonce, applicationId, callbackOrigin: documentBase.origin, assetRoots: entries };
  bootstrap.textContent = `(${frameBootstrap.toString()})(${JSON.stringify(config)})`.replace(/<\/script/gi, '<\\/script');
  parsed.head.prepend(bootstrap);
  parsed.head.prepend(baseElement);
  return '<!doctype html>\n' + parsed.documentElement.outerHTML;
}
