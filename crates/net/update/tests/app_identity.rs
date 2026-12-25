//! 앱 이름 매개변수화(MDStudio 묶음 L): 자산 앞붙이·배치 검사·User-Agent 가 앱마다 갈리고, SQLStudio 기본값은 그대로다.

use lumi_update::AppIdentity;
use lumi_update::github::{Asset, Release, pick_assets, pick_assets_for};
use lumi_update::stage::{check_layout, check_layout_for};

const MD: AppIdentity = AppIdentity::new("MDStudio", &[]);

fn asset(name: &str) -> Asset {
    Asset { name: name.into(), url: format!("https://github.com/o/r/releases/download/v1.2.0/{name}"), size: 10, digest: None }
}

fn release() -> Release {
    Release {
        tag: "v1.2.0".into(),
        version: lumi_update::parse_version("1.2.0").unwrap(),
        name: None,
        body: String::new(),
        html_url: None,
        published: None,
        prerelease: false,
        assets: vec![asset("SQLStudio-1.2.0-win-x64.zip"), asset("MDStudio-1.2.0-win-x64.zip"), asset("SHA256SUMS")],
    }
}

#[test]
fn assets_are_picked_by_app_prefix() {
    let r = release();
    assert_eq!(pick_assets(&r, "win-x64").unwrap().zip.name, "SQLStudio-1.2.0-win-x64.zip");
    assert_eq!(pick_assets_for(&r, "win-x64", "MDStudio").unwrap().zip.name, "MDStudio-1.2.0-win-x64.zip");
    assert!(pick_assets_for(&r, "win-x64", "Other").is_none());
}

#[test]
fn layout_check_uses_the_app_executable() {
    let main = MD.main_exe();
    assert!(check_layout_for(MD, &[main.clone(), "resources/a.txt".into()]).is_ok());
    assert!(check_layout_for(MD, &[main.clone(), "SQLStudio.Script.exe".into()]).is_err(), "MDStudio 에는 SQLStudio 보조 실행 파일이 없다");
    assert!(check_layout_for(MD, &["SQLStudio.exe".into()]).is_err());
    assert!(check_layout(&[AppIdentity::SQLSTUDIO.main_exe(), "SQLStudio.Script.exe".into()]).is_ok());
}

#[test]
fn user_agent_names_the_app() {
    assert_eq!(MD.user_agent("0.1.0"), "MDStudio/0.1.0");
    assert_eq!(lumi_update::user_agent("0.1.0"), "SQLStudio/0.1.0");
}
