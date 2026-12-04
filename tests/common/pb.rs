//! Tiny protobuf encoder for tests.

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

pub fn enc_varint(field: u32, v: u64) -> Vec<u8> {
    let mut out = Vec::new();
    put_varint(&mut out, (field as u64) << 3);
    put_varint(&mut out, v);
    out
}

pub fn enc_bytes(field: u32, b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    put_varint(&mut out, ((field as u64) << 3) | 2);
    put_varint(&mut out, b.len() as u64);
    out.extend_from_slice(b);
    out
}
