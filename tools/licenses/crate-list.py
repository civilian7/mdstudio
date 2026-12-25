"""SQLStudio 가 링크하는 서드파티 크레이트 목록을 만든다(도움말 > 오픈소스 라이선스 대화상자).

`cargo metadata`(잠금 파일 그대로, --offline)의 의존 그래프에서 `sql-studio` 의 **일반 의존**(build·dev 제외)을
따라가 모은다. 모든 플랫폼(Windows·macOS·Linux) 의존을 합친다. 우리 크레이트(crates/·apps/)는 빼고, 포크·vendor
(forks/·vendor/)와 crates.io·git 크레이트를 남긴다.

    python tools/licenses/crate-list.py            # apps/sql-studio/assets/licenses/crates.tsv 를 다시 쓴다
    python tools/licenses/crate-list.py --check    # 지금 파일과 다르면 1 로 끝난다
    python tools/licenses/crate-list.py --app md-studio   # MDStudio: apps/md-studio/resources/licenses/ 에 같은 파일 셋

출력(TSV, UTF-8, 이름 순): name, version, license(SPDX 식, 없으면 license-file 이름), repository(없으면 homepage), source.
의존성이 바뀌면(Cargo.lock) 다시 돌려 커밋한다. 앱 시험 `help::licenses` 가 파일 형식을 확인한다.

함께 만드는 것(2026-10-26, 오픈소스 라이선스 화면의 "전문"):

- `crate-texts.tsv`: name, version, authors(`; `로 이음), files(`파일이름=글번호`를 `;`로 이음). 크레이트 패키지 폴더
  맨 위의 `LICENSE*`·`COPYING*`·`UNLICENSE*`·`NOTICE*`·`COPYRIGHT*` 파일만 본다(없으면 빈 칸 — 앱이 "전문 없음"으로 보인다).
- `license-texts.txt`: 글 번호마다 한 번만 담은 전문. 각 글은 `\x1e<번호>\n` 다음에 온다. 줄 끝을 LF 로, 줄 끝 공백을
  지우고, 빈 줄 여러 개를 하나로 줄인 글이 같으면 같은 번호(같은 전문은 한 번만 보관한다). 내용은 바꾸지 않는다.

전문 보충(2026-10-29, docs/48-license-gaps.md). 네트워크는 쓰지 않는다(이미 내려받은 `~/.cargo/registry` 패키지 폴더만):

1. 더 넓게 찾기: 맨 위 파일 이름에 `license`·`licence`·`copying`·`unlicense`·`notice`·`copyright`가 낱말로 들어 있으면
   (`MIT-LICENSE`·`license.md` 등, 소스·라이브러리 확장자 제외), 맨 위 `LICENSES/`·`licenses/`·`legal/` 폴더 안 파일, 한 단계
   아래 폴더(시험·예제·벤치 제외)의 라이선스 파일(`quickjs/LICENSE` — 함께 컴파일되는 C 코드). 포크·vendor 크레이트는
   `forks/<이름>/`·`vendor/<이름>/` 맨 위까지 올라가 본다.
2. 그래도 없으면 라이선스 식의 **표준 문구**(`tools/licenses/templates/*.txt`). 파일 이름 칸을 `standard:<SPDX>`로 적어 앱이
   "표준 문구(이 크레이트에 라이선스 파일 없음)"로 보이게 한다. `{copyright}`는 Cargo.toml `authors`(없으면
   `the <크레이트> authors`)로 채운다. `A OR B`(옛 `A/B`)는 [`PREFERENCE`] 차례로 하나를 고르고, `A AND B`는 모두,
   `WITH` 예외·모르는 식별자가 걸리면 채우지 않고 목록(`--report`)에 남긴다.
"""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "apps" / "sql-studio" / "assets" / "licenses" / "crates.tsv"
TEXTS_MAP = OUT.with_name("crate-texts.tsv")
TEXTS = OUT.with_name("license-texts.txt")
APP = "sql-studio"
# `--app <패키지>` 로 고르는 앱별 출력 자리(crates.tsv 자리, 나머지 둘은 같은 폴더)
APP_OUTS = {
    "sql-studio": OUT,
    "md-studio": ROOT / "apps" / "md-studio" / "resources" / "licenses" / "crates.tsv",
}
TEMPLATES = ROOT / "tools" / "licenses" / "templates"
LICENSE_FILE = re.compile(r"^(licen[sc]e|copying|unlicense|notice|copyright)", re.I)
# 더 넓은 이름: 낱말 경계(-, _, ., 처음·끝)로 들어 있으면
LICENSE_WORD = re.compile(r"(^|[-_. ])(licen[sc]es?|copying|unlicense|notice|copyright)([-_. ]|$)", re.I)
NOT_TEXT = {".rs", ".a", ".lib", ".dll", ".so", ".dylib", ".c", ".h", ".cc", ".cpp", ".toml", ".json", ".yml", ".yaml", ".py", ".sh", ".js", ".html"}
LICENSE_DIRS = {"licenses", "license", "legal"}
SKIP_DIRS = {"tests", "test", "examples", "example", "benches", "bench", "fuzz", "target", ".git", ".github", "docs", "doc", "src"}
STANDARD = "standard:"
# OR 식에서 고르는 차례(앞일수록 먼저). 모두 tools/licenses/templates/<식별자>.txt 가 있다.
PREFERENCE = ["MIT", "Apache-2.0", "BSD-3-Clause", "BSD-2-Clause", "ISC", "Zlib", "BSL-1.0", "Unlicense", "CC0-1.0", "MPL-2.0"]


