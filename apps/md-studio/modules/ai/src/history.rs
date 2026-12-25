//! AI 채팅 대화 기록(원본 `LumiMD.AiChat` 의 `SCAIChatHistory` · `SCAIChatHistory.SQLite`, 9차 G).
//!
//! 원본 규칙 그대로 **SQLite 파일 하나**(`ai_conversations`·`ai_messages`)에 쌓는다:
//! - 대화는 **범위(scope)** 로 묶인다 — MDStudio 의 범위는 원본처럼 **활성 문서 경로**(저장하지 않은 문서는 빈 범위 하나를
//!   함께 쓴다, 원본 `ChatGetHistoryScope`). 목록은 그 범위의 대화만, 최근 갱신 순(원본 `GetConversations`, 기본 20개).
//! - 제목은 첫 질문 앞 50자(원본 `CONVERSATION_TITLE_LENGTH = 50`, 첫 줄만 — 줄바꿈이 목록을 깨지 않게).
//! - [`ChatStore::cleanup`]: 마지막 갱신 뒤 보존 기간(기본 30일, 원본 `DEFAULT_RETENTION_DAYS`)이 지난 대화와 **메시지 없는 빈
//!   대화**를 지운다(원본 `Initialize` → `Cleanup`). 0 이하면 기간으로는 지우지 않는다.
//! - 저장하는 것: 질문·답 글과 붙인 자료 **이름**(문서 글 자체는 넣지 않는다 — '지금 문서 보내기'로 보낸 본문·API 키·비밀은
//!   저장하지 않는다). 시각은 유닉스 초(원본은 `datetime('now','localtime')` 글 — 시간대가 바뀌어도 순서가 맞게 숫자로 둔다).
//! - 예전 판(8차까지)의 JSON 파일 폴더(`<id>.json`)는 [`ChatStore::import_json_dir`] 가 한 번만 빈 범위로 옮긴다(파일은 지우지 않음).
//!
//! 툴킷 독립 — 앱(`src/ai_chat.rs`)이 경로·범위·설정을 넘긴다.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};

/// 예전 JSON 대화 파일의 판.
pub const VERSION: u32 = 1;
/// 제목 길이(원본 `CONVERSATION_TITLE_LENGTH`).
pub const TITLE_CHARS: usize = 50;
/// 보존 기간 기본값(원본 `DEFAULT_RETENTION_DAYS`).
pub const DEFAULT_RETENTION_DAYS: u32 = 30;
/// 목록 기본 개수(원본 `GetConversations` 의 `ALimit = 20`).
pub const DEFAULT_LIMIT: usize = 20;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct SavedTurn {
    pub user: String,
    pub attached: Option<String>,
    pub answer: String,
}

/// 대화 하나(불러오기 결과·예전 JSON 파일 꼴).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Conversation {
    pub version: u32,
    pub id: String,
    pub title: String,
    /// 유닉스 초.
    pub created: i64,
    pub updated: i64,
    /// 답을 낸 모델(보기용).
    pub model: String,
    pub turns: Vec<SavedTurn>,
}

/// 목록 한 줄.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub id: i64,
    /// 범위(문서 경로, 빈 글 = 저장하지 않은 문서).
    pub scope: String,
    pub title: String,
    pub created: i64,
    pub updated: i64,
    /// 질문·답 쌍 수.
    pub turns: usize,
}

