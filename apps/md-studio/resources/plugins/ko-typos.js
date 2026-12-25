/**
 * @name 자주 틀리는 표현
 * @name:en Frequent Typos
 * @version 1.3.0
 * @author FullBit
 * @group 점검
 * @permissions text.read text.write document.read
 * @mcp on
 * @preview off
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {enum:report|fix} [mode=report] 동작 — report = 찾은 곳만 보이기(점검 결과 탭), fix = 바로 고치기
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en mode Action — report = only show the places found (Check Results tab), fix = fix them right away
 * @agent Find frequently misspelled Korean expressions (되요→돼요, 몇일→며칠, 금새→금세, 할께→할게 …) outside code, links and URLs. mode=report lists each place (line, column, wrong → right, context) in the app's Check Results panel (returned to agents as `findings`); mode=fix replaces them in one undo step and returns { changed }.
 * @description
 * 「되요 → 돼요」, 「몇일 → 며칠」, 「금새 → 금세」 같은 자주 틀리는 한국어 표현(맞춤법·외래어 표기) 약 120가지를 찾아 보고하거나 고칩니다.
 *
 * **사용법** — 문서를 열고 실행합니다. 동작을 `report`(기본)로 두면 찾은 곳(틀린 표현 → 바른 표현, 앞뒤 글)을 아래 도크의
 * 「점검 결과」 탭에 모아 보이고 줄을 누르면 그 자리로 갑니다. `fix` 로 두면 문서에서 바로 고치고 「N곳을 고쳤습니다」 알림의
 * [되돌리기](또는 실행 취소 한 번)로 되돌립니다.
 *
 * **한계** — 맞춤법 검사기가 아니라 정해 둔 표로 찾습니다. 문맥을 보지 않으므로 고치기 전에 `report` 로 먼저 확인하기를 권합니다.
 * 코드·링크·인터넷 주소·앞맺음 안의 글은 건드리지 않습니다.
 * @description:en
 * Finds and reports, or fixes, about 120 frequently misspelled Korean expressions (spelling and loanword notation) such as 「되요 → 돼요」, 「몇일 → 며칠」 and 「금새 → 금세」.
 *
 * **Usage** — Open a document and run. With the action set to `report` (the default), the places found (wrong → right, with surrounding text) are collected in the
 * Check Results tab of the bottom dock; click a row to go there. With `fix` the document is corrected directly, and the [Undo] of the "fixed N place(s)"
 * notification (or one undo) takes it back.
 *
 * **Limits** — This is not a spell checker; it looks things up in a fixed table. It does not read context, so check with `report` before fixing.
 * Text inside code, links, web addresses and front matter is left alone.
 */

