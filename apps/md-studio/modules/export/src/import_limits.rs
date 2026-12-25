//! 가져오기 그림 상한(2026-11-13, 유상 판매 전 보강): 문서 가져오기(HWPX·HWP 5·HWP 3.0·DOCX·PDF)와 그림 끌어 놓기가
//! 문서로 끌어오는 그림의 **개수·하나 크기·총 바이트**를 묶는다. zip 폭탄·그림 수천 장·수 GB 문서가 디스크와 메모리를 채우지 않게.
//!
//! - 상한을 넘은 그림은 **가져오기를 멈추지 않고 건너뛴다**(링크도 넣지 않는다). 건너뛴 수는 [`ImageBudget::skipped`] 로 세어
//!   부르는 쪽이 사용자에게 알린다.
//! - 크기는 **압축을 푼 뒤** 바이트로 잰다. 압축 항목은 선언 크기를 믿지 않고 [`ImageBudget::read_cap`] 에서 읽기를 끊는다
//!   (선언 크기가 상한을 넘으면 읽지도 않는다) — 압축 해제 크기 상한 [`MAX_UNPACKED_BYTES`].
//! - 같은 그림을 여러 번 부르는 문서는 한 번만 센다(각 가져오기가 저장한 그림을 기억한다).
//! - 상한은 정상 문서가 닿지 않을 만큼 넉넉하게 잡았다: 2,000장, 하나 100 MB, 합계 1 GB.

use std::io::Read;

/// 문서 하나에서 가져오는 그림 수 상한.
pub const MAX_IMAGES: usize = 2_000;
/// 그림 하나 상한(압축을 푼 바이트).
pub const MAX_IMAGE_BYTES: u64 = 100 << 20;
/// 문서 하나에서 가져오는 그림 바이트 합 상한.
pub const MAX_TOTAL_BYTES: u64 = 1 << 30;
/// 압축 항목(zip·deflate) 하나를 풀 때 읽는 상한 — 그림 하나 상한과 같다(그 이상 풀어 봐야 버린다).
pub const MAX_UNPACKED_BYTES: u64 = MAX_IMAGE_BYTES;

/// 상한 묶음(시험은 작은 값으로 경계를 본다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub count: usize,
    pub image_bytes: u64,
    pub total_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { count: MAX_IMAGES, image_bytes: MAX_IMAGE_BYTES, total_bytes: MAX_TOTAL_BYTES }
    }
}

#[cfg(test)]
thread_local! {
    /// 시험이 가져오기 함수 안의 상한을 작게 바꾼다([`with_test_limits`]).
    static TEST_LIMITS: std::cell::Cell<Option<Limits>> = const { std::cell::Cell::new(None) };
}

/// 시험: `f` 동안 이 스레드의 가져오기 상한을 `l` 로.
#[cfg(test)]
pub(crate) fn with_test_limits<R>(l: Limits, f: impl FnOnce() -> R) -> R {
    TEST_LIMITS.with(|c| c.set(Some(l)));
    let r = f();
    TEST_LIMITS.with(|c| c.set(None));
    r
}

/// 가져오기 하나가 쓰는 그림 몫.
#[derive(Debug, Default, Clone)]
pub struct ImageBudget {
    limits: Limits,
    count: usize,
    bytes: u64,
    skipped: usize,
}

impl ImageBudget {
    /// 기본 상한([`MAX_IMAGES`]·[`MAX_IMAGE_BYTES`]·[`MAX_TOTAL_BYTES`]).
    pub fn new() -> Self {
        #[cfg(test)]
        if let Some(l) = TEST_LIMITS.with(|c| c.get()) {
            return Self::with_limits(l);
        }
        Self::default()
    }

