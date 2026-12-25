/**
 * @name 표 합계 넣기
 * @name:en Add Table Total
 * @version 1.0.0
 * @author FullBit
 * @group 변환
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param:en doc Document — Document id. Omit for the active document.
 * @agent Add (or update) a "합계" total row at the end of the Markdown table that contains the caret. Numeric columns (thousands separators, decimals, negatives, a short unit such as 원 or % allowed) are summed; other columns are left empty. Fails when the caret is not inside a table. One undo step.
 * @description
 * 커서가 있는 표의 숫자 열을 더해 맨 아래에 「합계」 행을 넣습니다. 이미 합계 행이 있으면 새로 계산해 바꿉니다.
 *
 * **사용법** — 커서를 표 안에 두고 실행합니다. `1,234` · `-5.5` · `3,000원` · `12%` 같은 숫자를 읽고, 단위는 그대로 붙여 씁니다. 값을 고친 뒤 다시 실행하면 합계 행만 바뀝니다.
 *
 * **한계** — 숫자가 아닌 칸이 섞인 열은 비워 둡니다. 첫 열은 「합계」 글자 자리라 더하지 않습니다. 평균·개수 같은 다른 계산은 하지 않습니다.
 * @description:en
 * Adds up the numeric columns of the table at the caret and inserts a 「합계」 (total) row at the bottom. An existing total row is recalculated and replaced.
 *
 * **Usage** — Put the caret in a table and run. Numbers such as `1,234`, `-5.5`, `3,000원` and `12%` are read, and the unit is kept in the total. After changing values, run again and only the total row changes.
 *
 * **Limits** — Columns with non-numeric cells are left empty. The first column holds the 「합계」 label and is not added up. Other calculations such as averages or counts are not done.
 */

const TOTAL = '합계';

// 표 한 줄을 칸으로 나눈다 — `\|` 와 인라인 코드 안의 `|` 는 칸 구분이 아니다.
function splitRow(line) {
  let s = line.trim();
  if (s.startsWith('|')) s = s.slice(1);
  if (s.endsWith('|') && !s.endsWith('\\|')) s = s.slice(0, -1);
  const cells = [];
  let cur = '';
  let code = false;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '\\' && i + 1 < s.length) {
      cur += c + s[i + 1];
      i++;
    } else if (c === '`') {
      code = !code;
      cur += c;
    } else if (c === '|' && !code) {
      cells.push(cur.trim());
      cur = '';
    } else {
      cur += c;
    }
  }
  cells.push(cur.trim());
  return cells;
}

// 칸 글 → { value, scaled, decimals, comma, prefix, unit } 또는 null(숫자가 아님). 빈 칸은 undefined.
const NUM = /^([-−]?)\s*([$₩€£¥]?)\s*([-−]?)((?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?|\.\d+)\s*([^\d\s.,|]{0,4})$/;

function parseNumber(cell) {
  const t = cell.replace(/\*\*|__/g, '').trim();
  if (t === '') return undefined;
  const m = NUM.exec(t);
  if (!m) return null;
  const negative = (m[1] || m[3]) !== '';
  const digits = m[4].replace(/,/g, '');
  const decimals = digits.includes('.') ? digits.split('.')[1].length : 0;
  return { digits, negative, decimals, comma: m[4].includes(','), prefix: m[2], unit: m[5] };
}

// 소수 자릿수를 맞춘 정수로(부동소수 오차 없이 더한다).
function scaled(n, decimals) {
  const [whole, frac = ''] = n.digits.split('.');
  const v = BigInt((whole || '0') + frac.padEnd(decimals, '0'));
  return n.negative ? -v : v;
}

function format(total, decimals, comma, prefix, unit) {
  const negative = total < 0n;
  let s = (negative ? -total : total).toString().padStart(decimals + 1, '0');
  let whole = decimals ? s.slice(0, -decimals) : s;
  const frac = decimals ? s.slice(-decimals) : '';
  if (comma) whole = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  return `${negative ? '-' : ''}${prefix}${whole}${frac ? '.' + frac : ''}${unit}`;
}

function isTotalRow(cells) {
  const first = (cells[0] || '').replace(/\*\*|__/g, '').trim();
  return first === TOTAL || /^total$/i.test(first);
}

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['table'] });
  const table = nodes.find(n => n.position.start.offset <= sel.start && sel.start <= n.position.end.offset);
  if (!table) throw new sc.UsageError('커서를 표 안에 두고 실행하세요.');

  // 표의 줄들(위치는 UTF-16 — JS 문자열 그대로)
  const start = table.position.start.offset;
  const end = table.position.end.offset;
  const lines = [];
  let at = start;
  for (const line of text.slice(start, end).split('\n')) {
    lines.push({ line, start: at, end: at + line.length });
    at += line.length + 1;
  }
  const header = splitRow(lines[0].line);
  const columns = header.length;
  let body = lines.slice(2).map(l => ({ ...l, cells: splitRow(l.line) }));
  const old = body.length && isTotalRow(body[body.length - 1].cells) ? body.pop() : null;
  if (body.length === 0) throw new sc.UsageError('표에 더할 행이 없습니다.');

  // 열마다: 빈 칸이 아닌 것이 모두 숫자면 더한다
  const sums = [];
  let found = 0;
  for (let c = 0; c < columns; c++) {
    const nums = body.map(r => parseNumber(r.cells[c] || ''));
    const values = nums.filter(n => n !== undefined);
    if (c === 0 || values.length === 0 || values.some(n => n === null)) {
      sums.push('');
      continue;
    }
    const decimals = Math.max(...values.map(n => n.decimals));
    const total = values.reduce((s, n) => s + scaled(n, decimals), 0n);
    const unit = values.every(n => n.unit === values[0].unit) ? values[0].unit : '';
    const prefix = values.every(n => n.prefix === values[0].prefix) ? values[0].prefix : '';
    sums.push(format(total, decimals, values.some(n => n.comma), prefix, unit));
    found++;
  }
  if (found === 0) throw new sc.UsageError('이 표에는 더할 숫자 열이 없습니다.');

  sums[0] = TOTAL;
  const row = `| ${sums.join(' | ')} |`;
  if (old) {
    if (old.line !== row) {
      await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, old.start, old.end), text: row }] });
    }
  } else {
    const last = lines[lines.length - 1];
    await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, last.end, last.end), text: '\n' + row }] });
  }
  return { columns: found, rows: body.length, updated: !!old };
});
