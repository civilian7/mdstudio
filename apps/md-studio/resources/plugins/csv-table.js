/**
 * @name CSV·TSV → 표
 * @name:en CSV/TSV to Table
 * @version 1.0.0
 * @author FullBit
 * @group 변환
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {enum:자동|쉼표|탭|세미콜론} [delimiter=자동] 구분자
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en delimiter Delimiter
 * @agent Replace the selected CSV, TSV or semicolon-separated text with a Markdown table. The delimiter is detected from the first line unless given. Quoted fields (with commas, line breaks and doubled quotes) are handled per RFC 4180; the first row becomes the header; pipes are escaped and line breaks inside a field become <br>. Fails when nothing is selected. One undo step.
 * @description
 * 선택한 CSV·TSV 글(엑셀에서 복사한 칸 포함)을 마크다운 표로 바꿉니다.
 *
 * **사용법** — 엑셀·스프레드시트에서 칸을 복사해 붙여 넣거나 CSV 글을 붙여 넣은 뒤 그 부분을 선택하고 실행합니다. 구분자는 첫 줄을 보고 고르며(탭·쉼표·세미콜론), 직접 고를 수도 있습니다. 첫 줄이 표 머리가 됩니다.
 *
 * **한계** — 선택이 없으면 실행하지 않습니다. 따옴표로 감싼 칸 안의 쉼표·줄바꿈은 읽지만, 여는 따옴표의 짝이 없으면 선택 끝까지를 한 칸으로 읽습니다. 칸 안의 줄바꿈은 `<br>` 이 됩니다. 숫자 열을 오른쪽 정렬하지는 않습니다(「표 정렬」로 다듬으세요).
 * @description:en
 * Turns the selected CSV or TSV text (including cells copied from Excel) into a Markdown table.
 *
 * **Usage** — Copy cells from Excel or a spreadsheet, or paste CSV text, then select it and run. The delimiter is detected from the first line (tab, comma or semicolon), or you can choose it. The first line becomes the table header.
 *
 * **Limits** — Nothing runs without a selection. Commas and line breaks inside quoted cells are read, but an opening quote without its closing pair makes the rest of the selection one cell. Line breaks inside a cell become `<br>`. Numeric columns are not right-aligned (tidy them with Table Align).
 */

const NAMES = { 쉼표: ',', 탭: '\t', 세미콜론: ';', comma: ',', tab: '\t', semicolon: ';' };

// 첫 줄(따옴표 밖)에서 가장 많이 나온 구분자.
function detect(text) {
  const counts = { '\t': 0, ',': 0, ';': 0 };
  let quoted = false;
  for (const c of text) {
    if (c === '"') quoted = !quoted;
    else if (!quoted && c === '\n') break;
    else if (!quoted && c in counts) counts[c]++;
  }
  const best = Object.keys(counts).sort((a, b) => counts[b] - counts[a])[0];
  return counts[best] > 0 ? best : null;
}

// RFC 4180: 따옴표로 감싼 칸(쉼표·줄바꿈·"" 포함).
function parse(text, sep) {
  const rows = [];
  let row = [];
  let cur = '';
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') {
        cur += '"';
        i++;
      } else if (c === '"') {
        quoted = false;
      } else {
        cur += c;
      }
    } else if (c === '"' && cur === '') {
      quoted = true;
    } else if (c === sep) {
      row.push(cur);
      cur = '';
    } else if (c === '\n') {
      row.push(cur);
      rows.push(row);
      row = [];
      cur = '';
    } else if (c !== '\r') {
      cur += c;
    }
  }
  if (cur !== '' || row.length) {
    row.push(cur);
    rows.push(row);
  }
  return rows.filter(r => !(r.length === 1 && r[0].trim() === ''));
}

const cell = v => v.trim().replace(/\|/g, '\\|').replace(/\r?\n/g, '<br>');

sc.operation('run', async ({ doc, delimiter = '자동' }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  if (sel.start === sel.end) throw new sc.UsageError('표로 바꿀 CSV·TSV 글을 먼저 선택하세요.');
  const raw = text.slice(sel.start, sel.end);
  const trailing = /\n*$/.exec(raw)[0];
  const body = raw.slice(0, raw.length - trailing.length);
  const sep = NAMES[delimiter] || detect(body);
  if (!sep) throw new sc.UsageError('구분자(탭·쉼표·세미콜론)를 찾지 못했습니다.');
  const rows = parse(body, sep);
  if (rows.length === 0) throw new sc.UsageError('선택한 글에 행이 없습니다.');
  const cols = Math.max(...rows.map(r => r.length));
  const line = r => {
    const cells = [];
    for (let c = 0; c < cols; c++) cells.push(cell(r[c] || ''));
    return `| ${cells.join(' | ')} |`;
  };
  const table = [line(rows[0]), `| ${Array(cols).fill('---').join(' | ')} |`, ...rows.slice(1).map(line)].join('\n');
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, sel.start, sel.end), text: table + trailing }] });
  return { rows: rows.length, columns: cols, delimiter: sep === '\t' ? 'tab' : sep };
});
