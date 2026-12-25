//! 저장을 둘로 나눈다(2026-11-13, 큰 문서 저장의 배경 처리): **정하기**(UI 스레드 — BOM·줄 끝·경로·손상 검사)와 **쓰기**(어느 스레드나
//! — 바이트 만들기·원자적 쓰기·표식 뜨기), 그리고 쓰기가 성공한 뒤 **반영하기**(UI 스레드 — 기준값·표식 옮기기).
//!
//! 규칙은 [`Document::save_as`] 와 같다 — 그 함수도 이 세 단계로 돈다. 쓰는 동안 편집기 글이 더 바뀌어도 기준값은 **쓴 글**로 옮긴다
//! (그 뒤의 편집은 수정됨으로 남는다).

use std::io;
use std::path::{Path, PathBuf};

use crate::{DiskStamp, Document, Error, Options, Source};

/// 저장 한 번의 계획.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavePlan {
    path: PathBuf,
    bom: bool,
    crlf: bool,
}

/// 디스크에 쓴 결과(반영하기 재료). 기준값 사본까지 쓰는 쪽 스레드에서 만들어 UI 스레드가 큰 글을 복사하지 않게 한다.
#[derive(Debug)]
pub struct Written {
    /// 쓴 글(LF).
    pub text: String,
    /// 같은 글의 사본(새 기준값).
    pub baseline: String,
    /// 쓴 직후 뜬 표식.
    pub stamp: DiskStamp,
}

impl SavePlan {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 글(LF) → 디스크 바이트(BOM·줄 끝).
    pub fn encode(&self, text_lf: &str) -> Vec<u8> {
        let body = if self.crlf { text_lf.replace('\n', "\r\n") } else { text_lf.to_string() };
        let mut bytes = Vec::with_capacity(body.len() + 3);
        if self.bom {
            bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        }
        bytes.extend_from_slice(body.as_bytes());
        bytes
    }

    /// 원자적으로 쓰고 표식을 뜬다(배경 스레드에서 불러도 된다). 실패하면 원래 파일은 그대로다.
    pub fn write(&self, text_lf: String) -> io::Result<Written> {
        lumi_atomic::atomic_write(&self.path, &self.encode(&text_lf))?;
        Ok(self.already_written(text_lf))
    }

    /// 같은 부호화 규칙(BOM·줄 끝)으로 다른 경로에 쓰는 계획 — 새 묶음은 묶음 경로로 정하고, 지은 뒤에야 본문 파일 경로를 안다.
    pub fn retarget(&self, path: &Path) -> SavePlan {
        SavePlan { path: path.to_path_buf(), ..self.clone() }
    }

    /// 다른 길(묶음 짓기)이 이미 [`Self::encode`] 로 이 경로에 썼다: 다시 쓰지 않고 표식만 떠 반영 재료를 만든다.
    pub fn already_written(&self, text_lf: String) -> Written {
        let stamp = DiskStamp::of(&self.path);
        let baseline = text_lf.clone();
        Written { text: text_lf, baseline, stamp }
    }
}

impl Document {
    /// `path` 에 저장할 계획. 문서는 바꾸지 않는다.
    ///
    /// 손상 문서(읽지 못한 바이트가 대체 문자로 남은 문서)는 **원본 경로**로는 거절한다 — 덮어쓰면 원본 바이트가 사라진다.
    /// 다른 경로로는 허락한다(대체 문자로 굳은 사본이 생기고 원본은 그대로 — 그 뒤 문서는 새 파일이고 손상이 아니다).
    pub fn plan_save(&self, path: &Path, opts: &Options) -> Result<SavePlan, Error> {
        if self.read_damaged && self.is_own_path(path) {
            return Err(Error::Damaged);
        }
        let (_, bom, crlf) = self.disk_text("", opts);
        Ok(SavePlan { path: path.to_path_buf(), bom, crlf })
    }

    /// 지금 경로에 저장할 계획(파일 문서만 — 아니면 `NoPath`).
    pub fn plan_save_here(&self, opts: &Options) -> Result<SavePlan, Error> {
        let path = self.path.clone().filter(|_| self.source == Source::File).ok_or(Error::NoPath)?;
        self.plan_save(&path, opts)
    }

    /// 쓰기가 성공한 뒤: 본문·기준값·경로·표식을 쓴 것으로 옮긴다.
    pub fn finish_save(&mut self, plan: &SavePlan, written: Written) {
        self.has_bom = plan.bom;
        self.used_crlf = plan.crlf;
        let shared: std::sync::Arc<str> = std::sync::Arc::from(written.text);
        self.text = shared.clone();
        self.baseline = shared;
        self.source = Source::File;
        self.path = Some(plan.path.clone());
        self.stamp = written.stamp;
        // 이제 디스크의 파일은 우리가 쓴 것이다: 손상(원본 바이트 보호)·섞인 줄 끝은 풀린다
        self.read_damaged = false;
        self.mixed_eol = false;
        // UTF-8 이 아닌 인코딩으로 연 문서가 방금 UTF-8 로 쓰였다(`encode` 는 늘 UTF-8): 이 문서에서 처음이면 알림 하나를 남긴다.
        // 바이트에는 손대지 않는다 — 알림 재료만 둔다(셸이 `take_utf8_notice` 로 꺼낸다)
        if !self.utf8_noticed
            && let Some(from) = self.converted_from
        {
            self.utf8_notice_due = Some(from);
            self.utf8_noticed = true;
        }
        // 이제 디스크의 파일은 UTF-8 이다: 표시(상태 표시줄·문서 정보)가 원래 인코딩을 계속 보이지 않게 지운다.
        // 「원래 변환해 열었다」는 사실이 필요한 곳은 `utf8_noticed` 가 지닌다(알림을 다시 내지 않는다)
        self.converted_from = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_write_finish_matches_save_as() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.md");
        std::fs::write(&p, b"\xEF\xBB\xBFa\r\nb\r\n").unwrap();
        let mut d = Document::open(&p, &Options::default()).unwrap();
        d.set_text("a\nb\nc\n");
        let plan = d.plan_save_here(&Options::default()).unwrap();
        // 쓰는 동안 문서는 그대로다(기준값·표식 안 옮김)
        let w = plan.write(d.text().to_string()).unwrap();
        assert!(d.is_dirty());
        d.finish_save(&plan, w);
        assert!(!d.is_dirty());
        assert!(!d.disk_changed(), "자기 쓰기를 바깥 변경으로 읽지 않는다");
        assert_eq!(std::fs::read(&p).unwrap(), b"\xEF\xBB\xBFa\r\nb\r\nc\r\n", "BOM·CRLF 를 지킨다");
    }