// [틀린 표현, 바른 표현] — 긴 것을 먼저 본다(안되요 → 안 돼요 가 되요 → 돼요 보다 먼저).
const PAIRS = [
  ['안되요', '안 돼요'],
  ['않되', '안 되'],
  ['되요', '돼요'],
  ['됬', '됐'],
  ['뵈요', '봬요'],
  ['몇일', '며칠'],
  ['어떻해', '어떡해'],
  ['금새', '금세'],
  ['오랫만', '오랜만'],
  ['왠만', '웬만'],
  ['왠일', '웬일'],
  ['웬지', '왠지'],
  ['할께', '할게'],
  ['설겆이', '설거지'],
  ['희안', '희한'],
  ['역활', '역할'],
  ['일일히', '일일이'],
  ['깨끗히', '깨끗이'],
  ['곰곰히', '곰곰이'],
  ['어의없', '어이없'],
  ['내노라', '내로라'],
  ['할려고', '하려고'],
  ['쉽상', '십상'],
  ['눈쌀', '눈살'],
  ['삼가하', '삼가'],
  ['단언컨데', '단언컨대'],
  ['요컨데', '요컨대'],
  ['구지', '굳이'],
  ['댓가', '대가'],
  ['꺼려하', '꺼리'],
  // 맞춤법 확장
  ['설레임', '설렘'],
  ['짜집기', '짜깁기'],
  ['뒤치닥거리', '뒤치다꺼리'],
  ['뗄래야', '떼려야'],
  ['할려면', '하려면'],
  ['갈려고', '가려고'],
  ['볼려고', '보려고'],
  ['어줍잖', '어쭙잖'],
  ['귀뜸', '귀띔'],
  ['닥달', '닦달'],
  ['무릎쓰', '무릅쓰'],
  ['생각컨대', '생각건대'],
  ['익숙치', '익숙지'],
  ['섭섭치', '섭섭지'],
  ['넉넉치', '넉넉지'],
  ['오도방정', '오두방정'],
  ['들이키', '들이켜'],
  ['담궈', '담가'],
  ['잠궈', '잠가'],
  ['애시당초', '애당초'],
  ['우뢰', '우레'],
  ['통털어', '통틀어'],
  ['널부러', '널브러'],
  ['움추리', '움츠리'],
  ['으례', '으레'],
  ['웅큼', '움큼'],
  ['핼쓱', '핼쑥'],
  ['헬쓱', '핼쑥'],
  ['희노애락', '희로애락'],
  ['아뭏든', '아무튼'],
  ['어쨋든', '어쨌든'],
  ['않하', '안 하'],
  ['짜투리', '자투리'],
  ['째째', '쩨쩨'],
  ['거에요', '거예요'],
  ['이였', '이었'],
  ['있슴', '있음'],
  ['없슴', '없음'],
  ['했슴', '했음'],
  ['육계장', '육개장'],
  ['주구장창', '주야장천'],
  ['일사분란', '일사불란'],
  ['풍지박산', '풍비박산'],
  ['홀홀단신', '혈혈단신'],
  ['성대묘사', '성대모사'],
  ['산수갑산', '삼수갑산'],
  ['절대절명', '절체절명'],
  ['동거동락', '동고동락'],
  ['야밤도주', '야반도주'],
  ['유도심문', '유도신문'],
  ['폐륜', '패륜'],

  // 외래어 표기(국립국어원 외래어 표기법)
  ['컨텐츠', '콘텐츠'],
  ['메세지', '메시지'],
  ['악세사리', '액세서리'],
  ['악세서리', '액세서리'],
  ['화이팅', '파이팅'],
  ['리더쉽', '리더십'],
  ['멤버쉽', '멤버십'],
  ['파트너쉽', '파트너십'],
  ['스폰서쉽', '스폰서십'],
  ['쥬스', '주스'],
  ['플랫홈', '플랫폼'],
  ['어플리케이션', '애플리케이션'],
  ['렌트카', '렌터카'],
  ['비지니스', '비즈니스'],
  ['쇼파', '소파'],
  ['워크샵', '워크숍'],
  ['쵸콜릿', '초콜릿'],
  ['초콜렛', '초콜릿'],
  ['다이나믹', '다이내믹'],
  ['테크놀러지', '테크놀로지'],
  ['스케쥴', '스케줄'],
  ['컨셉트', '콘셉트'],
  ['컨셉', '콘셉트'],
  ['바베큐', '바비큐'],
  ['프로포즈', '프러포즈'],
  ['레크레이션', '레크리에이션'],
  ['매니아', '마니아'],
  ['심포지움', '심포지엄'],
  ['타겟', '타깃'],
  ['가디건', '카디건'],
  ['링겔', '링거'],
  ['비스켓', '비스킷'],
  ['쥬얼리', '주얼리'],
  ['셋팅', '세팅'],
  ['앵콜', '앙코르'],
  ['팜플렛', '팸플릿'],
  ['카페트', '카펫'],
  ['로보트', '로봇'],
  ['데이타', '데이터'],
  ['메뉴얼', '매뉴얼'],
  ['네비게이션', '내비게이션'],
  ['런닝', '러닝'],
  ['수퍼', '슈퍼'],
  ['케잌', '케이크'],
  ['쥬니어', '주니어'],
  ['알콜', '알코올'],
  ['앙케이트', '앙케트'],
  ['윈드쇼핑', '윈도쇼핑'],
];

const WORDS = {
  ko: { found: (wrong, right, ctx) => `「${wrong}」 → 「${right}」: ${ctx}` },
  en: { found: (wrong, right, ctx) => `"${wrong}" → "${right}": ${ctx}` },
};

