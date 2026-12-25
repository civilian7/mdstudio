시험 전용(TEST ONLY) — 비밀이 아니다.

lumi-rest 의 https:// 프록시 단위 시험(src/tls_tests.rs)이 127.0.0.1 가짜 TLS 프록시에 쓰는
일회용 인증서·개인 키다. 운영 코드는 이 폴더를 읽지 않는다(시험만 include_bytes! 로 넣는다).
ca.key·other-ca.key 는 만들고 바로 지웠다(새 인증서가 필요하면 openssl 로 다시 만든다).

ca.crt          시험 루트 CA(시험이 #[cfg(test)] 신뢰 루트로만 넣는다)
proxy.*         ca 가 서명, SAN DNS:localhost, IP:127.0.0.1(가짜 프록시)
wrong-name.*    ca 가 서명, SAN DNS:other-host.invalid(이름 불일치 시험)
target.*        ca 가 서명, SAN IP:93.184.216.34(CONNECT 뒤 목적지 흉내)
untrusted.*     other-ca 가 서명(신뢰하지 않는 인증서 시험), other-ca.crt 는 신뢰 루트에 넣지 않는다
