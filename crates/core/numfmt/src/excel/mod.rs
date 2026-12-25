//! 엑셀 쪽 기반 타입: 날짜 일련번호, 셀 값과 오류, 숫자 텍스트 해석.
//!
//! gridcraft-core(커밋 `84acf62`)의 `date.rs`, `value.rs`, `parse.rs`를 가져왔다. serde 와 wasm 부분은 뺐다.
//! 셀 주소(`addr.rs`)는 가져오지 않았다.

pub mod date;
pub mod parse;
pub mod value;

pub use date::DateSystem;
pub use value::{Array, CellError, Value, compare, compare_numbers, compare_text, number_to_text, sort_compare};
