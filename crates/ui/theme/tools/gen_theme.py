#!/usr/bin/env python3
"""IntelliJ Islands 테마 소스에서 lumi-theme 토큰 파일(themes/islands-{dark,light}.json)을 만든다.

입력은 JetBrains/intellij-community 공개 소스(Apache-2.0)다. 기준 커밋과 라이선스 고지는
NOTICE 를 본다. 이 스크립트는 Python 3 표준 라이브러리만 쓴다.

    python -I crates/ui/theme/tools/gen_theme.py [--src <intellij-community 폴더>]

변환 방식
- UI 테마(.theme.json): `colors`(이름 있는 색)와 `ui`(컴포넌트 키)를 부모 테마 순서대로 병합하고,
  이름 참조("text-default" 등)를 모두 #RRGGBB[AA] 로 풀어 쓴다.
- 에디터 색 구성표(.xml): `parent_scheme` 체인(Islands Dark -> Darcula -> Default)을 따라
  "가장 가까운 구성표에서 정의한 옵션이 이긴다"(IntelliJ 규칙, 속성 단위 병합 아님)로 푼다.
- 소스에 없는 값은 "ours" 표시와 함께 이 파일에서 정한다. 출력의 `sources` 표가 모든 토큰의
  출처(colors: / ui: / scheme: / ours)를 기록한다.

토큰 출처 표현 (아래 표의 값)
    c:<이름>             테마 `colors` 의 이름 있는 색
    u:<키>               테마 `ui` 의 평탄화된 키(예: Table.gridColor). 이름 참조를 풀어 쓴다
    sa:<ATTR>[.<PROP>]   에디터 구성표 속성(기본 FOREGROUND). 비어 있으면 `|` 뒤 대안으로 넘어간다
    sc:<COLOR>           에디터 구성표 `colors` 옵션(예: CARET_COLOR)
    n:<키>[@i]           ui 숫자(또는 "w,h" 문자열의 i 번째)
    lit:#hex             소스에 없어 우리가 정한 색(대안 끝에 둔다)
    alias:<토큰 경로>     이미 정의한 우리 토큰을 가리킨다(소스에 없는 용도의 파생)
    {dark:.., light:..}  모드별로 다른 표현
    숫자/목록 리터럴      소스에 없어 우리가 정한 값
"""
import argparse
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

COMMIT = "facf403338f27999a983900b052ff328c3bb1796"
DEFAULT_SRC = Path("E:/works/projects/_external/intellij-community@facf403")
HERE = Path(__file__).resolve().parent
OUT_DIR = HERE.parent / "themes"

# 모드별 입력. ui 는 자식 -> 부모 순서(앞이 우선), scheme 은 시작 구성표 파일.
MODES = {
    "dark": {
        "name": "Islands Dark",
        "ui": ["islands/ManyIslandsDark.theme.json", "expUI/expUI_dark.theme.json"],
        "scheme": "islands/IslandSchemeDark.xml",
    },
    "light": {
        "name": "Islands Light",
        "ui": [
            "islands/ManyIslandsLight.theme.json",
            "expUI/expUI_light_with_light_header.theme.json",
            "expUI/expUI_light.theme.json",
        ],
        # ManyIslandsLight 의 editorScheme "Light" = expUI_lightScheme.xml (부모: Default)
        "scheme": "expUI/expUI_lightScheme.xml",
    },
}

THEMES = "platform/platform-resources/src/themes/"
SCHEME_MANAGER = "platform/platform-resources/src/DefaultColorSchemesManager.xml"

HEX_RE = re.compile(r"^#([0-9A-Fa-f]{6}|[0-9A-Fa-f]{8})$")
PALETTE_RE = re.compile(r"^(gray|blue|green|red|yellow|orange|purple)-\d+$")


def norm_hex(v):
    """#RRGGBB[AA] 대문자로. 구성표의 앞자리 0 생략("33b3" = 0033b3)도 처리한다."""
    v = v.strip().lstrip("#")
    if len(v) in (6, 8):
        return "#" + v.upper()
    if len(v) < 6:
        return "#" + v.zfill(6).upper()
    raise ValueError("색 형식을 알 수 없다: %r" % v)


class Unresolved(Exception):
    pass


# ── 소스 읽기 ───────────────────────────────────────────────────────────────

def flatten(obj, prefix=""):
    for k, v in obj.items():
        if isinstance(v, dict):
            yield from flatten(v, prefix + k + ".")
        else:
            yield prefix + k, v


def load_ui(src, files):
    """부모 -> 자식 순으로 덮어써 병합한 (colors, ui_flat)."""
    colors, ui = {}, {}
    for f in reversed(files):
        p = src / THEMES / f
        if not p.exists():
            raise SystemExit("소스 파일이 없다: %s" % p)
        d = json.loads(p.read_text(encoding="utf-8"))
        colors.update(d.get("colors", {}))
        ui.update(dict(flatten(d.get("ui", {}))))
    return colors, ui


def parse_scheme(s):
    cs = s.find("colors")
    colors = {o.get("name"): o.get("value") for o in cs if o.get("value")} if cs is not None else {}
    attrs = {}
    a = s.find("attributes")
    if a is not None:
        for o in a:
            v = o.find("value")
            props = {}
            if v is not None:
                for p in v:
                    if p.get("value"):
                        props[p.get("name")] = p.get("value")
            attrs[o.get("name")] = {"base": o.get("baseAttributes"), "props": props}
    return colors, attrs


