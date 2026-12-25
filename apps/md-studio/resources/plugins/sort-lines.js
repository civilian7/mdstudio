/**
 * @name 줄 정렬·중복 제거
 * @name:en Sort Lines and Remove Duplicates
 * @version 1.0.0
 * @author FullBit
 * @group 정리·서식
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {enum:오름차순|내림차순|그대로} [order=오름차순] 정렬
 * @param {boolean} [unique=true] 같은 줄은 하나만
 * @param {boolean} [ignore_case=false] 대소문자 무시
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en order Order
 * @param:en unique Keep only one of identical lines
 * @param:en ignore_case Ignore case
 * @agent Sort the selected lines (whole lines) in natural order and optionally remove duplicate lines. Fails when nothing is selected. One undo step.
 * @description
 * 선택한 줄들을 정렬하고 같은 줄을 하나만 남깁니다. 숫자는 크기대로(2가 10보다 앞) 정렬합니다.
 *
 * **사용법** — 정렬할 줄을 선택하고 실행합니다. 줄 가운데서 선택을 시작해도 줄 전체가 대상입니다. 정렬 방향(오름차순·내림차순·그대로), 같은 줄 지우기, 대소문자 무시를 고를 수 있습니다.
 *
 * **한계** — 선택이 없으면 실행하지 않습니다. 목록 항목의 하위 줄(들여 쓴 줄)도 한 줄로 따로 정렬되므로, 여러 줄짜리 항목은 섞일 수 있습니다.
 * @description:en
 * Sorts the selected lines and keeps only one of identical lines. Numbers are sorted by value (2 before 10).
 *
 * **Usage** — Select the lines to sort and run. Even if the selection starts in the middle of a line, the whole line is used. You can choose the order (ascending, descending or unchanged), removing identical lines and ignoring case.
 *
 * **Limits** — Nothing runs without a selection. Sub-lines of list items (indented lines) are sorted as separate lines, so multi-line items can get mixed up.
 */

function natural(a, b) {
  const re = /(\d+)|(\D+)/g;
  const x = a.match(re) || [];
  const y = b.match(re) || [];
  for (let i = 0; i < Math.min(x.length, y.length); i++) {
    const p = x[i];
    const q = y[i];
    const pn = /^\d/.test(p);
    const qn = /^\d/.test(q);
    if (pn && qn) {
      const d = Number(p) - Number(q);
      if (d) return d;
      if (p.length !== q.length) return p.length - q.length;
    } else if (p !== q) {
      return p < q ? -1 : 1;
    }
  }
  return x.length - y.length;
}

sc.operation('run', async ({ doc, order = '오름차순', unique = true, ignore_case = false }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  if (sel.start === sel.end) throw new sc.UsageError('정렬할 줄을 먼저 선택하세요.');
  // 고른 줄 전체: 앞은 줄 처음, 끝이 다음 줄 처음이면 그 줄은 빼고, 아니면 줄 끝까지
  const start = text.lastIndexOf('\n', sel.start - 1) + 1;
  let end = sel.end;
  if (end > start && text[end - 1] === '\n') {
    end -= 1;
  } else {
    const nl = text.indexOf('\n', end);
    end = nl < 0 ? text.length : nl;
  }
  const lines = text.slice(start, end).split('\n');
  const key = (s) => (ignore_case ? s.toLowerCase() : s);
  let out = lines.slice();
  if (order === '오름차순') out.sort((a, b) => natural(key(a), key(b)));
  else if (order === '내림차순') out.sort((a, b) => natural(key(b), key(a)));
  if (unique) {
    const seen = new Set();
    out = out.filter((l) => {
      const k = key(l);
      if (seen.has(k)) return false;
      seen.add(k);
      return true;
    });
  }
  const joined = out.join('\n');
  if (joined !== lines.join('\n')) {
    await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, start, end), text: joined }] });
  }
  return { lines: lines.length, removed: lines.length - out.length };
});
