//! 폴더 순회(`ignore`). 링크는 따라가지 않는다(고리·루트 밖으로 나가기 없음). `.git` 폴더는 늘 건너뛰고, 막은 경로 아래는 들어가지 않는다.
//! 순회는 여러 스레드(`WalkParallel`, [`threads`])다 — 결과 차례는 부르는 쪽이 경로로 맞춘다.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ignore::overrides::Override;
use ignore::{WalkBuilder, WalkParallel};

use crate::Options;
use crate::query::is_under;

/// 순회 스레드 수: 옵션(0 = 자동)이 아니면 min(코어, 8).
pub fn threads(opt: &Options) -> usize {
    if opt.threads > 0 {
        return opt.threads;
    }
    std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8)
}

pub fn parallel(root: &Path, opt: &Options, blocked: &Arc<Vec<PathBuf>>, overrides: Override) -> WalkParallel {
    let mut b = WalkBuilder::new(root);
    let respect = opt.respect_gitignore;
    b.hidden(!opt.hidden)
        .git_ignore(respect)
        .git_global(respect)
        .git_exclude(respect)
        .ignore(respect)
        .parents(respect)
        .require_git(false)
        .follow_links(false)
        .max_depth(Some(opt.max_depth))
        .overrides(overrides)
        .threads(threads(opt));
    let blocked = blocked.clone();
    b.filter_entry(move |e| {
        if e.depth() == 0 {
            return true;
        }
        if e.file_type().is_some_and(|t| t.is_dir()) && e.file_name() == ".git" {
            return false;
        }
        !blocked.iter().any(|p| is_under(e.path(), p))
    });
    b.build_parallel()
}