def load_scheme_chain(src, start):
    """시작 구성표 -> parent_scheme 체인(관리자 파일의 Darcula/Default 포함)."""
    mgr = {s.get("name"): s for s in ET.parse(src / SCHEME_MANAGER).getroot().iter("scheme")}
    cur = ET.parse(src / THEMES / start).getroot()
    if cur.tag != "scheme":
        cur = next(cur.iter("scheme"))
    chain = [parse_scheme(cur)]
    while cur.get("parent_scheme"):
        cur = mgr[cur.get("parent_scheme")]
        chain.append(parse_scheme(cur))
    return chain


def scheme_attr(chain, name):
    """가장 가까운 구성표의 정의가 이긴다. baseAttributes 는 그 위에 겹쳐 쓴다."""
    for _colors, attrs in chain:
        o = attrs.get(name)
        if o is None:
            continue
        props = {}
        if o["base"]:
            props.update(scheme_attr(chain, o["base"]))
        props.update(o["props"])
        return props
    return {}


def scheme_color(chain, name):
    for colors, _attrs in chain:
        if colors.get(name):
            return colors[name]
    return None


# ── 해석기 ──────────────────────────────────────────────────────────────────

class Resolver:
    def __init__(self, mode, src):
        cfg = MODES[mode]
        self.mode = mode
        self.colors, self.ui = load_ui(src, cfg["ui"])
        self.chain = load_scheme_chain(src, cfg["scheme"])
        self.tokens = {}   # "a.b.c" -> 값
        self.sources = {}

    def color_name(self, name, seen=()):
        if name in seen:
            raise Unresolved("순환 참조: %s" % name)
        if HEX_RE.match(name):
            return norm_hex(name)
        if name not in self.colors:
            raise Unresolved("colors 에 없음: %s" % name)
        return self.color_name(self.colors[name], seen + (name,))

    def ui_color(self, key):
        if key not in self.ui:
            raise Unresolved("ui 에 없음: %s" % key)
        v = self.ui[key]
        if not isinstance(v, str):
            raise Unresolved("ui 값이 문자열이 아님: %s" % key)
        return self.color_name(v)

    def ui_num(self, key):
        idx = None
        if "@" in key:
            key, idx = key.split("@")
        if key not in self.ui:
            raise Unresolved("ui 에 없음: %s" % key)
        v = self.ui[key]
        if idx is not None:
            return float(str(v).split(",")[int(idx)])
        return float(v)

    def one(self, expr):
        """표현식 하나(대안 `|` 없는)를 (값, 출처)로."""
        kind, _, rest = expr.partition(":")
        if kind == "c":
            return self.color_name(rest), "colors:" + rest
        if kind == "u":
            return self.ui_color(rest), "ui:" + rest
        if kind == "n":
            return self.ui_num(rest), "ui:" + rest.split("@")[0]
        if kind == "sa":
            attr, _, prop = rest.partition(".")
            props = scheme_attr(self.chain, attr)
            prop = prop or "FOREGROUND"
            if prop not in props:
                raise Unresolved("구성표 속성 없음: %s.%s" % (attr, prop))
            return norm_hex(props[prop]), "scheme:%s.%s" % (attr, prop)
        if kind == "sc":
            v = scheme_color(self.chain, rest)
            if not v:
                raise Unresolved("구성표 색 없음: " + rest)
            return norm_hex(v), "scheme:" + rest
        if kind == "lit":
            return norm_hex(rest), "ours"
        if kind == "alias":
            if rest not in self.tokens:
                raise Unresolved("alias 대상이 아직 없음: " + rest)
            return self.tokens[rest], "ours:alias " + rest
        raise Unresolved("알 수 없는 표현: " + expr)

    def get(self, spec):
        if isinstance(spec, dict):
            spec = spec[self.mode]
        if isinstance(spec, (int, float)) and not isinstance(spec, bool):
            return float(spec), "ours"
        if isinstance(spec, list):
            return spec, "ours"
        last = None
        for alt in spec.split("|"):
            try:
                return self.one(alt)
            except Unresolved as e:
                last = e
        raise last

    def put(self, path, spec, note=""):
        v, src = self.get(spec)
        self.tokens[path] = v
        self.sources[path] = src + (" (%s)" % note if note else "")


# ── 토큰 정의 ───────────────────────────────────────────────────────────────
# (경로, 표현식[, 메모]). 순서가 곧 출력 순서다. alias 는 앞에서 정의한 토큰만 가리킬 수 있다.

