//! 묶음 E 가 쓰는 메뉴 막대 메뉴: 도구(`tools`)·AI(`ai`). 다른 기능도 같은 메뉴를 쓸 수 있게 없을 때만 만든다.

use lumi_shell::{ActionRegistry, RegistryError};

pub(crate) const TOOLS: &str = "tools";
pub(crate) const AI: &str = "ai";

/// 메뉴가 없으면 만든다(여러 번 불러도 된다).
pub(crate) fn ensure(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    for (path, order) in [(AI, 650), (TOOLS, 700)] {
        if reg.menu_path_order(path).is_none() {
            reg.add_menu(path, order)?;
        }
    }
    Ok(())
}