def normalize(text: str) -> str:
    """줄 끝 LF·줄 끝 공백 지움·빈 줄 여러 개 → 하나·앞뒤 빈 줄 지움."""
    out: list[str] = []
    blank = False
    for line in text.replace("\r\n", "\n").replace("\r", "\n").split("\n"):
        line = line.rstrip()
        if not line:
            if blank:
                continue
            blank = True
        else:
            blank = False
        out.append(line)
    return "\n".join(out).strip("\n")


def license_files(pkg: dict) -> list[tuple[str, str]]:
    """(파일 이름, 정리한 글) — 패키지 폴더 맨 위만, 이름 순."""
    d = Path(pkg["manifest_path"]).parent
    files = []
    for f in sorted(d.iterdir(), key=lambda f: f.name.lower()):
        if f.is_file() and LICENSE_FILE.match(f.name):
            text = normalize(f.read_text(encoding="utf-8", errors="replace"))
            if text:
                files.append((f.name, text))
    return files


def _read(f: Path) -> str:
    return normalize(f.read_text(encoding="utf-8", errors="replace"))


def _is_license_name(f: Path) -> bool:
    return f.is_file() and f.suffix.lower() not in NOT_TEXT and bool(LICENSE_WORD.search(f.name))


def wider_license_files(pkg: dict) -> list[tuple[str, str]]:
    """맨 위에 흔한 이름의 파일이 없을 때 더 넓게(모듈 설명 1번). (보이는 이름, 글)."""
    d = Path(pkg["manifest_path"]).parent
    out: list[tuple[str, str]] = []

    def add(f: Path, shown: str) -> None:
        text = _read(f)
        if text and all(shown != s for s, _ in out):
            out.append((shown, text))

    entries = sorted(d.iterdir(), key=lambda f: f.name.lower())
    for f in entries:
        if _is_license_name(f):
            add(f, f.name)
    for sub in entries:
        if not sub.is_dir() or sub.name.lower() in SKIP_DIRS:
            continue
        inner = sorted(sub.iterdir(), key=lambda f: f.name.lower())
        for f in inner:
            if f.is_file() and (sub.name.lower() in LICENSE_DIRS or _is_license_name(f)) and f.suffix.lower() not in NOT_TEXT:
                add(f, f"{sub.name}/{f.name}")
    if out or pkg.get("source") is not None:
        return out
    # 포크·vendor: 그 묶음 맨 위(forks/<이름>/, vendor/<이름>/)까지 올라가 본다
    rel = d.resolve().relative_to(ROOT).parts
    if len(rel) >= 2 and rel[0] in ("forks", "vendor"):
        top = ROOT / rel[0] / rel[1]
        cur = d.parent
        while True:
            for f in sorted(cur.iterdir(), key=lambda f: f.name.lower()):
                if f.is_file() and LICENSE_FILE.match(f.name):
                    add(f, f.relative_to(ROOT).as_posix())
            if out or cur.resolve() == top.resolve() or cur == ROOT:
                break
            cur = cur.parent
    return out


