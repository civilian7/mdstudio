// lumiStudio: 수정함 (2026-11-06) — 캡션바 모듈(`caption.rs`)
mod alert_dialog;
mod caption;
mod content;
mod description;
mod dialog;
mod drag;
mod dispatch_anchor;
mod entrance;
mod footer;
mod header;
mod title;

pub use alert_dialog::*;
pub use caption::CAPTION_CLOSE_WIDTH;
pub(crate) use caption::{CaptionClose, DialogCaption};
pub use content::DialogContent;
pub use description::DialogDescription;
pub use dialog::*;
pub(crate) use dispatch_anchor::DialogDispatchAnchor;
pub(crate) use drag::{begin as begin_title_drag};
pub use entrance::DialogEntrance;
pub use footer::*;
pub use header::DialogHeader;
pub use title::DialogTitle;
