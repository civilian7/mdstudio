"""forks/ 에 업스트림 새 버전을 3-way 병합으로 반영한다.

    python -I tools/fork/sync_upstream.py <새 gpui-component rev> [--dry-run]

세 트리를 비교한다.
  base   = UPSTREAM.toml 에 적힌 기준 rev 의 원본 (import-upstream.sh 로 다시 만든다)
  theirs = 새 rev 의 원본
  ours   = 지금의 forks/ (우리 수정 포함)

파일마다:
  - theirs 가 base 와 같으면 그대로 둔다 (업스트림 변경 없음)
  - ours 가 base 와 같으면 theirs 로 바꾼다 (우리가 안 고친 파일)
  - 둘 다 바뀌었으면 `git merge-file` 로 병합한다. 충돌은 <<<<<<< 표시로 남긴다
  - forks/gpui/*/Cargo.toml 은 병합하지 않고 theirs 를 쓴 뒤 repath_gpui.py 를 다시 돌린다
    (crates.io 정규화 형식이고, 우리 수정은 path 넣기뿐이다)
  - 업스트림에서 새로 생긴 파일은 추가, 업스트림에서 지운 파일은 우리가 안 고쳤을 때만 지운다
  - 우리가 지운 파일은 업스트림이 고쳤어도 다시 만들지 않고 보고만 한다
  - 우리만 가진 파일(README.md, CHANGES.md, UPSTREAM.toml, 우리가 추가한 파일)은 건드리지 않는다

--dry-run 이면 forks/ 의 사본에 적용하고 결과만 보고한다.
끝나면 UPSTREAM.toml 의 rev 와 gpui 버전을 갱신한다(--dry-run 제외).
"""
import argparse
import filecmp
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FORKS = ROOT / "forks"
IMPORT = ROOT / "tools" / "fork" / "import-upstream.sh"
REPATH = ROOT / "tools" / "fork" / "repath_gpui.py"
OURS_ONLY = {"README.md", "CHANGES.md", "UPSTREAM.toml"}


def upstream_rev() -> str:
    text = (FORKS / "UPSTREAM.toml").read_text(encoding="utf-8")
    m = re.search(r'\[gpui-component\][^\[]*?rev = "([^"]+)"', text, re.S)
    if not m:
        sys.exit("UPSTREAM.toml 에서 gpui-component rev 를 찾지 못했다")
    return m.group(1)


def find_bash() -> str:
    """Windows 에서 그냥 'bash' 를 부르면 WSL bash(System32)가 잡힌다. Git Bash 를 찾는다."""
    if sys.platform != "win32":
        return "bash"
    git = shutil.which("git")
    if git:
        g = Path(git)
        # cmd\git.exe, bin\git.exe, mingw64in\git.exe 어디서 잡히든 Git 설치 폴더의 binash.exe 를 찾는다
        for cand in (g.parents[1] / "bin" / "bash.exe", g.parents[2] / "bin" / "bash.exe", g.parents[1] / "usr" / "bin" / "bash.exe"):
            if cand.exists():
                return str(cand)
    sys.exit("Git Bash 를 찾지 못했다 (git 이 PATH 에 있어야 한다)")


def import_tree(rev: str, out: Path) -> None:
    subprocess.run([find_bash(), IMPORT.as_posix(), rev, out.as_posix()], check=True)


def files(tree: Path) -> set[str]:
    return {p.relative_to(tree).as_posix() for p in tree.rglob("*") if p.is_file()}


def same(a: Path, b: Path) -> bool:
    return a.exists() and b.exists() and filecmp.cmp(a, b, shallow=False)


def is_text(p: Path) -> bool:
    try:
        p.read_bytes()[:8000].decode("utf-8")
        return b"\0" not in p.read_bytes()[:8000]
    except UnicodeDecodeError:
        return False


def gpui_manifest(rel: str) -> bool:
    parts = rel.split("/")
    return len(parts) == 3 and parts[0] == "gpui" and parts[2] == "Cargo.toml"