SEMANTIC = [
    # 면(Islands 의 깊이 층)
    ("semantic.surface.window", "c:main-window-bg"),
    ("semantic.surface.window_alt", "c:main-window-bg-alt"),
    ("semantic.surface.panel", "c:tool-window-bg"),
    ("semantic.surface.panel_alt", "c:tool-window-bg-alt"),
    ("semantic.surface.panel_inline", "c:tool-window-bg-inline"),
    ("semantic.surface.editor", "c:editor-bg"),
    ("semantic.surface.popup", "c:popup-bg"),
    ("semantic.surface.raised", "c:control-bg-raised"),
    ("semantic.surface.input", "c:control-bg"),
    ("semantic.surface.feedback", "c:feedback-bg"),
    # 테두리
    ("semantic.border.window", "c:main-window-border"),
    ("semantic.border.panel", "c:tool-window-border"),
    ("semantic.border.panel_inline", "c:tool-window-border-inline"),
    ("semantic.border.editor", "c:editor-border"),
    ("semantic.border.popup", "c:popup-border"),
    ("semantic.border.control", "c:control-border"),
    ("semantic.border.control_disabled", "c:control-border-disabled"),
    ("semantic.border.control_raised", "c:control-border-raised"),
    ("semantic.border.divider", "c:toolbar-border"),
    # 글자
    ("semantic.text.primary", "c:text-default"),
    ("semantic.text.muted", "c:text-muted"),
    ("semantic.text.secondary", "c:text-secondary"),
    ("semantic.text.disabled", "c:text-disabled"),
    ("semantic.text.on_accent", "c:text-over-accent"),
    ("semantic.text.link", "c:text-link"),
    # 강조(브랜드)
    ("semantic.accent.brand", "c:accent-brand-bg"),
    ("semantic.accent.brand_border", "c:accent-brand-border"),
    ("semantic.accent.brand_soft", "c:accent-brand-bg-secondary"),
    ("semantic.accent.brand_soft_border", "c:accent-brand-border-secondary"),
    ("semantic.accent.brand_hover", "c:blue-70", "우리 선택: 채움 버튼 호버/눌림용 한 단계 어두운 파랑(소스의 toolbar-selected-bg-hovered 는 라이트에서 밝은 파랑이다)"),
    ("semantic.accent.neutral", "c:accent-neutral-bg"),
    # 상태 4색 x (fg, bg, border, solid)
    ("semantic.status.success.fg", "c:text-success"),
    ("semantic.status.success.bg", "c:feedback-success-bg"),
    ("semantic.status.success.border", "c:feedback-success-border"),
    ("semantic.status.success.solid", "c:accent-success-bg"),
    ("semantic.status.success.solid_hover", "c:toolbar-run-bg-hovered"),
    ("semantic.status.warning.fg", "c:text-warning"),
    ("semantic.status.warning.bg", "c:feedback-warning-bg"),
    ("semantic.status.warning.border", "c:feedback-warning-border"),
    ("semantic.status.warning.solid", "c:accent-warning-bg"),
    ("semantic.status.warning.solid_hover", {"dark": "c:yellow-70", "light": "c:yellow-80"}, "우리 선택: solid 보다 한 단계 어두운 노랑"),
    ("semantic.status.error.fg", "c:text-error"),
    ("semantic.status.error.bg", "c:feedback-error-bg"),
    ("semantic.status.error.border", "c:feedback-error-border"),
    ("semantic.status.error.solid", "c:accent-error-bg"),
    ("semantic.status.error.solid_hover", "c:toolbar-stop-bg-hovered"),
    ("semantic.status.info.fg", "c:text-link"),
    ("semantic.status.info.bg", "c:feedback-brand-bg"),
    ("semantic.status.info.border", "c:feedback-brand-border"),
    ("semantic.status.info.solid", "c:accent-brand-bg"),
    ("semantic.status.info.solid_hover", "alias:semantic.accent.brand_hover"),
    # 선택
    ("semantic.selection.active", "c:selection-bg-active"),
    ("semantic.selection.active_muted", "c:selection-bg-active-muted"),
    ("semantic.selection.inactive", "c:selection-bg-inactive"),
    ("semantic.selection.hover", "c:selection-bg-hovered"),
    ("semantic.selection.text", "u:*.selectionForeground"),
    # 반투명 덮개(호버/눌림)
    ("semantic.overlay.hover", "c:core-bg-transparent-hovered"),
    ("semantic.overlay.pressed", "c:core-bg-transparent-pressed"),
    ("semantic.overlay.border", "c:core-border-transparent"),
    # 포커스, 아이콘
    ("semantic.focus.ring", "u:*.focusColor"),
    ("semantic.icon.default", "c:icon-default-stroke"),
    ("semantic.icon.disabled", "c:icon-disabled"),
    ("semantic.icon.on_accent", "c:icon-over-accent"),
]

