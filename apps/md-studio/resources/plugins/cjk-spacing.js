/**
 * @name 한영 사이 띄어쓰기
 * @name:en Hangul-Latin Spacing
 * @version 1.0.0
 * @author FullBit
 * @group 정리·서식
 * @permissions text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param:en doc Document — Document id. Omit for the active document.
 * @agent Insert a space between Hangul and an adjacent Latin word where it is missing (e.g. "이번Release" → "이번 Release", "GitHub저장소" → "GitHub 저장소"), in the selection or the whole document. A Latin word followed by a Korean particle or suffix (API를, Rust로, Windows에서) is left alone, and digits are never separated (2026년, 3개). Only prose text is touched: code, URLs, link targets, HTML and front matter are skipped. One undo step.
 * @description
 * 한글과 영문 낱말이 붙어 있는 곳에 빈칸을 하나 넣습니다(`이번Release` → `이번 Release`).
 *
 * **사용법** — 텍스트를 선택하면 선택한 부분만, 선택이 없으면 문서 전체를 고칩니다. 영문 뒤에 조사·어미(`API를`·`Rust로`·`Windows에서`)가 오면 띄우지 않습니다.
 *
 * **한계** — 숫자와 한글 사이는 띄우지 않습니다(`2026년`·`3개`). 조사 목록에 없는 붙임말(`OS별` 등)은 띄울 수 있으니 결과를 훑어보세요. 굵게·링크처럼 서식이 경계에 걸린 곳(`**Rust**언어`)은 고치지 않습니다. 코드·URL·링크 주소·HTML·앞맺음은 건드리지 않습니다.
 * @description:en
 * Inserts a space where a Hangul word and a Latin word touch (`이번Release` → `이번 Release`).
 *
 * **Usage** — With a selection only the selected text is fixed; without one the whole document is. When a Korean particle or ending follows the Latin word (`API를`, `Rust로`, `Windows에서`), no space is added.
 *
 * **Limits** — Digits and Hangul are not separated (`2026년`, `3개`). Suffixes missing from the particle list (such as `OS별`) may get a space, so look over the result. Places where formatting such as bold or a link sits on the boundary (`**Rust**언어`) are not fixed. Code, URLs, link targets, HTML and front matter are left alone.
 */

const HANGUL = '[가-힣ㄱ-ㅎㅏ-ㅣ]';
// 영문 낱말 바로 뒤에 붙는 조사·어미·접미(첫 글자들). 이것으로 시작하면 띄우지 않는다.
const PARTICLES = [
  '으로서', '으로써', '으로', '에서', '에게', '한테', '께서', '까지', '부터', '처럼', '보다', '하고', '이랑', '이나', '이며', '이고', '이다',
  '입니다', '이었', '였', '이라', '라고', '라는', '와', '과', '은', '는', '이', '가', '을', '를', '의', '에', '도', '로', '만', '랑', '나',
  '께', '들', '님', '씨', '등', '용', '식', '형', '적', '화', '상', '하', '한', '할', '해', '했', '함', '합', '된', '되', '됩', '됨', '인', '일',
  '임', '요', '야', '든', '마다', '뿐', '조차', '밖에', '별', '판', '측', '쪽',
];

function fixSpacing(s) {
  // 한글 바로 뒤 영문 낱말
  let out = s.replace(new RegExp(`(${HANGUL})([A-Za-z])`, 'g'), '$1 $2');
  // 영문 낱말 바로 뒤 한글(조사·어미면 그대로)
  out = out.replace(new RegExp(`([A-Za-z])(${HANGUL}+)`, 'g'), (m, a, rest) => (PARTICLES.some(p => rest.startsWith(p)) ? m : `${a} ${rest}`));
  return out;
}

// 바뀐 부분만 한 번에 넣는다(실행 취소 한 번). 대리 쌍 가운데서 자르지 않는다.
async function commit(doc, text, out) {
  if (out === text) return false;
  const max = Math.min(text.length, out.length);
  let a = 0;
  while (a < max && text.charCodeAt(a) === out.charCodeAt(a)) a++;
  if (a > 0 && /[\uD800-\uDBFF]/.test(text[a - 1])) a--;
  let b = 0;
  while (b < max - a && text.charCodeAt(text.length - 1 - b) === out.charCodeAt(out.length - 1 - b)) b++;
  if (b > 0 && /[\uDC00-\uDFFF]/.test(text[text.length - b])) b--;
  await sc.invoke('text.replace', { doc, edits: [{ range: sc.util.range(text, a, text.length - b), text: out.slice(a, out.length - b) }] });
  return true;
}

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const sel = await sc.invoke('text.selection', { doc });
  const [from, to] = sel.start === sel.end ? [0, text.length] : [sel.start, sel.end];
  // 산문 글 마디(text)만 — 코드·URL·링크 주소·HTML·앞맺음은 마디가 다르다
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['text'] });
  let out = '';
  let at = 0;
  let spots = 0;
  for (const n of nodes) {
    const s = Math.max(n.position.start.offset, from);
    const e = Math.min(n.position.end.offset, to);
    if (s >= e) continue;
    const raw = text.slice(s, e);
    // 맨 URL(자동 링크로 읽지 않은 것)은 남긴다
    const fixed = raw.split(/(\bhttps?:\/\/\S+|\bwww\.\S+)/).map((part, i) => (i % 2 ? part : fixSpacing(part))).join('');
    if (fixed === raw) continue;
    spots += fixed.length - raw.length;
    out += text.slice(at, s) + fixed;
    at = e;
  }
  out += text.slice(at);
  await commit(doc, text, out);
  // 넣은 빈칸 수 = 고친 곳(앱 알림 「N곳을 고쳤습니다」 + [되돌리기])
  return { changed: spots, spaces: spots };
});
