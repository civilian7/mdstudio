//! 표시 시간대(2026-10-28, 설정 `[grid] time_zone`, docs/24 '표시 시간대'). **표시 전용**이다 — 값·정렬·거르기·
//! 편집기 글·기본 복사·내보내기는 원본(UTC 절대 시각) 그대로다.
//!
//! - 시간대가 있는 값(`Value::DateTimeTz`, 드라이버가 UTC 로 정규화한 절대 시각)만 이 시간대의 벽시계 시각으로 보인다.
//! - 시간대가 없는 값(`DateTime`·`Date`)은 바꾸지 않는다(DB 가 준 그대로, 시간대 해석은 사용자 몫).
//! - 기본은 한국 표준시(KST, +09:00, [`KST_MINUTES`]). 그 밖에 UTC, 이 PC 시간대(`chrono::Local`, 서머타임 반영),
//!   고정 오프셋(`+hh:mm`·`-hh:mm`). IANA 이름(`Asia/Tokyo`)은 `chrono-tz`가 필요해 하지 않는다.
//! - 셀 편집에서 오프셋 없이 친 시각은 이 시간대로 읽는다([`crate::edit::parse_input_in`]).

use chrono::{DateTime, FixedOffset, Local, NaiveDateTime, Offset as _, TimeZone as _, Utc};

/// 한국 표준시 오프셋(분). 기본값은 이 한 곳에서 정한다.
pub const KST_MINUTES: i32 = 9 * 60;
/// 고정 오프셋 한도(분, ±18:00 — chrono `FixedOffset`과 같다).
pub const MAX_OFFSET_MINUTES: i32 = 18 * 60;

/// 시간대 있는 값을 보일 시간대.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimeZoneSetting {
    /// 한국 표준시(+09:00, 서머타임 없음). 기본.
    #[default]
    Kst,
    Utc,
    /// 이 PC 시간대(`chrono::Local`, 시각마다 서머타임 반영).
    Local,
    /// 고정 오프셋(분, 동쪽이 +).
    Fixed(i32),
}

/// 고정 오프셋 글 오류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffsetError {
    /// `+hh:mm`·`-hh:mm` 꼴이 아니다.
    Format,
    /// ±18:00 을 넘거나 분이 59 를 넘는다.
    Range,
}

impl OffsetError {
    /// 메시지 키 꼬리(앱 `settings.grid.tz_error.*`).
    pub fn key(self) -> &'static str {
        match self {
            OffsetError::Format => "format",
            OffsetError::Range => "range",
        }
    }
}

/// `+09:00`·`-03:30`·`+0530`·`+9` → 분. 부호는 꼭 써야 한다(`09:00`은 동·서가 모호하다). `Z`는 0.
pub fn parse_offset(text: &str) -> Result<i32, OffsetError> {
    let s = text.trim();
    if s.eq_ignore_ascii_case("z") {
        return Ok(0);
    }
    let (sign, rest) = match s.chars().next() {
        Some('+') => (1, &s[1..]),
        Some('-' | '\u{2212}') => (-1, &s[s.chars().next().map_or(1, char::len_utf8)..]),
        _ => return Err(OffsetError::Format),
    };
    let digits_only = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let (h, m) = match rest.split_once(':') {
        Some((h, m)) if digits_only(h) && h.len() <= 2 && digits_only(m) && m.len() == 2 => (h, m),
        None if digits_only(rest) && rest.len() <= 2 => (rest, "0"),
        None if digits_only(rest) && rest.len() == 4 => (&rest[..2], &rest[2..]),
        _ => return Err(OffsetError::Format),
    };
    let (h, m): (i32, i32) = (h.parse().map_err(|_| OffsetError::Format)?, m.parse().map_err(|_| OffsetError::Format)?);
    let total = h * 60 + m;
    if m > 59 || total > MAX_OFFSET_MINUTES {
        return Err(OffsetError::Range);
    }
    Ok(sign * total)
}

/// 분 → `+09:00` 꼴.
pub fn format_offset(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let a = minutes.unsigned_abs();
    format!("{sign}{:02}:{:02}", a / 60, a % 60)
}

