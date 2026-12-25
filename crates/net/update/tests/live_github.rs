//! 게시한 MDStudio 릴리스를 실제 GitHub 에서 확인한다(네트워크를 쓰므로 평소에는 건너뛴다). 릴리스를 올린 뒤 돌린다:
//! `cargo test -p lumi-update --test live_github -- --ignored`

use std::sync::{Arc, atomic::AtomicBool};

use lumi_update::github::{GithubOptions, check};
use lumi_update::stage::{Limits, download_for};
use lumi_update::{AppIdentity, Signed};

/// 앱에 내장한 공개 키(`apps/md-studio/src/ext/update_ui.rs`)와 같다.
const PUBLIC_KEY: &str = "HVhMC+vshV48bePQ0UAYNfxZ7lNv04On1WqYf+Hf4F0=";
const APP: AppIdentity = AppIdentity::new("MDStudio", &["MDStudio.MCP.exe"]);

#[tokio::test]
#[ignore = "네트워크(GitHub)를 쓴다"]
async fn published_release_is_signed_and_downloads() {
    let mut o = GithubOptions::new("civilian7/mdstudio", false, Some(PUBLIC_KEY.into()));
    o.app = APP;
    // 낮은 판에서는 서명이 맞는 새 버전으로 보인다
    let f = check(&o, "0.0.1").await.unwrap();
    assert!(matches!(f.signed, Signed::Verified(_)), "{:?}", f.signed);
    // 같은 판에서는 바꿀 것이 없다
    assert!(!check(&o, &f.release.version.to_string()).await.unwrap().installable());
    // 실제로 내려받은 파일의 해시가 서명된 값과 같다
    let dir = tempfile::tempdir().unwrap();
    let got = download_for(APP, &f.zip.unwrap().url, &dir.path().join("a.zip"), &o.asset_hosts, "0.0.1", Limits::default(), Arc::new(AtomicBool::new(false)), |_, _| {}).await.unwrap();
    assert_eq!(Some(got), f.sha256);
}
