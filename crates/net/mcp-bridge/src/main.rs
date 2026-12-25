//! `lumi-mcp-bridge`(배포 이름 `SQLStudio.MCP.exe`): stdio ↔ Streamable HTTP 다리.
//!
//! stdio 전송만 아는 MCP 클라이언트(Claude Desktop 의 `command` 설정 등)가 SQLStudio 의 MCP 서버에 붙게 한다.
//! 표준 입력의 JSON-RPC 한 줄마다 `POST /mcp`로 보내고, 응답(JSON 또는 SSE 이벤트)을 표준 출력에 한 줄씩 쓴다.
//!
//! - 대상은 `http://127.0.0.1[:포트]/…` 만 받는다(기본 `http://127.0.0.1:7700/mcp`). `localhost`·`[::1]` 은 받지 않는다 — 두 서버는
//!   127.0.0.1 에만 묶이는데 `localhost` 는 `::1` 로 풀릴 수 있고, 그 자리는 다른 로컬 프로세스가 잡을 수 있다(docs/93 재점검 4).
//! - 토큰: 환경 변수(`--token-env`, 기본 `SQLSTUDIO_MCP_TOKEN`)가 있으면 그것, 없으면 OS 키 저장소(서비스 `SQLStudio`,
//!   계정 `mcp-token`, 앱과 같은 사용자). 401 이면 키 저장소에서 다시 읽고 한 번 더 보낸다(앱에서 토큰을 재생성한 경우).
//! - 서버가 꺼져 있으면 요청마다 JSON-RPC 오류로 답한다(클라이언트가 멈추지 않게).
//! - 표준 출력에는 프로토콜 메시지만 쓴다. 진단은 표준 오류로. 토큰은 어디에도 쓰지 않는다.
//! - `--no-keyring`: 환경 변수만 읽고 키 저장소는 보지 않는다. SQLStudio AI 패널 에이전트 모드(docs/42)가 CLI 에게 이 다리를
//!   줄 때 쓴다 — 세션 토큰이 없거나 거절돼도 사용자 토큰(넓은 범위)으로 넘어가지 않게.
//! - `--keyring-only`: 키 저장소만 읽고 환경 변수는 보지 않는다(MDStudio 연결 조각 — 토큰을 환경 변수에 두지 않는다, docs/93).
//! - `--verify-server`(docs/93 M9): 토큰을 보내기 **전에** 서버 정체를 확인한다. 무작위 nonce 로 `GET /mcp-identity?nonce=…`(토큰 없음)
//!   → 서버가 `HMAC-SHA256(토큰, "lumi-mcp-identity-v2\n" + 리슨 주소 + "\n" + nonce)` 를 돌려주면 다리가 자기 토큰과 **자기가 접속하려는
//!   주소**(`127.0.0.1:<포트>`)로 검증(상수 시간)하고, 맞을 때만 `Authorization` 을 보낸다. 포트를 먼저 차지한 다른 프로세스는 토큰을
//!   모르니 증명을 만들지 못하고 토큰도 받지 못한다. 그 프로세스가 nonce 를 진짜 서버(다른 포트)로 중계해 받은 증명도 주소가 달라 맞지
//!   않는다(v1 은 주소가 글에 없어 통과했다 — 재점검 4). 판이 다른 옛 서버(v1)와는 맞지 않는다(토큰을 보내지 않는 쪽으로 실패). 확인은
//!   **요청마다** 한다 — 확인한 서버가 내려간 뒤 다른 프로세스가 포트를 잡아도 다음 요청의 토큰이 새지 않게. MDStudio 서버와
//!   SQLStudio `lumi-mcp` 서버 둘 다 이 주소가 있다(SQLStudio 는 사용자·에이전트 토큰마다 증명을 `proofs` 로 함께 주므로 어느 하나라도
//!   맞으면 된다). 이 주소가 없는 옛 판 서버에는 이 옵션을 쓰지 않는다.

mod dll_search;
mod http;
mod secret;

use std::sync::Arc;

use hyper::body::Incoming;
use hyper::{Method, Response};
use serde_json::{Value as J, json};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::sync::{Mutex, RwLock};

const DEFAULT_URL: &str = "http://127.0.0.1:7700/mcp";
const DEFAULT_SERVICE: &str = "MDStudio";
const DEFAULT_ACCOUNT: &str = "mcp-token";
const DEFAULT_TOKEN_ENV: &str = "MDSTUDIO_MCP_TOKEN";

