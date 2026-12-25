//! 찾기 도구 창의 기억(찾은 글·범위·옵션)과 찾기 실행.
//! `find_panel.rs` 에서 떼어 냈다(2026-11-11 구조 정리).

use super::*;

impl FindPanel {
    // ── 기억 ──

    /// 지금 옵션·범위·포함/제외 글을 기억에 담고 파일에 쓴다.
    pub(super) fn remember(&mut self, cx: &App) {
        let m = &mut self.memo;
        m.kind = self.kind;
        m.scope = self.scope.clone();
        (m.case_sensitive, m.regex, m.whole_word, m.multiline, m.hidden, m.gitignore) =
            (self.case, self.regex, self.word, self.multiline, self.hidden, self.gitignore);
        m.wildcard = self.wildcard;
        m.include = self.include.read(cx).value().to_string();
        m.exclude = self.exclude.read(cx).value().to_string();
        if let Some(p) = &self.memo_path {
            save_memo(p, &self.memo);
        }
    }

    /// 찾을 글 칸 ↑(`older`)·↓: 최근 찾은 글을 차례로 넣는다(찾기는 Enter). 넘길 일이 없으면 `false`(입력란 기본 동작).
    pub(super) fn step_recent(&mut self, older: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let current = self.query.read(cx).value().to_string();
        let Some(text) = self.cursor.step(&self.memo.recent, older, &current) else { return false };
        self.query.update(cx, |s, cx| s.set_value(text, window, cx));
        cx.notify();
        true
    }

    pub(super) fn use_recent(&mut self, q: &str, window: &mut Window, cx: &mut Context<Self>) {
        let q = q.to_string();
        self.query.update(cx, |s, cx| s.set_value(q, window, cx));
        self.run(window, cx);
    }

    pub(super) fn set_kind(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = kind;
        self.remember(cx);
        cx.notify();
        if !self.query.read(cx).value().trim().is_empty() {
            self.run(window, cx);
        }
    }

