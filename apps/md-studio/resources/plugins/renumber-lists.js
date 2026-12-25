/**
 * @name 번호 목록 다시 매기기
 * @name:en Renumber Lists
 * @version 1.0.0
 * @author FullBit
 * @group 정리·서식
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {enum:유지|1부터} [start=유지] 시작 번호 — 유지 = 목록 첫 항목의 번호부터, 1부터 = 늘 1부터
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en start Start number — 유지 (keep) = from the number of the list's first item, 1부터 (from 1) = always from 1
 * @agent Renumber ordered (numbered) Markdown lists so every list counts 1, 2, 3 … (or from its first number) at each nesting level, keeping the "1." or "1)" delimiter. Works on the selected lines, or the whole document when nothing is selected. Fenced code blocks are skipped. One undo step.
 * @description
 * 번호 목록의 번호를 차례대로 다시 매깁니다(항목을 지우거나 옮겨 번호가 어긋났을 때).
 *
 * **사용법** — 문서에서 실행하면 문서 전체, 줄을 선택하고 실행하면 선택한 줄만 고칩니다. 들여 쓴 하위 목록은 따로 셉니다. 시작 번호는 「유지」(목록 첫 항목의 번호부터)나 「1부터」를 고릅니다. `1.` 과 `1)` 꼴은 그대로 둡니다.
 *
 * **한계** — 코드 블록 안은 건드리지 않습니다. 번호 자릿수가 바뀌어도(9 → 10) 이어지는 줄의 들여쓰기는 고치지 않습니다. 들여쓰기 없이 이어 쓴 문단 줄은 목록이 끝난 것으로 봅니다.
 * @description:en
 * Renumbers numbered lists in order (when deleting or moving items has left the numbers out of order).
 *
 * **Usage** — Run it in a document to fix the whole document, or select lines and run to fix only those lines. Indented sub-lists are counted on their own. For the start number choose 「유지」 (from the number of the list's first item) or 「1부터」 (from 1). The `1.` and `1)` forms are kept.
 *
 * **Limits** — Code blocks are left alone. When the number of digits changes (9 → 10), the indentation of continuation lines is not adjusted. A paragraph line continued without indentation is taken as the end of the list.
 */

const FENCE = /^\s*(`{3,}|~{3,})/;
const ITEM = /^(\s*)(\d{1,9})([.)])(\s+|$)/;
const BULLET = /^(\s*)[-*+](\s+|$)/;

// 들여쓰기 폭(탭 = 4칸).
function indentOf(s) {
  let w = 0;
  for (const c of s) w += c === '\t' ? 4 - (w % 4) : 1;
  return w;
}

// 선택한 줄들의 범위(UTF-16). 선택이 없으면 문서 전체.
function lineSpan(text, sel) {
  if (sel.start === sel.end) return [0, text.length];
  const s = text.lastIndexOf('\n', sel.start - 1) + 1;
  let e = sel.end;
  if (e > s && text[e - 1] === '\n') e -= 1;
  else {
    const nl = text.indexOf('\n', e);
    e = nl < 0 ? text.length : nl;
  }
  return [s, e];
}

sc.operation('run', async ({ doc, start = '유지' }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const [from, to] = lineSpan(text, sel);
  const fromOne = start === '1부터' || String(start) === '1';
  const lines = text.split('\n');
  const stack = []; // { indent, delim, next }
  let fence = null;
  let at = 0;
  let changed = 0;
  let lists = 0;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const lineStart = at;
    at += line.length + 1;
    const f = FENCE.exec(line);
    if (fence) {
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length && line.trim() === f[1]) fence = null;
      continue;
    }
    if (line.trim() === '') continue;
    const w = indentOf(/^\s*/.exec(line)[0]);
    const m = ITEM.exec(line);
    if (m && !f) {
      while (stack.length && stack[stack.length - 1].indent > w) stack.pop();
      let top = stack[stack.length - 1];
      if (top && top.indent === w && top.delim !== m[3]) {
        stack.pop();
        top = undefined;
      }
      if (!top || top.indent !== w) {
        top = { indent: w, delim: m[3], next: fromOne ? 1 : Number(m[2]) };
        stack.push(top);
        lists++;
      }
      const want = String(top.next++);
      if (want !== m[2] && lineStart >= from && lineStart <= to) {
        lines[i] = m[1] + want + line.slice(m[1].length + m[2].length);
        changed++;
      }
      continue;
    }
    // 같은 들여쓰기(또는 더 왼쪽)의 다른 줄은 그 단계의 번호 목록을 끝낸다
    const b = BULLET.exec(line);
    while (stack.length && stack[stack.length - 1].indent >= w && (b || !m)) stack.pop();
    if (f) fence = f[1];
  }
  if (changed === 0) return { lists, changed: 0 };
  const out = lines.join('\n');
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, from, to), text: out.slice(from, to + (out.length - text.length)) }] });
  return { lists, changed };
});