#[derive(Clone, Debug)]
struct Options {
    url: String,
    service: String,
    account: String,
    token_env: String,
    /// 키 저장소를 보지 않는다(환경 변수만).
    no_keyring: bool,
    /// 환경 변수를 보지 않는다(키 저장소만).
    keyring_only: bool,
    /// 토큰을 보내기 전에 서버 정체를 확인한다(`/mcp-identity`).
    verify_server: bool,
}

/// 진단에 쓰는 자기 이름: 실행 파일 이름(`SQLStudio.MCP`·`MDStudio.MCP` — 같은 소스를 두 앱이 쓴다).
pub(crate) fn me() -> String {
    std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| "mcp-bridge".into())
}

fn usage() -> ! {
    eprintln!(
        "사용법: {} [--url {DEFAULT_URL}] [--keyring-service {DEFAULT_SERVICE}] \
         [--keyring-account {DEFAULT_ACCOUNT}] [--token-env {DEFAULT_TOKEN_ENV}] [--no-keyring | --keyring-only] [--verify-server]",
        me()
    );
    std::process::exit(2);
}

fn parse_args() -> Options {
    let mut o = Options {
        url: DEFAULT_URL.into(),
        service: DEFAULT_SERVICE.into(),
        account: DEFAULT_ACCOUNT.into(),
        token_env: DEFAULT_TOKEN_ENV.into(),
        no_keyring: false,
        keyring_only: false,
        verify_server: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| usage());
        match a.as_str() {
            "--url" => o.url = value(),
            "--keyring-service" => o.service = value(),
            "--keyring-account" => o.account = value(),
            "--token-env" => o.token_env = value(),
            "--no-keyring" => o.no_keyring = true,
            "--keyring-only" => o.keyring_only = true,
            "--verify-server" => o.verify_server = true,
            "-h" | "--help" => usage(),
            _ => usage(),
        }
    }
    if o.no_keyring && o.keyring_only {
        usage();
    }
    o
}

/// 정체 확인 증명 글 앞붙이(서버 `md_studio_mcp::IDENTITY_LABEL`·`lumi_mcp::IDENTITY_LABEL` 과 같은 값). v2 = 글에 리슨 주소가 든다.
const IDENTITY_LABEL: &str = "lumi-mcp-identity-v2\n";
/// 정체 확인 경로(서버 `md_studio_mcp::IDENTITY_PATH`).
const IDENTITY_PATH: &str = "/mcp-identity";

/// MCP 주소 → 다리가 접속할 서버 주소를 정규화한 글(`127.0.0.1:<포트>`, 포트가 없으면 80 을 적는다). 받는 꼴은
/// `http://127.0.0.1[:포트][/…]` 뿐이다 — `localhost`·`[::1]`·다른 호스트·`https`·사용자 정보(`a@`)·숫자가 아닌 포트는 `None`.
///
/// 이 글이 정체 확인 증명에 들어간다(서버는 자기가 리슨하는 주소로 계산한다 — `identity_listen`). 주소를 느슨하게 읽으면
/// (`http://127.0.0.1:80@evil.example/` 처럼 HTTP 클라이언트가 다르게 푸는 꼴) 판정한 곳과 접속하는 곳이 달라지므로 엄격하게 본다.
fn target_authority(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) if !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()) => (h, p.parse::<u16>().ok()?),
        Some(_) => return None,
        None => (authority, 80),
    };
    (host == "127.0.0.1").then(|| format!("127.0.0.1:{port}"))
}

/// 정체 확인 요청 경로. 접속하는 곳은 늘 [`target_authority`] 의 주소다.
fn identity_path(nonce: &str) -> String {
    format!("{IDENTITY_PATH}?nonce={nonce}")
}