// 건드리지 않을 곳(코드·HTML·링크·그림·참조 정의·앞맺음·인터넷 주소)을 표시한 배열(UTF-16 위치마다 true).
function protectedMask(text, nodes) {
  const mask = new Uint8Array(text.length);
  const mark = (a, b) => mask.fill(1, a, b);
  for (const n of nodes) mark(n.position.start.offset, n.position.end.offset);
  for (const m of text.matchAll(/(?:https?|ftp):\/\/\S+|www\.\S+/g)) mark(m.index, m.index + m[0].length);
  return mask;
}

// 줄(1부터)·칸(코드 포인트 1부터)과 앞뒤 글.
function lineColOf(text, at) {
  let line = 1;
  let start = 0;
  for (let i = 0; i < at; i++) {
    if (text.charCodeAt(i) === 10) {
      line++;
      start = i + 1;
    }
  }
  return { line, col: Array.from(text.slice(start, at)).length + 1 };
}

function context(text, at, len) {
  const a = Math.max(0, text.lastIndexOf('\n', at - 1) + 1, at - 12);
  const e = text.indexOf('\n', at + len);
  const b = Math.min(e < 0 ? text.length : e, at + len + 12);
  return text.slice(a, b);
}

// 이 플러그인의 표 + 설치한 교정표(자료 묶음, `lumimd.corrections.get`). 같은 틀린 표현은 처음 것만, 긴 것을 먼저.
async function allPairs() {
  const seen = new Set();
  const out = [];
  let tables = [];
  try {
    ({ tables } = await sc.invoke('lumimd.corrections.get', {}));
  } catch (_) {
    tables = [];
  }
  for (const [wrong, right] of [...PAIRS, ...tables.flatMap(t => t.pairs)]) {
    if (!seen.has(wrong)) {
      seen.add(wrong);
      out.push([wrong, right]);
    }
  }
  return out.map((p, i) => [p, i]).sort((a, b) => b[0][0].length - a[0][0].length || a[1] - b[1]).map(x => x[0]);
}

// 찾은 곳들(겹치지 않게, 앞에서부터).
function findAll(text, mask, pairs) {
  const hits = [];
  const taken = new Uint8Array(text.length);
  for (const [wrong, right] of pairs) {
    let at = text.indexOf(wrong);
    while (at >= 0) {
      const end = at + wrong.length;
      let free = true;
      for (let i = at; i < end; i++) if (mask[i] || taken[i]) free = false;
      if (free) {
        taken.fill(1, at, end);
        hits.push({ at, wrong, right });
      }
      at = text.indexOf(wrong, end);
    }
  }
  return hits.sort((a, b) => a.at - b.at);
}

sc.operation('run', async ({ doc, mode = 'report' }) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const info = await sc.invoke('document.get', { doc });
  const { text } = await sc.invoke('text.get', { doc: info.doc });
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc: info.doc, types: ['code', 'inlineCode', 'html', 'link', 'image', 'definition', 'yaml', 'toml'] });
  const hits = findAll(text, protectedMask(text, nodes), await allPairs());

  if (mode === 'fix') {
    if (hits.length === 0) return { changed: 0 };
    let out = '';
    let last = 0;
    for (const h of hits) {
      out += text.slice(last, h.at) + h.right;
      last = h.at + h.wrong.length;
    }
    out += text.slice(last);
    await sc.invoke('text.replace', { doc: info.doc, edits: [{ range: sc.util.range(text, 0, text.length), text: out }] });
    // 고친 곳 수 → 앱 알림 「자주 틀리는 표현: N곳을 고쳤습니다」 + [되돌리기]
    return { changed: hits.length };
  }

  // 보고 모드: 찾은 곳 → 「점검 결과」 탭(없으면 빈 목록 — 「문제가 없습니다」)
  await sc.findings.add(
    hits.map(h => ({ doc: info.doc, ...lineColOf(text, h.at), severity: 'info', message: W.found(h.wrong, h.right, context(text, h.at, h.wrong.length).replace(/\s+/g, ' ').trim()) })),
  );
  return { found: hits.length };
});
