//! 도구 표 한 곳(원본 `LumiMD.McpCatalog` 46개 + MDStudio 가 더한 것 — 기록·블레임·문서 안 찾기·링크 검사·절 끝 넣기·모두 바꾸기·연결 문서 읽기/더하기·코드 서식·범위 지우기). 이름·설명·입력 스키마·종류·구현 위치를 함께 둔다 —
//! `tools/list` 와 README 「MCP 도구 구현 상태」 표가 이 표를 본다.
//!
//! 종류:
//! - [`Kind::Read`] 읽기(늘 목록에 나온다).
//! - [`Kind::View`] 보기만 바꿈(고르기·접기·보기 방식 — 문서 글은 그대로). 묻지 않는다.
//! - [`Kind::Write`] 문서 글을 바꾼다. 설정에서 쓰기를 허락했을 때만 목록에 나오고, **호출마다 앱이 확인**한다.
//! - [`Kind::Exec`] 파일·외부·명령(저장·열기·내보내기·확장 실행·명령 실행 …). 쓰기 허락이 있어야 나오고, **호출마다 앱이 확인**한다.
//! - [`Kind::Mixed`] 인자에 따라 읽기만(`table action=tsv`·`csv_to_table` insert 없음) 또는 고침. 늘 목록에 나오고, 고치는 갈래만
//!   쓰기 허락과 확인을 거친다(MCP 검토 2026-11-08).
//!
//! 구현: [`Where::Module`] = 이 크레이트가 문서 사본으로 직접(앱은 확인·적용만), [`Where::App`] = 앱이 `DocHost::app_call` 로
//! 처리(앱이 [`DocHost::app_tools`]에 이름을 낼 때만 목록에 나온다).

use serde_json::{Value as J, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Read,
    View,
    Write,
    Exec,
    Mixed,
}

/// 도구 주석의 힌트(`destructiveHint`·`openWorldHint`): 문서를 통째로 바꾸거나 여러 곳을 한 번에 바꾸는 쓰기, 글을 지우기만 하는
/// 쓰기(`delete_range` — 범위가 문서 전체일 수 있고 넣는 글이 없다, 2026-11-20), 바깥(파일 시스템·웹)을 보는 도구.
pub fn destructive(name: &str) -> bool {
    matches!(name, "write_document" | "edit_document" | "replace_all" | "delete_range")
}

pub fn open_world(name: &str) -> bool {
    matches!(name, "open_url" | "search_files" | "find_files")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Module,
    App,
}

pub struct Def {
    pub name: &'static str,
    pub kind: Kind,
    pub at: Where,
    /// 원본 46개에 있는 이름인가(아니면 MDStudio 가 더한 것).
    pub original: bool,
    pub description: &'static str,
    pub schema: fn() -> J,
}

fn doc() -> J {
    json!({ "type": "integer", "description": "Document id from list_documents. Omit for the active document." })
}

fn obj(props: J, required: &[&str]) -> J {
    let mut p = props;
    if let Some(m) = p.as_object_mut() {
        m.insert("doc".into(), doc());
    }
    json!({ "type": "object", "properties": p, "required": required })
}

fn plain(props: J, required: &[&str]) -> J {
    json!({ "type": "object", "properties": props, "required": required })
}

/// `new_from_template`·`insert_snippet` 의 `values`: 사용자 정의 토큰 이름 → 글, 또는 반복 블록(`{{#each}}`)이 도는 글 목록·
/// 글 잎 객체 목록(docs/101). 기본 토큰 이름은 열쇠·항목 필드 모두 받지 않는다(docs/93). 검사는 `tokens::parse_values`.
fn values_schema() -> J {
    let text = json!({ "type": ["string", "number", "boolean"] });
    json!({
        "type": "object",
        "additionalProperties": {
            "oneOf": [
                text,
                { "type": "array", "maxItems": 500, "items": { "oneOf": [text, { "type": "object", "additionalProperties": text }] } }
            ]
        },
        "description": "Custom token name → text, e.g. {\"Client\": \"ACME\"}. For a {{#each Items}} block (see `blocks` in list_library) give a list: texts for {{this}}, or objects of field → text, e.g. {\"Items\": [{\"Name\": \"Keyboard\", \"Qty\": \"2\"}]} (at most 500 items, no nested lists). A {{#if Name}} block is true when its value is non-empty text or a non-empty list. Numbers and booleans become text. Values are inserted as plain text (tokens inside them are not expanded). Built-in token names (date, time, weekday, year, author, org, email, cursor and their Korean names) are refused, also as item fields: the author, org and email come only from the user's settings."
    })
}