/// 첫 질문 첫 줄 앞 50자(넘으면 `…`).
pub fn title_from(question: &str) -> String {
    let line = question.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let mut t: String = line.chars().take(TITLE_CHARS).collect();
    if line.chars().count() > TITLE_CHARS {
        t.push('…');
    }
    t
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn err(e: rusqlite::Error) -> String {
    e.to_string()
}

/// 대화 기록 저장소(파일 하나). 부를 때마다 열어 써도 된다(연결은 가볍다).
pub struct ChatStore {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS ai_conversations (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  scope TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL,
  model TEXT NOT NULL DEFAULT '',
  created INTEGER NOT NULL,
  updated INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS ai_conversations_scope ON ai_conversations(scope, updated);
CREATE TABLE IF NOT EXISTS ai_messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  conversation_id INTEGER NOT NULL REFERENCES ai_conversations(id),
  role TEXT NOT NULL,
  content TEXT NOT NULL,
  attached TEXT,
  created INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS ai_messages_conv ON ai_messages(conversation_id, id);
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

impl ChatStore {
    /// 파일을 연다(없으면 폴더·파일·표를 만든다).
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let conn = Connection::open(path).map_err(err)?;
        Self::init(conn)
    }

    /// 메모리 저장소(시험용).
    pub fn open_in_memory() -> Result<Self, String> {
        Self::init(Connection::open_in_memory().map_err(err)?)
    }

    fn init(conn: Connection) -> Result<Self, String> {
        // 다른 MDStudio 창이 같은 파일을 쓰는 동안 잠깐 기다린다
        let _ = conn.busy_timeout(std::time::Duration::from_secs(3));
        conn.execute_batch(SCHEMA).map_err(err)?;
        Ok(Self { conn })
    }

    /// 새 대화(빈 대화 — 메시지가 없으면 [`cleanup`](Self::cleanup) 이 지운다). 새 id.
    pub fn create(&self, scope: &str, title: &str, model: &str) -> Result<i64, String> {
        let now = now_secs();
        self.conn
            .execute("INSERT INTO ai_conversations (scope, title, model, created, updated) VALUES (?1, ?2, ?3, ?4, ?4)", params![scope, title, model, now])
            .map_err(err)?;
        Ok(self.conn.last_insert_rowid())
    }

    /// 대화의 질문·답을 통째로 바꿔 쓴다(한 트랜잭션, 갱신 시각 = 지금). 없는 id 면 오류.
    pub fn save_turns(&mut self, id: i64, title: &str, model: &str, turns: &[SavedTurn]) -> Result<(), String> {
        let now = now_secs();
        let tx = self.conn.transaction().map_err(err)?;
        let n = tx.execute("UPDATE ai_conversations SET title = ?2, model = ?3, updated = ?4 WHERE id = ?1", params![id, title, model, now]).map_err(err)?;
        if n == 0 {
            return Err(format!("conversation {id} not found"));
        }
        tx.execute("DELETE FROM ai_messages WHERE conversation_id = ?1", params![id]).map_err(err)?;
        {
            let mut ins = tx.prepare("INSERT INTO ai_messages (conversation_id, role, content, attached, created) VALUES (?1, ?2, ?3, ?4, ?5)").map_err(err)?;
            for t in turns {
                ins.execute(params![id, "user", t.user, t.attached, now]).map_err(err)?;
                ins.execute(params![id, "assistant", t.answer, Option::<String>::None, now]).map_err(err)?;
            }
        }
        tx.commit().map_err(err)
    }

    /// 범위의 대화(`None` = 모든 범위)를 최근 갱신 순으로 `limit` 개.
    pub fn list(&self, scope: Option<&str>, limit: usize) -> Vec<Summary> {
        let sql = "SELECT c.id, c.scope, c.title, c.created, c.updated,
                          (SELECT COUNT(*) FROM ai_messages m WHERE m.conversation_id = c.id AND m.role = 'user')
                   FROM ai_conversations c
                   WHERE (?1 IS NULL OR c.scope = ?1)
                   ORDER BY c.updated DESC, c.id DESC LIMIT ?2";
        let Ok(mut st) = self.conn.prepare(sql) else { return Vec::new() };
        let rows = st.query_map(params![scope, limit as i64], |r| {
            Ok(Summary { id: r.get(0)?, scope: r.get(1)?, title: r.get(2)?, created: r.get(3)?, updated: r.get(4)?, turns: r.get::<_, i64>(5)? as usize })
        });
        rows.map(|it| it.flatten().collect()).unwrap_or_default()
    }

    /// 대화 하나(질문·답 쌍으로 묶는다 — 짝 없는 끝 질문은 빈 답).
    pub fn load(&self, id: i64) -> Result<Conversation, String> {
        let head = self
            .conn
            .query_row("SELECT title, model, created, updated FROM ai_conversations WHERE id = ?1", params![id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?))
            })
            .optional()
            .map_err(err)?
            .ok_or_else(|| format!("conversation {id} not found"))?;
        let mut st = self.conn.prepare("SELECT role, content, attached FROM ai_messages WHERE conversation_id = ?1 ORDER BY id").map_err(err)?;
        let msgs: Vec<(String, String, Option<String>)> =
            st.query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(err)?.flatten().collect();
        let mut turns: Vec<SavedTurn> = Vec::new();
        for (role, content, attached) in msgs {
            if role == "user" {
                turns.push(SavedTurn { user: content, attached, answer: String::new() });
            } else if let Some(last) = turns.last_mut().filter(|t| t.answer.is_empty()) {
                last.answer = content;
            } else {
                turns.push(SavedTurn { user: String::new(), attached: None, answer: content });
            }
        }
        Ok(Conversation { version: VERSION, id: id.to_string(), title: head.0, created: head.2, updated: head.3, model: head.1, turns })
    }

    /// 대화와 그 메시지를 지운다(없어도 성공).
    pub fn delete(&self, id: i64) -> Result<(), String> {
        self.conn.execute("DELETE FROM ai_messages WHERE conversation_id = ?1", params![id]).map_err(err)?;
        self.conn.execute("DELETE FROM ai_conversations WHERE id = ?1", params![id]).map_err(err)?;
        Ok(())
    }

    /// 보존 기간이 지난 대화와 빈 대화를 지운다. 지운 대화 수.
    pub fn cleanup(&self, retention_days: u32) -> usize {
        self.cleanup_at(retention_days, now_secs())
    }

    fn cleanup_at(&self, retention_days: u32, now: i64) -> usize {
        let mut n = 0;
        if retention_days > 0 {
            let cut = now - retention_days as i64 * 86_400;
            let _ = self.conn.execute("DELETE FROM ai_messages WHERE conversation_id IN (SELECT id FROM ai_conversations WHERE updated < ?1)", params![cut]);
            n += self.conn.execute("DELETE FROM ai_conversations WHERE updated < ?1", params![cut]).unwrap_or(0);
        }
        n += self.conn.execute("DELETE FROM ai_conversations WHERE id NOT IN (SELECT DISTINCT conversation_id FROM ai_messages)", []).unwrap_or(0);
        n
    }

    /// 모든 대화를 지운다(설정 「대화 기록 지우기」). 지운 수.
    pub fn clear(&self) -> usize {
        let _ = self.conn.execute("DELETE FROM ai_messages", []);
        self.conn.execute("DELETE FROM ai_conversations", []).unwrap_or(0)
    }

    /// 예전 판 JSON 대화 폴더를 빈 범위로 옮긴다 — 저장소마다 한 번만(`meta.json_imported`). 옮긴 수.
    pub fn import_json_dir(&mut self, dir: &Path) -> usize {
        let done: Option<String> = self.conn.query_row("SELECT value FROM meta WHERE key = 'json_imported'", [], |r| r.get(0)).optional().ok().flatten();
        if done.is_some() {
            return 0;
        }
        let mut n = 0;
        for path in json_files(dir) {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let Ok(c) = serde_json::from_str::<Conversation>(&text) else { continue };
            if c.version > VERSION || c.turns.is_empty() {
                continue;
            }
            let Ok(id) = self.create("", &c.title, &c.model) else { continue };
            if self.save_turns(id, &c.title, &c.model, &c.turns).is_ok() {
                let _ = self.conn.execute("UPDATE ai_conversations SET created = ?2, updated = ?3 WHERE id = ?1", params![id, c.created, c.updated]);
                n += 1;
            }
        }
        let _ = self.conn.execute("INSERT OR REPLACE INTO meta (key, value) VALUES ('json_imported', ?1)", params![n.to_string()]);
        n
    }
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(q: &str, a: &str) -> SavedTurn {
        SavedTurn { user: q.into(), attached: None, answer: a.into() }
    }

    #[test]
    fn scope_list_load_delete() {
        let mut s = ChatStore::open_in_memory().unwrap();
        let a = s.create("C:\\doc\\a.md", &title_from("첫 질문"), "m").unwrap();
        s.save_turns(a, "첫 질문", "m", &[SavedTurn { user: "첫 질문".into(), attached: Some("a.md".into()), answer: "답".into() }, turn("둘", "둘째 답")]).unwrap();
        let b = s.create("", "빈 범위", "").unwrap();
        s.save_turns(b, "빈 범위", "", &[turn("q", "r")]).unwrap();
        // 범위마다 따로
        assert_eq!(s.list(Some("C:\\doc\\a.md"), 20).iter().map(|x| x.id).collect::<Vec<_>>(), vec![a]);
        assert_eq!(s.list(Some(""), 20).iter().map(|x| x.id).collect::<Vec<_>>(), vec![b]);
        assert_eq!(s.list(None, 20).len(), 2);
        let l = s.list(Some("C:\\doc\\a.md"), 20);
        assert_eq!((l[0].turns, l[0].title.as_str()), (2, "첫 질문"));
        let c = s.load(a).unwrap();
        assert_eq!(c.turns.len(), 2);
        assert_eq!(c.turns[0].attached.as_deref(), Some("a.md"));
        assert_eq!(c.turns[1].answer, "둘째 답");
        // 바꿔 쓰기는 통째(쌓이지 않음)
        s.save_turns(a, "첫 질문", "m", &[turn("하나", "만")]).unwrap();
        assert_eq!(s.load(a).unwrap().turns.len(), 1);
        s.delete(a).unwrap();
        assert!(s.load(a).is_err());
        assert_eq!(s.list(None, 20).len(), 1);
        assert!(s.save_turns(a, "x", "", &[]).is_err(), "지운 대화에 쓰지 않는다");
    }

    #[test]
    fn cleanup_retention_and_empty() {
        let mut s = ChatStore::open_in_memory().unwrap();
        let old = s.create("", "old", "").unwrap();
        s.save_turns(old, "old", "", &[turn("q", "a")]).unwrap();
        let _empty = s.create("", "empty", "").unwrap();
        let fresh = s.create("", "fresh", "").unwrap();
        s.save_turns(fresh, "fresh", "", &[turn("q", "a")]).unwrap();
        let now = now_secs();
        s.conn.execute("UPDATE ai_conversations SET updated = ?1 WHERE id = ?2", params![now - 31 * 86_400, old]).unwrap();
        // 0일 = 기간으로는 지우지 않고 빈 대화만
        assert_eq!(s.cleanup_at(0, now), 1);
        assert_eq!(s.list(None, 20).len(), 2);
        assert_eq!(s.cleanup_at(30, now), 1);
        assert_eq!(s.list(None, 20).iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), vec!["fresh"]);
        assert_eq!(s.clear(), 1);
    }

    #[test]
    fn imports_old_json_once_and_titles() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("ai-chats");
        std::fs::create_dir_all(&d).unwrap();
        let c = Conversation { version: 1, id: "1000".into(), title: "옛 대화".into(), created: 5, updated: 9, model: "m".into(), turns: vec![turn("q", "a")] };
        std::fs::write(d.join("1000.json"), serde_json::to_string(&c).unwrap()).unwrap();
        std::fs::write(d.join("999.json"), "{ broken").unwrap();
        let mut s = ChatStore::open(&dir.path().join("h.db")).unwrap();
        assert_eq!(s.import_json_dir(&d), 1);
        assert_eq!(s.import_json_dir(&d), 0, "한 번만");
        let l = s.list(Some(""), 20);
        assert_eq!((l.len(), l[0].updated, l[0].title.as_str()), (1, 9, "옛 대화"));
        assert!(d.join("1000.json").exists(), "옛 파일은 지우지 않는다");
        // 다시 열어도 그대로(파일 저장소)
        drop(s);
        let s = ChatStore::open(&dir.path().join("h.db")).unwrap();
        assert_eq!(s.list(None, 20).len(), 1);
        assert_eq!(title_from("  \n첫 질문입니다\n둘째 줄"), "첫 질문입니다");
        assert_eq!(title_from(&"가".repeat(70)).chars().count(), TITLE_CHARS + 1);
    }
}
