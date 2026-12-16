// Window-scoped fallback for sites which cache compiled assets on first load.
// Keep the cache local to this document. Never expose a native storage bridge.
(() => {
  if (!isSecureContext || 'caches' in window) return;
  const token = Symbol();
  class Cache {
    constructor(secret) { if (secret !== token) throw new TypeError('Illegal constructor'); }
    get [Symbol.toStringTag]() { return 'Cache'; }
  }
  class CacheStorage {
    constructor(secret) { if (secret !== token) throw new TypeError('Illegal constructor'); }
    get [Symbol.toStringTag]() { return 'CacheStorage'; }
  }
  Object.defineProperty(window,'Cache',{value:Cache,configurable:true});
  Object.defineProperty(window,'CacheStorage',{value:CacheStorage,configurable:true});
  const stores = new Map();
  const MAX_BYTES = 24 * 1024 * 1024;
  const MAX_ITEMS = 48;
  const request = value => value instanceof Request ? value : new Request(value);
  const key = (r, opts = {}) => {
    const u = new URL(r.url);
    u.hash = '';
    if (opts.ignoreSearch) u.search = '';
    return u.href;
  };
  function newCache() {
    const entries = new Map();
    let bytes = 0;
    function remove(k) {
      if (!entries.has(k)) return false;
      bytes -= entries.get(k).size;
      return entries.delete(k);
    }
    function matches(value, opts = {}) {
      if (value === undefined) return Array.from(entries.values());
      const r = request(value);
      if (r.method !== 'GET' && !opts.ignoreMethod) return [];
      return Array.from(entries.values()).filter(e =>
        key(e.r,opts) === key(r,opts) &&
        (opts.ignoreVary || e.vary.every(h => e.r.headers.get(h) === r.headers.get(h))));
    }
    const cache = {
      async match(value, opts) { return matches(value,opts)[0]?.response.clone(); },
      async matchAll(value, opts) { return matches(value,opts).map(e => e.response.clone()); },
      async keys(value, opts) { return matches(value,opts).map(e => e.r.clone()); },
      async delete(value, opts) {
        const list = matches(value, opts);
        for (const e of list) remove(key(e.r));
        return list.length !== 0;
      },
      async put(value, response) {
        const r = request(value);
        const vary = (response.headers.get('vary') || '').split(',').map(s=>s.trim()).filter(Boolean);
        if (r.method !== 'GET' || !/^https?:/.test(r.url) || response.status === 206 ||
            vary.includes('*') || response.bodyUsed) throw new TypeError('Uncacheable response');
        const size = Number(response.headers.get('content-length'));
        if (!Number.isSafeInteger(size) || size <= 0 || size > MAX_BYTES ||
            response.headers.has('content-encoding')) return;
        const copy = response.clone();
        remove(key(r));
        while (bytes + size > MAX_BYTES || entries.size >= MAX_ITEMS) remove(entries.keys().next().value);
        entries.set(key(r),{r:r.clone(),response:copy,vary,size});
        bytes += size;
      },
      async add(value) {
        const response = await fetch(value);
        if (!response.ok) throw new TypeError('Fetch failed');
        return cache.put(value,response);
      },
      async addAll(values) { for (const value of values) await cache.add(value); }
    };
    return Object.assign(new Cache(token),cache);
  }
  const storage = {
    async open(name) {
      name=String(name);
      if (!stores.has(name)) {
        if (stores.size >= 3) stores.delete(stores.keys().next().value);
        stores.set(name,newCache());
      }
      return stores.get(name);
    },
    async has(name) { return stores.has(String(name)); },
    async keys() { return Array.from(stores.keys()); },
    async delete(name) { return stores.delete(String(name)); },
    async match(value,opts={}) {
      for(const [name,cache] of stores) {
        if (opts.cacheName !== undefined && opts.cacheName !== name) continue;
        const hit = await cache.match(value,opts);
        if (hit) return hit;
      }
    }
  };
  Object.defineProperty(window,'caches',{value:Object.assign(new CacheStorage(token),storage),configurable:true});
})();
