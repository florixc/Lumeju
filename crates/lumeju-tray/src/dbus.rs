//! Client D-Bus minimo in puro std: socket Unix, AUTH EXTERNAL, Hello,
//! chiamate di metodo e lettura dei segnali. Serve solo a fare da
//! StatusNotifierWatcher e a chiamare GetAll/Activate sugli Item.
//! Niente dipendenze: zbus non e' nel progetto e non serve per cosi' poco.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

#[derive(Clone, Debug)]
pub enum Value {
    Byte(u8),
    Bool(bool),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    Str(String),
    Obj(String),
    Array(Vec<Value>),
    Struct(Vec<Value>),
    Dict(Vec<(Value, Value)>),
    Variant(Box<Value>),
}

pub struct Cursor<'a> { b: &'a [u8], pos: usize }
impl<'a> Cursor<'a> {
    pub fn new(b: &'a [u8]) -> Self { Cursor { b, pos: 0 } }
    fn align(&mut self, n: usize) { let r = self.pos % n; if r != 0 { self.pos += n - r; } }
    pub fn u8(&mut self) -> u8 { let v = self.b[self.pos]; self.pos += 1; v }
    pub fn u32(&mut self) -> u32 { self.align(4); let v = u32::from_le_bytes(self.b[self.pos..self.pos + 4].try_into().unwrap()); self.pos += 4; v }
    pub fn i32(&mut self) -> i32 { self.u32() as i32 }
    pub fn u64(&mut self) -> u64 { self.align(8); let v = u64::from_le_bytes(self.b[self.pos..self.pos + 8].try_into().unwrap()); self.pos += 8; v }
    pub fn i64(&mut self) -> i64 { self.u64() as i64 }
    pub fn boolean(&mut self) -> bool { self.u32() != 0 }
    pub fn string(&mut self) -> String { let n = self.u32() as usize; let s = String::from_utf8_lossy(&self.b[self.pos..self.pos + n]).into_owned(); self.pos += n + 1; s }
    pub fn signature(&mut self) -> String { let n = self.u8() as usize; let s = String::from_utf8_lossy(&self.b[self.pos..self.pos + n]).into_owned(); self.pos += n + 1; s }
    pub fn value(&mut self, sig: &str) -> Value {
        let (v, rest) = parse_value(self, sig.as_bytes());
        let _ = rest; v
    }
}

fn parse_value<'a, 's>(c: &mut Cursor<'a>, sig: &'s [u8]) -> (Value, &'s [u8]) {
    // Restituisce (valore, resto della firma). Firma consumata: un solo tipo.
    match sig[0] {
        b'y' => (Value::Byte(c.u8()), &sig[1..]),
        b'b' => (Value::Bool(c.boolean()), &sig[1..]),
        b'i' => (Value::I32(c.i32()), &sig[1..]),
        b'u' => (Value::U32(c.u32()), &sig[1..]),
        b'x' => (Value::I64(c.i64()), &sig[1..]),
        b't' => (Value::U64(c.u64()), &sig[1..]),
        b's' | b'g' => (Value::Str(c.string()), &sig[1..]),
        b'o' => (Value::Obj(c.string()), &sig[1..]),
        b'v' => { let inner = c.signature(); let v = parse_value(c, inner.as_bytes()).0; (Value::Variant(Box::new(v)), &sig[1..]) }
        b'a' => {
            // tipo elemento = un solo tipo (puo' essere {..} o (..))
            let (elem_sig, rest) = single_type(&sig[1..]);
            c.align(4);
            let total = c.u32() as usize;
            let end = c.pos + total;
            let mut items = Vec::new();
            if elem_sig[0] == b'{' {
                while c.pos < end { let (k, _) = parse_value(c, &elem_sig[1..]); let (v, _) = parse_value(c, &elem_sig[1..].split(|&x| x == b'}').next().unwrap_or(&[]).to_vec().leak()); let _ = v; items.push(Value::Dict(vec![])); let _ = k; break; }
                // dict: gestito dal chiamante via parse_dict, qui non si arriva per i nostri tipi
                while c.pos < end { c.pos += 1; }
            } else {
                while c.pos < end { let (v, _) = parse_value(c, &elem_sig); items.push(v); }
            }
            (Value::Array(items), rest)
        }
        b'(' => {
            c.align(8);
            let mut fields = Vec::new(); let mut s = &sig[1..];
            while !s.is_empty() && s[0] != b')' { let (v, r) = parse_value(c, s); fields.push(v); s = r; }
            (Value::Struct(fields), &s[1..])
        }
        b'{' => {
            c.align(8);
            let (k, r1) = parse_value(c, &sig[1..]);
            let (v, r2) = parse_value(c, r1);
            // r2 inizia da '}'
            (Value::Dict(vec![(k, v)]), &r2[1..])
        }
        _ => (Value::Str(String::new()), &sig[1..]),
    }
}

fn single_type(sig: &[u8]) -> (Vec<u8>, &[u8]) {
    match sig[0] {
        b'a' => { let (inner, rest) = single_type(&sig[1..]); let mut v = vec![b'a']; v.extend(inner); (v, rest) }
        b'(' => { let mut depth = 0; let mut i = 0; loop { if sig[i] == b'(' { depth += 1; } if sig[i] == b')' { depth -= 1; if depth == 0 { break; } } i += 1; } (sig[..=i].to_vec(), &sig[i + 1..]) }
        b'{' => { let mut depth = 0; let mut i = 0; loop { if sig[i] == b'{' { depth += 1; } if sig[i] == b'}' { depth -= 1; if depth == 0 { break; } } i += 1; } (sig[..=i].to_vec(), &sig[i + 1..]) }
        _ => (vec![sig[0]], &sig[1..]),
    }
}

fn encode_value(out: &mut Vec<u8>, sig: &[u8], v: &Value) {
    // Solo i tipi che usiamo per le chiamate: stringhe, oggetti, u32, array di stringhe, dict string->variant.
    match sig[0] {
        b's' | b'o' => { let s = match v { Value::Str(s) | Value::Obj(s) => s.clone(), _ => String::new() }; align(out, 4); out.extend((s.len() as u32).to_le_bytes()); out.extend(s.as_bytes()); out.push(0); }
        b'u' => { align(out, 4); let n = match v { Value::U32(n) => *n, _ => 0 }; out.extend(n.to_le_bytes()); }
        b'i' => { align(out, 4); let n = match v { Value::I32(n) => *n, _ => 0 }; out.extend(n.to_le_bytes()); }
        b'b' => { align(out, 4); let n = match v { Value::Bool(b) => *b as u32, _ => 0 }; out.extend(n.to_le_bytes()); }
        b'v' => { let inner = match v { Value::Variant(inner) => inner.as_ref(), _ => v }; let isig = sig_of(inner); out.push(isig.len() as u8); out.extend(isig.as_bytes()); out.push(0); encode_value(out, isig.as_bytes(), inner); }
        b'a' => {
            let (elem, _) = single_type(&sig[1..]);
            let mut body = Vec::new();
            if let Value::Array(items) = v { for it in items { encode_value(&mut body, &elem, it); } }
            if elem[0] == b'{' { /* dict: non usato nelle chiamate */ }
            align(out, 4); out.extend((body.len() as u32).to_le_bytes()); out.extend(body);
        }
        _ => {}
    }
}

fn sig_of(v: &Value) -> &'static str {
    match v { Value::Byte(_) => "y", Value::Bool(_) => "b", Value::I32(_) => "i", Value::U32(_) => "u", Value::I64(_) => "x", Value::U64(_) => "t", Value::Str(_) => "s", Value::Obj(_) => "o", Value::Array(_) => "as", Value::Struct(_) => "(ii)", Value::Dict(_) => "a{sv}", Value::Variant(_) => "v" }
}
fn align(out: &mut Vec<u8>, n: usize) { while out.len() % n != 0 { out.push(0); } }

