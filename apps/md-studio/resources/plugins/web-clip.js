/**
 * @name 웹 문서 스크랩
 * @name:en Web Clip
 * @version 1.0.0
 * @author FullBit
 * @group 만들기
 * @permissions document.read text.write
 * @network *
 * @title 웹 문서 넣기
 * @title:en Insert Web Page
 * @preview off
 * @param {uri} url 주소
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {integer:1..6} [heading=2] 제목 단계
 * @param:en url Address
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en heading Heading level
 * @agent Download a web page, keep its main content (article, then main, then body), convert it to Markdown and insert it at the caret of a document (the active one unless doc is given) under a heading with the source link. Relative links and images become absolute. Returns the range of the inserted text.
 * @description
 * 웹 페이지의 본문을 마크다운으로 바꿔 커서 자리에 넣습니다. 제목과 출처 링크를 함께 붙입니다.
 *
 * **사용법** — 넣을 자리에 커서를 두고 실행한 뒤 주소를 입력합니다. 상대 링크·그림 주소는 절대 주소로 바뀝니다.
 *
 * **한계** — 인터넷에 접속합니다. 스크립트로 내용을 그리는 페이지(SPA)·로그인이 필요한 페이지는 본문을 얻지 못합니다. 그림은 내려받지 않고 주소만 넣습니다.
 * @description:en
 * Converts the main content of a web page to Markdown and inserts it at the caret, with a heading and a source link.
 *
 * **Usage** — Put the caret where it should go, run, and enter the address. Relative links and image addresses become absolute.
 *
 * **Limits** — It connects to the internet. Pages drawn by scripts (SPA) and pages that need a login do not yield their content. Images are not downloaded; only their addresses are inserted.
 */