/// 무작위 nonce(16진 64자, OS 난수).
fn new_nonce() -> Result<String, String> {
    use ring::rand::SecureRandom as _;
    let mut b = [0u8; 32];
    ring::rand::SystemRandom::new().fill(&mut b).map_err(|_| "no OS random source".to_string())?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

fn hex_bytes(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

/// 정체 확인 응답 몸통의 증명들: `proof` 하나 + `proofs` 배열(SQLStudio — 살아 있는 토큰마다). 많아도 앞 64개만 본다.
fn proofs_in(body: &str) -> Vec<String> {
    let Ok(j) = serde_json::from_str::<J>(body) else { return Vec::new() };
    let mut out: Vec<String> = j.get("proof").and_then(J::as_str).map(str::to_string).into_iter().collect();
    if let Some(list) = j.get("proofs").and_then(J::as_array) {
        out.extend(list.iter().filter_map(J::as_str).take(64).map(str::to_string));
    }
    out
}

/// 서버가 돌려준 증명이 이 토큰·**접속하려는 주소**(`authority`)·nonce 의 HMAC 인가(상수 시간 비교 — `ring::hmac::verify`).
/// 주소가 글에 들어 있어 다른 포트의 서버가 만든 증명(중계)은 맞지 않는다.
fn proof_ok(token: &str, authority: &str, nonce: &str, proof_hex: &str) -> bool {
    let Some(tag) = hex_bytes(proof_hex.trim()) else { return false };
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, token.as_bytes());
    ring::hmac::verify(&key, format!("{IDENTITY_LABEL}{authority}\n{nonce}").as_bytes(), &tag).is_ok()
}

fn read_token(o: &Options) -> Option<String> {
    if !o.keyring_only
        && let Ok(t) = std::env::var(&o.token_env)
        && !t.trim().is_empty()
    {
        return Some(t.trim().to_string());
    }
    if o.no_keyring {
        eprintln!("{}: 환경 변수 {}에 토큰이 없다(--no-keyring: 키 저장소는 보지 않는다)", me(), o.token_env);
        return None;
    }
    match secret::read(&o.service, &o.account) {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("{}: 키 저장소에서 토큰을 읽지 못함({}/{}): {e}", me(), o.service, o.account);
            None
        }
    }
}

struct Bridge {
    o: Options,
    /// 접속할 서버 주소(`127.0.0.1:<포트>` — [`target_authority`]). 정체 확인 주소와 증명 글에 쓴다.
    authority: String,
    /// MCP 요청 경로(`/mcp`).
    path: String,
    token: RwLock<Option<String>>,
    session: RwLock<Option<String>>,
    protocol: RwLock<Option<String>>,
    out: Mutex<tokio::io::Stdout>,
}

impl Bridge {
    /// 보낼 토큰과 그것을 보낼 연결. `--verify-server` 면 이 토큰으로 서버 정체를 확인한 뒤에만 돌려준다(확인 실패 = 오류, 토큰은
    /// 보내지 않는다).
    ///
    /// 확인은 **요청마다** 한다(docs/93 M9 후속): 한 번 확인한 결과를 기억하면, 앱이 닫힌 뒤 다른 프로세스가 같은 포트를 잡았을 때
    /// 다음 요청의 토큰이 그쪽으로 간다. 비용은 로컬 왕복 1회(+HMAC) — 확인 요청과 본 요청은 같은 연결로 간다
    /// (우리 서버는 keep-alive). 서버가 확인 응답 뒤 연결을 닫았을 때만 같은 주소로 다시 붙는다.
    async fn token_to_send(&self) -> Result<(String, http::Conn), String> {
        let token = self.token.read().await.clone().unwrap_or_default();
        if self.o.verify_server && token.is_empty() {
            return Err("no MCP token: open the app's MCP settings to create one".into());
        }
        let mut conn = http::Conn::open(&self.authority).await.map_err(|e| self.unreachable(&e))?;
        if self.o.verify_server {
            self.check_identity(&mut conn, &token).await?;
            if !conn.is_open().await {
                conn = http::Conn::open(&self.authority).await.map_err(|e| self.unreachable(&e))?;
            }
        }
        Ok((token, conn))
    }

    fn unreachable(&self, e: &str) -> String {
        format!("MCP server is not reachable at {} ({e}). Enable it in the app's MCP settings.", self.o.url)
    }

