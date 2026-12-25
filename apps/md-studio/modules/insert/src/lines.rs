//! 글 ↔ 줄 위치(바이트). 줄바꿈은 LF(줄 끝 `\r`은 줄 글에서 뗀다).

/// 줄 시작 바이트 표.
pub struct LineIndex {
    starts: Vec<usize>,
}

/// 줄 끝 `\r` 하나를 뗀다.
pub fn trim_cr(s: &str) -> &str {
    s.strip_suffix('\r').unwrap_or(s)
}

impl LineIndex {
    pub fn new(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Self { starts }
    }

    pub fn count(&self) -> usize {
        self.starts.len()
    }

    /// 줄 글들(`\r` 뗌).
    pub fn lines<'a>(&self, text: &'a str) -> Vec<&'a str> {
        (0..self.count()).map(|i| trim_cr(&text[self.starts[i]..self.raw_end(text, i)])).collect()
    }

    /// 바이트 → 줄 번호.
    pub fn line_of(&self, byte: usize) -> usize {
        match self.starts.binary_search(&byte) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        }
    }

    pub fn line_start(&self, line: usize) -> usize {
        self.starts[line.min(self.starts.len() - 1)]
    }

    fn raw_end(&self, text: &str, line: usize) -> usize {
        self.starts.get(line + 1).map_or(text.len(), |s| s - 1)
    }

    /// 줄 끝(줄바꿈과 그 앞 `\r` 제외).
    pub fn line_end(&self, text: &str, line: usize) -> usize {
        let line = line.min(self.starts.len() - 1);
        let end = self.raw_end(text, line);
        if end > self.starts[line] && text.as_bytes()[end - 1] == b'\r' { end - 1 } else { end }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index() {
        let t = "ab\r\ncd\n";
        let i = LineIndex::new(t);
        assert_eq!(i.lines(t), vec!["ab", "cd", ""]);
        assert_eq!(i.line_of(5), 1);
        assert_eq!(i.line_end(t, 0), 2);
        assert_eq!(i.line_end(t, 1), 6);
        assert_eq!(i.line_of(7), 2);
    }
}
