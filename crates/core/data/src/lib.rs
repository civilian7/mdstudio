//! lumiStudio 데이터 모델.
//!
//! - [`Value`]: 셀 하나의 값. DB 파라미터와 조회 결과에 같이 쓴다.
//! - [`ColumnType`]: 열의 논리 타입. DB마다 다른 물리 타입을 이 타입으로 맞춘다(docs/11-data-access.md 4절).
//! - [`Dataset`]: 조회 결과. **열 지향**으로 저장해 그리드의 정렬, 필터, 합계(DataController)가 열 단위로 빠르게 돈다.
//!
//! 금액은 반드시 [`Decimal`]이다. 부동소수점은 금액에 쓰지 않는다.

mod dataset;
mod value;

pub use dataset::{Column, ColumnData, ColumnMeta, Dataset, DatasetBuilder};
pub use value::{ColumnType, Value};

pub use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
pub use rust_decimal::Decimal;
