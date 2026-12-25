//! 편집 오버레이: 원천 데이터는 그대로 두고 **원천 행 번호**를 키로 제출 전 변경을 겹쳐 둔다.
//!
//! - 고친 셀: `(원천 행, 열) → 새 값`. 원래 값과 같아지면 지운다(되돌림).
//! - 지운 행: 원천 행 번호 집합(줄 긋기·흐림).
//! - 새 행: 원천 뒤에 붙는 행. 번호는 `원천 행 수 + n`이고 **지워도 다른 새 행 번호가 바뀌지 않는다**
//!   (화면 순서·선택이 번호를 들고 있다). 셀은 값 또는 `DEFAULT`(DB 기본값, INSERT 에서 뺀다).
//!
//! 정렬은 원천 행만 하고 새 행은 늘 끝에 둔다([`crate::GridModel`]).

use std::collections::{BTreeMap, BTreeSet};

use lumi_data::Value;

/// 셀의 제출 전 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CellState {
    #[default]
    Clean,
    Edited,
    Inserted,
    Deleted,
}

/// 새 행 셀 값: 값 또는 DB 기본값.
#[derive(Clone, Debug, PartialEq)]
pub enum CellInput {
    Value(Value),
    /// `DEFAULT`: INSERT 에서 이 열을 빼 DB 기본값(자동 증가 포함)을 받는다.
    Default,
}

impl CellInput {
    /// 제출·복사용 값(DEFAULT 는 NULL).
    pub fn value(&self) -> Value {
        match self {
            CellInput::Value(v) => v.clone(),
            CellInput::Default => Value::Null,
        }
    }
}

/// 제출 전 변경.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditOverlay {
    edits: BTreeMap<(usize, usize), Value>,
    deleted: BTreeSet<usize>,
    /// 새 행 번호 → 셀(숨은 열 포함, 길이 = 열 수 + 숨은 열 수).
    inserted: BTreeMap<usize, Vec<CellInput>>,
    /// 다음 새 행 번호 오프셋(원천 행 수에 더한다).
    next_insert: usize,
}

impl EditOverlay {
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty() && self.deleted.is_empty() && self.inserted.is_empty()
    }

    /// 변경 건수: 고친 행 수 + 지운 행 수 + 새 행 수(지운 행의 셀 고침은 세지 않는다).
    pub fn change_count(&self) -> usize {
        self.modified_rows().len() + self.deleted.len() + self.inserted.len()
    }

    /// 셀을 고친 원천 행(지운 행 제외).
    pub fn modified_rows(&self) -> BTreeSet<usize> {
        self.edits.keys().map(|(r, _)| *r).filter(|r| !self.deleted.contains(r)).collect()
    }

    /// 원천 행 셀 값을 바꾼다. `original`과 같으면 고침을 지운다.
    pub fn set(&mut self, row: usize, col: usize, value: Value, original: &Value) {
        if &value == original {
            self.edits.remove(&(row, col));
        } else {
            self.edits.insert((row, col), value);
        }
    }

    /// 새 행 셀 값을 바꾼다.
    pub fn set_inserted(&mut self, row: usize, col: usize, input: CellInput) {
        if let Some(c) = self.inserted.get_mut(&row).and_then(|r| r.get_mut(col)) {
            *c = input;
        }
    }

    pub fn is_inserted(&self, row: usize) -> bool {
        self.inserted.contains_key(&row)
    }

    pub fn is_deleted(&self, row: usize) -> bool {
        self.deleted.contains(&row)
    }

    /// 행을 지운다. 새 행이면 바로 없앤다(`true`), 원천 행이면 지움 표시.
    pub fn delete_row(&mut self, row: usize) -> bool {
        if self.inserted.remove(&row).is_some() {
            return true;
        }
        self.deleted.insert(row);
        false
    }

    /// 새 행을 붙이고 그 번호를 돌려준다.
    pub fn insert_row(&mut self, source_rows: usize, cells: Vec<CellInput>) -> usize {
        let row = source_rows + self.next_insert;
        self.next_insert += 1;
        self.inserted.insert(row, cells);
        row
    }

    /// 새 행 번호들(붙인 순서).
    pub fn inserted_rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.inserted.keys().copied()
    }

    pub fn inserted_cells(&self, row: usize) -> Option<&[CellInput]> {
        self.inserted.get(&row).map(Vec::as_slice)
    }

    pub fn deleted_rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.deleted.iter().copied()
    }

    /// 원천 행의 고친 셀 `(열, 값)`.
    pub fn row_edits(&self, row: usize) -> impl Iterator<Item = (usize, &Value)> + '_ {
        self.edits.range((row, 0)..(row + 1, 0)).map(|((_, c), v)| (*c, v))
    }

    /// 원천 행 셀의 고친 값(있으면).
    pub fn edited(&self, row: usize, col: usize) -> Option<&Value> {
        self.edits.get(&(row, col))
    }

    pub fn state(&self, row: usize, col: usize) -> CellState {
        if self.inserted.contains_key(&row) {
            CellState::Inserted
        } else if self.deleted.contains(&row) {
            CellState::Deleted
        } else if self.edits.contains_key(&(row, col)) {
            CellState::Edited
        } else {
            CellState::Clean
        }
    }

    /// 셀 하나를 되돌린다(새 행 셀은 그대로).
    pub fn revert_cell(&mut self, row: usize, col: usize) {
        self.edits.remove(&(row, col));
    }

    /// 행 전체를 되돌린다: 지움 취소 + 고침 지우기, 새 행이면 없앤다.
    pub fn revert_row(&mut self, row: usize) {
        self.deleted.remove(&row);
        self.inserted.remove(&row);
        self.edits.retain(|(r, _), _| *r != row);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_keyed_by_source_row_and_stable_insert_ids() {
        let mut o = EditOverlay::default();
        assert!(o.is_empty());
        o.set(3, 1, Value::Int(5), &Value::Int(1));
        o.delete_row(4);
        let a = o.insert_row(10, vec![CellInput::Default, CellInput::Value(Value::Null)]);
        let b = o.insert_row(10, vec![CellInput::Default, CellInput::Default]);
        assert_eq!((a, b), (10, 11));
        o.set_inserted(a, 1, CellInput::Value("x".into()));
        assert_eq!(o.state(3, 1), CellState::Edited);
        assert_eq!(o.state(3, 0), CellState::Clean);
        assert_eq!(o.state(4, 0), CellState::Deleted);
        assert_eq!(o.state(11, 1), CellState::Inserted);
        assert_eq!(o.change_count(), 4);
        // 새 행을 지워도 다른 새 행 번호는 그대로
        assert!(o.delete_row(a));
        assert_eq!(o.inserted_rows().collect::<Vec<_>>(), vec![11]);
        assert_eq!(o.insert_row(10, vec![]), 12);
        // 원래 값으로 돌아오면 고침이 없어진다
        o.set(3, 1, Value::Int(1), &Value::Int(1));
        assert_eq!(o.state(3, 1), CellState::Clean);
        o.revert_row(4);
        assert_eq!(o.state(4, 0), CellState::Clean);
        o.clear();
        assert!(o.is_empty());
    }
}
