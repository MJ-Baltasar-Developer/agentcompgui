mod common;
use agentcompgui::core::protobuf::*;
use common::pb::*;

fn cat(parts: &[Vec<u8>]) -> Vec<u8> {
    parts.concat()
}

#[test]
fn walks_nested_usage() {
    let usage = cat(&[
        enc_varint(2, 2262),
        enc_varint(3, 1062),
        enc_varint(5, 22566),
        enc_varint(9, 971),
        enc_varint(10, 91),
    ]);
    let buf = enc_bytes(1, &cat(&[enc_bytes(4, &usage), enc_bytes(19, b"gemini-4-neon")]));
    let f = walk(&buf).unwrap();
    assert_eq!(get_u64(&f, "1.4.2"), Some(2262));
    assert_eq!(get_u64(&f, "1.4.5"), Some(22566));
    assert_eq!(get_str(&f, "1.19"), Some("gemini-4-neon".to_string()));
}

#[test]
fn reads_kv_map() {
    let entry = |k: &str, v: &str| enc_bytes(20, &cat(&[enc_bytes(1, k.as_bytes()), enc_bytes(2, v.as_bytes())]));
    let buf = enc_bytes(1, &cat(&[entry("last_step_index", "6"), entry("other", "x")]));
    let f = walk(&buf).unwrap();
    let m = get_map(&f, "1.20");
    assert_eq!(m[0], ("last_step_index".to_string(), "6".to_string()));
    assert_eq!(m[1], ("other".to_string(), "x".to_string()));
}

#[test]
fn truncated_input_returns_none() {
    let mut buf = enc_varint(1, u64::MAX);
    buf.truncate(buf.len() - 1);
    assert!(walk(&buf).is_none());
}

#[test]
fn garbage_does_not_panic() {
    let mut x: u32 = 12345;
    for len in 0..256usize {
        let buf: Vec<u8> = (0..len)
            .map(|_| {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                (x >> 24) as u8
            })
            .collect();
        let _ = walk(&buf);
    }
}

#[test]
fn max_varint_ok() {
    let f = walk(&enc_varint(7, u64::MAX)).unwrap();
    assert_eq!(get_u64(&f, "7"), Some(u64::MAX));
}
