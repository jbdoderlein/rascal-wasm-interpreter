export const CAPACITY = 64 * 1024;
export const HEADER_BYTES = 12;
export const MAX_BYTES = 8 * 1024 * 1024;
export const TIMEOUT_MS = 30000;
export const STATE = 0, LENGTH = 1, STATUS = 2;
export const EMPTY = 0, DATA = 1, DONE = 2, CANCELED = 3, FAILED = 4;
export const OK = 0, NOT_FOUND = 1, IO = 2, UNSUPPORTED = 3, INTERRUPTED = 4, LIMIT = 5;

/** Reject unsafe paths before URL normalization can remove their segments. */
function segments(path) {
  return path.split('/').map(segment => {
    const decoded = decodeURIComponent(segment);
    if (decoded === '.' || decoded === '..' || /[\\/\u0000-\u001f\u007f]/.test(decoded)) {
      throw new Error('The resource path is not supported.');
    }
    return decoded;
  });
}

export function resolveProjectRoots(roots, base) {
  if (!roots || typeof roots !== 'object' || Array.isArray(roots)) {
    throw new Error('Project roots must map names to HTTP directories.');
  }
  return Object.fromEntries(Object.entries(roots).map(([name, root]) => {
    if (!/^[A-Za-z0-9_.~-]+$/.test(name) || typeof root !== 'string' || /[\\\u0000-\u0020\u007f?#]/.test(root)) {
      throw new Error('The project root is invalid.');
    }
    const url = new URL(root, base);
    if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password || url.search || url.hash) {
      throw new Error('Project roots must be HTTP directories without credentials, a query, or a fragment.');
    }
    if (!url.pathname.endsWith('/')) url.pathname += '/';
    return [name, url.href];
  }));
}

export function resourceURL(uri, roots) {
  const match = /^project:\/\/([A-Za-z0-9_.~-]+)(\/[^?#]*)$/.exec(uri);
  if (!match || /[\\\u0000-\u0020\u007f]/.test(uri) || !Object.hasOwn(roots, match[1])) {
    throw new Error('The project resource has no configured resolver.');
  }
  const path = segments(match[2]).slice(1);
  if (path.some(segment => !segment)) throw new Error('The resource path must identify a file.');
  const root = new URL(roots[match[1]]);
  const url = new URL(path.map(encodeURIComponent).join('/'), root);
  if (url.origin !== root.origin || !url.pathname.startsWith(root.pathname) || url.search || url.hash) {
    throw new Error('The resource path is outside the project root.');
  }
  return url.href;
}