# ── 표준 문구(모듈 설명 2번) ───────────────────────────────────────────────

def _tokens(expr: str) -> list[str]:
    # 옛 표기 `MIT/Apache-2.0` = OR
    expr = expr.replace("/", " OR ")
    return re.findall(r"\(|\)|[^\s()]+", expr)


def _parse(tokens: list[str]):
    """SPDX 식 → 나무: ("id", 이름) | ("with", 이름, 예외) | ("or", [..]) | ("and", [..]). 풀지 못하면 ValueError."""
    pos = 0

    def peek():
        return tokens[pos] if pos < len(tokens) else None

    def take():
        nonlocal pos
        pos += 1
        return tokens[pos - 1]

    def atom():
        t = peek()
        if t is None or t in (")", "OR", "AND", "WITH"):
            raise ValueError(f"unexpected {t!r}")
        take()
        if t == "(":
            node = or_expr()
            if take() != ")":
                raise ValueError("missing )")
            return node
        if peek() == "WITH":
            take()
            return ("with", t, take())
        return ("id", t)

    def and_expr():
        items = [atom()]
        while peek() == "AND":
            take()
            items.append(atom())
        return items[0] if len(items) == 1 else ("and", items)

    def or_expr():
        items = [and_expr()]
        while peek() == "OR":
            take()
            items.append(and_expr())
        return items[0] if len(items) == 1 else ("or", items)

    node = or_expr()
    if pos != len(tokens):
        raise ValueError("trailing tokens")
    return node


def _choose(node) -> list[str] | None:
    """표준 문구로 채울 식별자 목록(OR 는 차례대로 하나, AND 는 모두). 못 채우면 None."""
    kind = node[0]
    if kind == "id":
        name = node[1].removesuffix("+")
        return [name] if name in PREFERENCE else None
    if kind == "with":
        return None  # 예외 문구는 표준 문구가 없다 — 사람이 본다
    if kind == "and":
        out: list[str] = []
        for n in node[1]:
            c = _choose(n)
            if c is None:
                return None
            out += [x for x in c if x not in out]
        return out
    best = None
    for n in node[1]:
        c = _choose(n)
        if c is not None and (best is None or max(map(PREFERENCE.index, c)) < max(map(PREFERENCE.index, best))):
            best = c
    return best


def standard_ids(expr: str) -> list[str] | None:
    try:
        return _choose(_parse(_tokens(expr)))
    except ValueError:
        return None


def copyright_line(pkg: dict) -> str:
    authors = [" ".join(a.split()) for a in pkg.get("authors") or [] if a.strip()]
    holder = ", ".join(authors) if authors else f"the {pkg['name']} authors"
    return f"Copyright (c) {holder}"


def standard_texts(pkg: dict, expr: str) -> list[tuple[str, str]] | None:
    """(`standard:<식별자>`, 채운 글) 목록. 식을 풀지 못하면 None."""
    ids = standard_ids(expr)
    if not ids:
        return None
    out = []
    for i in ids:
        body = (TEMPLATES / f"{i}.txt").read_text(encoding="utf-8")
        out.append((STANDARD + i, normalize(body.replace("{copyright}", copyright_line(pkg)))))
    return out


def source_of(pkg: dict) -> str | None:
    src = pkg.get("source")
    if src is None:
        rel = Path(pkg["manifest_path"]).resolve().relative_to(ROOT).as_posix()
        top = rel.split("/", 1)[0]
        # 우리 코드는 고지 대상이 아니다
        return f"path:{top}" if top in ("forks", "vendor") else None
    if src.startswith("registry+"):
        return "crates.io"
    if src.startswith("git+"):
        return "git"
    return src.split("+", 1)[0]


