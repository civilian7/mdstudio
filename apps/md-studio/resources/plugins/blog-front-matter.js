/**
 * @name 블로그 앞맺음
 * @name:en Blog Front Matter
 * @version 1.0.0
 * @author FullBit
 * @group 만들기
 * @permissions document.read text.read text.write
 * @mcp on
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {string[]} [tags] 태그 — 쉼표로 나눠 적습니다. 비우면 있는 태그를 그대로 둡니다
 * @param {string:/^\d{4}-\d{2}-\d{2}$/} [date] 날짜 — YYYY-MM-DD. 비우면 오늘(이미 있으면 그대로)
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en tags Tags — Separate with commas. Leave empty to keep the existing tags
 * @param:en date Date — YYYY-MM-DD. Empty means today (an existing date is kept)
 * @agent Insert or complete the YAML front matter of a blog post (Jekyll/Hugo/Astro style) at the top of a document: title (from the first level-1 heading, else the document title), date, tags, slug (from the title) and draft: true are added only when missing; tags are replaced when given. Other keys and their order are kept. One undo step.
 * @description
 * 블로그 글 맨 위의 YAML 앞맺음(`---` 사이)을 만들거나 빠진 칸(`title`·`date`·`tags`·`slug`·`draft`)을 채웁니다.
 *
 * **사용법** — 글을 열고 실행합니다. 제목은 첫 1단계 제목(없으면 문서 이름), 날짜는 오늘, 슬러그는 제목에서 만들고 `draft: true` 를 넣습니다.
 * 이미 있는 칸은 바꾸지 않고, 태그만 입력했을 때 새 값으로 바꿉니다. 다른 칸과 차례는 그대로입니다.
 *
 * **한계** — 한 줄짜리 `키: 값` 만 읽습니다. 여러 줄 목록으로 적은 `tags:` 는 그대로 둡니다. 슬러그는 소문자로 바꾸고 기호를 빼고 빈칸을 `-` 로
 * 바꿀 뿐 한글을 로마자로 바꾸지 않습니다. TOML 앞맺음(`+++`)은 다루지 않습니다.
 * @description:en
 * Creates the YAML front matter (between `---` lines) at the top of a blog post or fills in missing keys (`title`, `date`, `tags`, `slug`, `draft`).
 *
 * **Usage** — Open the post and run. The title comes from the first level-1 heading (or the document name), the date is today, the slug is made from the title, and `draft: true` is added.
 * Existing keys are not changed; tags are replaced only when you enter them. Other keys and their order stay as they are.
 *
 * **Limits** — Only single-line `key: value` entries are read. A `tags:` written as a multi-line list is left alone. The slug is only lowercased, stripped of symbols and has spaces
 * turned into `-`; Hangul is not romanized. TOML front matter (`+++`) is not handled.
 */

const pad = v => String(v).padStart(2, '0');
const today = (d = new Date()) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;

// YAML 큰따옴표 글(필요할 때만).
function yamlString(s) {
  return /^[\w가-힣][\w가-힣 .,()/-]*$/.test(s) && !/^(true|false|null|yes|no|on|off|~)$/i.test(s) && !/^\d/.test(s) ? s : JSON.stringify(s);
}

function slugOf(title) {
  return title
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s-]/gu, '')
    .trim()
    .replace(/\s+/g, '-')
    .replace(/-+/g, '-');
}

// 코드 블록 밖의 첫 `# 제목`.
function firstH1(body) {
  let fence = null;
  for (const line of body.split('\n')) {
    const f = /^ {0,3}(`{3,}|~{3,})/.exec(line);
    if (fence) {
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length) fence = null;
      continue;
    }
    if (f) {
      fence = f[1];
      continue;
    }
    const m = /^ {0,3}#\s+(.+?)\s*#*\s*$/.exec(line);
    if (m) return m[1].replace(/[*_`~]/g, '').trim();
  }
  return '';
}

sc.operation('run', async ({ doc, tags, date }) => {
  const info = await sc.invoke('document.get', { doc });
  const { text } = await sc.invoke('text.get', { doc: info.doc });
  const m = /^---\n([\s\S]*?\n)?---[ \t]*(?:\n|$)/.exec(text);
  const lines = m && m[1] ? m[1].replace(/\n$/, '').split('\n') : [];
  const body = m ? text.slice(m[0].length) : text;
  const has = k => lines.some(l => new RegExp(`^${k}\\s*:`).test(l));
  const value = k => {
    const l = lines.find(l => new RegExp(`^${k}\\s*:`).test(l));
    return l ? l.replace(/^[^:]*:\s*/, '').replace(/^["']|["']$/g, '').trim() : '';
  };

  const added = [];
  const updated = [];
  const title = has('title') ? value('title') : firstH1(body) || String(info.title || '').replace(/\.(md|markdown)$/i, '');
  if (!has('title') && title) {
    lines.push(`title: ${yamlString(title)}`);
    added.push('title');
  }
  if (!has('date')) {
    lines.push(`date: ${date || today()}`);
    added.push('date');
  }
  const tagList = (Array.isArray(tags) ? tags : String(tags || '').split(',')).map(t => String(t).trim()).filter(Boolean);
  const tagLine = `tags: [${tagList.map(yamlString).join(', ')}]`;
  const tagAt = lines.findIndex(l => /^tags\s*:/.test(l));
  if (tagAt < 0) {
    lines.push(tagLine);
    added.push('tags');
  } else if (tagList.length && lines[tagAt].replace(/^tags\s*:\s*/, '').trim() !== '' && lines[tagAt] !== tagLine) {
    // 한 줄짜리 태그만 바꾼다(여러 줄 목록은 그대로)
    lines[tagAt] = tagLine;
    updated.push('tags');
  }
  if (!has('slug') && title) {
    lines.push(`slug: ${slugOf(title)}`);
    added.push('slug');
  }
  if (!has('draft')) {
    lines.push('draft: true');
    added.push('draft');
  }

  const front = `---\n${lines.join('\n')}\n---\n`;
  const out = m ? front + body : `${front}\n${text}`;
  if (out !== text) {
    await sc.invoke('text.replace', { doc: info.doc, edits: [{ range: sc.util.range(text, 0, text.length), text: out }] });
  }
  return { added, updated, created: !m };
});
