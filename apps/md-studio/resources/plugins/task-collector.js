/**
 * @name 할 일 모으기
 * @name:en Collect Tasks
 * @version 1.0.0
 * @author FullBit
 * @group 통계·모으기
 * @permissions document.read document.write text.read
 * @mcp on
 * @preview off
 * @agent Collect unchecked task list items (- [ ]) from every open document into a new document grouped by source document, with line numbers. Returns the count per document.
 * @description
 * 열려 있는 문서들에서 끝나지 않은 체크박스(`- [ ]`)를 모아 「할 일 모음」 문서를 만듭니다.
 *
 * **사용법** — 모을 문서들을 열어 두고 실행합니다. 모음은 새 탭(저장하지 않은 문서)으로 열립니다 — 문서별로 묶고 몇 번째 줄인지
 * 적으며, 파일이 있는 문서는 제목이 링크입니다. 모을 것이 없으면 알림만 뜹니다.
 *
 * **한계** — 열려 있는 문서만 봅니다(폴더 전체는 보지 않습니다). 항목의 첫 줄만 옮기고 원래 문서는 고치지 않습니다.
 * @description:en
 * Collects unfinished checkboxes (`- [ ]`) from the open documents into a "Task roundup" document.
 *
 * **Usage** — Open the documents to collect from and run. The roundup opens in a new tab (an unsaved document) — grouped by document with the line number of each item,
 * and the heading of a document that has a file is a link. When there is nothing to collect, only a notification appears.
 *
 * **Limits** — Only open documents are read (not the whole folder). Only the first line of each item is copied, and the original documents are not changed.
 */

// 글 안의 마크다운 기호를 이스케이프한다 — 제목의 `*` 나 `[` 가 서식으로 읽히지 않게.
function escapeInline(text) {
  return String(text).replace(/([\\`*_[\]<>|#])/g, '\\$1');
}

// 오늘 날짜(로컬) — YYYY-MM-DD.
function today(date = new Date()) {
  const pad = n => String(n).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

// 체크박스 항목의 <첫 줄>만 — 항목 안의 하위 목록·문단까지 끌고 오면 모음이 원문 복사본이 된다.
function firstLine(text, item) {
  const raw = text.slice(item.position.start.offset, item.position.end.offset).split('\n')[0];
  return raw.replace(/^\s*(?:[-*+]|\d+[.)])\s+\[[ ]\]\s*/, '').trim();
}

sc.operation('run', async () => {
  const { documents } = await sc.invoke('document.list');
  const sections = [];
  const counts = [];

  for (const d of documents) {
    const { nodes } = await sc.invoke('lumimd.ast.get', { doc: d.doc, types: ['listItem'] });
    const open = nodes.filter(n => n.checked === false);

    if (open.length === 0) {
      continue;
    }

    const { text } = await sc.invoke('text.get', { doc: d.doc });
    // 파일이 있으면 링크로 — 모음 문서에서 눌러 그 문서를 연다.
    const head = d.path ? `## [${escapeInline(d.title)}](<${d.path}>)` : `## ${escapeInline(d.title)}`;

    sections.push(head, '', ...open.map(n => `- [ ] ${firstLine(text, n)} _(${n.position.start.line}줄)_`), '');
    counts.push({ doc: d.doc, title: d.title, open: open.length });
  }

  const total = counts.reduce((s, c) => s + c.open, 0);

  if (total === 0) {
    await sc.notify('할 일 모으기: 열린 문서에 끝나지 않은 할 일이 없습니다.');
    return { total, documents: counts };
  }

  // 모음 → 새 탭(저장하지 않은 문서, 제목 「할 일 모음 — 날짜」 — 앱 알림 「결과를 새 탭으로 열었습니다」)
  const text = [`# 할 일 모음 — ${today()}`, '', `문서 ${counts.length}개 · ${total}건`, '', ...sections].join('\n');
  const { doc } = await sc.invoke('document.new', { title: `할 일 모음 — ${today()}`, text });

  return { doc, total, documents: counts };
});

sc.command({ name: 'run', caption: '열린 문서의 할 일 모으기', icon: 'check', menu: 'tools', operation: 'run' });
