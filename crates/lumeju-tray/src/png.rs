//! Scrive un PNG RGBA con compressione "stored" (nessuna): basta per icone piccole,
//! senza dipendenze. Serve per le IconPixmap SNI (byte ARGB grezzi).

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 { let mut c = i; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; } table[i as usize] = c; }
    let mut crc = 0xFFFFFFFFu32;
    for &b in data { crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8); }
    crc ^ 0xFFFFFFFF
}
fn adler(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
    (b << 16) | a
}
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);
    let mut crc_data = Vec::new(); crc_data.extend(kind); crc_data.extend(data);
    out.extend(crc32(&crc_data).to_be_bytes());
}
/// `argb`: byte ARGB, riga per riga, larghezza `w`, altezza `h`. Restituisce i byte PNG.
pub fn encode_argb(w: u32, h: u32, argb: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    let stride = (w as usize) * 4;
    for y in 0..h as usize {
        raw.push(0u8); // filtro None
        for x in 0..w as usize {
            let i = y * stride + x * 4;
            raw.push(argb[i + 1]); // R
            raw.push(argb[i + 2]); // G
            raw.push(argb[i + 3]); // B
            raw.push(argb[i]);     // A
        }
    }
    // zlib: header 0x78 0x01 + blocchi stored + adler32
    let mut z = vec![0x78, 0x01];
    let mut off = 0;
    while off < raw.len() {
        let chunk_len = (raw.len() - off).min(65535);
        let last = if off + chunk_len >= raw.len() { 1u8 } else { 0 };
        z.push(last);
        z.extend((chunk_len as u16).to_le_bytes());
        z.extend((!chunk_len as u16).to_le_bytes());
        z.extend(&raw[off..off + chunk_len]);
        off += chunk_len;
    }
    if raw.is_empty() { z.push(1); z.extend(0u16.to_le_bytes()); z.extend(0xFFFFu16.to_le_bytes()); }
    z.extend(adler(&raw).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes()); ihdr.extend(h.to_be_bytes());
    ihdr.extend([8u8, 6, 0, 0, 0]); // 8 bit, RGBA
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