fn fixed(minutes: i32) -> FixedOffset {
    FixedOffset::east_opt(minutes.clamp(-MAX_OFFSET_MINUTES, MAX_OFFSET_MINUTES) * 60).unwrap_or_else(|| Utc.fix())
}

impl TimeZoneSetting {
    /// 설정 글(`kst`·`utc`·`local`·`+05:30`) → 시간대. 모르는 글은 `None`(부른 쪽이 기본을 쓴다).
    pub fn parse(text: &str) -> Option<Self> {
        let s = text.trim();
        match s.to_ascii_lowercase().as_str() {
            "" | "kst" => Some(TimeZoneSetting::Kst),
            "utc" => Some(TimeZoneSetting::Utc),
            "local" => Some(TimeZoneSetting::Local),
            _ => parse_offset(s).ok().map(TimeZoneSetting::Fixed),
        }
    }

    /// 설정 글(`parse`의 반대).
    pub fn to_setting(self) -> String {
        match self {
            TimeZoneSetting::Kst => "kst".into(),
            TimeZoneSetting::Utc => "utc".into(),
            TimeZoneSetting::Local => "local".into(),
            TimeZoneSetting::Fixed(m) => format_offset(m),
        }
    }

    /// 이 절대 시각에서의 오프셋(이 PC 시간대는 그 시각의 서머타임을 따른다).
    pub fn offset_at(self, utc: DateTime<Utc>) -> FixedOffset {
        self.offset_at_with(utc, &|u| Local.offset_from_utc_datetime(&u.naive_utc()).fix())
    }

    /// `offset_at`, 이 PC 시간대 계산을 넣어 준다(시험).
    pub fn offset_at_with(self, utc: DateTime<Utc>, local: &dyn Fn(DateTime<Utc>) -> FixedOffset) -> FixedOffset {
        match self {
            TimeZoneSetting::Kst => fixed(KST_MINUTES),
            TimeZoneSetting::Utc => fixed(0),
            TimeZoneSetting::Local => local(utc),
            TimeZoneSetting::Fixed(m) => fixed(m),
        }
    }

    /// 절대 시각 → 이 시간대의 시각(오프셋 포함).
    pub fn to_display(self, utc: DateTime<Utc>) -> DateTime<FixedOffset> {
        utc.with_timezone(&self.offset_at(utc))
    }

    /// 이 시간대의 벽시계 시각(오프셋 없이) → 절대 시각. 이 PC 시간대에서 서머타임으로 없거나 두 번 있는 시각은
    /// 앞쪽(이른 시각)을 고르고, 없는 시각이면 `None`.
    pub fn from_local(self, local: NaiveDateTime) -> Option<DateTime<Utc>> {
        match self {
            TimeZoneSetting::Local => Local.from_local_datetime(&local).earliest().map(|d| d.with_timezone(&Utc)),
            _ => {
                let off = self.offset_at_with(Utc::now(), &|_| Utc.fix());
                off.from_local_datetime(&local).single().map(|d| d.with_timezone(&Utc))
            }
        }
    }
}