// 글 안의 마크다운 기호를 이스케이프한다 — 제목의 `*` 나 `[` 가 서식으로 읽히지 않게.
function escapeInline(text) {
  return String(text).replace(/([\\`*_[\]<>|#])/g, '\\$1');
}

// 웹 문서 스크랩의 HTML 정리 — 본문이 아닌 것(메뉴·편집 링크·각주 번호·언어 목록)을 걷어 낸다.

// 통째로 버릴 태그.
const DROP_TAGS = new Set([
  'script', 'style', 'noscript', 'template', 'svg', 'nav', 'footer', 'aside', 'form', 'button', 'iframe',
]);

// 이 class 를 하나라도 가진 요소는 통째로 버린다. ★낱말 단위로 대조한다 — 'reference' 가 'references'(출처 목록)
//   까지 지우지 않게.
const DROP_CLASSES = new Set([
  'mw-editsection',     // 위키백과 「[편집]」
  'reference',          // 위키백과 본문의 각주 번호 [1]
  'mw-cite-backlink',   // 출처 목록의 ↑ 되돌아가기
  'mw-jump-link',
  'mw-portlet',         // 언어 목록·도구 상자
  'vector-dropdown',
  'vector-menu',
  'vector-page-toolbar',
  'vector-toc',
  'toc',
  'navbox',
  'catlinks',
  'printfooter',
  'noprint',
  'mw-indicators',
  'breadcrumb',
  'breadcrumbs',
  'skip-link',
  'share',
  'social',
]);

// 이 id 를 가진 요소는 통째로 버린다.
const DROP_IDS = new Set([
  'toc', 'catlinks', 'p-lang-btn', 'siteSub', 'contentSub', 'mw-navigation', 'jump-to-nav',
]);

// 이 role 을 가진 요소는 통째로 버린다.
const DROP_ROLES = new Set(['navigation', 'banner', 'contentinfo', 'search']);

// 닫는 태그가 없는 태그 — 짝을 찾지 않는다.
const VOID_TAGS = new Set([
  'area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input', 'link', 'meta', 'param', 'source', 'track', 'wbr',
]);

function attr(attrs, name) {
  const m = new RegExp(`\\b${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, 'i').exec(attrs);
  return m ? (m[1] ?? m[2] ?? m[3] ?? '') : '';
}

function isNoise(tag, attrs) {
  if (DROP_TAGS.has(tag)) {
    return true;
  }

  if (DROP_IDS.has(attr(attrs, 'id'))) {
    return true;
  }

  if (DROP_ROLES.has(attr(attrs, 'role').toLowerCase())) {
    return true;
  }

  return attr(attrs, 'class').split(/\s+/).some(c => DROP_CLASSES.has(c));
}

// shouldDrop(tag, attrs) 가 참인 요소를 <여는 태그부터 짝이 맞는 닫는 태그까지> 통째로 지운다.
// ★정규식 하나로는 중첩된 <div> 의 짝을 못 맞춘다 — 같은 태그의 여닫기를 세어 끝을 찾는다.
function removeElements(html, shouldDrop) {
  const openRe = /<([a-zA-Z][\w-]*)\b([^>]*)>/g;
  let out = '';
  let pos = 0;
  let m;

  while ((m = openRe.exec(html)) !== null) {
    const tag = m[1].toLowerCase();
    const attrs = m[2];

    if (!shouldDrop(tag, attrs)) {
      continue;
    }

    out += html.slice(pos, m.index);
    let end = m.index + m[0].length;

    if (!VOID_TAGS.has(tag) && !attrs.trimEnd().endsWith('/')) {
      const tagRe = new RegExp(`<(/?)${tag}\\b[^>]*>`, 'gi');
      tagRe.lastIndex = end;
      let depth = 1;
      let t;

      while (depth > 0 && (t = tagRe.exec(html)) !== null) {
        if (t[1]) {
          depth--;
        } else if (!t[0].endsWith('/>')) {
          depth++;
        }

        if (depth === 0) {
          end = tagRe.lastIndex;
        }
      }

      // 짝이 없으면(깨진 HTML) 여는 태그만 지운다 — 뒤의 본문까지 통째로 날리지 않게.
    }

    pos = end;
    openRe.lastIndex = end;
  }

  return out + html.slice(pos);
}

// 없는 문서로 가는 링크(위키백과의 빨간 링크)는 글자만 남긴다 — 눌러도 「문서 만들기」 화면이다.
function unwrapDeadLinks(html) {
  return html.replace(/<a\b([^>]*)>([\s\S]*?)<\/a>/gi, (whole, attrs, inner) => {
    const href = attr(attrs, 'href');
    const cls = attr(attrs, 'class').split(/\s+/);

    // ★속성 값 안의 & 는 흔히 &amp; 로 적혀 온다 — 그래서 ';' 뒤의 것도 본다.
    return (/[?&;]redlink=1\b/.test(href) || cls.includes('new')) ? inner : whole;
  });
}

// 본문만 남긴다 — 주석·잡음 요소를 걷고 빨간 링크를 푼다.
function cleanHtml(html) {
  const noComments = String(html).replace(/<!--[\s\S]*?-->/g, '');

  return unwrapDeadLinks(removeElements(noComments, isNoise));
}

// 본문으로 볼 자리 — 앞의 것이 있으면 그것만 쓴다. 메뉴·바닥글이 섞이는 것을 줄인다.
const CONTAINERS = ['article', 'main', 'body'];

function pick(html) {
  for (const tag of CONTAINERS) {
    const m = new RegExp(`<${tag}\\b[^>]*>([\\s\\S]*)</${tag}>`, 'i').exec(html);

    if (m) {
      return m[1];
    }
  }

  return html;
}

// ★변환기는 기준 주소를 모른다 — 상대 링크를 그대로 두면 문서에서 깨진다. 넘기기 전에 절대 주소로 바꾼다.
function absolutize(html, base) {
  return html.replace(/\b(href|src)\s*=\s*(["'])(.*?)\2/gi, (whole, attr, q, value) => {
    if (/^(#|data:|mailto:|javascript:)/i.test(value)) {
      return whole;
    }

    try {
      return `${attr}=${q}${new URL(value, base).href}${q}`;
    } catch {
      return whole;
    }
  });
}

function decodeEntities(text) {
  const named = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ' };

  return text
    .replace(/&#x([0-9a-f]+);/gi, (_, h) => String.fromCodePoint(parseInt(h, 16)))
    .replace(/&#(\d+);/g, (_, d) => String.fromCodePoint(parseInt(d, 10)))
    .replace(/&([a-z]+);/gi, (m, n) => named[n.toLowerCase()] ?? m);
}

sc.operation('run', async ({ url, heading = 2, doc }, ctx) => {
  // ★넣을 문서를 fetch <전에> 잡아 둔다 — 받는 동안(최대 30초) 사용자가 탭을 바꾸면, 그때의 활성 문서에
  //   글이 들어간다. doc 을 끝까지 넘긴다.
  const target = (await sc.invoke('document.get', { doc })).doc;
  const res = await fetch(url, { signal: ctx.signal, totalTimeout: 30000 });

  if (!res.ok) {
    throw new Error(`페이지를 받지 못했습니다: HTTP ${res.status}`);
  }

  const type = res.headers.get('content-type') ?? '';

  if (!/html/i.test(type)) {
    throw new Error(`HTML 문서가 아닙니다(${type || '형식 모름'})`);
  }

  const html = await res.text();
  // 리디렉션을 거쳤으면 최종 주소가 기준이다.
  const base = res.url || url;
  const title = decodeEntities(/<title[^>]*>([\s\S]*?)<\/title>/i.exec(html)?.[1] ?? '').replace(/\s+/g, ' ').trim()
    || base;

  const { markdown } = await sc.invoke('lumimd.markdown.import', {
    html: absolutize(cleanHtml(pick(html)), base),
  });

  const text = [
    `${'#'.repeat(heading)} ${escapeInline(title)}`,
    '',
    `> 출처: <${base}>`,
    '',
    markdown.trim(),
    // 빈 줄로 끝낸다 — 문서 중간에 넣으면 뒤따르는 문단이 마지막 블록에 붙어 한 문단이 된다.
    '',
    '',
  ].join('\n');

  const { range } = await sc.invoke('text.insert', { doc: target, text });

  return { title, chars: text.length, range };
});

sc.command({ name: 'run', caption: '웹 문서 넣기…', icon: 'globe', menu: 'tools', operation: 'run' });