    /// 서버 정체 확인(토큰은 보내지 않는다).
    async fn check_identity(&self, conn: &mut http::Conn, token: &str) -> Result<(), String> {
        let nonce = new_nonce()?;
        // 머리와 몸통까지 합쳐 10초(포트를 쥔 다른 프로세스가 답하지 않고 잡아 두는 경우)
        let asked = tokio::time::timeout(std::time::Duration::from_secs(10), async {
            let resp = conn.send(Method::GET, &identity_path(&nonce), &[], String::new()).await?;
            let status = resp.status();
            Ok::<_, String>((status, http::text(resp).await?))
        });
        let (status, text) = asked.await.map_err(|_| self.unreachable("timed out"))?.map_err(|e| self.unreachable(&e))?;
        let refused = "the process listening on this port did not prove it knows the MCP token; the token was not sent \
                       (another program may be using the port, or the app and this bridge are different versions — \
                       check the port in the app's MCP settings and register the AI app again)";
        if !status.is_success() {
            eprintln!("{}: 정체 확인 실패(HTTP {status})", me());
            return Err(refused.into());
        }
        // 하나라도 맞으면(모두 본다 — 맞은 자리에 따라 일찍 끝나지 않게)
        let ok = proofs_in(&text).iter().fold(false, |acc, p| proof_ok(token, &self.authority, &nonce, p) | acc);
        if ok {
            Ok(())
        } else {
            eprintln!("{}: 정체 확인 실패(증명이 맞지 않음)", me());
            Err(refused.into())
        }
    }

    async fn write(&self, msg: &J) {
        let mut line = msg.to_string();
        line.push('\n');
        let mut out = self.out.lock().await;
        if out.write_all(line.as_bytes()).await.is_err() || out.flush().await.is_err() {
            std::process::exit(0); // 클라이언트가 떠났다
        }
    }

    /// 응답과 그 연결(몸통을 다 읽을 때까지 쥐고 있는다).
    async fn send(&self, body: &str) -> Result<(Response<Incoming>, http::Conn), String> {
        let (token, mut conn) = self.token_to_send().await?;
        let auth = format!("Bearer {token}");
        let (session, protocol) = (self.session.read().await.clone(), self.protocol.read().await.clone());
        let mut headers =
            vec![("Authorization", auth.as_str()), ("Content-Type", "application/json"), ("Accept", "application/json, text/event-stream")];
        if let Some(s) = &session {
            headers.push(("Mcp-Session-Id", s));
        }
        if let Some(v) = &protocol {
            headers.push(("MCP-Protocol-Version", v));
        }
        let resp = conn.send(Method::POST, &self.path, &headers, body.to_string()).await.map_err(|e| self.unreachable(&e))?;
        Ok((resp, conn))
    }

