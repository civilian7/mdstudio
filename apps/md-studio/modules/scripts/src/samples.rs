//! 플러그인 예제 문서 묶음(`resources/plugin-samples/<언어>/`) 복사 — 툴킷 독립(앱은 사본 폴더를 정하고 탐색기에 여는 일만 한다).

use std::path::Path;

/// 폴더째 복사한다(이미 있는 같은 이름의 파일은 덮어쓰고, 대상에만 있는 파일은 그대로 둔다). 복사한 파일 수.
pub fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(dst)?;
    let mut n = 0;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            n += copy_tree(&e.path(), &to)?;
        } else {
            std::fs::copy(e.path(), &to)?;
            n += 1;
        }
    }
    Ok(n)
}
