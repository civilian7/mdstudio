// lumi-script 샌드박스 머리글(docs/110 §10). 엔진이 `(native, cfg)`로 한 번 부르고, 돌려준 `api`는 Rust 만 쥔다
// (스크립트는 `native`·`api`에 닿을 수 없다 — 이 함수의 닫힌 변수다). 스크립트보다 먼저 strict 로 돈다.
//
// 하는 일: ① 전역을 허용 목록만 남기고 지운다(능력·비결정 전역 제거) ② eval·Function 생성자 막기 ③ Date 를 UTC·값 필수로,
// Math.random 막기 ④ console ⑤ 단계별 ctx 만들기·emit 버퍼. 검증의 경계는 Rust 다 — 여기 검사는 줄 번호를 붙이려는 것.
(function (native, cfg) {
  'use strict';
  const G = globalThis;
  // 스크립트가 바꿔도 머리글이 흔들리지 않게 쓸 것을 먼저 쥔다
  const O = Object;
  const freeze = O.freeze, isFrozen = O.isFrozen, keys = O.keys, defineProperty = O.defineProperty;
  const getOwnPropertyNames = O.getOwnPropertyNames, getPrototypeOf = O.getPrototypeOf, hasOwn = O.hasOwn;
  const isArray = Array.isArray, isView = ArrayBuffer.isView;
  const apply = Reflect.apply, construct = Reflect.construct, deleteProperty = Reflect.deleteProperty;
  const imul = Math.imul, floor = Math.floor;
  const StringCtor = String, MapCtor = Map, SetCtor = Set;
  const mapHas = Map.prototype.has, mapSet = Map.prototype.set, setHas = Set.prototype.has;
  const jsonStringify = JSON.stringify;
  const reExec = RegExp.prototype.exec;
  const RealDate = Date, dateUTC = Date.UTC, dateParse = Date.parse;
  const DP = Date.prototype;
  const dateGetTime = DP.getTime, dateToISO = DP.toISOString;

  const fail = (msg) => native.apiError(StringCtor(msg)); // 잡을 수 없는 오류로 던진다(돌아오지 않음)
  const describe = (v) => (typeof v === 'string' ? jsonStringify(v) : v === null ? 'null' : typeof v);

  // ── ① 전역 허용 목록(표준 ES 내장만). 나머지(performance·WeakRef·FinalizationRegistry·SharedArrayBuffer·Atomics·eval …)는 지운다. ──
  const KEEP = new SetCtor([
    'globalThis', 'undefined', 'NaN', 'Infinity',
    'Object', 'Function', 'Array', 'Number', 'Boolean', 'String', 'Symbol', 'BigInt', 'Date', 'RegExp', 'Promise', 'Proxy', 'Reflect',
    'JSON', 'Math', 'Map', 'Set', 'WeakMap', 'WeakSet', 'Iterator',
    'Error', 'AggregateError', 'EvalError', 'RangeError', 'ReferenceError', 'SyntaxError', 'TypeError', 'URIError', 'InternalError',
    'SuppressedError', 'DisposableStack', 'AsyncDisposableStack',
    'ArrayBuffer', 'DataView', 'Int8Array', 'Uint8Array', 'Uint8ClampedArray', 'Int16Array', 'Uint16Array', 'Int32Array', 'Uint32Array',
    'BigInt64Array', 'BigUint64Array', 'Float16Array', 'Float32Array', 'Float64Array',
    'parseInt', 'parseFloat', 'isNaN', 'isFinite', 'decodeURI', 'decodeURIComponent', 'encodeURI', 'encodeURIComponent', 'escape', 'unescape',
    'queueMicrotask',
  ]);
  const globals = getOwnPropertyNames(G);
  for (let i = 0; i < globals.length; i++) {
    const name = globals[i];
    if (apply(setHas, KEEP, [name])) continue;
    if (!deleteProperty(G, name)) throw new Error('sandbox: could not remove global ' + name);
  }
  const symbols = O.getOwnPropertySymbols(G);
  for (let i = 0; i < symbols.length; i++) deleteProperty(G, symbols[i]);

  // ── ② 문자열로 코드 만들기 막기: Function·GeneratorFunction·AsyncFunction 생성자. 전역 eval 은 위에서 지웠다. ──
  const FnProto = Function.prototype;
  const blocked = function Function() {
    throw new EvalError('code generation from strings is not available in the sandbox');
  };
  defineProperty(blocked, 'prototype', { value: FnProto });
  const fnProtos = [FnProto, getPrototypeOf(function* () {}), getPrototypeOf(async function () {}), getPrototypeOf(async function* () {})];
  for (let i = 0; i < fnProtos.length; i++) defineProperty(fnProtos[i], 'constructor', { value: blocked, writable: false, configurable: false });
  defineProperty(G, 'Function', { value: blocked, writable: true, configurable: true, enumerable: false });

  // ── ③ 결정성: 시각은 ctx.now 로만, 난수는 ctx.random(seed) 로만, 시간대는 늘 UTC(PC 마다 같은 결과) ──
  const LOCAL_ISO = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?$/;
  const fixDateText = (v) => (typeof v === 'string' && apply(reExec, LOCAL_ISO, [v]) !== null ? v + 'Z' : v);
  const SandboxDate = function Date(...args) {
    if (new.target === undefined) throw new TypeError('Date() is not available in the sandbox: use new Date(ctx.now)');
    if (args.length === 0) throw new TypeError('new Date() without a value is not available in the sandbox: use new Date(ctx.now)');
    if (args.length === 1) return construct(RealDate, [fixDateText(args[0])], new.target);
    return construct(RealDate, [apply(dateUTC, null, args)], new.target);
  };
  defineProperty(SandboxDate, 'prototype', { value: DP });
  defineProperty(DP, 'constructor', { value: SandboxDate, writable: true, configurable: true });
  SandboxDate.UTC = dateUTC;
  SandboxDate.parse = function parse(s) { return apply(dateParse, RealDate, [fixDateText(s)]); };
  SandboxDate.now = function now() { throw new TypeError('Date.now() is not available in the sandbox: use ctx.now'); };
  const parts = ['FullYear', 'Month', 'Date', 'Hours', 'Minutes', 'Seconds', 'Milliseconds'];
  for (let i = 0; i < parts.length; i++) {
    DP['get' + parts[i]] = DP['getUTC' + parts[i]];
    DP['set' + parts[i]] = DP['setUTC' + parts[i]];
  }
  DP.getDay = DP.getUTCDay;
  DP.getYear = function getYear() { return this.getUTCFullYear() - 1900; };
  deleteProperty(DP, 'setYear');
  const isoOf = (d) => { const t = apply(dateGetTime, d, []); return t !== t ? null : apply(dateToISO, d, []); };
  DP.getTimezoneOffset = function getTimezoneOffset() { const t = apply(dateGetTime, this, []); return t !== t ? NaN : 0; };
  DP.toString = DP.toLocaleString = function toString() { const s = isoOf(this); return s === null ? 'Invalid Date' : s; };
  DP.toDateString = DP.toLocaleDateString = function toDateString() { const s = isoOf(this); return s === null ? 'Invalid Date' : s.slice(0, 10); };
  DP.toTimeString = DP.toLocaleTimeString = function toTimeString() { const s = isoOf(this); return s === null ? 'Invalid Date' : s.slice(11, 19); };
  defineProperty(G, 'Date', { value: SandboxDate, writable: true, configurable: true, enumerable: false });
  defineProperty(Math, 'random', {
    value: function random() { throw new TypeError('Math.random() is not available in the sandbox: use ctx.random(seed)'); },
    writable: true, configurable: true,
  });

  // ── ④ console(디버깅용, 호스트가 줄 수·크기를 자른다) ──
  const show = (v) => {
    if (typeof v === 'string') return v;
    try {
      const j = jsonStringify(v, (k, x) => (typeof x === 'bigint' ? StringCtor(x) + 'n' : x));
      return j === undefined ? StringCtor(v) : j;
    } catch (e) {
      try { return StringCtor(v); } catch (e2) { return '[' + typeof v + ']'; }
    }
  };
  const print = (level) => function () {
    let s = '';
    for (let i = 0; i < arguments.length; i++) s += (i ? ' ' : '') + show(arguments[i]);
    native.log(level, s);
  };
  defineProperty(G, 'console', {
    value: freeze({ log: print('log'), info: print('info'), warn: print('warn'), error: print('error'), debug: print('log') }),
    writable: true, configurable: true, enumerable: false,
  });

  // ── ⑤ ctx ──
  const deepFreeze = (v, d) => {
    if (v !== null && typeof v === 'object' && !isView(v) && !isFrozen(v) && d < 64) {
      freeze(v);
      const ks = keys(v);
      for (let i = 0; i < ks.length; i++) deepFreeze(v[ks[i]], d + 1);
    }
    return v;
  };
  const now = StringCtor(cfg.now);
  const info = deepFreeze(cfg.info === undefined ? null : cfg.info, 0);
  const lookups = info !== null && typeof info === 'object' && hasOwn(info, 'lookups') && info.lookups !== null && typeof info.lookups === 'object' ? info.lookups : null;

  /** 결정적 난수: 같은 seed 면 늘 같은 수열(mulberry32, seed 는 FNV-1a 로 32비트). */
  function random(seed) {
    if (typeof seed !== 'number' && typeof seed !== 'string') throw new TypeError('ctx.random(seed): seed must be a number or a string');
    const s = StringCtor(seed);
    let h = 0x811c9dc5;
    for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = imul(h, 0x01000193); }
    let a = h >>> 0;
    const next = function () {
      a = (a + 0x6d2b79f5) | 0;
      let t = imul(a ^ (a >>> 15), 1 | a);
      t = (t + imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    next.int = function (min, max) {
      min = floor(min); max = floor(max);
      if (!(max >= min)) throw new RangeError('random.int(min, max): max must be >= min');
      return min + floor(next() * (max - min + 1));
    };
    next.pick = function (list) {
      if (!isArray(list) || list.length === 0) throw new TypeError('random.pick(list): list must be a non-empty array');
      return list[floor(next() * list.length)];
    };
    return freeze(next);
  }

  /** 호스트가 준 찾기 표(`info.lookups[name][key]`), 없으면 null. */
  function lookup(name, key) {
    if (lookups === null || typeof name !== 'string' || !hasOwn(lookups, name)) return null;
    const m = lookups[name];
    const k = StringCtor(key);
    return m !== null && typeof m === 'object' && hasOwn(m, k) ? m[k] : null;
  }

  let options = freeze({});
  let outTables = null; // Map<이름, true>
  let emitting = false, cap = 0, n = 0, bufT = [], bufR = [];

  function emit(table, row) {
    if (!emitting) fail('ctx.emit(table, row) can only be called during transform, begin or end');
    if (typeof table !== 'string' || outTables === null || !apply(mapHas, outTables, [table])) {
      fail('ctx.emit(table, row): unknown table ' + describe(table));
    }
    if (row === null || typeof row !== 'object' || isArray(row)) fail('ctx.emit(table, row): row must be a plain object (got ' + describe(row) + ')');
    if (n >= cap) native.emitLimit(cap);
    bufR[n] = { ...row }; // 지금 값으로 복사(같은 객체를 고쳐 다시 내도 앞의 행이 바뀌지 않게)
    bufT[n] = table;
    n++;
  }

  const planCtx = (target, pkg, answers) => freeze({
    target: deepFreeze(target, 0),
    package: deepFreeze(pkg, 0),
    options: deepFreeze(answers, 0),
    now, info, random, lookup,
    include(names) { native.include(names); },
    exclude(names) { native.exclude(names); },
    onConflict(table, mode) { native.onConflict(table, mode); },
    rename(from, to) { native.rename(from, to); },
    ask(id, spec) { return native.ask(id, spec); },
    sql(text, opts) { native.sql(text, opts); },
    note(message) { native.note(message); },
  });

  let tctx = null, actx = null;
  const transformCtx = () => tctx || (tctx = freeze({ options, now, info, random, lookup, emit }));
  const afterCtx = () => actx || (actx = freeze({
    options, now, info, random, lookup,
    resetSequences(tables) { native.resetSequences(tables); },
    createIndexes() { native.createIndexes(); },
    analyze() { native.analyze(); },
    openErd(path) { native.openErd(path); },
    note(message) { native.note(message); },
    sql(text, opts) { native.sql(text, opts); },
  }));

  // Rust 만 쓰는 손잡이
  return freeze({
    planCtx,
    transformCtx,
    afterCtx,
    setOptions(o) { options = deepFreeze(o, 0); tctx = null; actx = null; },
    setOutput(names) {
      const m = new MapCtor();
      for (let i = 0; i < names.length; i++) apply(mapSet, m, [names[i], true]);
      outTables = m;
    },
    beginEmits(c) { emitting = true; cap = c; n = 0; bufT = []; bufR = []; },
    takeEmits() { const out = [bufT, bufR, n]; emitting = false; cap = 0; n = 0; bufT = []; bufR = []; return out; },
    // 단계 이름 → 함수(없으면 undefined). 정식 꼴은 `export default { plan, transform, after }`.
    fn(main, name) { const f = main[name]; return typeof f === 'function' ? f : undefined; },
  });
})