COMPONENT = [
    ("component.window.bg", "u:MainWindow.background"),
    ("component.window.border", "u:Borders.color"),
    ("component.window.island_border", "u:Island.borderColor"),
    # 도구 모음
    ("component.toolbar.bg", "u:MainToolbar.background"),
    ("component.toolbar.separator", "u:MainToolbar.separatorColor"),
    ("component.toolbar.button_hover", "u:ActionButton.hoverBackground"),
    ("component.toolbar.button_pressed", "u:ActionButton.pressedBackground"),
    ("component.toolbar.selected_bg", "c:toolbar-selected-bg"),
    ("component.toolbar.selected_hover_bg", "c:toolbar-selected-bg-hovered"),
    ("component.toolbar.run_bg", "c:toolbar-run-bg"),
    ("component.toolbar.stop_bg", "c:toolbar-stop-bg"),
    # 탭(에디터 탭)
    ("component.tab.bg", "u:EditorTabs.background"),
    ("component.tab.hover_bg", "u:EditorTabs.hoverBackground"),
    ("component.tab.selected_bg", "u:EditorTabs.underlinedTabBackground"),
    ("component.tab.selected_border", "u:EditorTabs.underlinedBorderColor"),
    ("component.tab.selected_bg_inactive", "u:EditorTabs.inactiveUnderlinedTabBackground"),
    ("component.tab.selected_border_inactive", "u:EditorTabs.inactiveUnderlinedTabBorderColor"),
    ("component.tab.under_border", "u:EditorTabs.underTabsBorderColor"),
    ("component.tab.fg", "c:text-default"),
    ("component.tab.fg_muted", "c:text-muted"),
    # 도구 창(좌우하 패널)
    ("component.tool_window.bg", "u:ToolWindow.background"),
    ("component.tool_window.header_border", "u:ToolWindow.Header.borderColor"),
    ("component.tool_window.stripe_bg", "u:ToolWindow.Stripe.background"),
    ("component.tool_window.button_fg", "u:ToolWindow.Button.foreground"),
    ("component.tool_window.button_selected_fg", "u:ToolWindow.Button.selectedForeground"),
    ("component.tool_window.button_selected_bg", "u:ToolWindow.Button.selectedBackground"),
    # 상태 표시줄
    ("component.statusbar.bg", "u:StatusBar.background"),
    ("component.statusbar.fg", "u:StatusBar.Widget.foreground"),
    ("component.statusbar.hover_fg", "u:StatusBar.Widget.hoverForeground"),
    ("component.statusbar.hover_bg", "u:StatusBar.Widget.hoverBackground"),
    # 트리
    ("component.tree.bg", "c:tool-window-bg", "Tree.background 키가 없어 도구 창 바탕을 쓴다"),
    ("component.tree.fg", "c:text-default"),
    ("component.tree.hover_bg", "u:Tree.hoverBackground"),
    ("component.tree.selection_bg", "c:selection-bg-active"),
    ("component.tree.selection_bg_inactive", "c:selection-bg-inactive"),
    ("component.tree.indent_guide", "u:Tree.hash"),
    # 워크스페이스 파일 아이콘(확장자별 약한 강조). Islands 팔레트에서 글자용 단계(라이트 -80, 다크 -100 = text-* 와 같은 단계)
    ("component.tree.file_sql", {"dark": "c:blue-100", "light": "c:blue-80"}, "워크스페이스 .sql 파일 아이콘"),
    ("component.tree.file_script", {"dark": "c:yellow-100", "light": "c:yellow-80"}, "워크스페이스 .js 스크립트 아이콘"),
    ("component.tree.file_json", {"dark": "c:orange-100", "light": "c:orange-80"}, "워크스페이스 JSON 파일 아이콘"),
    ("component.tree.file_table", {"dark": "c:green-100", "light": "c:green-80"}, "워크스페이스 CSV·스프레드시트 아이콘"),
    ("component.tree.file_image", {"dark": "c:purple-100", "light": "c:purple-80"}, "워크스페이스 이미지 파일 아이콘"),
    ("component.tree.file_database", {"dark": "c:teal-100", "light": "c:teal-80"}, "워크스페이스 DB 파일 아이콘"),
    ("component.tree.file_pdf", {"dark": "c:red-100", "light": "c:red-80"}, "워크스페이스 PDF 아이콘"),
    # 레퍼런스 항목 종류 칩(영문자 한 글자): 불투명 바탕 + 글자, 다크 -120/-40 · 라이트 -60/-140(대비 6:1 이상)
    ("component.tree.kind_function_fg", {"dark": "c:blue-120", "light": "c:blue-60"}, "레퍼런스 종류 칩 글자(함수)"),
    ("component.tree.kind_function_bg", {"dark": "c:blue-40", "light": "c:blue-140"}, "레퍼런스 종류 칩 바탕(함수)"),
    ("component.tree.kind_method_fg", {"dark": "c:purple-120", "light": "c:purple-60"}, "레퍼런스 종류 칩 글자(메서드·프로시저)"),
    ("component.tree.kind_method_bg", {"dark": "c:purple-40", "light": "c:purple-140"}, "레퍼런스 종류 칩 바탕(메서드·프로시저)"),
    ("component.tree.kind_type_fg", {"dark": "c:green-120", "light": "c:green-60"}, "레퍼런스 종류 칩 글자(형·클래스·뷰·패키지)"),
    ("component.tree.kind_type_bg", {"dark": "c:green-40", "light": "c:green-140"}, "레퍼런스 종류 칩 바탕(형·클래스·뷰·패키지)"),
    ("component.tree.kind_keyword_fg", {"dark": "c:orange-120", "light": "c:orange-60"}, "레퍼런스 종류 칩 글자(키워드·구문·지시어)"),
    ("component.tree.kind_keyword_bg", {"dark": "c:orange-40", "light": "c:orange-140"}, "레퍼런스 종류 칩 바탕(키워드·구문·지시어)"),
    ("component.tree.kind_value_fg", {"dark": "c:yellow-120", "light": "c:yellow-60"}, "레퍼런스 종류 칩 글자(속성·전역·옵션)"),
    ("component.tree.kind_value_bg", {"dark": "c:yellow-40", "light": "c:yellow-140"}, "레퍼런스 종류 칩 바탕(속성·전역·옵션)"),
    ("component.tree.kind_other_fg", {"dark": "c:gray-120", "light": "c:gray-60"}, "레퍼런스 종류 칩 글자(주제·기타)"),
    ("component.tree.kind_other_bg", {"dark": "c:gray-40", "light": "c:gray-140"}, "레퍼런스 종류 칩 바탕(주제·기타)"),
    # 목록
    ("component.list.bg", "c:popup-bg", "List.background 키가 없어 팝업 바탕을 쓴다"),
    ("component.list.fg", "c:text-default"),
    ("component.list.hover_bg", "u:List.hoverBackground"),
    ("component.list.selection_bg", "c:selection-bg-active"),
    ("component.list.selection_fg", "u:*.selectionForeground"),
    # 그리드/표 (대기 셀 색은 소스에 없어 상태 색을 파생)
    ("component.grid.bg", "c:editor-bg"),
    ("component.grid.fg", "c:text-default"),
    ("component.grid.header_bg", "c:tool-window-bg-inline", "TableHeader.background 키가 없다"),
    ("component.grid.header_fg", "c:text-muted"),
    ("component.grid.header_border", "u:TableHeader.bottomSeparatorColor"),
    ("component.grid.line", "u:Table.gridColor"),
    ("component.grid.stripe", "u:Table.stripeColor"),
    ("component.grid.hover_bg", "u:Table.hoverBackground"),
    ("component.grid.selection_bg", "c:selection-bg-active"),
    ("component.grid.selection_bg_inactive", "c:selection-bg-inactive"),
    ("component.grid.selection_fg", "u:*.selectionForeground"),
    ("component.grid.null_fg", "c:text-secondary"),
    ("component.grid.pending_edit_bg", "alias:semantic.status.warning.bg"),
    ("component.grid.pending_insert_bg", "alias:semantic.status.success.bg"),
    ("component.grid.pending_delete_bg", "alias:semantic.status.error.bg"),
    ("component.grid.pending_edit_border", "alias:semantic.status.warning.border"),
    # 팝업, 메뉴, 툴팁
    ("component.popup.bg", "u:Popup.background"),
    ("component.popup.border", "u:Popup.borderColor"),
    ("component.popup.separator", "u:Separator.separatorColor|c:popup-border"),
    ("component.menu.bg", "u:Menu.background"),
    ("component.menu.border", "u:Menu.borderColor|c:popup-border"),
    ("component.menu.separator", "u:Menu.separatorColor|c:popup-border"),
    ("component.menu.hover_bg", "c:selection-bg-active", "MenuItem 선택색 키가 없다"),
    ("component.menu.fg", "c:text-default"),
    ("component.menu.fg_disabled", "c:text-disabled"),
    # 단축키 키캡(키마다 상자: 메뉴·명령 팔레트·툴팁·단축키 설정, 2026-10-29). 원본에 키가 없어 우리가 정한다:
    # 바탕은 메뉴 바탕에서 한 단계(라이트는 어둡게, 다크는 밝게), 글자는 본문 가까이 짙게, 테두리는 바탕보다 한 단계 더.
    ("component.menu.keycap_bg", {"dark": "c:gray-50", "light": "c:gray-150"}, "단축키 키캡 바탕(원본에 없음)"),
    ("component.menu.keycap_border", {"dark": "c:gray-70", "light": "c:gray-120"}, "단축키 키캡 테두리(원본에 없음)"),
    ("component.menu.keycap_fg", {"dark": "c:gray-130", "light": "c:gray-40"}, "단축키 키캡 글자(원본에 없음)"),
    ("component.tooltip.bg", "u:ToolTip.background"),
    ("component.tooltip.border", "u:ToolTip.borderColor"),
    ("component.tooltip.fg", "u:ToolTip.foreground"),
    ("component.tooltip.fg_muted", "u:ToolTip.infoForeground"),
    # 버튼(기본은 테두리만, primary 는 브랜드색 채움)
    ("component.button.bg", "u:Button.startBackground|c:transparent"),
    ("component.button.border", "u:Button.startBorderColor"),
    ("component.button.fg", "c:text-default"),
    ("component.button.hover_bg", "c:core-bg-transparent-hovered", "Button 호버색 키가 없어 도구 모음 호버를 쓴다"),
    ("component.button.pressed_bg", "c:core-bg-transparent-pressed"),
    ("component.button.primary_bg", "u:Button.default.startBackground"),
    ("component.button.primary_border", "u:Button.default.startBorderColor"),
    ("component.button.primary_fg", "u:Button.default.foreground"),
    ("component.button.primary_hover_bg", "alias:semantic.accent.brand_hover"),
    # 입력 필드
    ("component.input.bg", "u:TextField.background"),
    ("component.input.fg", "c:text-default"),
    ("component.input.border", "u:Component.borderColor"),
    ("component.input.border_focus", "u:*.focusColor"),
    ("component.input.border_error", "u:Component.errorFocusColor"),
    ("component.input.border_warning", "u:Component.warningFocusColor"),
    ("component.input.placeholder", "c:text-secondary"),
    ("component.input.bg_disabled", "u:ComboBox.disabledBackground"),
    ("component.input.fg_disabled", "c:text-disabled"),
    # 스크롤바, 분할선, 토글, 진행 막대
    ("component.scrollbar.thumb", "u:ScrollBar.Transparent.thumbColor|lit:#80808059"),
    ("component.scrollbar.thumb_hover", "u:ScrollBar.Transparent.hoverThumbColor|lit:#8080808C"),
    ("component.scrollbar.track", "u:ScrollBar.Transparent.trackColor|lit:#80808000"),
    ("component.splitter.bg", "u:Borders.color"),
    ("component.toggle.on_bg", "c:toggle-on-bg"),
    ("component.toggle.off_bg", "c:toggle-off-bg"),
    ("component.toggle.on_notch", "c:toggle-on-notch"),
    ("component.toggle.off_notch", "c:toggle-off-notch"),
    ("component.progress.bar", "u:ProgressBar.progressColor"),
    ("component.progress.track", "u:ProgressBar.trackColor"),
    # ERD 다이어그램 캔버스(SQLStudio). 원본에 대응 키가 없어 우리 선택(ours)
    ("component.diagram.bg", "c:editor-bg"),
    ("component.diagram.grid", "alias:semantic.surface.panel_alt"),
    ("component.diagram.entity_bg", {"dark": "alias:semantic.surface.window", "light": "alias:semantic.surface.panel"}),
    ("component.diagram.header_bg", {"dark": "c:blue-30", "light": "c:blue-150"}),
    ("component.diagram.border", "alias:semantic.border.control"),
    ("component.diagram.edge", "alias:semantic.icon.default"),
    ("component.diagram.highlight", "alias:semantic.accent.brand"),
    ("component.diagram.key", {"dark": "c:yellow-110", "light": "c:yellow-90"}),
    ("component.diagram.area_bg", {"dark": "c:blue-20", "light": "c:blue-160"}),
    ("component.diagram.note_bg", {"dark": "c:yellow-30", "light": "c:yellow-160"}),
]

