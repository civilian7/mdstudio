//! 바깥 변경 감시(원본 `LumiMD.FileWatch`)가 쓰는 표식 다루기.

use crate::{DiskStamp, Document, Source};

impl Document {
    /// 디스크 표식만 다시 뜬다(본문은 그대로). 「그대로 둔다」·「파일이 사라졌다」 뒤에 같은 물음이 되풀이되지 않게.
    pub fn restamp(&mut self) {
        if let (Source::File, Some(p)) = (self.source, &self.path) {
            self.stamp = DiskStamp::of(p);
        }
    }

    /// 표식을 볼 파일(파일 문서만).
    pub fn stamp_path(&self) -> Option<&std::path::Path> {
        match self.source {
            Source::File => self.path.as_deref(),
            Source::New => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Document, Options};

    #[test]
    fn restamp_stops_disk_changed() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.md");
        std::fs::write(&p, "a").unwrap();
        let mut d = Document::open(&p, &Options::default()).unwrap();
        std::fs::write(&p, "changed!").unwrap();
        assert!(d.disk_changed());
        d.restamp();
        assert!(!d.disk_changed());
        assert_eq!(d.text(), "a", "본문은 그대로");
        assert_eq!(d.stamp_path(), Some(p.as_path()));
        assert_eq!(Document::new().stamp_path(), None);
    }
}
