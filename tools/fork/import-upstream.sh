#!/usr/bin/env bash
# 손대지 않은 업스트림 원본으로 forks/ 트리를 만든다.
#
#   tools/fork/import-upstream.sh <gpui-component rev> <출력 폴더>
#
# - gpui-component 를 rev 로 받아 UPSTREAM.toml 의 include/exclude 범위만 복사한다.
# - 그 rev 의 Cargo.lock 에 적힌 gpui-pre* 패키지(버전 그대로)를 crates.io 에서 받아 gpui/ 에 둔다.
# - 우리 수정(경로 전환, 멤버 정리)은 하지 않는다. 그건 main 브랜치의 몫이다.
#
# 쓰는 곳: vendor/gpui 브랜치에 원본을 커밋할 때 (forks/README.md "업스트림 반영").
set -euo pipefail

REV="${1:?gpui-component rev}"
OUT="${2:?출력 폴더}"
REPO="https://github.com/longbridge/gpui-component.git"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
rm -rf "$OUT/gpui" "$OUT/gpui-component"
mkdir -p "$OUT/gpui" "$OUT/gpui-component"

echo "== gpui-component $REV"
git -c core.autocrlf=false clone -q --filter=blob:none "$REPO" "$WORK/gc"
git -C "$WORK/gc" checkout -q "$REV"
for p in crates themes Cargo.toml Cargo.lock LICENSE-APACHE README.md; do
  cp -r "$WORK/gc/$p" "$OUT/gpui-component/"
done
for p in crates/story-web crates/webview crates/base/examples/wasm; do
  rm -rf "$OUT/gpui-component/$p"
done

echo "== gpui-pre* (그 rev 의 Cargo.lock 기준)"
# Cargo.lock 의 [[package]] 블록에서 crates.io 출처의 gpui-pre* 이름과 버전을 뽑는다.
mapfile -t PKGS < <(awk '
  /^\[\[package\]\]/ { name=""; ver=""; src="" }
  /^name = /    { gsub(/"/,"",$3); name=$3 }
  /^version = / { gsub(/"/,"",$3); ver=$3 }
  /^source = "registry/ { if (name ~ /^gpui-pre/) print name "@" ver }
' "$WORK/gc/Cargo.lock" | sort -u)
[ "${#PKGS[@]}" -gt 0 ] || { echo "Cargo.lock 에 gpui-pre 패키지가 없다"; exit 1; }

mkdir -p "$WORK/fetch/src"
{ printf '[package]\nname = "fetch"\nversion = "0.0.0"\nedition = "2021"\n[workspace]\n[dependencies]\n'
  for pv in "${PKGS[@]}"; do echo "${pv%@*} = \"=${pv#*@}\""; done; } > "$WORK/fetch/Cargo.toml"
echo 'fn main() {}' > "$WORK/fetch/src/main.rs"
# 일부 패키지는 서로 다른 대상(target)에서만 쓰여 함께 해석되지 않을 수 있다. fetch 만 하므로 문제없다.
(cd "$WORK/fetch" && cargo fetch -q)

REG="$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/index.crates.io-*/ | head -1)"
for pv in "${PKGS[@]}"; do
  n="${pv%@*}"; v="${pv#*@}"
  cp -r "$REG/$n-$v" "$OUT/gpui/$n"
done

# 선택 의존(예: gpui-pre-zlog)은 Cargo.lock 에 없을 수 있다. manifest 가 참조하는 gpui-pre* 를
# 모두 갖출 때까지 받는다. 버전은 이미 받은 gpui-pre 와 같은 것을 쓴다.
GV="$(sed -n 's/^version = "\(.*\)"/\1/p' "$OUT/gpui/gpui-pre/Cargo.toml" | head -1)"
for round in 1 2 3 4 5; do
  missing=""
  for n in $( { grep -rhoE 'package = "gpui-pre[-a-z]*"' "$OUT"/gpui/*/Cargo.toml | sed 's/.*"\(.*\)"/\1/'
                grep -rhoE '^\[.*dependencies\.gpui-pre[-a-z]*\]' "$OUT"/gpui/*/Cargo.toml | sed 's/.*dependencies\.\(.*\)\]/\1/'; } | sort -u); do
    [ -d "$OUT/gpui/$n" ] || missing="$missing $n"
  done
  [ -z "$missing" ] && break
  echo "   선택 의존 추가:$missing"
  { printf '[package]\nname = "fetch2"\nversion = "0.0.0"\nedition = "2021"\n[workspace]\n[dependencies]\n'
    for n in $missing; do echo "$n = \"=$GV\""; done; } > "$WORK/fetch/Cargo.toml"
  (cd "$WORK/fetch" && cargo fetch -q)
  for n in $missing; do cp -r "$REG/$n-$GV" "$OUT/gpui/$n"; done
done

echo "== 완료: gpui ${#PKGS[@]}개, gpui-component $REV → $OUT"