EDITOR = [
    ("editor.bg", "sa:TEXT.BACKGROUND|c:editor-bg"),
    ("editor.fg", "sa:TEXT"),
    ("editor.caret", "sc:CARET_COLOR|alias:editor.fg"),
    ("editor.caret_row_bg", "sc:CARET_ROW_COLOR"),
    ("editor.selection_bg", "sc:SELECTION_BACKGROUND"),
    ("editor.selection_fg", "alias:editor.fg", "구성표 SELECTION_FOREGROUND 는 쓰지 않는다(글자색 유지)"),
    ("editor.selection_bg_inactive", {"dark": "c:blue-40", "light": "c:blue-140"}, "초점 잃은 편집기의 선택(우리 선택: 원본 구성표에 없다, 활성 선택보다 옅게)"),
    ("editor.line_number", "sc:LINE_NUMBERS_COLOR"),
    ("editor.line_number_active", "sc:LINE_NUMBER_ON_CARET_ROW_COLOR"),
    ("editor.gutter_bg", "alias:editor.bg", "Islands 는 거터를 에디터 바탕과 같게 둔다(EDITOR_GUTTER_BACKGROUND 가 비어 있다)"),
    ("editor.indent_guide", "sc:INDENT_GUIDE"),
    ("editor.indent_guide_active", {"dark": "c:gray-80", "light": "c:gray-100"}, "캐럿이 든 블록의 활성 들여쓰기 안내선(우리 선택: 보통 안내선보다 진하게, VS Code activeIndentGuide 대비 수준)"),
    ("editor.whitespace", "sc:WHITESPACES"),
    ("editor.match_brace_bg", "sa:MATCHED_BRACE_ATTRIBUTES.BACKGROUND"),
    ("editor.search_match_bg", "sa:TEXT_SEARCH_RESULT_ATTRIBUTES.BACKGROUND"),
    ("editor.identifier_highlight_bg", "sa:IDENTIFIER_UNDER_CARET_ATTRIBUTES.BACKGROUND"),
    ("editor.error_underline", "sa:ERRORS_ATTRIBUTES.EFFECT_COLOR"),
    ("editor.warning_underline", "sa:WARNING_ATTRIBUTES.EFFECT_COLOR|sa:WARNING_ATTRIBUTES.ERROR_STRIPE_COLOR|c:text-warning"),
    ("editor.warning_marker", {"dark": "alias:editor.warning_underline", "light": "alias:semantic.status.warning.fg"}, "진단 경고 표식(밑줄·거터·스크롤바·문제 탭): 라이트는 밑줄 노랑이 흰 바탕에서 약해(약 1.7:1) 글자용 경고색(약 4.5:1), 다크는 밑줄 노랑 그대로"),
    ("editor.inlay_bg", "sa:INLAY_DEFAULT.BACKGROUND"),
    ("editor.inlay_fg", "sa:INLAY_DEFAULT.FOREGROUND"),
    ("editor.console_bg", "sc:CONSOLE_BACKGROUND_KEY|alias:editor.bg"),
    ("editor.bookmark_bg", "u:Bookmark.MnemonicAssigned.background"),
    ("editor.bookmark_fg", "u:Bookmark.MnemonicAssigned.foreground"),
    ("editor.bookmark_stripe", "sa:BOOKMARKS_ATTRIBUTES.ERROR_STRIPE_COLOR|alias:editor.bookmark_bg"),
]

