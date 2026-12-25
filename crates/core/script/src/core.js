// lumi-script 기본 전역(엔진 내장). 엔진이 `(native, file)`로 부르고, 돌려준 `lumi` 도우미를 다른 모듈 머리글에 넘긴다.
// 사용자 스크립트는 sloppy 모드지만 이 파일은 strict 로 돈다.
(function (native, file) {
  'use strict';
  const INSPECT = Symbol.for('lumi.inspect');

  // ── Decimal: 정확한 10진수(rust_decimal). 연산은 메서드로, 연산자(+ - …)는 valueOf(Number)로 떨어진다(근사). ──
  class Decimal {
    #v;
    constructor(v) {
      if (v instanceof Decimal) {
        this.#v = v.toString();
      } else if (typeof v === 'bigint') {
        this.#v = native.decNorm(v.toString());
      } else if (typeof v === 'number') {
        if (!Number.isFinite(v)) throw new RangeError('Decimal: not a finite number: ' + v);
        this.#v = native.decNorm(String(v));
      } else if (typeof v === 'string') {
        this.#v = native.decNorm(v);
      } else {
        throw new TypeError('Decimal: expected string, number or bigint');
      }
    }
    static #of(x) { return x instanceof Decimal ? x : new Decimal(x); }
    toString() { return this.#v; }
    toJSON() { return this.#v; }
    valueOf() { return Number(this.#v); }
    toNumber() { return Number(this.#v); }
    add(x) { return new Decimal(native.decOp('add', this.#v, Decimal.#of(x).toString())); }
    sub(x) { return new Decimal(native.decOp('sub', this.#v, Decimal.#of(x).toString())); }
    mul(x) { return new Decimal(native.decOp('mul', this.#v, Decimal.#of(x).toString())); }
    div(x) { return new Decimal(native.decOp('div', this.#v, Decimal.#of(x).toString())); }
    mod(x) { return new Decimal(native.decOp('rem', this.#v, Decimal.#of(x).toString())); }
    neg() { return new Decimal(native.decOp('neg', this.#v, '0')); }
    abs() { return new Decimal(native.decOp('abs', this.#v, '0')); }
    cmp(x) { return native.decCmp(this.#v, Decimal.#of(x).toString()); }
    eq(x) { return this.cmp(x) === 0; }
    lt(x) { return this.cmp(x) < 0; }
    gt(x) { return this.cmp(x) > 0; }
    isZero() { return this.cmp('0') === 0; }
    /** 소수 n 자리로 반올림(0에서 먼 쪽). */
    round(n) { return new Decimal(native.decRound(this.#v, n === undefined ? 0 : n)); }
    toFixed(n) { return native.decFixed(this.#v, n === undefined ? 0 : n); }
    get [Symbol.toStringTag]() { return 'Decimal'; }
  }
  Object.freeze(Decimal.prototype);

  // ── console: 출력 탭(앱)·stdout(CLI) ──
  function inspect(v, depth, seen) {
    depth = depth || 0;
    seen = seen || [];
    if (v === null) return 'null';
    if (v === undefined) return 'undefined';
    const t = typeof v;
    if (t === 'string') return depth ? JSON.stringify(v) : v;
    if (t === 'number' || t === 'boolean') return String(v);
    if (t === 'bigint') return v.toString() + 'n';
    if (t === 'symbol') return v.toString();
    if (t === 'function') return '[Function ' + (v.name || 'anonymous') + ']';
    if (typeof v[INSPECT] === 'function') return String(v[INSPECT]());
    if (v instanceof Decimal) return v.toString();
    if (v instanceof Date) return isNaN(v.getTime()) ? 'Invalid Date' : v.toISOString();
    if (v instanceof Error) return (v.name || 'Error') + ': ' + v.message;
    if (v instanceof Uint8Array) return 'Uint8Array(' + v.length + ')';
    if (seen.indexOf(v) >= 0) return '[Circular]';
    if (depth > 4) return Array.isArray(v) ? '[Array]' : '[Object]';
    seen = seen.concat([v]);
    if (Array.isArray(v)) {
      const items = v.slice(0, 100).map((x) => inspect(x, depth + 1, seen));
      if (v.length > 100) items.push('… ' + (v.length - 100) + ' more');
      return '[' + items.join(', ') + ']';
    }
    if (v instanceof Map) {
      const items = [];
      for (const [k, x] of v) {
        if (items.length >= 100) { items.push('…'); break; }
        items.push(inspect(k, depth + 1, seen) + ' => ' + inspect(x, depth + 1, seen));
      }
      return 'Map(' + v.size + ') {' + items.join(', ') + '}';
    }
    if (v instanceof Set) {
      return 'Set(' + v.size + ') {' + Array.from(v).slice(0, 100).map((x) => inspect(x, depth + 1, seen)).join(', ') + '}';
    }
    const keys = Object.keys(v);
    const items = keys.slice(0, 100).map((k) => (/^[A-Za-z_$\u0080-￿][\w$\u0080-￿]*$/.test(k) ? k : JSON.stringify(k)) + ': ' + inspect(v[k], depth + 1, seen));
    if (keys.length > 100) items.push('…');
    return '{' + items.join(', ') + '}';
  }
  const print = (level) => function () {
    const parts = [];
    for (let i = 0; i < arguments.length; i++) parts.push(inspect(arguments[i]));
    native.print(level, parts.join(' '), callerLine());
  };
  // console.table(data, columns?): 객체 배열(또는 값 배열)을 글자 수로 맞춘 표로. 결과(Result)처럼 자기 표가 있는 값은 그것을,
  // 배열이 아니면 console.log 와 같다. 100행·열 40자까지(DB 결과 표 `console.log(r)`와 같은 꼴).
  function tableText(data, columns) {
    const rows = Array.isArray(data) ? data : null;
    if (!rows) return inspect(data);
    if (!rows.length) return '(0 rows)';
    const cellText = (v) => {
      const s = typeof v === 'string' ? v : inspect(v, 1);
      return s.replace(/[\r\n\t]/g, ' ');
    };
    const objects = rows.every((r) => r !== null && typeof r === 'object' && !Array.isArray(r) && !(r instanceof Date) && !(r instanceof Decimal));
    let keys;
    if (Array.isArray(columns)) keys = columns.map(String);
    else if (objects) {
      keys = [];
      for (const r of rows.slice(0, 100)) for (const k of Object.keys(r)) if (keys.indexOf(k) < 0) keys.push(k);
    } else keys = ['Values'];
    const shown = rows.slice(0, 100);
    const cells = [keys].concat(shown.map((r) => (objects ? keys.map((k) => (k in r ? cellText(r[k]) : '')) : [cellText(r)])));
    const widths = keys.map((_, c) => Math.min(40, Math.max.apply(null, cells.map((row) => [...row[c]].length))));
    const fit = (s, w) => { const ch = [...s].slice(0, w); return ch.join('') + ' '.repeat(w - ch.length); };
    const lines = cells.map((row) => row.map((v, c) => fit(v, widths[c])).join(' | ').replace(/\s+$/, ''));
    lines.splice(1, 0, widths.map((w) => '-'.repeat(w)).join('-+-'));
    lines.push((rows.length > shown.length ? '… ' : '') + '(' + rows.length + ' rows)');
    return lines.join('\n');
  }
  const console = {
    log: print('log'),
    info: print('info'),
    warn: print('warn'),
    error: print('error'),
    debug: print('log'),
    table(data, columns) {
      const text = data !== null && typeof data === 'object' && typeof data[INSPECT] === 'function' ? String(data[INSPECT]()) : tableText(data, columns);
      native.print('log', text, callerLine());
    },
  };

  /** 이 호출을 부른 사용자 스크립트 줄(오류·출력 위치). 모르면 0. */
  function callerLine() {
    const s = new Error().stack || '';
    const lines = s.split('\n');
    for (let i = 0; i < lines.length; i++) {
      const at = lines[i].indexOf(file + ':');
      if (at < 0) continue;
      const m = /^:(\d+)/.exec(lines[i].slice(at + file.length));
      if (m) return Number(m[1]);
    }
    return 0;
  }

  const define = (name, value) =>
    Object.defineProperty(globalThis, name, { value, writable: true, configurable: true, enumerable: false });
  define('console', console);
  define('Decimal', Decimal);
  define('decimal', (v) => new Decimal(v));
  define('sleep', (ms) => native.sleep(Number(ms) || 0));
  define('progress', (done, total, text) =>
    native.progress(Number(done) || 0, total === undefined || total === null ? null : Number(total), text === undefined ? null : String(text)));
  define('today', () => native.today());
  define('exit', (code) => native.exit(code === undefined || code === null ? 0 : Number(code)));
  define('now', () => new Date());

  return Object.freeze({ Decimal, inspect, INSPECT, callerLine, define, file });
})
