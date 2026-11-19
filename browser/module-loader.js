/** Fetch configured project sources. Rust prepares dependencies before execution. */
export class ProjectModules {
  constructor({ entryModule, roots, exchange, interrupted }) {
    this.entryModule = entryModule;
    this.roots = roots;
    this.exchange = exchange;
    this.interrupted = interrupted;
    this.sources = new Map();
  }

  async evaluate(request, signal) {
    this.preparationFailed=true;
    const sources = new Map(this.sources);
    const supplied = request.workspace?.modules || [];
    let active = request.workspace?.active;
    if (!active) {
      if (!this.entryModule) throw problem('ModuleImport', 'An entry module or editor workspace is required.');
      if (!sources.has(this.entryModule)) sources.set(this.entryModule, await this.fetch(this.entryModule, signal));
      active = sources.get(this.entryModule).source;
    }
    for (;;) {
      this.check(signal);
      const inputs = new Map([...sources.values()].map(input => [input.source, input]));
      const expectedModules = Object.fromEntries([...sources].map(([name,input]) => [input.source,name]));
      for (const input of supplied) {
        inputs.set(input.source,input);
        delete expectedModules[input.source];
      }
      const workspace = {active,modules:[...inputs.values()]};
      const prepared = this.exchange('module_prepare', {source:request.source,code:request.code,workspace,expectedModules});
      if (prepared.diagnostic) return {...failure(prepared.diagnostic), module:null};
      // All fetched headers passed Rust validation. Keep source, including after a later fetch failure.
      this.sources = new Map(sources);
      if (!prepared.missingModules.length) {
        this.check(signal);
        this.preparationFailed=false;
        return this.exchange('repl_evaluate', {...request,workspace});
      }
      for (const missing of prepared.missingModules) {
        if (sources.has(missing.name)) throw problem('ModuleNameMismatch', `Module ${missing.name} remains unavailable after its source was supplied.`, missing.location);
        try { sources.set(missing.name, await this.fetch(missing.name, signal)); }
        catch (error) { error.location ||= missing.location; throw error; }
      }
    }
  }

  check(signal) {
    if (signal.aborted || this.interrupted()) throw problem('Interrupted', 'Module loading was interrupted.');
  }

  async fetch(name, signal) {
    if (!/^[A-Za-z_][A-Za-z0-9_-]*(?:::[A-Za-z_][A-Za-z0-9_-]*)*$/.test(name)) throw problem('ModuleImport', `Module name ${name} cannot be resolved to a source path.`);
    const relative = name.split('::').map(encodeURIComponent).join('/') + '.rsc';
    for (const root of this.roots) {
      this.check(signal);
      const url = new URL(relative,root);
      let response;
      try {response = await fetch(url,{signal});}
      catch (error) {
        this.check(signal);
        throw problem('ModuleFetch', `Cannot load ${name} from ${url}: ${error.message}`);
      }
      if (response.status === 404) continue;
      if (!response.ok) throw problem('ModuleFetch', `Cannot load ${name} from ${url}: HTTP ${response.status}.`);
      let code;
      try {code=await response.text();}
      catch(error) {this.check(signal);throw problem('ModuleFetch',`Cannot read ${name} from ${url}: ${error.message}`);}
      this.check(signal);
      return {source:url.href,code};
    }
    throw problem('ModuleImport', `Module ${name} was not found in the configured source roots.`);
  }
}

function problem(kind,message,location) {return Object.assign(new Error(message),{kind,location});}
export function failure(diagnostic) {return {preview:null,display:null,value:null,output:'',diagnostic};}