    /// 메시지 하나를 보내고 응답을 표준 출력으로 옮긴다.
    async fn relay(&self, line: String) {
        let msg: J = match serde_json::from_str(&line) {
            Ok(m) => m,
            Err(e) => {
                self.write(&json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": format!("parse error: {e}") } })).await;
                return;
            }
        };
        let id = msg.get("id").cloned().filter(|_| msg.get("method").is_some());
        let mut resp = self.send(&line).await;
        if matches!(&resp, Ok((r, _)) if r.status().as_u16() == 401) {
            // 앱에서 토큰을 재생성했을 수 있다: 다시 읽고 한 번 더(`--verify-server` 면 새 토큰으로 정체를 다시 확인한 뒤에만 — `send`)
            *self.token.write().await = read_token(&self.o);
            resp = self.send(&line).await;
        }
        let (resp, _conn) = match resp {
            Ok(r) => r,
            Err(m) => return self.fail(id, m).await,
        };
        if let Some(s) = resp.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()) {
            *self.session.write().await = Some(s.to_string());
        }
        let status = resp.status();
        let sse = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("text/event-stream"));
        if status.as_u16() == 202 || (status.is_success() && id.is_none() && !sse) {
            return; // 알림·응답의 접수
        }
        if !status.is_success() {
            let text = http::text(resp).await.unwrap_or_default();
            // 서버가 JSON-RPC 오류를 몸통에 담았으면 그대로
            if let Ok(j) = serde_json::from_str::<J>(&text)
                && j.get("jsonrpc").is_some()
            {
                return self.write(&j).await;
            }
            let hint = if status.as_u16() == 401 { " (token rejected: check MDStudio > Settings > MCP server)" } else { "" };
            return self.fail(id, format!("HTTP {status}{hint}: {}", text.trim())).await;
        }
        if sse {
            self.pump_sse(resp.into_body()).await;
        } else {
            match http::text(resp).await.map(|t| serde_json::from_str::<J>(&t)) {
                Ok(Ok(j)) => self.observe_and_write(&j).await,
                Ok(Err(e)) => self.fail(id, format!("bad JSON from server: {e}")).await,
                Err(e) => self.fail(id, format!("read error: {e}")).await,
            }
        }
    }

    async fn observe_and_write(&self, j: &J) {
        // 초기화 응답의 판을 이후 요청 머리에 싣는다
        if let Some(v) = j.pointer("/result/protocolVersion").and_then(J::as_str) {
            *self.protocol.write().await = Some(v.to_string());
        }
        self.write(j).await;
    }

    /// SSE 몸통에서 `data:` 이벤트를 꺼내 한 줄씩 쓴다(응답 하나에 알림이 앞설 수 있다).
    async fn pump_sse(&self, mut body: Incoming) {
        // 바이트로 모아 줄 단위로 푼다(조각 경계가 UTF-8 글자 중간일 수 있다)
        let mut buf: Vec<u8> = Vec::new();
        let mut data = String::new();
        loop {
            let chunk = match http::chunk(&mut body).await {
                Ok(Some(c)) => c,
                Ok(None) => break,
                Err(e) => {
                    eprintln!("{}: SSE 읽기 오류: {e}", me());
                    break;
                }
            };
            buf.extend_from_slice(&chunk);
            while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
                let raw: Vec<u8> = buf.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&raw);
                let line = line.trim_end_matches(['\r', '\n']);
                if line.is_empty() {
                    if !data.is_empty() {
                        if let Ok(j) = serde_json::from_str::<J>(&data) {
                            self.observe_and_write(&j).await;
                        }
                        data.clear();
                    }
                } else if let Some(d) = line.strip_prefix("data:") {
                    if !data.is_empty() {
                        data.push('\n');
                    }
                    data.push_str(d.strip_prefix(' ').unwrap_or(d));
                }
            }
        }
        if !data.is_empty()
            && let Ok(j) = serde_json::from_str::<J>(&data)
        {
            self.observe_and_write(&j).await;
        }
    }

    async fn fail(&self, id: Option<J>, message: String) {
        eprintln!("{}: {message}", me());
        if let Some(id) = id {
            self.write(&json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": message } })).await;
        }
    }

    /// 끝: 세션을 닫는다(있으면).
    async fn close(&self) {
        let Some(s) = self.session.read().await.clone() else {
            return;
        };
        // 정체를 확인한 토큰으로만(`--verify-server`)
        let Ok((token, mut conn)) = self.token_to_send().await else { return };
        let auth = format!("Bearer {token}");
        let headers = [("Authorization", auth.as_str()), ("Mcp-Session-Id", s.as_str())];
        let done = conn.send(Method::DELETE, &self.path, &headers, String::new());
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), done).await;
    }
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
pub(crate) async fn main() {
    // 무엇보다 먼저: 이후 DLL 동적 로딩은 System32 에서만(docs/93 재점검 10 — 이 다리는 AI 앱이 띄우는 프로세스다)
    dll_search::harden();
    let o = parse_args();
    let Some(authority) = target_authority(&o.url) else {
        eprintln!(
            "{}: http://127.0.0.1:<port>/… 주소만 받는다(localhost·[::1] 은 받지 않는다 — 서버는 127.0.0.1 에만 묶인다): {}",
            me(),
            o.url
        );
        std::process::exit(2);
    };
    let token = read_token(&o);
    let bridge = Arc::new(Bridge {
        path: http::path_of(&o.url),
        token: RwLock::new(token),
        session: RwLock::new(None),
        protocol: RwLock::new(None),
        out: Mutex::new(tokio::io::stdout()),
        authority,
        o,
    });
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut tasks = tokio::task::JoinSet::new();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        // 초기화는 세션 ID 를 받아야 하므로 끝날 때까지 기다린다. 나머지는 겹쳐 보낸다(긴 질의 중에도 취소 알림이 가게).
        let is_init = line.contains("\"initialize\"");
        let b = bridge.clone();
        if is_init {
            b.relay(line).await;
        } else {
            tasks.spawn(async move { b.relay(line).await });
        }
        while tasks.try_join_next().is_some() {}
    }
    while tasks.join_next().await.is_some() {}
    bridge.close().await;
}

#[cfg(test)]
mod tests {
    use super::{identity_path, new_nonce, proof_ok, proofs_in, target_authority};