    pub fn with_limits(limits: Limits) -> Self {
        ImageBudget { limits, ..Default::default() }
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// 남은 총 바이트.
    pub fn remaining(&self) -> u64 {
        self.limits.total_bytes.saturating_sub(self.bytes)
    }

    /// 그림을 더 받을 수 있나(읽기 전에 본다 — 개수·총량이 찼으면 읽지 않고 건너뛴다).
    pub fn has_room(&self) -> bool {
        self.count < self.limits.count && self.remaining() > 0
    }

    /// 그림 하나를 읽을 때 끊을 자리(받을 수 있는 최대 + 1 — 넘었는지 알 수 있게).
    pub fn read_cap(&self) -> u64 {
        self.limits.image_bytes.min(self.remaining()).saturating_add(1)
    }

    /// `len` 바이트 그림이 들어가나(세지 않는다).
    pub fn fits(&self, len: u64) -> bool {
        self.has_room() && len <= self.limits.image_bytes && len <= self.remaining()
    }

    /// `len` 바이트 그림을 받는다 — 들어가면 세고 `true`, 아니면 건너뜀으로 세고 `false`. 빈 그림은 건너뛴다.
    pub fn admit(&mut self, len: u64) -> bool {
        if len > 0 && self.fits(len) {
            self.count += 1;
            self.bytes += len;
            true
        } else {
            self.skipped += 1;
            false
        }
    }

    /// 읽지도 않고 건너뛴 그림 하나(개수가 찼거나 선언 크기가 상한을 넘을 때).
    pub fn skip(&mut self) {
        self.skipped += 1;
    }

    /// 받은 그림 수.
    pub fn admitted(&self) -> usize {
        self.count
    }

    /// 받은 바이트 합.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// 상한 때문에 건너뛴 그림 수.
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    /// 읽기 하나를 상한까지만 읽는다. 상한을 넘으면 `None`(세지는 않는다 — 부르는 쪽이 [`Self::skip`]).
    pub fn read_limited(&self, r: impl Read) -> Option<Vec<u8>> {
        let cap = self.read_cap();
        let mut v = Vec::new();
        r.take(cap).read_to_end(&mut v).ok()?;
        if (v.len() as u64) >= cap { None } else { Some(v) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> ImageBudget {
        ImageBudget::with_limits(Limits { count: 3, image_bytes: 10, total_bytes: 25 })
    }

    #[test]
    fn admits_up_to_each_limit_and_counts_the_rest() {
        let mut b = small();
        // 경계: 하나 상한과 같은 크기는 받는다, 하나 넘으면 건너뛴다
        assert!(b.admit(10));
        assert!(!b.admit(11));
        assert!(b.admit(10));
        // 총량: 남은 5 바이트 — 6 은 건너뛰고 5 는 받는다
        assert!(!b.admit(6));
        assert!(b.admit(5));
        // 개수(3)가 찼다
        assert!(!b.has_room());
        assert!(!b.admit(1));
        assert_eq!((b.admitted(), b.bytes(), b.skipped()), (3, 25, 3));
    }

    #[test]
    fn count_limit_alone() {
        let mut b = ImageBudget::with_limits(Limits { count: 2, image_bytes: 100, total_bytes: 1000 });
        assert!(b.admit(1) && b.admit(1));
        assert!(!b.admit(1));
        b.skip();
        assert_eq!((b.admitted(), b.skipped()), (2, 2));
    }

    #[test]
    fn empty_image_is_skipped() {
        let mut b = small();
        assert!(!b.admit(0));
        assert_eq!(b.skipped(), 1);
    }

    #[test]
    fn read_limited_stops_at_the_cap() {
        let b = small();
        assert_eq!(b.read_limited(&[7u8; 10][..]), Some(vec![7u8; 10]));
        assert_eq!(b.read_limited(&[7u8; 11][..]), None);
        // 끝없는 읽기(압축 폭탄 흉내)도 상한 + 1 에서 멈춘다
        assert_eq!(b.read_limited(std::io::repeat(0)), None);
    }

    #[test]
    fn defaults_are_generous() {
        let b = ImageBudget::new();
        assert_eq!(b.limits(), Limits { count: MAX_IMAGES, image_bytes: MAX_IMAGE_BYTES, total_bytes: MAX_TOTAL_BYTES });
        assert!(b.fits(MAX_IMAGE_BYTES) && !b.fits(MAX_IMAGE_BYTES + 1));
    }
}
