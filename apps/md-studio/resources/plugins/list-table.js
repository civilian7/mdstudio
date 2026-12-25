/**
 * @name 목록 ↔ 표
 * @name:en List / Table
 * @version 1.0.0
 * @author FullBit
 * @group 변환
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {enum:목록 → 표|표 → 목록} [to=목록 → 표] 방향
 * @param {string} [sep=:] 구분 글자 — 목록 항목을 칸으로 나눌 글자(표 → 목록에서는 첫 칸 뒤에 붙는 글자)
 * @param {integer:2..10} [columns=2] 칸 수 — 목록 → 표에서 나눌 칸 수(마지막 칸에 나머지를 모두)
 * @param {string} [header] 머리 — 쉼표로 나눈 열 이름. 비우면 「항목, 내용」(영어 화면은 Item, Value)
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en to Direction
 * @param:en sep Separator — The character that splits a list item into cells (for table → list, the character added after the first cell)
 * @param:en columns Columns — The number of cells for list → table (the rest all goes into the last cell)
 * @param:en header Header — Column names separated by commas. Empty means 「항목, 내용」 (Item, Value on an English screen)
 * @agent Convert between a bullet list and a table. List to table: the selected list items ("- key: value") are split at the separator into up to `columns` cells and replace the selection with a Markdown table (header from `header`, comma separated). Table to list: the table at the caret becomes a bullet list "- first: second, third". One undo step.
 * @description
 * `- 이름: 값` 꼴의 목록을 표로, 표를 같은 꼴의 목록으로 바꿉니다.
 *
 * **사용법** — 목록 → 표: 목록 줄들을 선택하고 실행합니다. 항목마다 「구분 글자」(기본 `:`)에서 나눠 칸을 만들고, 「칸 수」를 넘는 나머지는 마지막 칸에 그대로 둡니다(`10:30` 처럼 값 속의 `:` 은 지켜집니다). 표 → 목록: 커서를 표 안에 두고 실행하면 머리 행을 뺀 행마다 `- 첫 칸: 나머지 칸` 줄이 됩니다.
 *
 * **한계** — 하위 목록(들여 쓴 항목)도 한 행이 되며 들여쓰기는 버립니다. 목록이 아닌 줄은 건너뜁니다. 칸 안의 `|` 는 `\|` 로 바꿉니다.
 * @description:en
 * Converts a list of the form `- name: value` into a table, and a table back into a list of the same form.
 *
 * **Usage** — List → table: select the list lines and run. Each item is split at the "Separator" (default `:`) into cells, and anything beyond the "Columns" count stays in the last cell (a `:` inside a value such as `10:30` is kept). Table → list: put the caret in a table and run, and every row except the header becomes a `- first cell: other cells` line.
 *
 * **Limits** — Sub-lists (indented items) become rows too and their indentation is dropped. Lines that are not list items are skipped. A `|` inside a cell becomes `\|`.
 */

const ITEM = /^\s*(?:[-*+]|\d{1,9}[.)])\s+(?:\[[ xX]\]\s+)?(.*)$/;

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

function lineSpan(text, sel) {
  const s = text.lastIndexOf('\n', sel.start - 1) + 1;
  let e = sel.end;
  if (e > s && text[e - 1] === '\n') e -= 1;
  else {
    const nl = text.indexOf('\n', e);
    e = nl < 0 ? text.length : nl;
  }
  return [s, e];
}

sc.operation('run', async ({ doc, to = '목록 → 표', sep = ':', columns = 2, header }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const mark = String(sep || ':');
  if (to === '표 → 목록' || to === 'table-to-list') {
    const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['table'] });
    const table = nodes.find(n => n.position.start.offset <= sel.start && sel.start <= n.position.end.offset);
    if (!table) throw new sc.UsageError('커서를 표 안에 두고 실행하세요.');
    const s = text.lastIndexOf('\n', table.position.start.offset - 1) + 1;
    const e = table.position.end.offset;
    const rows = text.slice(s, e).split('\n').slice(2).map(splitRow);
    const list = rows
      .map(r => {
        const rest = r.slice(1).filter(c => c !== '');
        return rest.length ? `- ${r[0]}${mark} ${rest.join(', ')}` : `- ${r[0]}`;
      })
      .join('\n');
    await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, s, e), text: list }] });
    return { rows: rows.length };
  }
  if (sel.start === sel.end) throw new sc.UsageError('표로 바꿀 목록 줄을 먼저 선택하세요.');
  const [s, e] = lineSpan(text, sel);
  const n = Math.max(2, Math.min(10, Number(columns) || 2));
  const rows = [];
  for (const line of text.slice(s, e).split('\n')) {
    const m = ITEM.exec(line);
    if (!m) continue;
    const parts = [];
    let rest = m[1];
    while (parts.length < n - 1) {
      const i = rest.indexOf(mark);
      if (i < 0) break;
      parts.push(rest.slice(0, i));
      rest = rest.slice(i + mark.length);
    }
    parts.push(rest);
    rows.push(parts.map(p => p.trim().replace(/\|/g, '\\|')));
  }
  if (rows.length === 0) throw new sc.UsageError('선택한 줄에 목록 항목(- · * · 1.)이 없습니다.');
  const ko = String(await sc.app.locale()).toLowerCase().startsWith('ko');
  const names = header ? String(header).split(',').map(h => h.trim()) : ko ? ['항목', '내용'] : ['Item', 'Value'];
  const cols = Math.max(n === 2 ? 2 : Math.max(...rows.map(r => r.length)), names.length > n ? n : 0, 2);
  const head = [];
  for (let c = 0; c < cols; c++) head.push(names[c] || (ko ? `열 ${c + 1}` : `Column ${c + 1}`));
  const line = r => {
    const cells = [];
    for (let c = 0; c < cols; c++) cells.push(r[c] || '');
    return `| ${cells.join(' | ')} |`;
  };
  const table = [line(head), `| ${Array(cols).fill('---').join(' | ')} |`, ...rows.map(line)].join('\n');
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, s, e), text: table }] });
  return { rows: rows.length, columns: cols };
});