def sync(base: Path, theirs: Path, ours: Path) -> dict:
    report = {"updated": [], "merged": [], "conflict": [], "added": [], "deleted": [],
              "kept_ours_deleted_upstream": [], "ours_deleted_upstream_changed": []}
    fb, ft, fo = files(base), files(theirs), files(ours)
    for rel in sorted(fb | ft):
        if rel.split("/")[0] in OURS_ONLY and "/" not in rel:
            continue
        b, t, o = base / rel, theirs / rel, ours / rel
        if rel in fb and rel in ft:
            if same(b, t):
                continue
            if not o.exists():  # 우리가 지운 파일: 다시 만들지 않고 보고만 한다
                report["ours_deleted_upstream_changed"].append(rel)
                continue
            if gpui_manifest(rel) or same(o, b):
                o.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(t, o)
                report["updated"].append(rel)
                continue
            if not (is_text(o) and is_text(b) and is_text(t)):
                report["conflict"].append(rel + " (바이너리: 우리도 고침)")
                continue
            r = subprocess.run(["git", "merge-file", "-L", "ours", "-L", "base", "-L", "theirs",
                                str(o), str(b), str(t)])
            (report["conflict"] if r.returncode > 0 else report["merged"]).append(rel)
        elif rel in ft:  # 업스트림에서 새로 생김
            if o.exists() and not same(o, t):
                report["conflict"].append(rel + " (양쪽에서 새로 만듦)")
                continue
            o.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(t, o)
            report["added"].append(rel)
        else:  # 업스트림에서 지움
            if not o.exists():
                continue
            if same(o, b):
                o.unlink()
                report["deleted"].append(rel)
            else:
                report["kept_ours_deleted_upstream"].append(rel)
    # 업스트림에서 크레이트가 통째로 사라졌으면 빈 폴더가 남는다
    for d in sorted((p for p in ours.rglob("*") if p.is_dir()), key=lambda p: -len(p.parts)):
        if not any(d.iterdir()):
            d.rmdir()
    subprocess.run([sys.executable, "-I", str(REPATH), str(ours / "gpui")], check=True,
                   stdout=subprocess.DEVNULL)
    return report


def bump_upstream(new_rev: str, theirs: Path) -> None:
    p = FORKS / "UPSTREAM.toml"
    text = p.read_text(encoding="utf-8", newline="")  # 줄 끝을 그대로 지킨다
    text = re.sub(r'(\[gpui-component\][^\[]*?rev = ")[^"]+(")', rf"\g<1>{new_rev}\2", text, flags=re.S)
    m = re.search(r'^version = "([^"]+)"', (theirs / "gpui" / "gpui-pre" / "Cargo.toml").read_text(encoding="utf-8"), re.M)
    if m:
        text = re.sub(r'(\[gpui\][^\[]*?version = ")[^"]+(")', rf"\g<1>{m.group(1)}\2", text, flags=re.S)
    p.write_text(text, encoding="utf-8", newline="")


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("rev", help="새 gpui-component rev")
    ap.add_argument("--dry-run", action="store_true", help="forks/ 사본에 적용하고 결과만 보고")
    args = ap.parse_args()

    base_rev = upstream_rev()
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        print(f"== base {base_rev}")
        import_tree(base_rev, tmp / "base")
        print(f"== theirs {args.rev}")
        import_tree(args.rev, tmp / "theirs")
        ours = FORKS
        if args.dry_run:
            ours = tmp / "ours"
            shutil.copytree(FORKS, ours)
        report = sync(tmp / "base", tmp / "theirs", ours)
        if not args.dry_run:
            bump_upstream(args.rev, tmp / "theirs")

    print()
    for k, label in [("updated", "업스트림 것으로 교체"), ("merged", "자동 병합"), ("added", "추가"),
                     ("deleted", "삭제"), ("conflict", "★ 충돌 (직접 해결)"),
                     ("kept_ours_deleted_upstream", "★ 업스트림이 지웠지만 우리가 고친 파일 (판단 필요)"),
                     ("ours_deleted_upstream_changed", "★ 우리가 지웠지만 업스트림이 고친 파일 (판단 필요)")]:
        print(f"{label}: {len(report[k])}")
        if k in ("conflict", "kept_ours_deleted_upstream", "ours_deleted_upstream_changed"):
            for r in report[k]:
                print(f"   {r}")
    if args.dry_run:
        print("\n(--dry-run: forks/ 는 바뀌지 않았다)")
    else:
        print("\n다음: 충돌 해결 → 데모 빌드/실행 → forks/CHANGES.md 기록 → 커밋")


if __name__ == "__main__":
    main()
