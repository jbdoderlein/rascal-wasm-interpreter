'use strict';
const fs = require('node:fs');
const path = require('node:path');

// File-backed test host. Production browsers use the separate IO worker.
module.exports = function resourceReader(roots, exports) {
  return (pointer, length) => {
    const runtime = exports();
    const result = (status, bytes = Buffer.alloc(0)) => {
      const pointer = runtime.resource_result_resize(bytes.length);
      if (!pointer) return 5;
      new Uint8Array(runtime.memory.buffer, pointer, bytes.length).set(bytes);
      return status;
    };
    try {
      const uri = new TextDecoder('utf-8', {fatal:true}).decode(new Uint8Array(runtime.memory.buffer,pointer,length));
      const location = new URL(uri);
      if (location.protocol !== 'project:' || !Object.hasOwn(roots, location.host)) return result(3,Buffer.from('No project root is configured.'));
      const root = fs.realpathSync(roots[location.host]);
      const parts = location.pathname.split('/').slice(1).map(decodeURIComponent);
      if (parts.some(part => !part || part==='.' || part==='..' || /[\\/\0]/.test(part))) return result(3);
      const file = fs.realpathSync(path.join(root,...parts));
      if (!file.startsWith(root+path.sep)) return result(3);
      if (fs.statSync(file).size > 8*1024*1024) return result(5,Buffer.from('The resource byte limit was reached.'));
      return result(0,fs.readFileSync(file));
    } catch(error) {
      return result(error.code==='ENOENT'?1:2,Buffer.from(error.message));
    }
  };
};
