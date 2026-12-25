//! 명령 팔레트 설정 `[palette]`: 정렬 방식(`sort`)과 최근 실행한 명령 ID(`recent`, 새것이 앞).
//!
//! 앱마다 설정 파일이 따로라 최근 목록도 앱별이다. 지워진(등록되지 않은) ID 는 보일 때 건너뛰고, 새로 실행하면 뒤로 밀려 사라진다.

use serde::{Deserialize, Deserializer, Serialize};

/// 최근 사용 목록 최대 길이.
pub const MAX_RECENT: usize = 8;

/// 팔레트 정렬 방식.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaletteSort {
    /// 추천: 입력이 있으면 일치도, 없으면 최근 사용 → 기능별 묶음.
    #[default]
    Recommended,
    /// 기능별: 메뉴(최상위 메뉴 이름) 묶음, 묶음 안은 메뉴 순서.
    Group,
    /// 이름순: 가나다/ABC 순 평평한 목록.
    Name,
}

impl PaletteSort {
    pub const ALL: [PaletteSort; 3] = [Self::Recommended, Self::Group, Self::Name];

    /// 다음(`step` = 1)·이전(-1) 방식(돌기).
    pub fn cycle(self, step: isize) -> Self {
        let i = Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as isize;
        Self::ALL[(i + step).rem_euclid(Self::ALL.len() as isize) as usize]
    }

    /// 문구 키 꼬리(`shell.palette.sort.<꼬리>`)·칩 선택자 꼬리.
    pub fn key(self) -> &'static str {
        match self {
            Self::Recommended => "recommended",
            Self::Group => "group",
            Self::Name => "name",
        }
    }
}

/// `[palette]` 절.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PalettePrefs {
    #[serde(deserialize_with = "lenient_sort", skip_serializing_if = "is_default_sort")]
    pub sort: PaletteSort,
    /// 최근 실행한 명령 ID(새것이 앞, 중복 없음, 최대 [`MAX_RECENT`]).
    #[serde(deserialize_with = "lenient_recent", skip_serializing_if = "Vec::is_empty")]
    pub recent: Vec<String>,
}

fn is_default_sort(s: &PaletteSort) -> bool {
    *s == PaletteSort::default()
}

impl PalettePrefs {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// 명령을 실행했다: 맨 앞으로(있던 자리는 지움), 최대 길이로 자른다.
    pub fn record(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        self.recent.retain(|r| r != id);
        self.recent.insert(0, id.to_string());
        self.recent.truncate(MAX_RECENT);
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Lenient<T> {
    Ok(T),
    Bad(serde::de::IgnoredAny),
}

impl<T> Lenient<T> {
    fn ok(self) -> Option<T> {
        match self {
            Lenient::Ok(v) => Some(v),
            Lenient::Bad(_) => None,
        }
    }
}

fn lenient_sort<'de, D: Deserializer<'de>>(d: D) -> Result<PaletteSort, D::Error> {
    Ok(Lenient::<PaletteSort>::deserialize(d)?.ok().unwrap_or_else(|| {
        log::warn!("설정 [palette] sort 값을 알 수 없어 기본값(recommended)으로 읽음");
        PaletteSort::default()
    }))
}

fn lenient_recent<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let Some(list) = Lenient::<Vec<Lenient<String>>>::deserialize(d)?.ok() else {
        log::warn!("설정 [palette] recent 형식이 맞지 않아 빈 목록으로 읽음");
        return Ok(Vec::new());
    };
    let mut out: Vec<String> = Vec::new();
    for id in list.into_iter().filter_map(Lenient::ok) {
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    out.truncate(MAX_RECENT);
    Ok(out)
}

/// `[palette]` 절 읽기(형식이 통째로 다르면 기본값).
pub(crate) fn lenient_prefs<'de, D: Deserializer<'de>>(d: D) -> Result<PalettePrefs, D::Error> {
    Ok(Lenient::<PalettePrefs>::deserialize(d)?.ok().unwrap_or_else(|| {
        log::warn!("설정 [palette] 형식이 맞지 않아 기본값으로 읽음");
        PalettePrefs::default()
    }))
}