    #[test]
    fn proofs_are_read_from_proof_and_proofs() {
        assert_eq!(proofs_in(r#"{"proof":"aa"}"#), vec!["aa"]);
        assert_eq!(proofs_in(r#"{"proof":"aa","proofs":["aa","bb",1]}"#), vec!["aa", "aa", "bb"]);
        assert!(proofs_in("not json").is_empty() && proofs_in("{}").is_empty());
    }

    /// docs/93 M9·재점검 4: 증명 검증 — 서버(`md_studio_mcp::identity_proof`)와 같은 계산(알려진 값, Python
    /// `hmac.new(b"token", b"lumi-mcp-identity-v2\n127.0.0.1:7710\n" + b"0"*32, sha256)` 으로 잼). 글에 접속 주소가 들어 있어
    /// 다른 포트의 서버가 만든 증명(중계)·옛 판(v1, 주소 없음) 증명은 맞지 않는다.
    #[test]
    fn identity_proof_is_checked_against_the_token_and_the_address() {
        let nonce = "0".repeat(32);
        let at = "127.0.0.1:7710";
        let good = "8980bd34296f355b3b22e59f48fbe89b1a56b19d66a26d18c8c858ecdc7de999";
        assert!(proof_ok("token", at, &nonce, good));
        assert!(proof_ok("token", at, &nonce, &good.to_ascii_uppercase()), "16진 대소문자");
        assert!(!proof_ok("other", at, &nonce, good), "다른 토큰");
        assert!(!proof_ok("token", at, &"1".repeat(32), good), "다른 nonce");
        assert!(!proof_ok("token", "127.0.0.1:7711", &nonce, good), "다른 포트(중계된 증명)");
        // 옛 판(v1: 앞붙이 + nonce) 서버의 증명은 맞지 않는다 — 토큰을 보내지 않는 쪽으로 실패한다
        let v1 = "552cb618d13efb4c2755b2d0694c1dca1b63ea94e3054a97e65ca2cd9b1c4509";
        assert!(!proof_ok("token", at, &nonce, v1), "v1 증명");
        for bad in ["", "zz", &good[..62], &format!("{good}00")] {
            assert!(!proof_ok("token", at, &nonce, bad), "{bad}");
        }
        let n = new_nonce().unwrap();
        assert!(n.len() == 64 && n.bytes().all(|b| b.is_ascii_hexdigit()) && n != new_nonce().unwrap());
        assert_eq!(identity_path("ab"), "/mcp-identity?nonce=ab");
    }

    /// 대상은 `http://127.0.0.1[:포트]` 만 — 정규화한 주소(포트 명시)를 돌려준다. `localhost`·`[::1]`(다른 프로세스가 잡을 수 있는
    /// 자리)·다른 호스트·https·사용자 정보·이상한 포트는 거절.
    #[test]
    fn only_ipv4_loopback_literal() {
        assert_eq!(target_authority("http://127.0.0.1:7700/mcp").as_deref(), Some("127.0.0.1:7700"));
        assert_eq!(target_authority("http://127.0.0.1:07710/mcp?x#y").as_deref(), Some("127.0.0.1:7710"), "포트는 수로 읽어 다시 적는다");
        assert_eq!(target_authority("http://127.0.0.1/mcp").as_deref(), Some("127.0.0.1:80"), "기본 포트를 적는다");
        assert_eq!(target_authority("http://127.0.0.1").as_deref(), Some("127.0.0.1:80"));
        for bad in [
            "http://localhost:7700/mcp",
            "http://LOCALHOST:7700/mcp",
            "http://[::1]:7700/mcp",
            "https://127.0.0.1:7700/mcp",
            "HTTP://127.0.0.1:7700/mcp",
            "http://10.0.0.5:7700/mcp",
            "http://localhost.evil.example/mcp",
            "http://127.0.0.1.evil.example:7700/mcp",
            "http://127.0.0.1:7700@evil.example/mcp",
            "http://user@127.0.0.1:7700/mcp",
            "http://127.0.0.1:/mcp",
            "http://127.0.0.1:99999/mcp",
            "http://127.0.0.1:77 10/mcp",
            "http://127.0.0.1:+80/mcp",
            "http://127.1:7700/mcp",
            "http://0x7f.0.0.1:7700/mcp",
            "http:///mcp",
            "127.0.0.1:7700",
            "",
        ] {
            assert_eq!(target_authority(bad), None, "{bad}");
        }
    }
}