# 구문 색: (이름, 구성표 속성 대안 목록, 메모). SQL 전용 속성은 공개 소스에 없어 DEFAULT_* 에 대응시킨다.
SYNTAX = [
    ("keyword", "DEFAULT_KEYWORD", ""),
    ("string", "DEFAULT_STRING", ""),
    ("string_escape", "DEFAULT_VALID_STRING_ESCAPE", ""),
    ("number", "DEFAULT_NUMBER", ""),
    ("comment", "DEFAULT_LINE_COMMENT", ""),
    ("doc_comment", "DEFAULT_DOC_COMMENT", ""),
    ("identifier", "DEFAULT_IDENTIFIER", ""),
    ("function", "DEFAULT_FUNCTION_DECLARATION", "우리 선택: DEFAULT_FUNCTION_CALL 은 식별자와 같은 색이라 함수가 구분되지 않는다"),
    ("type", "DEFAULT_CLASS_REFERENCE|DEFAULT_IDENTIFIER", "SQL 전용 속성이 없어 클래스 참조색(없으면 식별자)"),
    ("table", "DEFAULT_CLASS_REFERENCE|DEFAULT_IDENTIFIER", "SQL 전용 속성이 없어 클래스 참조색(없으면 식별자)"),
    ("column", "DEFAULT_INSTANCE_FIELD", "SQL 전용 속성이 없어 인스턴스 필드색"),
    ("constant", "DEFAULT_CONSTANT", ""),
    ("operator", "DEFAULT_OPERATION_SIGN|DEFAULT_IDENTIFIER", ""),
    ("punctuation", "DEFAULT_COMMA|DEFAULT_IDENTIFIER", ""),
    ("parameter", "DEFAULT_METADATA", "우리 선택: 바인드 파라미터(:이름)는 어노테이션색으로 구분"),
    ("attribute", "DEFAULT_METADATA", ""),
]