/// 시간대 있는 값의 기본 표기(셀·합계 줄·그룹 머리·거르기 목록): `2026-10-28 19:46:00 +09:00`(초 아래는 있을 때만).
pub fn default_text(utc: DateTime<Utc>, zone: TimeZoneSetting) -> String {
    zone.to_display(utc).format("%Y-%m-%d %H:%M:%S%.f %:z").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
    }

    #[test]
    fn utc_to_kst_crosses_midnight() {
        // 15:00 UTC = 다음 날 00:00 KST
        assert_eq!(default_text(utc(2026, 10, 28, 15, 0), TimeZoneSetting::Kst), "2026-10-29 00:00:00 +09:00");
        assert_eq!(default_text(utc(2026, 10, 28, 15, 0), TimeZoneSetting::Utc), "2026-10-28 15:00:00 +00:00");
        // 윤일 경계: 2024-02-28 15:00 UTC = 02-29 00:00 KST, 02-29 15:00 UTC = 03-01 KST
        assert_eq!(default_text(utc(2024, 2, 28, 15, 0), TimeZoneSetting::Kst), "2024-02-29 00:00:00 +09:00");
        assert_eq!(default_text(utc(2024, 2, 29, 15, 0), TimeZoneSetting::Kst), "2024-03-01 00:00:00 +09:00");
        // 음수 오프셋: 연을 거꾸로 넘는다
        assert_eq!(default_text(utc(2026, 1, 1, 2, 0), TimeZoneSetting::Fixed(-210)), "2025-12-31 22:30:00 -03:30");
        // 초 아래 자리
        let t = Utc.from_utc_datetime(&NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().and_hms_milli_opt(0, 0, 0, 250).unwrap());
        assert_eq!(default_text(t, TimeZoneSetting::Kst), "2026-01-01 09:00:00.250 +09:00");
    }

    #[test]
    fn local_uses_injected_clock() {
        // 서머타임 흉내: 3월부터 +02:00, 그 전 +01:00
        let local = |u: DateTime<Utc>| fixed(if u.naive_utc().date() >= NaiveDate::from_ymd_opt(2026, 3, 29).unwrap() { 120 } else { 60 });
        assert_eq!(TimeZoneSetting::Local.offset_at_with(utc(2026, 1, 1, 0, 0), &local), fixed(60));
        assert_eq!(TimeZoneSetting::Local.offset_at_with(utc(2026, 7, 1, 0, 0), &local), fixed(120));
        // 다른 시간대는 주입을 쓰지 않는다
        assert_eq!(TimeZoneSetting::Kst.offset_at_with(utc(2026, 7, 1, 0, 0), &local), fixed(540));
        // 실제 이 PC 시간대도 값은 낸다(오프셋은 PC 마다 다르다)
        let shown = TimeZoneSetting::Local.to_display(utc(2026, 7, 1, 0, 0));
        assert_eq!(shown.with_timezone(&Utc), utc(2026, 7, 1, 0, 0), "절대 시각은 그대로");
    }

    #[test]
    fn offsets_parse_and_reject() {
        assert_eq!(parse_offset("+09:00"), Ok(540));
        assert_eq!(parse_offset(" -03:30 "), Ok(-210));
        assert_eq!(parse_offset("+0530"), Ok(330));
        assert_eq!(parse_offset("+9"), Ok(540));
        assert_eq!(parse_offset("Z"), Ok(0));
        assert_eq!(parse_offset("-00:00"), Ok(0));
        assert_eq!(parse_offset("+18:00"), Ok(1080));
        assert_eq!(parse_offset("09:00"), Err(OffsetError::Format), "부호 없음");
        assert_eq!(parse_offset("+9:0"), Err(OffsetError::Format));
        assert_eq!(parse_offset("+abc"), Err(OffsetError::Format));
        assert_eq!(parse_offset(""), Err(OffsetError::Format));
        assert_eq!(parse_offset("+18:01"), Err(OffsetError::Range));
        assert_eq!(parse_offset("+09:60"), Err(OffsetError::Range));
        assert_eq!(format_offset(-210), "-03:30");
        assert_eq!(format_offset(0), "+00:00");
    }

    #[test]
    fn settings_round_trip() {
        for z in [TimeZoneSetting::Kst, TimeZoneSetting::Utc, TimeZoneSetting::Local, TimeZoneSetting::Fixed(330), TimeZoneSetting::Fixed(-480)] {
            assert_eq!(TimeZoneSetting::parse(&z.to_setting()), Some(z));
        }
        assert_eq!(TimeZoneSetting::parse(""), Some(TimeZoneSetting::Kst));
        assert_eq!(TimeZoneSetting::parse("Asia/Tokyo"), None);
        assert_eq!(TimeZoneSetting::default(), TimeZoneSetting::Kst);
    }

    #[test]
    fn local_wall_time_to_utc() {
        let wall = NaiveDate::from_ymd_opt(2026, 10, 29).unwrap().and_hms_opt(0, 0, 0).unwrap();
        assert_eq!(TimeZoneSetting::Kst.from_local(wall), Some(utc(2026, 10, 28, 15, 0)));
        assert_eq!(TimeZoneSetting::Utc.from_local(wall), Some(utc(2026, 10, 29, 0, 0)));
        assert_eq!(TimeZoneSetting::Fixed(-210).from_local(wall), Some(utc(2026, 10, 29, 3, 30)));
    }
}