    #[test]
    fn damaged_and_new_documents_are_refused() {
        let d = Document::new();
        assert!(matches!(d.plan_save_here(&Options::default()), Err(Error::NoPath)));
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("bad.md");
        std::fs::write(&p, [b'a', 0xFF, 0xFE, 0xFD, b'b', 0x80]).unwrap();
        let d = Document::open(&p, &Options::default()).unwrap();
        assert!(d.read_damaged());
        assert!(matches!(d.plan_save(&p, &Options::default()), Err(Error::Damaged)));
        assert!(matches!(d.plan_save_here(&Options::default()), Err(Error::Damaged)));
    }

    /// 손상 문서(docs/94 H2): 원본 경로(대소문자만 다른 것도)는 거절, 다른 경로로는 저장되고 그 뒤로는 손상이 아니다. 원본은 그대로.
    #[test]
    fn damaged_document_saves_elsewhere_but_never_over_the_original() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("bad.md");
        let raw = [b'a', 0xFF, 0xFE, 0xFD, b'b', 0x80, b'\n'];
        std::fs::write(&p, raw).unwrap();
        let mut d = Document::open(&p, &Options::default()).unwrap();
        assert!(d.read_damaged());
        assert!(d.save(&Options::default()).is_err(), "원본 덮어쓰기는 거절");
        if cfg!(windows) {
            assert!(matches!(d.plan_save(&t.path().join("BAD.MD"), &Options::default()), Err(Error::Damaged)), "대소문자만 다른 같은 파일");
        }
        let q = t.path().join("copy.md");
        d.save_as(&q, &Options::default()).expect("다른 경로로는 저장된다");
        assert_eq!(std::fs::read(&p).unwrap(), raw, "원본 바이트는 그대로");
        assert!(!d.read_damaged(), "새 파일은 손상이 아니다");
        assert_eq!(d.path(), Some(q.as_path()));
        assert!(std::fs::read_to_string(&q).unwrap().contains('\u{FFFD}'), "대체 문자로 굳는다");
        d.set_text("고침\n");
        d.save(&Options::default()).expect("그 뒤로는 보통 문서");
    }

    /// 다른 이름 저장: 반영 전에는 경로·기준값이 그대로, 반영하면 한 번에 새 경로로(원래 파일은 그대로).
    #[test]
    fn save_as_plan_moves_path_only_on_finish() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.md");
        std::fs::write(&p, "a\r\n").unwrap();
        let mut d = Document::open(&p, &Options::default()).unwrap();
        d.set_text("a\nb\n");
        let q = t.path().join("b.md");
        let plan = d.plan_save(&q, &Options::default()).unwrap();
        let w = plan.write(d.text().to_string()).unwrap();
        assert_eq!(d.path(), Some(p.as_path()), "쓰는 동안 경로는 그대로");
        d.finish_save(&plan, w);
        assert_eq!(d.path(), Some(q.as_path()));
        assert!(!d.is_dirty() && !d.disk_changed());
        assert_eq!(std::fs::read(&q).unwrap(), b"a\r\nb\r\n", "줄 끝 규칙은 원래 문서의 것");
        assert_eq!(std::fs::read(&p).unwrap(), b"a\r\n", "원래 파일은 그대로");
    }

    /// 다른 경로로 옮긴 계획은 부호화 규칙이 같고, 이미 쓴 파일은 다시 쓰지 않고 표식만 뜬다.
    #[test]
    fn retarget_keeps_encoding_and_already_written_stamps() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.md");
        std::fs::write(&p, b"\xEF\xBB\xBFx\r\n").unwrap();
        let mut d = Document::open(&p, &Options::default()).unwrap();
        let plan = d.plan_save(&t.path().join("묶음.textbundle"), &Options::default()).unwrap();
        let body = t.path().join("text.md");
        let moved = plan.retarget(&body);
        assert_eq!(moved.path(), body.as_path());
        assert_eq!(moved.encode("y\n"), plan.encode("y\n"));
        std::fs::write(&body, moved.encode("y\n")).unwrap();
        let w = moved.already_written("y\n".into());
        d.finish_save(&moved, w);
        assert_eq!(d.path(), Some(body.as_path()));
        assert!(!d.is_dirty() && !d.disk_changed());
    }

    #[test]
    fn failed_write_keeps_the_document() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.md");
        std::fs::write(&p, "a").unwrap();
        let mut d = Document::open(&p, &Options::default()).unwrap();
        d.set_text("b");
        // 폴더 자리에는 쓸 수 없다
        let plan = d.plan_save(t.path(), &Options::default()).unwrap();
        assert!(plan.write("b".into()).is_err());
        assert!(d.is_dirty(), "실패하면 반영하지 않는다");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "a");
    }
}
