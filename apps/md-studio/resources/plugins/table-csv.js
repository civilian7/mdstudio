/**
 * @name 표 → CSV·TSV
 * @name:en Table to CSV/TSV
 * @version 1.0.0
 * @author FullBit
 * @group 변환
 * @permissions text.read document.read document.write
 * @mcp on
 * @preview off
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {enum:csv|tsv} [format=csv] 형식 — csv = 쉼표(엑셀에서 열기), tsv = 탭(엑셀·스프레드시트에 붙여 넣기)
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en format Format — csv = commas (open in Excel), tsv = tabs (paste into Excel or a spreadsheet)
 * @agent Convert the Markdown table at the caret into CSV (RFC 4180 quoting) or TSV and open it as a new document. Escaped pipes (\|) become |, the alignment row is dropped, inline Markdown inside cells is kept as written. Fails when the caret is not inside a table.
 * @description
 * 커서가 있는 표를 CSV(쉼표) 또는 TSV(탭) 글로 바꿔 새 문서로 엽니다.
 *
 * **사용법** — 커서를 표 안에 두고 실행합니다. CSV 는 저장해서 엑셀로 열고, TSV 는 통째로 복사해 엑셀·스프레드시트 칸에 붙여 넣으면 칸이 나뉩니다. 원래 문서는 그대로입니다.
 *
 * **한계** — 칸 안의 서식(`**굵게**`·링크)은 기호째 옮깁니다. 칸 안의 `<br>` 은 그대로 둡니다. TSV 에서는 칸 안의 탭·줄바꿈을 빈칸으로 바꿉니다.
 * @description:en
 * Converts the table at the caret into CSV (commas) or TSV (tabs) text and opens it as a new document.
 *
 * **Usage** — Put the caret in a table and run. Save CSV and open it in Excel; copy TSV as a whole and paste it into Excel or spreadsheet cells and it splits into cells. The original document stays as it is.
 *
 * **Limits** — Formatting inside cells (`**bold**`, links) is carried over with its marks. `<br>` inside cells is kept. In TSV, tabs and line breaks inside cells become spaces.
 */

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
  return cells.map(c => c.replace(/\\\|/g, '|'));
}

function csvField(v) {
  return /[",\r\n]|^\s|\s$/.test(v) ? `"${v.replace(/"/g, '""')}"` : v;
}

sc.operation('run', async ({ doc, format = 'csv' }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['table'] });
  const table = nodes.find(n => n.position.start.offset <= sel.start && sel.start <= n.position.end.offset);
  if (!table) throw new sc.UsageError('커서를 표 안에 두고 실행하세요.');
  const lines = text.slice(table.position.start.offset, table.position.end.offset).split('\n');
  const rows = lines.filter((_, i) => i !== 1).map(splitRow);
  const cols = Math.max(...rows.map(r => r.length));
  const tsv = format === 'tsv';
  const body = rows
    .map(r => {
      const cells = [];
      for (let c = 0; c < cols; c++) cells.push(r[c] || '');
      return tsv ? cells.map(v => v.replace(/[\t\r\n]+/g, ' ')).join('\t') : cells.map(csvField).join(',');
    })
    .join('\n');
  const { title } = await sc.invoke('document.get', { doc });
  const base = String(title || 'table').replace(/\.[^.]+$/, '');
  const created = await sc.invoke('document.new', { title: `${base}.${tsv ? 'tsv' : 'csv'}`, text: body + '\n' });
  return { rows: rows.length, columns: cols, doc: created.doc };
});
