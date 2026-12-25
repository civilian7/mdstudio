/**
 * @name 표 정렬
 * @name:en Table Align
 * @version 1.0.0
 * @author FullBit
 * @group 정리·서식
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {boolean} [all=false] 문서의 모든 표
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en all Every table in the document
 * @agent Pad the cells of the Markdown table at the caret (or of every table when all is true) so the column separators line up in a monospaced font. Korean and other wide characters count as two columns. The alignment row (:--, --:, :-:) is kept and cells are padded to match it. Missing cells are added as empty cells. One undo step.
 * @description
 * 표의 칸 너비를 맞춰 세로 막대(`|`)가 한 줄로 서게 합니다. 원문에서 표를 읽기 쉽게 만듭니다.
 *
 * **사용법** — 커서를 표 안에 두고 실행하면 그 표를, 「문서의 모든 표」를 켜면 문서의 표 전부를 정렬합니다. 한글처럼 넓은 글자는 두 칸으로 셉니다. 정렬 줄(`:--` 왼쪽 · `--:` 오른쪽 · `:-:` 가운데)에 맞춰 칸을 채우고, 모자란 칸은 빈 칸으로 채웁니다.
 *
 * **한계** — 너비는 고정폭 글꼴 기준이라 글꼴에 따라 조금 어긋날 수 있습니다(이모지·결합 문자). 칸 안의 글은 바꾸지 않습니다. 목록 안에 들여 쓴 표는 첫 줄의 들여쓰기를 따르고, 인용(`>`) 안의 표는 건드리지 않습니다.
 * @description:en
 * Pads table cells so the vertical bars (`|`) line up. Makes tables easier to read in the source.
 *
 * **Usage** — Put the caret in a table and run to align that table, or turn on "Every table in the document" to align them all. Wide characters such as Hangul count as two columns. Cells are padded to match the alignment row (`:--` left, `--:` right, `:-:` center), and missing cells are added as empty cells.
 *
 * **Limits** — Widths assume a monospaced font, so they can be slightly off depending on the font (emoji, combining characters). Cell text is not changed. A table indented inside a list follows the indentation of its first line, and tables inside quotes (`>`) are left alone.
 */

// 고정폭 글꼴에서 차지하는 칸 수(동아시아 넓은 글자 = 2).
function charWidth(cp) {
  if (cp < 0x1100) return 1;
  if (
    (cp >= 0x1100 && cp <= 0x115f) ||
    (cp >= 0x2e80 && cp <= 0x303e) ||
    (cp >= 0x3041 && cp <= 0x33ff) ||
    (cp >= 0x3400 && cp <= 0x4dbf) ||
    (cp >= 0x4e00 && cp <= 0x9fff) ||
    (cp >= 0xa960 && cp <= 0xa97f) ||
    (cp >= 0xac00 && cp <= 0xd7a3) ||
    (cp >= 0xf900 && cp <= 0xfaff) ||
    (cp >= 0xfe30 && cp <= 0xfe4f) ||
    (cp >= 0xff00 && cp <= 0xff60) ||
    (cp >= 0xffe0 && cp <= 0xffe6) ||
    (cp >= 0x1f300 && cp <= 0x1faff) ||
    (cp >= 0x20000 && cp <= 0x3fffd)
  )
    return 2;
  // 결합 문자는 0
  if ((cp >= 0x0300 && cp <= 0x036f) || (cp >= 0x200b && cp <= 0x200f)) return 0;
  return 1;
}

function width(s) {
  let w = 0;
  for (const ch of s) w += charWidth(ch.codePointAt(0));
  return w;
}

// 표 한 줄을 칸으로 — `\|` 와 인라인 코드 안의 `|` 는 칸 구분이 아니다.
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

function alignOf(cell) {
  const t = cell.replace(/\s/g, '');
  const l = t.startsWith(':');
  const r = t.endsWith(':');
  return l && r ? 'center' : r ? 'right' : l ? 'left' : 'none';
}

function pad(cell, w, align) {
  const gap = Math.max(0, w - width(cell));
  if (align === 'right') return ' '.repeat(gap) + cell;
  if (align === 'center') return ' '.repeat(Math.floor(gap / 2)) + cell + ' '.repeat(gap - Math.floor(gap / 2));
  return cell + ' '.repeat(gap);
}

function rule(w, align) {
  if (align === 'center') return ':' + '-'.repeat(Math.max(1, w - 2)) + ':';
  if (align === 'right') return '-'.repeat(Math.max(2, w - 1)) + ':';
  if (align === 'left') return ':' + '-'.repeat(Math.max(2, w - 1));
  return '-'.repeat(Math.max(3, w));
}

// 표 원문(여러 줄) → 정렬한 원문.
function alignTable(raw) {
  const lines = raw.split('\n');
  const indent = /^\s*/.exec(lines[0])[0];
  const rows = lines.map(splitRow);
  const cols = Math.max(...rows.map(r => r.length));
  const aligns = [];
  for (let c = 0; c < cols; c++) aligns.push(alignOf(rows[1][c] || ''));
  const widths = [];
  for (let c = 0; c < cols; c++) {
    let w = 3;
    rows.forEach((r, i) => {
      if (i !== 1) w = Math.max(w, width(r[c] || ''));
    });
    widths.push(w);
  }
  return rows
    .map((r, i) => {
      const cells = [];
      for (let c = 0; c < cols; c++) cells.push(i === 1 ? rule(widths[c], aligns[c]) : pad(r[c] || '', widths[c], aligns[c]));
      return `${indent}| ${cells.join(' | ')} |`;
    })
    .join('\n');
}

sc.operation('run', async ({ doc, all = false }, ctx) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['table'] });
  const tables = all ? nodes : nodes.filter(n => n.position.start.offset <= sel.start && sel.start <= n.position.end.offset);
  if (tables.length === 0) throw new sc.UsageError(all ? '문서에 표가 없습니다.' : '커서를 표 안에 두고 실행하세요.');
  let out = '';
  let at = 0;
  let changed = 0;
  for (const t of tables) {
    ctx.signal.throwIfAborted();
    // 표는 줄 처음부터(들여쓰기 포함) 줄 끝까지
    const start = text.lastIndexOf('\n', t.position.start.offset - 1) + 1;
    const end = t.position.end.offset;
    const raw = text.slice(start, end);
    // 인용(>) 안의 표는 건드리지 않는다
    if (/^\s*>/.test(raw)) continue;
    const aligned = alignTable(raw);
    if (aligned !== raw) changed++;
    out += text.slice(at, start) + aligned;
    at = end;
  }
  out += text.slice(at);
  if (changed === 0) return { tables: tables.length, changed: 0 };
  const first = text.lastIndexOf('\n', tables[0].position.start.offset - 1) + 1;
  const last = tables[tables.length - 1].position.end.offset;
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, first, last), text: out.slice(first, last + (out.length - text.length)) }] });
  return { tables: tables.length, changed };
});
