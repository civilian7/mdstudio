// MDStudio 확장 API(sc.*). 원본 LumiMD 스크립트와 같은 모양: sc.operation · sc.command · await sc.invoke(이름, 인자) · sc.util.range
// · sc.secrets.get(이름) · fetch(주소, 옵션) · URL · URLSearchParams · 작업 둘째 인자 ctx({signal, progress}).
// 호스트 함수: native.invoke(이름, 인자 JSON) → 결과 JSON, native.result(값 JSON), native.fetch(요청 JSON) → 응답 JSON,
// native.secret(이름), native.aborted(), native.url(입력, 기준). 발견 사항: sc.findings.add(항목 | 항목[]).
(function (native, lumi) {
  const ops = new Map();
  const commands = [];

  // UTF-16 오프셋 → {line(1부터), column(코드 포인트 1부터)}
  function pos(text, off) {
    let line = 1;
    let column = 1;
    for (let i = 0; i < off && i < text.length; ) {
      const c = text.codePointAt(i);
      if (c === 10) {
        line++;
        column = 1;
      } else {
        column++;
      }
      i += c > 0xffff ? 2 : 1;
    }
    return { line, column };
  }

  function named(name, message) {
    const e = new Error(message);
    e.name = name;
    return e;
  }

  // ── URLSearchParams / URL (QuickJS 에 없다; 풀기는 호스트 url 크레이트) ──
  const enc = (s) => encodeURIComponent(s).replace(/%20/g, '+');
  const dec = (s) => decodeURIComponent(String(s).replace(/\+/g, ' '));

  class URLSearchParams {
    constructor(init) {
      this._list = [];
      this._owner = null;
      if (typeof init === 'string') {
        const s = init.startsWith('?') ? init.slice(1) : init;
        for (const part of s.split('&')) {
          if (!part) continue;
          const i = part.indexOf('=');
          this._list.push(i < 0 ? [dec(part), ''] : [dec(part.slice(0, i)), dec(part.slice(i + 1))]);
        }
      } else if (init && typeof init[Symbol.iterator] === 'function') {
        for (const [k, v] of init) this._list.push([String(k), String(v)]);
      } else if (init && typeof init === 'object') {
        for (const k of Object.keys(init)) this._list.push([k, String(init[k])]);
      }
    }
    _sync() {
      if (this._owner) this._owner._setSearch(this.toString());
    }
    append(k, v) {
      this._list.push([String(k), String(v)]);
      this._sync();
    }
    set(k, v) {
      k = String(k);
      const i = this._list.findIndex((p) => p[0] === k);
      if (i < 0) {
        this._list.push([k, String(v)]);
      } else {
        this._list[i][1] = String(v);
        this._list = this._list.filter((p, j) => p[0] !== k || j === i);
      }
      this._sync();
    }
    get(k) {
      const p = this._list.find((p) => p[0] === String(k));
      return p ? p[1] : null;
    }
    getAll(k) {
      return this._list.filter((p) => p[0] === String(k)).map((p) => p[1]);
    }
    has(k) {
      return this._list.some((p) => p[0] === String(k));
    }
    delete(k) {
      this._list = this._list.filter((p) => p[0] !== String(k));
      this._sync();
    }
    forEach(fn) {
      for (const [k, v] of this._list) fn(v, k, this);
    }
    entries() {
      return this._list.map((p) => [p[0], p[1]])[Symbol.iterator]();
    }
    keys() {
      return this._list.map((p) => p[0])[Symbol.iterator]();
    }
    values() {
      return this._list.map((p) => p[1])[Symbol.iterator]();
    }
    [Symbol.iterator]() {
      return this.entries();
    }
    toString() {
      return this._list.map(([k, v]) => `${enc(k)}=${enc(v)}`).join('&');
    }
  }

  class URL {
    constructor(input, base) {
      let p;
      try {
        p = JSON.parse(native.url(String(input), base === undefined ? undefined : String(base)));
      } catch (e) {
        throw new TypeError(e.message);
      }
      this._p = p;
      this._sp = new URLSearchParams(p.search);
      this._sp._owner = this;
    }
    _setSearch(q) {
      this._p.search = q ? `?${q}` : '';
      this._reparse();
    }
    _reparse() {
      const p = this._p;
      const auth = p.username ? `${p.username}${p.password ? ':' + p.password : ''}@` : '';
      const href = `${p.protocol}//${auth}${p.host}${p.pathname}${p.search}${p.hash}`;
      this._p = JSON.parse(native.url(href, undefined));
    }
    get href() { return this._p.href; }
    get protocol() { return this._p.protocol; }
    get username() { return this._p.username; }
    get password() { return this._p.password; }
    get host() { return this._p.host; }
    get hostname() { return this._p.hostname; }
    get port() { return this._p.port; }
    get pathname() { return this._p.pathname; }
    set pathname(v) { this._p.pathname = String(v); this._reparse(); }
    get search() { return this._p.search; }
    set search(v) {
      v = String(v);
      this._p.search = v && !v.startsWith('?') ? `?${v}` : v;
      this._reparse();
      const sp = new URLSearchParams(this._p.search);
      this._sp._list = sp._list;
    }
    get hash() { return this._p.hash; }
    set hash(v) { v = String(v); this._p.hash = v && !v.startsWith('#') ? `#${v}` : v; this._reparse(); }
    get origin() { return this._p.origin; }
    get searchParams() { return this._sp; }
    toString() { return this.href; }
    toJSON() { return this.href; }
  }

  // ── Headers / Response / fetch ──
  class Headers {
    constructor(init) {
      this._list = [];
      if (init instanceof Headers) init = init._list;
      if (Array.isArray(init)) for (const [k, v] of init) this.append(k, v);
      else if (init && typeof init === 'object') for (const k of Object.keys(init)) this.append(k, init[k]);
    }
    append(k, v) {
      this._list.push([String(k).toLowerCase(), String(v)]);
    }
    set(k, v) {
      this.delete(k);
      this.append(k, v);
    }
    get(k) {
      const all = this._list.filter((p) => p[0] === String(k).toLowerCase()).map((p) => p[1]);
      return all.length ? all.join(', ') : null;
    }
    has(k) {
      return this._list.some((p) => p[0] === String(k).toLowerCase());
    }
    delete(k) {
      this._list = this._list.filter((p) => p[0] !== String(k).toLowerCase());
    }
    forEach(fn) {
      for (const [k, v] of this._list) fn(v, k, this);
    }
    entries() {
      return this._list.map((p) => [p[0], p[1]])[Symbol.iterator]();
    }
    [Symbol.iterator]() {
      return this.entries();
    }
  }

  class Response {
    constructor(r) {
      this.status = r.status;
      this.statusText = r.statusText || '';
      this.ok = r.status >= 200 && r.status < 300;
      this.url = r.url || '';
      this.headers = new Headers(r.headers || []);
      this._body = r.body || '';
      this._b64 = r.bodyBase64 || '';
      this.bodyUsed = false;
    }
    async text() {
      this.bodyUsed = true;
      return this._body;
    }
    async json() {
      this.bodyUsed = true;
      return JSON.parse(this._body);
    }
    async arrayBuffer() {
      this.bodyUsed = true;
      return base64Bytes(this._b64).buffer;
    }
  }

  // base64 → Uint8Array(응답 본문 바이트)
  function base64Bytes(b64) {
    const map = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
    const clean = String(b64 || '').replace(/[^A-Za-z0-9+/]/g, '');
    const out = new Uint8Array(Math.floor((clean.length * 3) / 4));
    let o = 0;
    for (let i = 0; i < clean.length; i += 4) {
      const n = (map.indexOf(clean[i]) << 18) | (map.indexOf(clean[i + 1]) << 12) | ((i + 2 < clean.length ? map.indexOf(clean[i + 2]) : 0) << 6) | (i + 3 < clean.length ? map.indexOf(clean[i + 3]) : 0);
      if (o < out.length) out[o++] = (n >> 16) & 255;
      if (i + 2 < clean.length && o < out.length) out[o++] = (n >> 8) & 255;
      if (i + 3 < clean.length && o < out.length) out[o++] = n & 255;
    }
    return out;
  }

  function abortError() {
    return named('AbortError', 'The operation was aborted');
  }

  const runSignal = Object.freeze({
    get aborted() {
      return native.aborted();
    },
    get reason() {
      return native.aborted() ? abortError() : undefined;
    },
    throwIfAborted() {
      if (native.aborted()) throw abortError();
    },
    addEventListener() {},
    removeEventListener() {},
  });

  async function fetch(input, init) {
    init = init || {};
    const signal = init.signal;
    if (signal && signal.aborted) throw abortError();
    const url = input instanceof URL ? input.href : typeof input === 'object' && input && input.url ? String(input.url) : String(input);
    const headers = new Headers(init.headers)._list;
    let body = init.body;
    if (body !== undefined && body !== null && typeof body !== 'string') {
      if (body instanceof URLSearchParams) {
        if (!headers.some((h) => h[0] === 'content-type')) headers.push(['content-type', 'application/x-www-form-urlencoded']);
        body = body.toString();
      } else {
        throw new TypeError('fetch: body must be a string (use JSON.stringify)');
      }
    }
    const req = {
      url,
      method: init.method || 'GET',
      headers,
      body: body === undefined ? null : body,
      timeout_ms: init.totalTimeout || init.timeout || 0,
    };
    // 보내기만 하고 한 번 양보한 뒤 받는다: Promise.all 로 여럿 부르면 함께 나간다
    const started = JSON.parse(native.fetchStart(JSON.stringify(req)));
    if (started.error) throw named(started.error.name === 'NetworkError' ? 'TypeError' : started.error.name, started.error.message);
    await null;
    const r = JSON.parse(native.fetchWait(String(started.id)));
    if (r.error) {
      if (signal && signal.aborted) throw abortError();
      throw named(r.error.name === 'NetworkError' ? 'TypeError' : r.error.name, r.error.message);
    }
    return new Response(r);
  }

  class UsageError extends Error {
    constructor(message) {
      super(message);
      this.name = 'UsageError';
    }
  }

  const sc = Object.freeze({
    operation(name, fn) {
      if (typeof fn !== 'function') throw new TypeError('sc.operation(name, fn): fn must be a function');
      ops.set(String(name), fn);
    },
    command(spec) {
      commands.push(spec);
    },
    invoke: async (name, args) => {
      name = String(name);
      args = args === undefined ? {} : args;
      // 자기 동작(「<내 id>.<동작>」)은 이 실행 안에서 바로 부른다(원본: 자기 자신은 선언 없이)
      const self = native.selfId();
      if (self && name.startsWith(self + '.') && ops.has(name.slice(self.length + 1))) {
        return await ops.get(name.slice(self.length + 1))(args, Object.freeze({ signal: runSignal, progress: () => {} }));
      }
      return JSON.parse(native.invoke(name, JSON.stringify(args)));
    },
    util: Object.freeze({
      range(text, start, end) {
        return { start: pos(String(text), Number(start)), end: pos(String(text), Number(end)) };
      },
    }),
    // ★동기(원본 그대로): 템플릿 글 안에서 바로 쓴다. 매니페스트에 선언한 이름만, 값이 없으면 오류.
    secrets: Object.freeze({
      get: (name) => native.secret(String(name)),
    }),
    // 호스트 API(앱 구성·명령·상태 칸·알림) — sc.invoke('app.describe' …)의 짧은 꼴
    app: Object.freeze({
      describe: async (part) => JSON.parse(native.invoke('app.describe', JSON.stringify(part === undefined ? {} : { part: String(part) }))),
      run: async (command) => JSON.parse(native.invoke('app.command.run', JSON.stringify({ command: String(command) }))),
      // 화면 언어 코드('ko' · 'en' …, 권한 없이). 만드는 글·알림을 앱 언어로 쓸 때.
      locale: async () => JSON.parse(native.invoke('app.locale', '{}')).locale,
    }),
    status: Object.freeze({
      set: async (text, tooltip) =>
        JSON.parse(native.invoke('ui.status.set', JSON.stringify({ text: String(text === undefined || text === null ? '' : text), tooltip: tooltip === undefined ? '' : String(tooltip) }))),
      clear: async () => JSON.parse(native.invoke('ui.status.set', JSON.stringify({ text: '' }))),
    }),
    // 「쓸 수 없는 상황」(커서가 표 밖 …)은 오류가 아니라 사용 안내다: throw new sc.UsageError(글) → 정보 알림 + 보통 줄, 실행은 정상 끝.
    UsageError,
    notify: async (text, level) => JSON.parse(native.invoke('ui.notify', JSON.stringify({ text: String(text), level: level === undefined ? 'info' : String(level) }))),
    // 점검형 플러그인의 발견 사항 → 끝나면 「점검 결과」 탭(플러그인 이름으로 묶임). 항목 하나 또는 배열 — 빈 배열 = 「문제 없음」.
    findings: Object.freeze({
      add: async (items) => JSON.parse(native.invoke('ui.findings.add', JSON.stringify(Array.isArray(items) ? { items } : items === undefined || items === null ? { items: [] } : items))),
    }),
    // 플러그인별 작은 저장소(실행 사이에 남는다, 64KB). 비밀값은 넣지 않는다(평문) — sc.secrets 를 쓴다.
    storage: Object.freeze({
      get: async (key, fallback) => {
        const r = JSON.parse(native.invoke('storage.get', JSON.stringify({ key: String(key) })));
        return r.found ? r.value : fallback;
      },
      set: async (key, value) => JSON.parse(native.invoke('storage.set', JSON.stringify({ key: String(key), value: value === undefined ? null : value }))),
      delete: async (key) => JSON.parse(native.invoke('storage.delete', JSON.stringify({ key: String(key) }))).deleted,
      keys: async () => JSON.parse(native.invoke('storage.keys', '{}')).keys,
      clear: async () => JSON.parse(native.invoke('storage.clear', '{}')).cleared,
    }),
    // 작업 폴더 파일(탭을 열지 않고) — 권한 workspace.read · workspace.write
    workspace: Object.freeze({
      files: async (opts) => JSON.parse(native.invoke('workspace.files', JSON.stringify(opts || {}))),
      read: async (path) => JSON.parse(native.invoke('workspace.read', JSON.stringify({ path: String(path) }))).text,
      exists: async (paths) => JSON.parse(native.invoke('workspace.exists', JSON.stringify({ paths: Array.from(paths, String) }))).exists,
      write: async (path, text) => JSON.parse(native.invoke('workspace.write', JSON.stringify({ path: String(path), text: String(text) }))),
    }),
  });

  lumi.define('sc', sc);
  lumi.define('fetch', fetch);
  lumi.define('URL', URL);
  lumi.define('URLSearchParams', URLSearchParams);
  lumi.define('Headers', Headers);
  lumi.define('Response', Response);
  lumi.define('__mdRun', async (name, argsJson) => {
    const fn = ops.get(name);
    if (!fn) throw new Error(`operation '${name}' is not registered (sc.operation)`);
    const ctx = Object.freeze({
      signal: runSignal,
      // 원본: ctx.progress(퍼센트, 글)
      progress: (percent, text) => {
        if (typeof progress === 'function') progress(Number(percent) || 0, 100, text === undefined ? undefined : String(text));
      },
    });
    let r;
    try {
      r = await fn(JSON.parse(argsJson), ctx);
    } catch (e) {
      if (!(e instanceof UsageError)) throw e;
      JSON.parse(native.invoke('ui.notify', JSON.stringify({ text: String(e.message), level: 'info' })));
      r = null;
    }
    native.result(JSON.stringify(r === undefined ? null : r));
  });
});
