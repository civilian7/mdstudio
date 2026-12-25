/**
 * @name 공백 정리
 * @name:en Tidy Whitespace
 * @version 1.0.0
 * @author FullBit
 * @group 정리·서식
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {integer:0..5} [max_blank=1] 빈 줄 최대 개수
 * @param {boolean} [keep_hard_breaks=true] 줄바꿈용 끝 공백 두 칸 유지
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en max_blank Maximum blank lines
 * @param:en keep_hard_breaks Keep two trailing spaces used as line breaks
 * @agent Remove trailing spaces and collapse runs of blank lines in a document, outside fenced code blocks. Markdown hard breaks (two trailing spaces before a text line) are kept. One undo step.
 * @description
 * 줄 끝 공백을 지우고 잇달아 있는 빈 줄을 줄입니다.
 *
 * **사용법** — 문서에서 실행하면 문서 전체를 정리합니다. 빈 줄 최대 개수(기본 1)와 줄바꿈용 끝 공백 두 칸 유지 여부를 고를 수 있습니다. 실행 취소 한 번으로 되돌립니다.
 *
 * **한계** — 코드 블록(울타리 ``` · ~~~) 안은 건드리지 않지만, 들여쓰기 코드 블록(공백 4칸)은 일반 글로 보고 끝 공백을 지웁니다. 문서 끝의 빈 줄은 남기지 않습니다.
 * @description:en
 * Removes trailing spaces and reduces runs of blank lines.
 *
 * **Usage** — Run it in a document to tidy the whole document. You can choose the maximum number of blank lines (default 1) and whether to keep two trailing spaces used as line breaks. One undo takes it back.
 *
 * **Limits** — Fenced code blocks (``` or ~~~) are left alone, but indented code blocks (four spaces) are treated as normal text and lose their trailing spaces. No blank lines are kept at the end of the document.
 */

const FENCE = /^ {0,3}(`{3,}|~{3,})/;

function tidy(text, maxBlank, keepBreaks) {
  const endsWithNewline = text.endsWith('\n');
  const lines = (endsWithNewline ? text.slice(0, -1) : text).split('\n');
  const out = [];
  let fence = null;
  let blanks = 0;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const m = FENCE.exec(line);
    if (fence) {
      out.push(line);
      // 닫는 울타리: 같은 글자, 같거나 더 긴 길이, 뒤에 공백만
      if (m && m[1][0] === fence[0] && m[1].length >= fence.length && line.trim() === m[1]) fence = null;
      continue;
    }
    if (m) {
      fence = m[1];
      blanks = 0;
      out.push(line.replace(/[ \t]+$/, ''));
      continue;
    }
    const trimmed = line.replace(/[ \t]+$/, '');
    if (trimmed === '') {
      blanks++;
      if (blanks <= maxBlank) out.push('');
      continue;
    }
    blanks = 0;
    const next = lines[i + 1];
    const hardBreak = keepBreaks && / {2,}$/.test(line) && next !== undefined && next.trim() !== '';
    out.push(hardBreak ? trimmed + '  ' : trimmed);
  }
  // 문서 끝의 빈 줄은 남기지 않는다
  while (out.length > 1 && out[out.length - 1] === '') out.pop();
  return out.join('\n') + (endsWithNewline ? '\n' : '');
}

sc.operation('run', async ({ doc, max_blank = 1, keep_hard_breaks = true }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const maxBlank = Math.max(0, Math.min(5, Number(max_blank) || 0));
  const out = tidy(text, maxBlank, keep_hard_breaks !== false);
  if (out === text) return { changed: false };
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, 0, text.length), text: out }] });
  return { changed: true, lines_before: text.split('\n').length, lines_after: out.split('\n').length };
});