pub struct Msg { pub mtype: u8, pub sender: String, pub path: String, pub iface: String, pub member: String, pub signature: String, pub body: Vec<u8>, pub reply_serial: u32 }

pub struct Conn { pub stream: UnixStream, pub serial: u32, pub unique: String }
impl Conn {
    pub fn connect() -> Option<Conn> {
        let addr = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok()?;
        // "unix:path=/run/user/1000/bus,guid=..." -> prendi path=
        let path = addr.split(',').find_map(|p| p.strip_prefix("path="))?.to_string();
        let mut s = UnixStream::connect(path).ok()?;
        s.set_read_timeout(Some(Duration::from_millis(200))).ok();
        s.set_write_timeout(Some(Duration::from_secs(2))).ok();
        let uid = unsafe { libc_getuid() };
        let hex: String = format!("{uid}").bytes().map(|b| format!("{b:02x}")).collect();
        s.write_all(b"\0").ok()?;
        s.write_all(format!("AUTH EXTERNAL {hex}\r\n").as_bytes()).ok()?;
        let mut buf = [0u8; 512]; let n = s.read(&mut buf).ok()?;
        if !String::from_utf8_lossy(&buf[..n]).contains("OK") { return None; }
        s.write_all(b"BEGIN\r\n").ok()?;
        let mut c = Conn { stream: s, serial: 0, unique: String::new() };
        // Hello
        let reply = c.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", "", &[])?;
        if let Some(Value::Str(u)) = decode_body(&reply).first() { c.unique = u.clone(); }
        Some(c)
    }
    pub fn call(&mut self, dest: &str, path: &str, iface: &str, member: &str, sig: &str, args: &[Value]) -> Option<Msg> {
        self.serial += 1; let serial = self.serial;
        let mut body = Vec::new();
        for (i, a) in args.iter().enumerate() { let _ = i; encode_value(&mut body, sig.as_bytes().get(i..i + 1).unwrap_or(b"s"), a); }
        // Per semplicita': le chiamate che facciamo hanno al massimo 2 stringhe / u32, codificate una a una
        let _ = body;
        // Ricostruisci il body con la firma intera, tipo per tipo
        let mut body = Vec::new();
        let mut sigb = sig.as_bytes();
        for a in args { let (one, rest) = single_type(sigb); encode_value(&mut body, &one, a); sigb = rest; }
        let mut fields = Vec::new();
        let mut add = |code: u8, val: Value| { fields.push((code, val)); };
        add(1, Value::Obj(path.to_string()));
        add(2, Value::Str(iface.to_string()));
        add(3, Value::Str(member.to_string()));
        if !dest.is_empty() { add(6, Value::Str(dest.to_string())); }
        if !sig.is_empty() { add(8, Value::Str(sig.to_string())); }
        // header fields: array di struct (byte, variant)
        let mut fbody = Vec::new();
        for (code, val) in &fields {
            align(&mut fbody, 8); fbody.push(*code);
            let inner = val.clone();
            let isig = sig_of(&inner);
            fbody.push(isig.len() as u8); fbody.extend(isig.as_bytes()); fbody.push(0);
            encode_value(&mut fbody, isig.as_bytes(), &inner);
        }
        let mut msg = Vec::new();
        msg.push(b'l'); msg.push(1u8); msg.push(0u8); msg.push(1u8);
        msg.extend((body.len() as u32).to_le_bytes());
        msg.extend((serial).to_le_bytes());
        align(&mut msg, 4); msg.extend((fbody.len() as u32).to_le_bytes()); msg.extend(fbody);
        // body allineato a 8
        while msg.len() % 8 != 0 { msg.push(0); }
        msg.extend(&body);
        self.stream.write_all(&msg).ok()?;
        // leggi la risposta (salta eventuali segnali: li rimette il chiamante via read_msg)
        loop { let m = self.read_msg()?; if m.mtype == 2 || m.mtype == 3 { return Some(m); } }
    }
    pub fn call_noreply(&mut self, dest: &str, path: &str, iface: &str, member: &str, sig: &str, args: &[Value]) {
        self.serial += 1; let serial = self.serial;
        let mut body = Vec::new(); let mut sigb = sig.as_bytes();
        for a in args { let (one, rest) = single_type(sigb); encode_value(&mut body, &one, a); sigb = rest; }
        let mut fbody = Vec::new();
        for (code, val) in [(1u8, Value::Obj(path.to_string())), (2, Value::Str(iface.to_string())), (3, Value::Str(member.to_string())), (6, Value::Str(dest.to_string())), (8, Value::Str(sig.to_string()))] {
            align(&mut fbody, 8); fbody.push(code); let isig = sig_of(&val); fbody.push(isig.len() as u8); fbody.extend(isig.as_bytes()); fbody.push(0); encode_value(&mut fbody, isig.as_bytes(), &val);
        }
        let mut msg = Vec::new(); msg.push(b'l'); msg.push(1u8); msg.push(1u8); msg.push(1u8);
        msg.extend((body.len() as u32).to_le_bytes()); msg.extend(serial.to_le_bytes());
        align(&mut msg, 4); msg.extend((fbody.len() as u32).to_le_bytes()); msg.extend(fbody);
        while msg.len() % 8 != 0 { msg.push(0); }
        msg.extend(&body);
        let _ = self.stream.write_all(&msg);
    }
    pub fn read_msg(&mut self) -> Option<Msg> {
        let mut hdr = [0u8; 16]; self.stream.read_exact(&mut hdr).ok()?;
        if hdr[0] != b'l' { return None; }
        let mtype = hdr[1];
        let body_len = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
        let fields_len = u32::from_le_bytes(hdr[12..16].try_into().unwrap()) as usize;
        let mut rest = vec![0u8; fields_len + ((8 - (16 + fields_len) % 8) % 8) + body_len];
        self.stream.read_exact(&mut rest).ok()?;
        let mut c = Cursor::new(&rest);
        let mut sender = String::new(); let mut path = String::new(); let mut iface = String::new(); let mut member = String::new(); let mut signature = String::new(); let mut reply_serial = 0;
        while (c.pos as usize) < fields_len {
            c.align(8); let code = c.u8();
            let vsig = c.signature();
            let v = c.value(&vsig);
            match code { 1 => if let Value::Obj(s) = v { path = s; }, 2 => if let Value::Str(s) = v { iface = s; }, 3 => if let Value::Str(s) = v { member = s; }, 5 => if let Value::U32(n) = v { reply_serial = n; }, 6 => if let Value::Str(s) = v { let _ = s; }, 7 => if let Value::Str(s) = v { sender = s; }, 8 => if let Value::Str(s) = v { signature = s; }, _ => {} }
        }
        let body_start = fields_len + ((8 - (16 + fields_len) % 8) % 8);
        Some(Msg { mtype, sender, path, iface, member, signature, body: rest[body_start..].to_vec(), reply_serial })
    }
}

pub fn decode_body(m: &Msg) -> Vec<Value> {
    if m.signature.is_empty() { return Vec::new(); }
    let mut c = Cursor::new(&m.body); let mut out = Vec::new(); let mut sig = m.signature.as_bytes();
    while !sig.is_empty() { let (one, rest) = single_type(sig); out.push(c.value(std::str::from_utf8(&one).unwrap_or(""))); sig = rest; }
    out
}

extern "C" { fn getuid() -> u32; }
unsafe fn libc_getuid() -> u32 { getuid() }