const NUMBER_STYLES:[&str; 8] = ["none", "decimal", "decimal_bare", "official", "chapter", "outline", "report", "word_list"];

macro_rules! def {
    ($name:literal, $kind:ident, $at:ident, $orig:literal, $desc:literal, $schema:expr) => {
        Def { name: $name, kind: Kind::$kind, at: Where::$at, original: $orig, description: $desc, schema: || $schema }
    };
}

/// 표 전체(차례 = 원본 카탈로그 차례, MDStudio 추가는 끝).
pub fn all() -> Vec<Def> {
    vec![
        def!("get_context", Read, Module, true,
            "What the user is working on: the active document (id, title, path, unsaved edits, disk state, view), the selected text (cut at 4000 characters, see truncated) and its range, the caret and the headings of its section, the number of open documents and the workspace folder. Call this first when the user says \"this document\", \"this section\" or \"the selection\".",
            plain(json!({}), &[])),
        def!("list_documents", Read, Module, true,
            "List the documents open in MDStudio. Each has an id to pass as `doc`; `active` marks the one the user is looking at. Text includes unsaved edits. `disk` compares the file on disk: ok, changed (edited outside MDStudio since it was read or saved), missing (deleted or moved; saving recreates it) or none (not a file yet) — ask the user before saving a changed or missing document. `view` is source (editor only), split (editor and preview) or preview (preview only); `live_preview` is true when the editor hides Markdown marks (live preview).",
            plain(json!({}), &[])),
        def!("read_document", Read, Module, true,
            "Read a document's Markdown source (LF line breaks). Optionally only lines start_line..start_line+line_count-1 (1-based).",
            obj(json!({ "start_line": { "type": "integer", "minimum": 1 }, "line_count": { "type": "integer", "minimum": 1 } }), &[])),
        def!("get_outline", Read, Module, true,
            "List the headings of a document with their level (1-6) and 1-based line number.",
            obj(json!({}), &[])),
        def!("get_selection", Read, Module, true,
            "The selected text, its range and the caret. Lines and columns are 1-based (columns = Unicode code points), end is exclusive. Empty text = nothing selected.",
            obj(json!({}), &[])),
        def!("edit_document", Write, Module, true,
            "Replace old_text with new_text. old_text must match the current source exactly (case-sensitive, LF) and occur once unless replace_all is true. If it does not match, read the document again. The user confirms; one Undo reverts it.",
            obj(json!({ "old_text": { "type": "string" }, "new_text": { "type": "string" }, "replace_all": { "type": "boolean" } }), &["old_text", "new_text"])),
        def!("insert_text", Write, Module, true,
            "Insert text at the caret (replacing the selection), or at line/column (1-based) when given. The user confirms; one Undo reverts it.",
            obj(json!({ "text": { "type": "string" }, "line": { "type": "integer", "minimum": 1 }, "column": { "type": "integer", "minimum": 1 } }), &["text"])),
        def!("write_document", Write, Module, true,
            "Replace the whole document with new Markdown. Prefer edit_document for local changes. The user confirms; one Undo reverts it.",
            obj(json!({ "text": { "type": "string" } }), &["text"])),
        def!("new_document", Exec, App, true,
            "Create a new untitled document and make it active. Returns its id. The user decides where to save it.",
            plain(json!({ "text": { "type": "string", "description": "Initial Markdown." } }), &[])),
        def!("open_document", Exec, App, true,
            "Open a file from disk (absolute path) and make it the active document; switch to it if it is already open. Returns its id. Markdown, text, .textbundle and .textpack open as they are. Hangul (hwp, hwpx, HWP 3), Word (docx), PDF and spreadsheets (xlsx, xls, ods) — and other Pandoc formats when Pandoc is installed — are converted to Markdown on the way in: the .md is written to markdown_path, or next to the file with the same name, and an existing file there is only replaced when overwrite is true. Password-protected files are refused. The user confirms.",
            plain(json!({
                "path": { "type": "string", "description": "Absolute path of the file to open." },
                "markdown_path": { "type": "string", "description": "Absolute path for the converted Markdown. Default: next to the file." },
                "overwrite": { "type": "boolean", "description": "Replace an existing file at markdown_path. Default false." }
            }), &["path"])),
        def!("get_problems", Read, Module, true,
            "Check a document with MDStudio's Markdown rules and list the problems: 1-based line and column, severity, rule code (markdownlint numbers), message, and whether auto_fix can repair it.",
            obj(json!({}), &[])),
        def!("auto_fix", Write, Module, true,
            "Repair the problems that have an unambiguous fix. Give rule and line to repair only that one. Returns how many were fixed. The user confirms; one Undo reverts it.",
            obj(json!({ "rule": { "type": "string" }, "line": { "type": "integer", "minimum": 1 } }), &[])),
        def!("number_headings", Write, Module, true,
            "Number or renumber every heading and update the anchor links pointing to them. Styles: none (remove numbers), decimal, decimal_bare, official, chapter, outline, report, word_list. The user confirms.",
            obj(json!({ "style": { "type": "string", "enum": NUMBER_STYLES } }), &["style"])),
        def!("table", Mixed, Module, true,
            "Work on the pipe table at a line: tsv returns tab-separated text without changing the document (always available, no confirmation); format pads cells so pipes line up and compact removes padding (these change the document: writing must be allowed and the user confirms).",
            obj(json!({ "line": { "type": "integer", "minimum": 1 }, "action": { "type": "string", "enum": ["format", "compact", "tsv"] } }), &["line", "action"])),
        def!("insert_table", Write, Module, true,
            "Insert an empty pipe table at the caret: a header row and `rows` body rows. The user confirms.",
            obj(json!({ "rows": { "type": "integer", "minimum": 1, "maximum": 200 }, "cols": { "type": "integer", "minimum": 1, "maximum": 50 } }), &["rows", "cols"])),
        def!("csv_to_table", Mixed, Module, true,
            "Convert CSV, TSV or semicolon-separated text to a pipe table (delimiter detected, first row = header). Returns the table without changing the document; with insert=true it is also inserted at the caret (writing must be allowed and the user confirms).",
            obj(json!({ "text": { "type": "string" }, "insert": { "type": "boolean" } }), &["text"])),
        def!("box_draw", Write, Module, true,
            "Fix text drawings in the fenced code block at a line: align_table lines up the right borders of a box-drawing table (Korean is two columns wide); tree draws connectors for an indented list in a ```boxtree block. The user confirms.",
            obj(json!({ "line": { "type": "integer", "minimum": 1 }, "action": { "type": "string", "enum": ["align_table", "tree"] }, "style": { "type": "string", "enum": ["line", "ascii"] } }), &["line", "action"])),
        def!("get_stats", Read, Module, true,
            "Count lines, characters, words, paragraphs, headings, code blocks, tables, images, links and list items, and estimate reading time.",
            obj(json!({}), &[])),
        def!("get_ast", Read, Module, true,
            "Parse a document into mdast nodes (GFM, front matter, math). Pass types (e.g. [\"link\",\"image\"]) to get only those, as a flat list in document order. position.start/end: line (1-based), column (code points, 1-based), offset (UTF-16, 0-based, end exclusive). Without types every node is listed flat (not a nested tree). Read-only.",
            obj(json!({ "types": { "type": "array", "items": { "type": "string" } } }), &[])),
        def!("insert_snippet", Write, App, true,
            "Insert a snippet at the caret. Get names from list_library with kind=snippet. Built-in tokens (date, time, author …) are filled by MDStudio; `values` fills the snippet's custom tokens (the `tokens` list in list_library) and its repeat/condition blocks (`blocks`); custom tokens without a value stay as {{name}}, blocks without a value repeat 0 times or are false. The result's `tokens.repeats` gives each block's repeat count. Unbalanced block tags are refused with line numbers. The user confirms.",
            obj(json!({ "name": { "type": "string" }, "values": values_schema() }), &["name"])),
        def!("insert_image", Exec, App, true,
            "Copy an image file next to the document (the .assets folder) and insert a link at the caret. The document must be saved. The user confirms.",
            obj(json!({ "path": { "type": "string" }, "alt": { "type": "string" } }), &["path"])),
        def!("select", View, App, true,
            "Select a range in the source or move the caret: give text (and occurrence), or 1-based line/column (end column exclusive; omit end_line to move the caret). With block=true it selects a column block (rectangle) like Alt+Shift+drag in the editor, one selection per row, so typing or deleting then works on every row: line/column and end_line/end_column are the two corners (columns are Unicode code points on that corner's line and may go past its end to reach further right). The rectangle between the corners is measured in display cells as the editor draws it: Hangul, CJK and other wide characters take two cells and a tab runs to the next tab stop, so on other rows the same cells can cover a different number of characters; a wide character cut by the left edge is left out and one cut by the right edge is included, and rows shorter than the block are selected only up to their end. Rows are the rows on screen (folded lines are skipped; with word wrap a long line counts as several rows). The result lists each row's range.",
            obj(json!({ "text": { "type": "string" }, "occurrence": { "type": "integer", "minimum": 1 }, "line": { "type": "integer", "minimum": 1 }, "column": { "type": "integer", "minimum": 1 }, "end_line": { "type": "integer", "minimum": 1 }, "end_column": { "type": "integer", "minimum": 1 }, "block": { "type": "boolean", "description": "Select a column block between line/column and end_line/end_column (all four required). Default false." } }), &[])),
        def!("set_view", View, App, true,
            "Change how a document is shown: source (editor only), split (editor and preview side by side) or preview (preview only).",
            obj(json!({ "mode": { "type": "string", "enum": ["source", "preview", "split"] } }), &["mode"])),
        def!("fold", View, App, true,
            "Fold or unfold sections in the source view.",
            obj(json!({ "action": { "type": "string", "enum": ["collapse", "expand", "collapse_all", "expand_all", "to_level"] }, "line": { "type": "integer" }, "level": { "type": "integer" } }), &["action"])),
        def!("bookmark", View, App, true,
            "Toggle a bookmark on a line, jump to the next/previous one, or clear them.",
            obj(json!({ "action": { "type": "string", "enum": ["toggle", "next", "previous", "clear"] }, "line": { "type": "integer" } }), &["action"])),
        def!("undo", Write, App, true,
            "Undo (or redo) the last edit in a document. Each AI edit is one step. The user confirms.",
            obj(json!({ "redo": { "type": "boolean" } }), &[])),
        def!("list_commands", Read, App, true,
            "List the editor commands you can run with run_command: everything behind the menus and also the commands that have no menu (caret and line operations, bookmarks, multi-caret, macros, table steps, ...). Only commands that stay inside the editor are offered (editing, formatting, view, navigation); file (open, save, export, import), clipboard, settings, system, network, terminal and script commands are not — use the dedicated tools (save_document, export, open_document, ...) for files. Each entry has: name (pass it to run_command), caption (what the user sees), menu (where it is, e.g. \"View > Editor > Minimap\"; null = no menu entry), shortcut (when it has one), enabled (false = locked right now, e.g. no document or read-only), and runs: \"now\" (finishes inside the run_command call) or \"later\" (opens a dialog or window that the user completes after the call returns — check with get_context afterwards). filter narrows by a word in the name, caption or menu path; enabled_only hides locked ones. ",
            plain(json!({ "filter": { "type": "string", "description": "Case-insensitive text to find in the name, caption or menu path." }, "enabled_only": { "type": "boolean", "description": "Only commands that can run now. Default false." } }), &[])),
        def!("run_command", Exec, App, true,
            "Run an editor command by name (from list_commands), as if the user chose it. Commands take no arguments: one that opens a dialog (runs \"later\") waits for the user. Prefer the dedicated tools (edit_document, table, export, ...) when they do the job. The user confirms. The result has done=true when the command finished inside the call (runs \"now\"), or queued=true when it opened a dialog or window that the user completes (runs \"later\").",
            obj(json!({ "command": { "type": "string" } }), &["command"])),
        def!("save_document", Exec, App, true,
            "Save a document to its file, or to path (Save As: .md, .markdown, .txt …, or .textbundle / .textpack to save as a bundle with its local images; an existing file is only replaced with overwrite=true). If the document's own file was changed outside MDStudio (disk = changed in list_documents), the save is refused: ask the user first, and pass force=true only when the user agreed to replace the outside change. The user confirms.",
            obj(json!({ "path": { "type": "string" }, "overwrite": { "type": "boolean" }, "force": { "type": "boolean", "description": "Save even though the file changed on disk, discarding the outside change. Only after the user agreed. Default false." } }), &[])),
        def!("close_document", Exec, App, true,
            "Close a document. A document with unsaved edits is not closed; save it first. The user confirms.",
            obj(json!({}), &[])),
        def!("list_recent_files", Read, App, true, "List the files opened recently, most recent first.", plain(json!({}), &[])),
        def!("get_workspace", Read, App, true,
            "Get the folder shown in the file explorer (the default for search_files). open is false when none.",
            plain(json!({}), &[])),
        def!("list_library", Read, App, true,
            "List libraries: document templates (new_from_template), snippets (insert_snippet). query filters by name. Each item has `tokens`: the custom tokens ({{name}} placeholders other than the built-in date, time, weekday, year, author, org, email and cursor) that `values` can fill, and `blocks`: its repeat blocks {name, kind:\"each\", fields} ({{#each name}}…{{/each}} — give a list of objects with these fields, or of texts when fields is empty) and condition blocks {name, kind:\"if\"} ({{#if name}}…{{else}}…{{/if}} — true when the value is non-empty).",
            plain(json!({ "kind": { "type": "string", "enum": ["template", "snippet"] }, "query": { "type": "string" } }), &["kind"])),
        def!("new_from_template", Exec, App, true,
            "Create a new document from a template (list_library kind=template) with placeholders filled in, and make it active. `values` fills the template's custom tokens (the `tokens` list in list_library) and its repeat/condition blocks (`blocks`); custom tokens without a value stay as {{name}}, blocks without a value repeat 0 times or are false. The result's `tokens.repeats` gives each block's repeat count. Unbalanced block tags are refused with line numbers. The user confirms.",
            plain(json!({ "name": { "type": "string" }, "title": { "type": "string" }, "values": values_schema() }), &["name"])),
        def!("find_symbols", Read, Module, true,
            "Search MDStudio's symbol table (arrows, box drawing, math, emoji…). Korean and English keywords work.",
            plain(json!({ "query": { "type": "string" }, "limit": { "type": "integer", "minimum": 1, "maximum": 200 } }), &["query"])),
        def!("get_user_info", Read, App, true, "Get the name, organization, e-mail and signature the user entered in settings. Works only when the user turned on sharing user info with AI apps in Settings > MCP; otherwise it returns an error saying so.", plain(json!({}), &[])),
        def!("search_files", Read, App, true,
            "Search file contents under a folder (default: the workspace) and return path, line and text for each match. .gitignore is respected. System folders and credential folders (.ssh, .aws, browser profiles, the OS credential store …) are never searched.",
            plain(json!({ "query": { "type": "string" }, "folder": { "type": "string" }, "regex": { "type": "boolean" }, "case_sensitive": { "type": "boolean" }, "whole_word": { "type": "boolean" }, "glob": { "type": "string" }, "max_results": { "type": "integer", "minimum": 1, "maximum": 1000 } }), &["query"])),
        def!("find_files", Read, App, true,
            "Find files by name with the Everything index (Windows, must be running). Only files inside the folders MDStudio lets AI tools use are returned (the explorer folder, folders of open documents, Settings > MCP > Allowed folders); matches elsewhere are only counted. Files in system and credential folders are left out.",
            plain(json!({ "query": { "type": "string" }, "max_results": { "type": "integer", "minimum": 1, "maximum": 1000 } }), &["query"])),
        // 아래한글(hwp·hwpx) 내보내기는 숨겼다(앱 `export::HANCOM_EXPORT`, docs/94 4.1절) — 되살리면 설명·enum 에 다시 넣는다
        def!("export", Exec, App, true,
            "Export a document to a file: html, pdf, docx (built in) or a Pandoc format (odt, epub, rtf, latex, rst, asciidoc, org, ipynb — only when Pandoc is installed). An existing file is only replaced with overwrite=true. The user confirms.",
            obj(json!({ "format": { "type": "string", "enum": ["pdf", "html", "docx", "odt", "epub", "rtf", "latex", "rst", "asciidoc", "org", "ipynb"] }, "path": { "type": "string" }, "overwrite": { "type": "boolean" } }), &["format", "path"])),
        def!("get_preview_html", Read, Module, true,
            "Get the HTML that MDStudio's HTML export produces for a document (GFM: tables, task lists, code blocks; unsafe raw HTML is filtered; headings have no id attributes). body_only (default true) returns only the body fragment, with math left as TeX in <code class=\"language-math\">; body_only=false returns the whole HTML file with its style sheet and math typeset as inline SVG. Mermaid blocks stay as code blocks.",
            obj(json!({ "body_only": { "type": "boolean" } }), &[])),
        def!("open_url", Exec, App, true,
            "Open an http(s) address: a Markdown file opens as is; a web page has its main article converted to Markdown and opened as a new unsaved document. The user confirms.",
            plain(json!({ "url": { "type": "string" } }), &["url"])),
        def!("list_extensions", Read, App, true,
            "List the operations of MDStudio scripts (Tools > Scripts) that allow AI agents (mcp: true), with their input schema, and user_folder where new scripts go.",
            plain(json!({}), &[])),
        def!("invoke_extension", Exec, App, true,
            "Run a script operation by its full name (<id>.<operation> from list_extensions) with arguments. Scripts may call the web services in their manifest. The user confirms.",
            plain(json!({ "name": { "type": "string" }, "args": { "type": "object" } }), &["name"])),
        // ── MDStudio 가 더한 것 ──
        def!("render_picture", Read, App, false,
            "Render a diagram or a formula to a PNG without touching any document: kind = mermaid, dot (Graphviz) or math (LaTeX), `source` = the code. Returns width, height (CSS pixels) and the PNG as base64 (png_base64). dark=true uses the dark theme colors; display=false renders inline-style math. Fails with the reason when the code cannot be rendered.",
            obj(json!({ "kind": { "type": "string", "enum": ["mermaid", "dot", "math"] }, "source": { "type": "string" }, "dark": { "type": "boolean" }, "display": { "type": "boolean" } }), &["kind", "source"])),
        def!("search_document", Read, Module, false,
            "Find literal text in a document. Returns line, column and the line text for each match (at most `limit`, default 50).",
            obj(json!({ "query": { "type": "string" }, "case_sensitive": { "type": "boolean" }, "limit": { "type": "integer" } }), &["query"])),
        def!("check_links", Read, Module, false,
            "Check links and images without network access: #anchors must match a heading, relative paths must exist next to the document. External URLs are only counted.",
            obj(json!({}), &[])),
        def!("insert_section", Write, Module, false,
            "Insert Markdown at the end of the section under `heading` (before the next heading of the same or higher level). The user confirms.",
            obj(json!({ "heading": { "type": "string" }, "text": { "type": "string" } }), &["heading", "text"])),
        def!("get_links", Read, Module, false,
            "List the documents this document links to: the `links:` entry of its front matter (or `-- links:` header lines), as written (relative to the document), with the 1-based line. This is the 'Linked documents' group of the outline.",
            obj(json!({}), &[])),
        def!("add_link", Write, Module, false,
            "Add a linked document to the `links:` front matter (created when missing). `target` is a path relative to this document, e.g. \"notes/a.md\" or \"../b.md#Heading\". The list is rewritten one entry per line; existing entries keep their order and the new one is added at the end. Already linked = no change. The user confirms; one Undo step.",
            obj(json!({ "target": { "type": "string" } }), &["target"])),
        def!("get_front_matter", Read, Module, false,
            "Read the YAML front matter as a list of properties: key, kind (text, number, date, datetime, check, list, complex), value (a list for list properties) and 1-based line. `present` is false when the document has none; `error` is set when it is broken.",
            obj(json!({}), &[])),
        def!("set_front_matter", Write, Module, false,
            "Set one front matter property (created when missing; the front matter itself is created when the document has none), or remove it with remove=true. `value` is a string, number, boolean or a list of them (a list is written one item per line). Other properties and comments are left alone. The user confirms; one Undo step.",
            obj(json!({ "key": { "type": "string" }, "value": {}, "remove": { "type": "boolean" } }), &["key"])),
        def!("section", Write, Module, false,
            "Work on a whole section (a heading and everything up to the next heading of the same or higher level): promote or demote it (its sub-headings move with it), move_up / move_down past the neighbouring section of the same level, or delete it. Point at the section with `heading` (its title) or `line` (any 1-based line inside it); the default is the section at the caret. The user confirms; one Undo step.",
            obj(json!({ "action": { "type": "string", "enum": ["promote", "demote", "move_up", "move_down", "delete"] }, "heading": { "type": "string" }, "line": { "type": "integer", "minimum": 1 } }), &["action"])),
        def!("insert_footnote", Write, Module, false,
            "Insert a footnote: the reference `[^n]` goes at `line`/`column` (default: the caret) and the definition `[^n]: text` is added at the end of the document. `n` is the next free number. Returns the label. The user confirms; one Undo step.",
            obj(json!({ "text": { "type": "string" }, "line": { "type": "integer", "minimum": 1 }, "column": { "type": "integer", "minimum": 1 } }), &["text"])),
        def!("insert_math", Write, Module, false,
            "Insert LaTeX math at `line`/`column` (default: the caret): inline `$tex$`, or with block=true a display block `$$ … $$` on its own lines (multi-line tex is a block by default). The user confirms; one Undo step.",
            obj(json!({ "tex": { "type": "string" }, "block": { "type": "boolean" }, "line": { "type": "integer", "minimum": 1 }, "column": { "type": "integer", "minimum": 1 } }), &["tex"])),
        def!("format_code", Write, Module, false,
            "Format (or with minify=true, shrink to one line) the JSON or XML code inside the fenced code block that contains `line` (default: the caret line). Only ```json and ```xml blocks; invalid code is reported with its line and column and nothing changes. The user confirms; one Undo step.",
            obj(json!({ "line": { "type": "integer", "minimum": 1 }, "minify": { "type": "boolean" }, "indent": { "type": "integer", "minimum": 1, "maximum": 8 } }), &[])),
        def!("replace_all", Write, Module, false,
            "Replace literal text `old` with `new`. Without all=true, `old` must occur exactly once. The user confirms; one Undo step.",
            obj(json!({ "old": { "type": "string" }, "new": { "type": "string" }, "all": { "type": "boolean" } }), &["old", "new"])),
        def!("delete_range", Write, Module, false,
            "Delete the text from line/column to end_line/end_column (1-based; columns are Unicode code points; the end is exclusive — end_line = line + 1 with end_column = 1 also deletes the line break). A range outside the document or with the end before the start is an error; an empty range changes nothing. The user confirms and sees the text to be deleted; one Undo step.",
            obj(json!({ "line": { "type": "integer", "minimum": 1 }, "column": { "type": "integer", "minimum": 1 }, "end_line": { "type": "integer", "minimum": 1 }, "end_column": { "type": "integer", "minimum": 1 } }), &["line", "column", "end_line", "end_column"])),
    ]
}

pub fn find(name: &str) -> Option<Def> {
    all().into_iter().find(|d| d.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forty_three_original_tools_and_unique_names() {
        let a = all();
        // 원본 46개 가운데 `insert_phrase` 는 상용구 기능과 함께(2026-11-06), `insert_clipart` 는 클립아트 기능과 함께, `insert_toc` 는 목차 삽입과 함께(2026-11-12) 뺐다(사용자 결정)
        assert_eq!(a.iter().filter(|d| d.original).count(), 43);
        let mut names: Vec<&str> = a.iter().map(|d| d.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), a.len());
        for d in &a {
            let s = (d.schema)();
            assert_eq!(s["type"], "object", "{}", d.name);
        }
    }
}
