/**
 * @name 외부 링크 검사
 * @name:en Check External Links
 * @version 1.1.0
 * @author FullBit
 * @group 점검
 * @permissions document.read text.read
 * @network *
 * @preview off
 * @param {integer} [doc] 문서 — Document id. Omit for the active document.
 * @param {integer:1..8} [concurrency=4] 동시 요청 수
 * @param:en doc Document — Document id. Omit for the active document.
 * @param:en concurrency Concurrent requests
 * @agent Check every external http(s) link, image and link reference definition in a document. Each broken URL goes to the app's Check Results panel at every line it appears (returned to agents as `findings`, with the counts).
 * @description
 * 문서의 외부 링크·그림 주소를 하나씩 열어 보고, 열리지 않는 것을 찾습니다.
 *
 * **사용법** — 점검할 문서를 열어 두고 실행합니다. 같은 주소는 한 번만 묻습니다. 열리지 않는 주소는 나온 줄마다
 * 아래 도크의 「점검 결과」 탭에 모이고, 줄을 누르면 그 링크로 갑니다.
 *
 * **한계** — 인터넷에 실제로 접속합니다(주소마다 HEAD, 안 되면 GET 한 번, 15초 제한). 로그인이 필요한 페이지·봇을 막는 사이트는
 * 깨진 것으로 보일 수 있고, 문서 안 `#앵커`·상대 경로 링크는 보지 않습니다(「문서 안 링크 점검」).
 * @description:en
 * Opens each external link and image address in a document and finds the ones that do not open.
 *
 * **Usage** — Open the document to check and run. Each address is requested only once. Addresses that do not open are collected for every line they appear on
 * in the Check Results tab of the bottom dock; click a row to go to the link.
 *
 * **Limits** — It really connects to the internet (HEAD for each address, one GET if that fails, 15-second limit). Pages that need a login and sites that block bots
 * may look broken, and `#anchor` and relative links inside the document are not checked (use Check Links in Document).
 */

const WORDS = {
  ko: { timeout: '시간 초과', failed: m => `연결 실패(${m})`, broken: (why, url) => `열리지 않음(${why}): ${url}` },
  en: { timeout: 'timed out', failed: m => `connection failed (${m})`, broken: (why, url) => `does not open (${why}): ${url}` },
};

// HEAD 를 받지 않는 서버가 많다 — 이 응답이면 GET 으로 한 번 더 묻는다.
const RETRY_WITH_GET = new Set([400, 403, 405, 501]);

async function probe(url, signal) {
  const opts = { signal, totalTimeout: 15000 };
  let res = await fetch(url, { ...opts, method: 'HEAD' });

  if (RETRY_WITH_GET.has(res.status)) {
    res = await fetch(url, { ...opts, method: 'GET' });
  }

  return res.status;
}

// 작업 목록을 limit 개씩 동시에 돌린다.
async function pool(items, limit, worker) {
  let next = 0;
  const run = async () => {
    while (next < items.length) {
      const i = next++;
      await worker(items[i], i);
    }
  };

  await Promise.all(Array.from({ length: Math.min(limit, items.length) }, run));
}

sc.operation('run', async ({ doc, concurrency = 4 }, ctx) => {
  const W = WORDS[String(await sc.app.locale()).toLowerCase().startsWith('ko') ? 'ko' : 'en'];
  const info = await sc.invoke('document.get', { doc });
  const { nodes } = await sc.invoke('lumimd.ast.get', { doc, types: ['link', 'image', 'definition'] });

  // 같은 주소는 한 번만 묻고, 나온 줄은 모두 적는다.
  const lines = new Map();

  for (const n of nodes) {
    if (!/^https?:\/\//i.test(n.url ?? '')) {
      continue;
    }

    if (!lines.has(n.url)) {
      lines.set(n.url, []);
    }

    lines.get(n.url).push({ line: n.position.start.line, col: n.position.start.column });
  }

  const urls = [...lines.keys()];
  const broken = [];
  let done = 0;

  await pool(urls, concurrency, async url => {
    try {
      const status = await probe(url, ctx.signal);

      if (status >= 400) {
        broken.push({ url, why: `HTTP ${status}` });
      }
    } catch (e) {
      // 취소는 검사 결과가 아니다 — 실행 전체를 멈춘다.
      if (ctx.signal.aborted) {
        throw e;
      }

      broken.push({ url, why: e.name === 'TimeoutError' ? W.timeout : W.failed(e.message) });
    }

    done++;
    ctx.progress(Math.round(done * 100 / urls.length), `${done}/${urls.length}`);
  });

  // 열리지 않는 주소 → 나온 자리마다 「점검 결과」 탭에(없으면 빈 목록 — 「문제가 없습니다」)
  const found = broken.flatMap(b => lines.get(b.url).map(at => ({ doc: info.doc, line: at.line, col: at.col, message: W.broken(b.why, b.url) })));
  found.sort((a, b) => a.line - b.line || a.col - b.col);
  await sc.findings.add(found);
  return { checked: urls.length, broken: broken.length };
});

sc.command({ name: 'run', caption: '외부 링크 검사', icon: 'link', menu: 'tools', operation: 'run' });
