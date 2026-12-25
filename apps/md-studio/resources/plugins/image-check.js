/**
 * @name 그림 점검
 * @name:en Check Images
 * @version 1.1.0
 * @author FullBit
 * @group 점검
 * @permissions text.read document.read workspace.read
 * @mcp on
 * @preview off
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {boolean} [unused=true] 안 쓰는 그림도 찾기
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en unused Also find unused images
 * @agent Check the local images referenced by a saved document (Markdown images, reference definitions, <img src>): paths are resolved against the document's folder and missing files are reported with line numbers. With unused=true, image files in the document's folder (and subfolders, when it is inside the workspace) that no Markdown file in that folder references are listed too. Results go to the app's Check Results panel (returned to agents as `findings`). Read-only.
 * @description
 * 문서의 그림 중 파일이 없는 것(깨진 그림)과, 문서 폴더에 있지만 어떤 마크다운 파일도 쓰지 않는 그림(안 쓰는 그림)을 찾습니다.
 *
 * **사용법** — 저장된 문서를 열고 실행합니다. 그림 주소는 문서 파일이 있는 폴더를 기준으로 풉니다. 안 쓰는 그림은 그 폴더(작업 폴더 안이면 하위 폴더 포함, 밖이면 그 폴더만)의
 * 그림 파일(png·jpg·jpeg·gif·svg·webp)을 같은 폴더의 마크다운 파일들이 쓰는지 봅니다. 결과는 아래 도크의 「점검 결과」 탭에
 * 모입니다 — 깨진 그림 줄을 누르면 그 자리로, 안 쓰는 그림을 누르면 파일 관리자에서 그 파일을 보입니다.
 *
 * **한계** — 인터넷 주소(`https://…`)·`data:` 그림·사이트 루트 기준 주소(`/img/a.png`)는 보지 않습니다. 작업 폴더 밖을 가리키는 그림은
 * 「확인 못 함」으로 적습니다. 안 쓰는 그림은 마크다운 파일만 보고 판단합니다(HTML·CSS 에서 쓰는 그림은 안 쓰는 것으로 보일 수 있습니다).
 * 그림 파일을 지우지는 않습니다.
 * @description:en
 * Finds images in a document whose file is missing (broken images) and images in the document's folder that no Markdown file uses (unused images).
 *
 * **Usage** — Open a saved document and run. Image paths are resolved against the folder of the document file. For unused images, the image files (png, jpg, jpeg, gif, svg, webp)
 * in that folder (subfolders included when it is inside the workspace, otherwise that folder only) are checked against the Markdown files of the same folder. Results are collected in the Check Results tab of the bottom dock
 * — click a broken image row to go there, or an unused image row to show that file in the file manager.
 *
 * **Limits** — Web addresses (`https://…`), `data:` images and site-root paths (`/img/a.png`) are not checked. Images pointing outside the workspace folder are
 * listed as "could not check". Unused images are judged from Markdown files only (images used from HTML or CSS may look unused).
 * Image files are never deleted.
 */

const WORDS = {
  ko: {
    needPath: '저장된 문서에서 실행하세요(그림 주소를 문서 폴더 기준으로 풉니다).',
    missing: '깨진 그림(파일 없음)',
    outside: '확인 못 함(작업 폴더 밖)',
    unused: (rel, size) => `안 쓰는 그림: ${rel} (${size} B)`,
  },
  en: {
    needPath: 'Run this on a saved document (image paths are resolved against its folder).',
    missing: 'broken image (file not found)',
    outside: 'not checked (outside the workspace)',
    unused: (rel, size) => `unused image: ${rel} (${size} B)`,
  },
};

const IMAGE_EXTS = ['png', 'jpg', 'jpeg', 'gif', 'svg', 'webp'];

// 경로의 폴더 부분.
function dirOf(p) {
  const i = Math.max(p.lastIndexOf('\\'), p.lastIndexOf('/'));
  return i < 0 ? '' : p.slice(0, i);
}

// 폴더 + 상대 경로(`..`·`.` 를 푼다 — 앱은 `..` 가 든 경로를 받지 않는다).
function resolve(dir, rel) {
  const sep = dir.includes('\\') ? '\\' : '/';
  const parts = dir.split(/[\\/]/).filter((s, i) => s !== '' || i === 0);
  for (const seg of rel.split(/[\\/]/)) {
    if (seg === '' || seg === '.') continue;
    if (seg === '..') {
      if (parts.length > 1) parts.pop();
    } else {
      parts.push(seg);
    }
  }
  return parts.join(sep);
}