METRICS = [
    ("metrics.font.ui_families", ["Malgun Gothic", "맑은 고딕", "Segoe UI", "Apple SD Gothic Neo", "Noto Sans CJK KR", "Noto Sans KR"]),
    ("metrics.font.mono_families", ["D2Coding", "JetBrains Mono", "Cascadia Mono", "Consolas", "Menlo", "DejaVu Sans Mono"]),
    # 2026-10-15 사용자 피드백: 13/11/13은 작은 글씨가 너무 작고, 14/13/14는 너무 크다 → 13/12/13.
    # 실행 중 확대·축소는 셸 설정(appearance.ui_font_size / editor_font_size)으로 한다.
    ("metrics.font.ui_size", 13),
    ("metrics.font.small_size", 12),
    ("metrics.font.mono_size", 13),
    ("metrics.radius.control", "n:Button.arc"),
    ("metrics.radius.compact", "n:Component.arc.compact"),
    ("metrics.radius.tab", "n:TabbedPane.tabSelectionArc"),
    ("metrics.radius.tooltip", "n:ToolTip.borderCornerRadius"),
    ("metrics.radius.banner", "n:Banner.arc"),
    ("metrics.radius.panel", "n:Island.arc"),
    ("metrics.spacing.island_gap", "n:Island.borderWidth"),
    ("metrics.spacing.xs", 4),
    ("metrics.spacing.sm", 8),
    ("metrics.spacing.md", 12),
    ("metrics.spacing.lg", 16),
    # 크기(px, UI 13px 기준). 앱은 `lumi_theme::layout`(UI 글꼴 비례 함수)으로 읽는다(2026-10-25 UX 점검 묶음 A).
    # Islands 원본 값 가운데 앱 화면과 다른 것(탭 40, 제목 표시줄 40, 도구 모음 40)은 실제 값(ours)으로 맞췄다.
    # control_height_compact·row_height·tree_row_height 는 원본 참고용(앱이 읽지 않음).
    ("metrics.size.control_height", "n:Button.minimumSize@1"),
    ("metrics.size.control_height_compact", "n:Button.minimumSize.compact@1"),
    ("metrics.size.row_height", "n:List.rowHeight"),
    ("metrics.size.row_height_compact", "n:List.rowHeight.compact"),
    ("metrics.size.tree_row_height", "n:Tree.rowHeight"),
    ("metrics.size.tab_height", 30),         # 문서 탭(Islands TabbedPane.tabHeight 40 은 참고)
    ("metrics.size.title_bar_height", 34),   # 포크 TitleBar::TITLE_BAR_HEIGHT(원본 TitlePane 40 은 참고)
    ("metrics.size.statusbar_height", 24),   # 상태 표시줄·결과 푸터(`layout::footer_h`)
    ("metrics.size.toolbar_height", 32),     # 주 도구 모음·도구 창 머리 줄·편집기 머리 줄(`layout::bar_h`)
    ("metrics.size.subbar_height", 28),      # 패널 안 하위 도구 모음·패널 머리 줄(`layout::subbar_h`)
]

# lumi 보정(2026-10-25 UX 점검 묶음 E): 글자-바탕 대비 4.5:1 미만인 조합을 고친다. 원본(Islands) 값에서
# 벗어나는 토큰만 여기에 둔다. (경로, 모드별 표현, 이유). 출처는 "ours:lumi 보정 (원본 …)"으로 남는다.
# 대비 시험: crates/ui/theme/src/tests.rs `contrast_pairs`.
LUMI_FIXES = [
    # T1: 다크 선택 줄(blue-50 #2A4371) 위 보조 글자 3.84 → blue-40 4.77. 트리·목록·그리드·메뉴 호버 선택색 모두.
    ("semantic.selection.active", {"dark": "c:blue-40", "light": "c:selection-bg-active"}, "T1 다크 선택 줄 위 보조 글자 대비"),
    ("component.tree.selection_bg", {"dark": "c:blue-40", "light": "c:selection-bg-active"}, "T1"),
    ("component.list.selection_bg", {"dark": "c:blue-40", "light": "c:selection-bg-active"}, "T1"),
    ("component.grid.selection_bg", {"dark": "c:blue-40", "light": "c:selection-bg-active"}, "T1"),
    ("component.menu.hover_bg", {"dark": "c:blue-40", "light": "c:selection-bg-active"}, "T1 메뉴 키캡(보조 글자)"),
    # T2: 그리드 NULL(text-secondary) 다크 3.82·라이트 선택 줄 3.4 → 보조 글자색(셀·줄무늬·선택 줄 모두 4.5 이상)
    ("component.grid.null_fg", "alias:semantic.text.muted", "T2 그리드 NULL 대비"),
    # T4·T5(+성공): 라이트 상태 글자 / 상태 바탕 4.2~4.3 → 한 단계 짙게(-70). 진단 경고 표식도 따라 짙어진다.
    ("semantic.status.error.fg", {"dark": "c:text-error", "light": "c:red-70"}, "T4 라이트 오류 글자 / 오류 바탕"),
    ("semantic.status.warning.fg", {"dark": "c:text-warning", "light": "c:yellow-70"}, "T5 라이트 경고 글자 / 경고 바탕"),
    ("semantic.status.success.fg", {"dark": "c:text-success", "light": "c:green-70"}, "라이트 성공 글자 / 성공 바탕(4.29)"),
]