    pub(super) fn set_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        self.scope = scope;
        self.remember(cx);
        cx.notify();
    }

    /// 지금 찾을 글로 찾기 칸을 채우고 방식을 고른다(명령에서).
    pub(super) fn prime(&mut self, kind: Kind, text: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = kind;
        if let Some(t) = text {
            self.query.update(cx, |s, cx| s.set_value(t, window, cx));
        }
        self.query.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        cx.notify();
    }

    pub(super) fn clear_results(&mut self) {
        self.groups.clear();
        self.rows.clear();
        self.ran = None;
        self.filtered = None;
        self.progress = Progress::default();
        self.index = IndexUsed::Walk;
    }

    /// 보이는 줄을 다시 편다(정렬·접기).
    pub(super) fn rebuild_rows(&mut self) {
        let mut order: Vec<usize> = (0..self.groups.len()).collect();
        match self.sort {
            SortBy::Found => order.sort_by_key(|&i| self.groups[i].found),
            SortBy::Path => order.sort_by_key(|&i| self.groups[i].label.to_lowercase()),
            SortBy::Count => order.sort_by(|&a, &b| self.groups[b].lines.len().cmp(&self.groups[a].lines.len()).then(a.cmp(&b))),
        }
        self.rows.clear();
        for g in order {
            self.rows.push(Row::File(g));
            if !self.groups[g].collapsed {
                self.rows.extend((0..self.groups[g].lines.len()).map(|l| Row::Line(g, l)));
            }
        }
    }

    pub(super) fn options(&self, cx: &App) -> Options {
        Options {
            case_sensitive: self.case,
            regex: self.regex,
            whole_word: self.word,
            multiline: self.multiline && self.regex,
            include: self.include.read(cx).value().to_string(),
            exclude: self.exclude.read(cx).value().to_string(),
            hidden: self.hidden,
            respect_gitignore: self.gitignore,
            // 설정 `[find] everything = auto`면 이름 찾기에 Everything 색인(실행 중일 때만, docs/44)
            name_index: match crate::ext::ext_prefs::everything_index(cx) {
                crate::ext::ext_prefs::EverythingIndex::Auto => NameIndex::Everything,
                crate::ext::ext_prefs::EverythingIndex::Off => NameIndex::Walk,
            },
            ..Options::default()
        }
    }

    pub(crate) fn is_running(&self) -> bool {
        self.state == RunState::Running
    }

    /// 찾는다(돌던 것은 멈춘다). 찾을 글은 최근 목록에, 옵션은 기억에 남긴다.
    pub(super) fn run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.query.read(cx).value().to_string();
        self.gens.cancel();
        self.task = None;
        self.clear_results();
        // 새 결과: 고른 줄 키(g0 …)가 다른 결과를 가리키지 않게
        self.list.update(cx, |l, cx| l.select_index(None, cx));
        if raw.trim().is_empty() {
            self.state = RunState::Idle;
            cx.notify();
            return;
        }
        shown::push_recent(&mut self.memo.recent, raw.trim());
        self.cursor = RecentCursor::default();
        self.remember(cx);
        let q = query::parse(raw.trim());
        let scan = q.scan_text(raw.trim());
        if self.kind == Kind::Document {
            self.run_document(&scan, &q, cx);
            return;
        }
        let roots = scope_roots(&self.scope, cx);
        if roots.is_empty() {
            self.state = RunState::Failed(t!("find.no_roots"));
            cx.notify();
            return;
        }
        if scan.trim().is_empty() && self.kind == Kind::Content {
            self.state = RunState::Failed(t!("nav.find.no_terms"));
            cx.notify();
            return;
        }
        let req = Request {
            roots: roots.clone(),
            query: scan,
            mode: if self.kind == Kind::Names { Mode::Name } else { Mode::Content },
            options: self.options(cx),
            limits: self.limits,
            // 시스템·자격 증명 폴더·파일 아래는 들어가지 않는다(SQLStudio 찾기와 같은 목록)
            blocked: lumi_filesearch::blocked_paths(),
            everything: self.everything.clone(),
        };
        let ticket = self.gens.next();
        let generation = ticket.generation();
        let rx = match lumi_filesearch::spawn(req, ticket) {
            Ok(rx) => rx,
            Err(e) => {
                self.state = RunState::Failed(error_text(&e));
                cx.notify();
                return;
            }
        };
        self.ran = Some(q.clone());
        self.state = RunState::Running;
        cx.notify();
        let _ = window;
        let case = self.case;
        self.task = Some(lumi_shell::pump::drain_every(rx, POLL, cx, move |p, events, cx| p.apply(generation, events, &roots, &q, case, cx)));
    }

    /// 받은 묶음을 붙인다. 계속 받을 것이면 `true`.
    pub(super) fn apply(&mut self, generation: u64, events: Vec<Event>, roots: &[PathBuf], q: &Query, case: bool, cx: &mut Context<Self>) -> bool {
        if !self.gens.is_current(generation) {
            return false;
        }
        if events.is_empty() {
            return true;
        }
        let had = self.groups.len();
        let mut done = false;
        for ev in events {
            match ev {
                Event::Done(s) => {
                    self.progress = s.progress;
                    self.index = s.index;
                    self.state = match s.stop {
                        Stop::Failed(e) => RunState::Failed(error_text(&e)),
                        other => RunState::Done(other),
                    };
                    // 연산자로 거른 뒤의 수(엔진 수는 거르기 전)
                    self.filtered = (q.filters_lines() || q.filters_paths()).then(|| self.counts());
                    self.task = None;
                    done = true;
                }
                Event::Progress(p) => self.progress = p,
                other => self.take(other, roots, q, case),
            }
        }
        if self.groups.len() != had {
            self.rebuild_rows();
        }
        cx.notify();
        !done
    }

    pub(super) fn counts(&self) -> (usize, usize) {
        let files = self.groups.len();
        let matches = self.groups.iter().map(|g| if g.name.is_some() { 1 } else { g.lines.len() }).sum();
        (files, matches)
    }

    pub(super) fn take(&mut self, ev: Event, roots: &[PathBuf], q: &Query, case: bool) {
        match ev {
            Event::Files(files) => {
                for f in files {
                    let label = rel_label(&f.path, roots);
                    if !q.path_matches(&label) {
                        continue;
                    }
                    let lines: Vec<LineRow> = f
                        .lines
                        .iter()
                        .filter(|l| q.line_matches(&l.preview, case))
                        .map(|l| {
                            let (preview, ranges) = shown::line_preview(l, |n| format!(" {}", t!("findx.multiline_more", lines = n as i64)));
                            LineRow { line: (l.line as usize).saturating_sub(1), range: l.line_ranges.first().cloned(), hl: ranges.first().cloned(), preview }
                        })
                        .collect();
                    if lines.is_empty() {
                        continue;
                    }
                    let found = self.groups.len();
                    self.groups.push(FileGroup { path: f.path, label, lines, name: None, collapsed: false, found });
                }
            }
            Event::Names(names) => {
                for n in names {
                    let label = rel_label(&n.path, roots);
                    if !q.path_matches(&label) {
                        continue;
                    }
                    let found = self.groups.len();
                    self.groups.push(FileGroup { label, path: n.path, lines: Vec::new(), name: Some(n.dir), collapsed: false, found });
                }
            }
            Event::Progress(_) | Event::Done(_) => {}
        }
    }

    /// 지금 문서 안에서 찾는다(줄 목록).
    pub(super) fn run_document(&mut self, scan: &str, q: &Query, cx: &mut Context<Self>) {
        let Some(tab) = AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()) else {
            self.state = RunState::Failed(t!("find.no_document"));
            cx.notify();
            return;
        };
        let (text, path, title) = {
            let t = tab.read(cx);
            // 편집기 글(문서 본문은 관찰로 한 박자 늦게 맞춰진다 — 하나 바꾸기 바로 뒤 다시 찾을 때 옛 글을 보지 않게)
            (t.editor().read(cx).value().to_string(), t.path().map(Path::to_path_buf), t.title())
        };
        // 원본 FindInDocFrame: 그대로·와일드카드·정규식 셋 중 하나(서로 배타). 그대로는 글자 단위 비교를 그대로 쓴다.
        let hits = match self.doc_mode() {
            SearchMode::Plain => md_studio_files::find::find_in_text(&text, scan, self.case, self.word, 5_000),
            mode => match Matcher::with_mode(scan, self.case, self.word, mode) {
                Ok(m) => md_studio_files::find::find_in_text_with(&text, 5_000, |l| m.find_in(l)),
                Err(e) => {
                    self.state = RunState::Failed(error_text(&QueryError::BadRegex(e)));
                    cx.notify();
                    return;
                }
            },
        };
        let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
        let mut lines = Vec::new();
        let mut total = 0;
        for h in hits {
            let ls = starts.get(h.line).copied().unwrap_or(0);
            let line_text = text[ls..].split('\n').next().unwrap_or("");
            if !q.line_matches(line_text, self.case) {
                continue;
            }
            total += h.count;
            let range = h.first.start - ls..h.first.end - ls;
            let lead = line_text.len() - line_text.trim_start().len();
            let hl = (range.start >= lead && range.end - lead <= h.preview.len()).then(|| range.start - lead..range.end - lead);
            lines.push(LineRow { line: h.line, range: Some(range), preview: h.preview, hl });
        }
        self.groups.push(FileGroup { path: path.unwrap_or_default(), label: title, lines, name: None, collapsed: false, found: 0 });
        self.ran = Some(q.clone());
        self.rebuild_rows();
        self.progress = Progress { files: 1, matches: total, ..Progress::default() };
        self.state = RunState::Done(Stop::Finished);
        cx.notify();
    }

    /// 이 문서 안 찾기의 읽는 법(원본 `TMdFindInDocFrame.SearchMode`).
    pub(super) fn doc_mode(&self) -> SearchMode {
        if self.regex {
            SearchMode::Regex
        } else if self.wildcard {
            SearchMode::Wildcard
        } else {
            SearchMode::Plain
        }
    }

    /// 하나 바꾸기(이 문서 안 찾기, 원본 `MdSourceReplace(AAll=False)`): 고른 글의 머리부터 첫 일치(없으면 한 바퀴 돌아),
    /// 편집 한 번(Ctrl+Z 한 번), 바꾼 글 뒤에 캐럿, 결과 목록을 다시 찾는다. 바꾼 수(0·1).
    pub(super) fn replace_one(&mut self, window: &mut Window, cx: &mut Context<Self>) -> usize {
        let raw = self.query.read(cx).value().to_string();
        if raw.trim().is_empty() {
            return 0;
        }
        let Some(editor) = crate::editor_ops::active_editor(cx) else {
            window.push_notification(gpui_kit::component::notification::Notification::info(t!("find.no_document")), cx);
            return 0;
        };
        if crate::tab_flags::refuse_read_only(window, cx) {
            return 0;
        }
        let q = query::parse(raw.trim());
        let scan = q.scan_text(raw.trim());
        let m = match Matcher::with_mode(&scan, self.case, self.word, self.doc_mode()) {
            Ok(m) => m,
            Err(e) => {
                self.state = RunState::Failed(error_text(&QueryError::BadRegex(e)));
                cx.notify();
                return 0;
            }
        };
        let with = self.replace.read(cx).value().to_string();
        let (text, from) = {
            let e = editor.read(cx);
            (e.value().to_string(), e.selected_range().start)
        };
        let case = self.case;
        let Some((range, new)) = md_studio_nav::replace::replace_next(&text, &m, &with, |l| q.line_matches(l, case), from) else {
            window.push_notification(gpui_kit::component::notification::Notification::info(crate::edit_cmds::not_found(raw.trim())), cx);
            return 0;
        };
        let at = range.start + new.len();
        editor.update(cx, |e, cx| {
            e.apply_edits(vec![(range, new)], window, cx);
            e.set_selected_range(at..at, cx);
        });
        // 원본: 바꾼 뒤 강조(일치 목록)를 되살린다
        self.run(window, cx);
        1
    }

    /// 돌던 찾기를 멈춘다(받은 결과는 그대로).
    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        if self.is_running() {
            self.gens.cancel();
            self.task = None;
            self.state = RunState::Done(Stop::Cancelled);
            cx.notify();
        }
    }

    /// 상태 줄의 '색인: …' 조각(이름 찾기가 끝났고 Everything 옵션이 켜졌을 때만).
    pub(super) fn index_text(&self) -> Option<String> {
        if self.kind != Kind::Names || !matches!(self.state, RunState::Done(_)) {
            return None;
        }
        let why = |f: Fallback| match f {
            Fallback::Unsupported => t!("findx.index.unsupported"),
            Fallback::NotRunning => t!("findx.index.not_running"),
            Fallback::Loading => t!("findx.index.loading"),
            Fallback::Query => t!("findx.index.query"),
            Fallback::NotIndexed => t!("findx.index.not_indexed"),
            Fallback::Failed => t!("findx.index.failed"),
            Fallback::Settings => t!("findx.index.settings"),
            Fallback::Excluded => t!("findx.index.excluded"),
            Fallback::Large => t!("findx.index.large"),
        };
        match self.index {
            IndexUsed::Walk => None,
            IndexUsed::Everything => Some(t!("findx.status.index_everything")),
            IndexUsed::Mixed(_) => Some(t!("findx.status.index_mixed")),
            IndexUsed::Fallback(f) => Some(t!("findx.status.index_walk", why = why(f))),
        }
    }

    /// 상태 줄 글("N개 파일 · M개 일치 · 중지됨/상한 도달 · 색인: …").
    pub(crate) fn status_text(&self) -> String {
        let (files, matches) = self.filtered.unwrap_or((self.progress.files, self.progress.matches));
        let counts = match self.kind {
            Kind::Names => t!("findx.status.items", count = files as i64),
            _ => t!("findx.status.files", files = files as i64, matches = matches as i64),
        };
        let tail = match &self.state {
            RunState::Idle => return String::new(),
            RunState::Failed(e) => return e.clone(),
            RunState::Running => Some(t!("findx.status.running", scanned = self.progress.scanned as i64)),
            RunState::Done(Stop::Cancelled) => Some(t!("findx.status.stopped")),
            RunState::Done(Stop::Limit) => Some(t!("findx.status.limit")),
            RunState::Done(_) => None,
        };
        let mut parts = vec![counts];
        if self.progress.skipped > 0 {
            parts.push(t!("findx.status.skipped", count = self.progress.skipped as i64));
        }
        parts.extend(tail);
        parts.extend(self.index_text());
        parts.join(" · ")
    }

    pub(super) fn toggle_group(&mut self, g: usize, cx: &mut Context<Self>) {
        if let Some(grp) = self.groups.get_mut(g) {
            grp.collapsed = !grp.collapsed;
            self.rebuild_rows();
            cx.notify();
        }
    }

    /// 접을 파일 묶음(내용 찾기 결과)이 있는가 — 문맥 메뉴의 「모두 접기 · 모두 펴기」를 보일지.
    pub(super) fn has_file_groups(&self) -> bool {
        self.groups.iter().any(|g| g.name.is_none() && !g.lines.is_empty())
    }

    pub(super) fn collapse_all(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        self.groups.iter_mut().for_each(|g| g.collapsed = collapsed);
        self.rebuild_rows();
        cx.notify();
    }

    pub(super) fn cycle_sort(&mut self, cx: &mut Context<Self>) {
        self.sort = match self.sort {
            SortBy::Found => SortBy::Path,
            SortBy::Path => SortBy::Count,
            SortBy::Count => SortBy::Found,
        };
        self.rebuild_rows();
        cx.notify();
    }

    /// 줄의 파일 경로(문서 안 찾기의 새 문서는 없음).
    pub(super) fn row_path(&self, ix: usize) -> Option<PathBuf> {
        let g = match self.rows.get(ix)? {
            Row::File(g) | Row::Line(g, _) => *g,
        };
        Some(self.groups.get(g)?.path.clone()).filter(|p| !p.as_os_str().is_empty())
    }

    pub(super) fn open_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(ix).copied() else { return };
        let Some(area) = AreaHandle::get(cx) else { return };
        match row {
            Row::Line(g, l) => {
                let (path, line) = (self.groups[g].path.clone(), self.groups[g].lines[l].clone());
                // 문서 안 찾기: 경로 없는 새 문서면 지금 탭에서
                if path.as_os_str().is_empty() {
                    area.update(cx, |a, cx| a.select_in_active(line.line, line.range, window, cx));
                } else {
                    area.update(cx, |a, cx| a.open_at(&path, line.line, line.range, window, cx));
                }
            }
            Row::File(g) => {
                let grp = self.groups[g].clone();
                match grp.name {
                    Some(true) => crate::explorer::add_folder(grp.path, cx),
                    Some(false) if crate::doc_kind::openable(&grp.path).is_some() => area.update(cx, |a, cx| a.open_paths(vec![grp.path], window, cx)),
                    Some(false) => cx.reveal_path(&grp.path),
                    None if !grp.path.as_os_str().is_empty() => area.update(cx, |a, cx| a.open_at(&grp.path, 0, None, window, cx)),
                    None => {}
                }
            }
        }
    }

    /// 바꾸기 미리 보기를 연다.
    pub(super) fn preview_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(q) = self.ran.clone() else {
            window.push_notification(gpui_kit::component::notification::Notification::info(t!("nav.find.replace_first")), cx);
            return;
        };
        let raw = self.query.read(cx).value().to_string();
        let spec = crate::find_replace::Spec {
            pattern: q.scan_text(raw.trim()),
            with: self.replace.read(cx).value().to_string(),
            case: self.case,
            word: self.word,
            mode: if self.kind == Kind::Document {
                self.doc_mode()
            } else if self.regex {
                SearchMode::Regex
            } else {
                SearchMode::Plain
            },
            query: q,
            files: self.groups.iter().filter(|g| g.name.is_none()).map(|g| (g.path.clone(), g.label.clone())).collect(),
        };
        crate::find_replace::open(spec, window, cx);
    }

    /// 아이콘 켜기/끄기 단추(SQLStudio 찾기와 같은 모양): 바꾸면 기억에 남긴다.
    pub(super) fn toggle(&self, id: &'static str, icon: Lucide, on: bool, tip: String, cx: &mut Context<Self>, f: fn(&mut Self)) -> Button {
        chrome::icon_button(id, icon, IconSize::Medium, cx).debug_selector(move || id.into()).selected(on).tooltip(tip).on_click(cx.listener(
            move |this, _, _, cx| {
                f(this);
                this.remember(cx);
                cx.notify();
            },
        ))
    }

    pub(super) fn scope_label(&self) -> String {
        match &self.scope {
            Scope::Explorer => t!("findx.scope.explorer"),
            Scope::DocFolder => t!("findx.scope.doc_folder"),
            Scope::Folder(p) => shown::file_name(p),
        }
    }
}