// 비교용 경로(대소문자·구분자 무시).
const key = p => p.replace(/\//g, '\\').toLowerCase();

// 그림 주소 → 파일 경로(로컬이 아니면 null).
function localPath(dir, url) {
  let u = String(url || '').trim();
  if (!u || u.startsWith('#') || u.startsWith('/') || /^[a-z][a-z0-9+.-]*:/i.test(u) && !/^[a-z]:[\\/]/i.test(u)) return null;
  u = u.replace(/[?#].*$/, '');
  try {
    u = decodeURIComponent(u);
  } catch (e) {
    // 잘못된 % 꼴은 그대로
  }
  return /^[a-z]:[\\/]/i.test(u) ? resolve(u.slice(0, 2) + '\\', u.slice(3)) : resolve(dir, u);
}

// 마크다운 글에 나오는 그림 주소들(그림·참조 정의·<img src>). 코드 블록은 거른다.
function imageUrls(text) {
  const out = [];
  let fence = null;
  for (const line of text.split('\n')) {
    const f = /^ {0,3}(`{3,}|~{3,})/.exec(line);
    if (fence) {
      if (f && f[1][0] === fence[0] && f[1].length >= fence.length) fence = null;
      continue;
    }
    if (f) {
      fence = f[1];
      continue;
    }
    for (const m of line.matchAll(/!\[[^\]]*\]\(\s*<?([^)\s>]+)>?/g)) out.push(m[1]);
    for (const m of line.matchAll(/<img\b[^>]*\bsrc\s*=\s*["']([^"']+)["']/gi)) out.push(m[1]);
    const d = /^\s{0,3}\[[^\]]+\]:\s*<?(\S+?)>?(?:\s|$)/.exec(line);
    if (d) out.push(d[1]);
  }
  return out;
}

sc.operation('run', async ({ doc, unused = true }, ctx) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const info = await sc.invoke('document.get', { doc });
  if (!info.path) throw new sc.UsageError(W.needPath);
  const dir = dirOf(info.path);
  const { text } = await sc.invoke('text.get', { doc: info.doc });

  // 이 문서의 그림 참조(그림 마디 + 그림처럼 보이는 참조 정의 + <img>)
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc: info.doc, types: ['image', 'definition', 'html'] });
  const refs = [];
  for (const n of nodes) {
    const line = n.position.start.line;
    const col = n.position.start.column;
    if (n.type === 'image') refs.push({ url: n.url, line, col });
    else if (n.type === 'definition' && new RegExp(`\\.(${IMAGE_EXTS.join('|')})([?#].*)?$`, 'i').test(n.url || '')) refs.push({ url: n.url, line, col });
    else if (n.type === 'html') for (const m of String(n.value).matchAll(/<img\b[^>]*\bsrc\s*=\s*["']([^"']+)["']/gi)) refs.push({ url: m[1], line, col });
  }
  const local = refs.map(r => ({ ...r, path: localPath(dir, r.url) })).filter(r => r.path);
  const exists = local.length ? await sc.workspace.exists(local.map(r => r.path)) : [];
  const broken = [];
  local.forEach((r, i) => {
    if (exists[i] !== true) broken.push({ line: r.line, col: r.col, url: r.url, why: exists[i] === false ? W.missing : W.outside });
  });

  // 안 쓰는 그림: 문서 폴더의 그림 파일 중 그 폴더의 마크다운 파일 어디에도 나오지 않는 것
  const unusedFiles = [];
  if (unused) {
    const images = (await sc.workspace.files({ folder: dir, exts: IMAGE_EXTS })).files;
    if (images.length) {
      const used = new Set(local.map(r => key(r.path)));
      const mds = (await sc.workspace.files({ folder: dir, max: 2000 })).files;
      for (const f of mds) {
        if (ctx.signal.aborted) throw new Error('aborted');
        if (key(f.path) === key(info.path)) continue;
        const other = await sc.workspace.read(f.path);
        for (const u of imageUrls(other)) {
          const p = localPath(dirOf(f.path), u);
          if (p) used.add(key(p));
        }
      }
      for (const img of images) if (!used.has(key(img.path))) unusedFiles.push(img);
    }
  }

  // 깨진 그림(그 줄) · 안 쓰는 그림(그림 파일 — 누르면 파일 관리자에서 보인다) → 「점검 결과」 탭. 없으면 빈 목록(「문제가 없습니다」)
  await sc.findings.add([
    ...broken.map(b => ({ doc: info.doc, line: b.line, col: b.col, severity: b.why === W.missing ? 'warning' : 'info', message: `${b.why}: ${b.url}` })),
    ...unusedFiles.map(f => ({ file: f.path, severity: 'info', message: W.unused(f.rel, f.size) })),
  ]);
  return { checked: local.length, broken: broken.length, unused: unusedFiles.length };
});