def build(mode, src):
    r = Resolver(mode, src)
    for entry in SEMANTIC + COMPONENT + EDITOR:
        path, spec = entry[0], entry[1]
        note = entry[2] if len(entry) > 2 else ""
        try:
            r.put(path, spec, note)
        except Unresolved as e:
            raise SystemExit("[%s] %s: %s" % (mode, path, e))
    # lumi 보정: 원본 값을 덮어쓰고 출처에 원본을 남긴다. alias 로 이 토큰을 가리킨 토큰(진단 경고 표식 등)도 다시 푼다.
    for path, spec, note in LUMI_FIXES:
        if path not in r.tokens:
            raise SystemExit("[%s] lumi 보정 대상이 없다: %s" % (mode, path))
        before, before_src = r.tokens[path], r.sources[path]
        r.put(path, spec)
        if r.tokens[path] != before:
            r.sources[path] = "ours:lumi 보정 %s (원본 %s %s, %s)" % (r.sources[path], before_src, before, note)
        else:
            r.sources[path] = before_src
    for entry in SEMANTIC + COMPONENT + EDITOR:
        path, spec = entry[0], entry[1]
        spec_m = spec[mode] if isinstance(spec, dict) else spec
        if isinstance(spec_m, str) and spec_m.startswith("alias:") and spec_m[6:] in {f[0] for f in LUMI_FIXES}:
            note = entry[2] if len(entry) > 2 else ""
            r.put(path, spec, note)
    # 구문 색: color + bold + italic (FONT_TYPE 1=굵게, 2=기울임)
    syntax = {}
    for name, attrs, note in SYNTAX:
        color, src_a, props = None, None, {}
        for a in attrs.split("|"):
            props = scheme_attr(r.chain, a)
            if "FOREGROUND" in props:
                color, src_a = norm_hex(props["FOREGROUND"]), a
                break
        if color is None:
            color, src_a, props = r.tokens["editor.fg"], "TEXT", {}
        ft = int(props.get("FONT_TYPE", "0"))
        syntax[name] = {"color": color, "bold": bool(ft & 1), "italic": bool(ft & 2)}
        r.sources["syntax." + name] = "scheme:" + src_a + (" (%s)" % note if note else "")
    syntax["error"] = {"color": r.tokens["editor.error_underline"], "bold": False, "italic": False}
    r.sources["syntax.error"] = "scheme:ERRORS_ATTRIBUTES.EFFECT_COLOR"
    for path, spec in METRICS:
        try:
            r.put(path, spec)
        except Unresolved as e:
            raise SystemExit("[%s] %s: %s" % (mode, path, e))
    # 팔레트: 이름 있는 원색(7색 10~160 단계 + 흑백 + 반투명 흑백)
    palette = {}
    for k in r.colors:
        if PALETTE_RE.match(k) or k in ("white", "black") or k.startswith("transparent-"):
            palette[k] = r.color_name(k)

    def nest(prefix):
        out = {}
        for path, v in r.tokens.items():
            if not path.startswith(prefix + "."):
                continue
            parts = path[len(prefix) + 1:].split(".")
            d = out
            for p in parts[:-1]:
                d = d.setdefault(p, {})
            if isinstance(v, float) and v == int(v):
                v = int(v)
            d[parts[-1]] = v
        return out

    return {
        "meta": {
            "name": MODES[mode]["name"],
            "mode": mode,
            "source": "JetBrains/intellij-community (Apache-2.0)",
            "source_commit": COMMIT,
            "generator": "crates/ui/theme/tools/gen_theme.py",
        },
        "palette": palette,
        "semantic": nest("semantic"),
        "component": nest("component"),
        "editor": nest("editor"),
        "syntax": syntax,
        "metrics": nest("metrics"),
        "sources": dict(sorted(r.sources.items())),
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--src", type=Path, default=DEFAULT_SRC, help="intellij-community 소스 폴더")
    args = ap.parse_args()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for mode in MODES:
        doc = build(mode, args.src)
        out = OUT_DIR / ("islands-%s.json" % mode)
        with open(out, "w", encoding="utf-8", newline="\n") as f:
            json.dump(doc, f, ensure_ascii=False, indent=2)
            f.write("\n")
        n = {k: sum(1 for _ in flatten(doc[k])) for k in ("semantic", "component", "editor", "metrics")}
        print("%s: palette=%d syntax=%d %s" % (out.name, len(doc["palette"]), len(doc["syntax"]), n))


if __name__ == "__main__":
    sys.exit(main())