def main() -> int:
    global APP, OUT, TEXTS_MAP, TEXTS
    sys.stdout.reconfigure(encoding="utf-8")
    if "--app" in sys.argv:
        APP = sys.argv[sys.argv.index("--app") + 1]
        OUT = APP_OUTS[APP]
        TEXTS_MAP = OUT.with_name("crate-texts.tsv")
        TEXTS = OUT.with_name("license-texts.txt")
    meta = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--offline"],
            cwd=ROOT, check=True, capture_output=True,
        ).stdout
    )
    pkgs = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    start = next(p["id"] for p in meta["packages"] if p["name"] == APP and p.get("source") is None)

    seen: set[str] = set()
    todo = [start]
    while todo:
        pid = todo.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            # 일반 의존만(kind = null). build·dev 의존은 실행 파일에 들어가지 않는다.
            if any(k.get("kind") is None for k in dep["dep_kinds"]):
                todo.append(dep["pkg"])

    rows = set()
    by_row: dict[tuple, dict] = {}
    for pid in seen:
        p = pkgs[pid]
        src = source_of(p)
        if src is None:
            continue
        lic = p.get("license") or (f"file: {Path(p['license_file']).name}" if p.get("license_file") else "?")
        url = p.get("repository") or p.get("homepage") or ""
        row = (p["name"], p["version"], " ".join(lic.split()), url, src)
        rows.add(row)
        by_row[row] = p

    ordered = sorted(rows, key=lambda r: (r[0].lower(), r[1]))
    text = "".join("\t".join(r) + "\n" for r in ordered)

    # 전문: 같은 글은 한 번만(처음 나온 차례로 번호)
    ids: dict[str, int] = {}
    blobs: list[str] = []
    map_lines = []
    report: list[tuple[str, ...]] = []  # (이름, 판, 식, 처리)
    for r in ordered:
        p = by_row[r]
        refs = []
        found = license_files(p)
        how = "file"
        if not found:
            found = wider_license_files(p)
            how = "wider"
        if not found:
            std = standard_texts(p, r[2])
            found = std or []
            how = "standard" if std else "missing"
        if how != "file":
            report.append((r[0], r[1], r[2], how, "; ".join(n for n, _ in found)))
        for name, body in found:
            key = hashlib.sha1(body.encode("utf-8")).hexdigest()
            if key not in ids:
                ids[key] = len(blobs)
                blobs.append(body)
            refs.append(f"{name}={ids[key]}")
        authors = "; ".join(" ".join(a.split()) for a in p.get("authors") or [])
        map_lines.append("\t".join([r[0], r[1], authors.replace("\t", " "), ";".join(refs)]) + "\n")
    map_text = "".join(map_lines)
    texts_text = "".join(f"\x1e{i}\n{b}\n" for i, b in enumerate(blobs))

    outputs = [(OUT, text), (TEXTS_MAP, map_text), (TEXTS, texts_text)]
    if "--check" in sys.argv:
        stale = False
        for path, want in outputs:
            # 체크아웃이 줄 끝을 CRLF 로 바꿀 수 있다(core.autocrlf)
            old = path.read_text(encoding="utf-8").replace("\r\n", "\n") if path.exists() else ""
            if old != want:
                print(f"{path} 가 낡았다: python tools/licenses/crate-list.py", file=sys.stderr)
                stale = True
        return 1 if stale else 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    for path, want in outputs:
        path.write_text(want, encoding="utf-8", newline="\n")
    unknown = sum(1 for r in rows if r[2] == "?")
    no_file = sum(1 for line in map_lines if line.rstrip("\n").endswith("\t"))
    counts = {k: sum(1 for x in report if x[3] == k) for k in ("wider", "standard", "missing")}
    print(f"{OUT.relative_to(ROOT)}: 크레이트 {len(rows)}개 (라이선스 표기 없음 {unknown})")
    print(f"{TEXTS.relative_to(ROOT)}: 전문 {len(blobs)}개 {len(texts_text.encode('utf-8')):,} 바이트 (전문 없는 크레이트 {no_file})")
    print(f"보충: 넓게 찾음 {counts['wider']} · 표준 문구 {counts['standard']} · 못 채움 {counts['missing']}")
    if "--report" in sys.argv:
        # 이름 판 식 처리(file 이 아닌 것만, TSV)
        for x in report:
            print("\t".join(x))
    return 0


if __name__ == "__main__":
    sys.exit(main())
