/**
 * @name 제목 수준 바꾸기
 * @name:en Shift Heading Level
 * @version 1.0.0
 * @author FullBit
 * @group 정리·서식
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {integer:-5..5} [delta=1] 단계 변화 — 1 = 한 단계 아래로(## → ###), -1 = 한 단계 위로(### → ##)
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en delta Level change — 1 = one level down (## → ###), -1 = one level up (### → ##)
 * @agent Shift Markdown heading levels by delta (positive = deeper, e.g. ## to ###; negative = higher) in the selected lines, or in the whole document when nothing is selected. Levels are clamped to 1..6 and the number of clamped headings is returned. Setext headings (underlined with === or ---) are rewritten as # headings. Fenced code blocks and front matter are skipped. One undo step.
 * @description
 * 제목(`#`)의 단계를 한꺼번에 올리거나 내립니다. 다른 문서에 붙여 넣을 글의 제목 단계를 맞출 때 씁니다.
 *
 * **사용법** — 줄을 선택하면 선택한 줄의 제목만, 선택이 없으면 문서 전체의 제목을 바꿉니다. 「단계 변화」 1 은 한 단계 아래(`##` → `###`), -1 은 한 단계 위입니다.
 *
 * **한계** — 단계는 1~6 안으로 맞추며, 그 때문에 더 바꾸지 못한 제목 수를 알려 줍니다(같은 단계로 겹칠 수 있습니다). 밑줄 꼴 제목(`===`·`---`)은 `#` 꼴로 바뀝니다. 코드 블록·앞맺음 안은 건드리지 않습니다.
 * @description:en
 * Raises or lowers the level of headings (`#`) in one go. Useful for matching heading levels before pasting text into another document.
 *
 * **Usage** — With lines selected only the headings in them change; without a selection every heading in the document does. A "Level change" of 1 moves one level down (`##` → `###`), -1 one level up.
 *
 * **Limits** — Levels are kept within 1–6, and the number of headings that could not move further is reported (they may end up on the same level). Underlined headings (`===`, `---`) become `#` headings. Code blocks and front matter are left alone.
 */

const FENCE = /^\s*(`{3,}|~{3,})/;
const ATX = /^( {0,3})(#{1,6})(?=\s|$)/;
const SETEXT = /^ {0,3}(=+|-+)\s*$/;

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

sc.operation('run', async ({ doc, delta = 1 }) => {
  const d = Math.max(-5, Math.min(5, Math.trunc(Number(delta) || 0)));
  if (d === 0) return { changed: 0, clamped: 0 };
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const [from, to] = lineSpan(text, sel);
  const lines = text.split('\n');
  const out = [];
  let fence = null;
  let front = lines[0] === '---';
  let at = 0;
  let changed = 0;
  let clamped = 0;
  const shift = (level) => {
    const want = level + d;
    const got = Math.max(1, Math.min(6, want));
    if (got !== want) clamped++;
    return got;
  };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const lineStart = at;
    at += line.length + 1;
    const inside = lineStart >= from && lineStart <= to;
    if (front) {
      out.push(line);
      if (i > 0 && (line === '---' || line === '...')) front = false;
      continue;
    }
    const f = FENCE.exec(line);
    if (fence) {
      out.push(line);
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length && line.trim() === f[1]) fence = null;
      continue;
    }
    if (f) {
      fence = f[1];
      out.push(line);
      continue;
    }
    const m = ATX.exec(line);
    if (m && inside) {
      const level = shift(m[2].length);
      if (level !== m[2].length) changed++;
      out.push(m[1] + '#'.repeat(level) + line.slice(m[0].length));
      continue;
    }
    // 밑줄 꼴 제목: 글 줄 + `===`/`---` 줄(앞 줄이 빈 줄·목록·제목이 아닐 때)
    const next = lines[i + 1];
    if (inside && at <= to && next !== undefined && SETEXT.test(next) && line.trim() !== '' && !/^\s*([-*+>]|\d+[.)]|#)/.test(line) && !line.includes('|')) {
      const level = shift(next.trim()[0] === '=' ? 1 : 2);
      out.push('#'.repeat(level) + ' ' + line.trim());
      changed++;
      i++;
      at += next.length + 1;
      continue;
    }
    out.push(line);
  }
  const result = out.join('\n');
  if (result === text) return { changed: 0, clamped };
  const end = to + (result.length - text.length);
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, from, to), text: result.slice(from, end) }] });
  return { changed, clamped };
});
