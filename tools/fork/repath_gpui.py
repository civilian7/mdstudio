"""forks/gpui/* 의 Cargo.toml 에서 gpui-pre-* 의존을 crates.io 대신 포크 경로로 돌린다.

crates.io 패키지의 Cargo.toml 은 정규화된 형태라 의존이
  [dependencies.collections]
  version = "=0.3.9"
  package = "gpui-pre-collections"
처럼 표(table) 하나씩으로 적혀 있다. 패키지 이름이 gpui-pre 로 시작하는 표에 path 를 넣는다.
한 번만 쓰는 도구다(포크 생성 시). 다시 실행해도 path 가 이미 있으면 건너뛴다.

사용: python -I tools/fork/repath_gpui.py forks/gpui
"""
import re
import sys
from pathlib import Path

HEADER = re.compile(r"^\[(?P<prefix>.*?dependencies)\.(?P<key>[A-Za-z0-9_\-\"']+)\]\s*$")


def repath(manifest: Path, forks: Path) -> int:
    # 원본 줄 끝(LF/CRLF)을 그대로 지킨다. 바뀌면 업스트림 병합 때 파일 전체가 다르게 보인다.
    # (Windows 에서 write_text 는 \n 을 \r\n 으로 바꿔 쓰므로 바이트로 읽고 쓴다.)
    text = manifest.read_bytes().decode("utf-8")
    nl = "\r\n" if "\r\n" in text else "\n"
    lines = text.splitlines()
    out, changed, i = [], 0, 0
    while i < len(lines):
        line = lines[i]
        m = HEADER.match(line)
        if not m:
            out.append(line)
            i += 1
            continue
        # 표 하나를 모은다
        block = [line]
        i += 1
        while i < len(lines) and not lines[i].startswith("["):
            block.append(lines[i])
            i += 1
        key = m.group("key").strip("\"'")
        pkg = key
        for b in block[1:]:
            pm = re.match(r'^package\s*=\s*"([^"]+)"', b)
            if pm:
                pkg = pm.group(1)
        if pkg.startswith("gpui-pre") and not any(b.startswith("path") for b in block[1:]):
            target = forks / pkg
            if not target.is_dir():
                raise SystemExit(f"{manifest}: {pkg} 포크가 없다 ({target})")
            block.insert(1, f'path = "../{pkg}"')
            changed += 1
        out.extend(block)
    if changed:
        manifest.write_bytes((nl.join(out) + nl).encode("utf-8"))
    return changed


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    forks = Path(sys.argv[1]).resolve()
    total = 0
    for manifest in sorted(forks.glob("*/Cargo.toml")):
        n = repath(manifest, forks)
        total += n
        print(f"{manifest.parent.name:32} {n}")
    print(f"total {total}")


if __name__ == "__main__":
    main()
