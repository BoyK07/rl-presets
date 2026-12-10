use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

const MAGIC1: u32 = 0xF005_BA11;
const MAGIC2: u32 = 0x7FFF_FFFF;
const OBJHDR: u32 = 0xFFFF_FFFF;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prop {
    pub name: String,
    /// Fixed-array slot; 0 for ordinary properties.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub index: i32,
    /// Only kept when the on-disk size differs from the computed one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<i32>,
    pub value: Value,
}

fn is_zero(v: &i32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Bool(bool),
    Int(i32),
    Object(i32),
    QWord(u64),
    Float(f32),
    Str(Option<String>),
    Name(Option<String>),
    /// enum "None" means a raw byte, otherwise the value is an enum name.
    Byte { enum_name: String, byte: u8, text: Option<String> },
    Struct { name: String, body: StructBody },
    Array(Array),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StructBody {
    Props(Vec<Prop>),
    Raw(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Array {
    Empty,
    Raw { count: i32, bytes: Vec<u8> },
    Int(Vec<i32>),
    Byte(Vec<u8>),
    QWord(Vec<u64>),
    Str(Vec<Option<String>>),
    Struct(Vec<Vec<Prop>>),
    StructClass(Vec<(String, Vec<Prop>)>),
}

impl Array {
    pub fn len(&self) -> usize {
        match self {
            Array::Empty => 0,
            Array::Raw { count, .. } => *count as usize,
            Array::Int(v) => v.len(),
            Array::Byte(v) => v.len(),
            Array::QWord(v) => v.len(),
            Array::Str(v) => v.len(),
            Array::Struct(v) => v.len(),
            Array::StructClass(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    pub type_name: String,
    pub props: Vec<Prop>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Save {
    pub version: [i32; 3],
    pub root: Vec<Prop>,
    pub objects: Vec<Object>,
}

// ---------------------------------------------------------------- reading

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8], pos: usize) -> Self {
        Reader { b, pos }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.b.len()).ok_or_else(|| Error::parse("unexpected end of data"))?;
        let s = &self.b[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }

    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }

    /// Reads a length-prefixed string; null (length 0) is distinct from empty.
    fn str(&mut self) -> Result<Option<String>> {
        let start = self.pos;
        let n = self.i32()?;
        if n == 0 {
            return Ok(None);
        }
        let s = if n > 0 {
            let raw = self.take(n as usize)?;
            if raw[raw.len() - 1] != 0 {
                return Err(Error::parse("string is not nul-terminated"));
            }
            raw[..raw.len() - 1].iter().map(|b| *b as char).collect::<String>()
        } else {
            let units = n.unsigned_abs() as usize;
            let raw = self.take(units * 2)?;
            let u: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            if u[units - 1] != 0 {
                return Err(Error::parse("wide string is not nul-terminated"));
            }
            String::from_utf16(&u[..units - 1]).map_err(|_| Error::parse("invalid utf-16 string"))?
        };
        let mut check = Vec::new();
        enc_str(&mut check, Some(&s));
        if check != self.b[start..self.pos] {
            return Err(Error::parse("string is not canonically encoded"));
        }
        Ok(Some(s))
    }

    fn name(&mut self) -> Result<String> {
        self.str()?.ok_or_else(|| Error::parse("unexpected null string"))
    }
}

fn read_props(r: &mut Reader, end: Option<usize>) -> Result<Vec<Prop>> {
    let mut props = Vec::new();
    loop {
        let name = r.name()?;
        if name == "None" {
            return Ok(props);
        }
        props.push(read_prop(r, name)?);
        if end.is_some_and(|e| r.pos > e) {
            return Err(Error::parse("property list overruns its struct"));
        }
    }
}

fn read_prop(r: &mut Reader, name: String) -> Result<Prop> {
    let typ = r.name()?;
    let size = r.i32()?;
    let index = r.i32()?;
    let mut start = r.pos;
    let value = match typ.as_str() {
        "BoolProperty" => {
            let v = r.take(1)?[0];
            if v > 1 {
                return Err(Error::parse("bool byte is not 0 or 1"));
            }
            start = r.pos;
            Value::Bool(v == 1)
        }
        "IntProperty" => Value::Int(r.i32()?),
        "ObjectProperty" => Value::Object(r.i32()?),
        "QWordProperty" => Value::QWord(r.u64()?),
        "FloatProperty" => Value::Float(r.f32()?),
        "StrProperty" => Value::Str(r.str()?),
        "NameProperty" => Value::Name(r.str()?),
        "ByteProperty" => {
            let enum_name = r.name()?;
            start = r.pos;
            if enum_name == "None" {
                Value::Byte { enum_name, byte: r.take(1)?[0], text: None }
            } else {
                Value::Byte { enum_name, byte: 0, text: r.str()? }
            }
        }
        "StructProperty" => {
            let sname = r.name()?;
            start = r.pos;
            let sz = usize::try_from(size).map_err(|_| Error::parse("negative struct size"))?;
            let mut sub = Reader::new(r.b, r.pos);
            let body = match read_props(&mut sub, Some(start + sz)) {
                Ok(p) if sub.pos == start + sz => {
                    r.pos = sub.pos;
                    StructBody::Props(p)
                }
                _ => {
                    r.pos = start;
                    StructBody::Raw(r.take(sz)?.to_vec())
                }
            };
            Value::Struct { name: sname, body }
        }
        "ArrayProperty" => Value::Array(read_array(r, size)?),
        other => return Err(Error::parse(format!("unknown property type {other:?}"))),
    };
    let consumed = (r.pos - start) as i64;
    Ok(Prop { name, index, size: (consumed != size as i64).then_some(size), value })
}

fn read_array(r: &mut Reader, size: i32) -> Result<Array> {
    let start = r.pos;
    let n = r.i32()?;
    let size = usize::try_from(size).map_err(|_| Error::parse("negative array size"))?;
    if size < 4 || n < 0 {
        return Err(Error::parse("bad array header"));
    }
    let rest = size - 4;
    let body = r.take(rest)?;
    debug_assert_eq!(r.pos, start + size);
    let n = n as usize;
    if n == 0 {
        return Ok(if rest == 0 { Array::Empty } else { Array::Raw { count: 0, bytes: body.to_vec() } });
    }
    if rest == 4 * n {
        return Ok(Array::Int(body.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect()));
    }
    if rest == n {
        return Ok(Array::Byte(body.to_vec()));
    }
    if rest == 8 * n {
        return Ok(Array::QWord(body.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect()));
    }
    let try_class = || -> Result<Array> {
        let mut s = Reader::new(body, 0);
        let mut items = Vec::new();
        for _ in 0..n {
            let tn = s.name()?;
            if s.u32()? != OBJHDR {
                return Err(Error::parse("class header"));
            }
            items.push((tn, read_props(&mut s, None)?));
        }
        exact(s.pos, body.len())?;
        Ok(Array::StructClass(items))
    };
    let try_plain = || -> Result<Array> {
        let mut s = Reader::new(body, 0);
        let mut items = Vec::new();
        for _ in 0..n {
            items.push(read_props(&mut s, None)?);
        }
        exact(s.pos, body.len())?;
        Ok(Array::Struct(items))
    };
    let try_str = || -> Result<Array> {
        let mut s = Reader::new(body, 0);
        let mut items = Vec::new();
        for _ in 0..n {
            items.push(s.str()?);
        }
        exact(s.pos, body.len())?;
        Ok(Array::Str(items))
    };
    try_class().or_else(|_| try_plain()).or_else(|_| try_str()).or_else(|_| Ok(Array::Raw { count: n as i32, bytes: body.to_vec() }))
}

fn exact(pos: usize, len: usize) -> Result<()> {
    if pos == len {
        Ok(())
    } else {
        Err(Error::parse("length mismatch"))
    }
}

// ---------------------------------------------------------------- writing

pub fn enc_str(out: &mut Vec<u8>, s: Option<&str>) {
    match s {
        None => out.extend_from_slice(&0i32.to_le_bytes()),
        Some(s) if s.chars().any(|c| c as u32 > 0xFF) => {
            let units: Vec<u16> = s.encode_utf16().collect();
            out.extend_from_slice(&(-(units.len() as i32 + 1)).to_le_bytes());
            for u in units {
                out.extend_from_slice(&u.to_le_bytes());
            }
            out.extend_from_slice(&[0, 0]);
        }
        Some(s) => {
            out.extend_from_slice(&(s.chars().count() as i32 + 1).to_le_bytes());
            out.extend(s.chars().map(|c| c as u8));
            out.push(0);
        }
    }
}

pub fn write_props(out: &mut Vec<u8>, props: &[Prop]) {
    for p in props {
        write_prop(out, p);
    }
    enc_str(out, Some("None"));
}

fn write_prop(out: &mut Vec<u8>, p: &Prop) {
    let mut pre = Vec::new();
    let mut body = Vec::new();
    let (typ, size): (&str, usize) = match &p.value {
        Value::Bool(v) => {
            body.push(*v as u8);
            ("BoolProperty", 0)
        }
        Value::Int(v) => {
            body.extend_from_slice(&v.to_le_bytes());
            ("IntProperty", 4)
        }
        Value::Object(v) => {
            body.extend_from_slice(&v.to_le_bytes());
            ("ObjectProperty", 4)
        }
        Value::QWord(v) => {
            body.extend_from_slice(&v.to_le_bytes());
            ("QWordProperty", 8)
        }
        Value::Float(v) => {
            body.extend_from_slice(&v.to_le_bytes());
            ("FloatProperty", 4)
        }
        Value::Str(s) => {
            enc_str(&mut body, s.as_deref());
            ("StrProperty", body.len())
        }
        Value::Name(s) => {
            enc_str(&mut body, s.as_deref());
            ("NameProperty", body.len())
        }
        Value::Byte { enum_name, byte, text } => {
            enc_str(&mut pre, Some(enum_name));
            if enum_name == "None" {
                body.push(*byte);
            } else {
                enc_str(&mut body, text.as_deref());
            }
            ("ByteProperty", body.len())
        }
        Value::Struct { name, body: sb } => {
            enc_str(&mut pre, Some(name));
            match sb {
                StructBody::Props(props) => write_props(&mut body, props),
                StructBody::Raw(b) => body.extend_from_slice(b),
            }
            ("StructProperty", body.len())
        }
        Value::Array(a) => {
            write_array(&mut body, a);
            ("ArrayProperty", body.len())
        }
    };
    enc_str(out, Some(&p.name));
    enc_str(out, Some(typ));
    out.extend_from_slice(&p.size.unwrap_or(size as i32).to_le_bytes());
    out.extend_from_slice(&p.index.to_le_bytes());
    out.extend_from_slice(&pre);
    out.extend_from_slice(&body);
}

fn write_array(out: &mut Vec<u8>, a: &Array) {
    out.extend_from_slice(&(a.len() as i32).to_le_bytes());
    match a {
        Array::Empty => {}
        Array::Raw { bytes, .. } => out.extend_from_slice(bytes),
        Array::Int(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Array::Byte(v) => out.extend_from_slice(v),
        Array::QWord(v) => v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Array::Str(v) => v.iter().for_each(|s| enc_str(out, s.as_deref())),
        Array::Struct(v) => v.iter().for_each(|p| write_props(out, p)),
        Array::StructClass(v) => {
            for (class, props) in v {
                enc_str(out, Some(class));
                out.extend_from_slice(&OBJHDR.to_le_bytes());
                write_props(out, props);
            }
        }
    }
}

// ---------------------------------------------------------------- save file

impl Save {
    pub fn from_plain(p: &[u8]) -> Result<Save> {
        let mut r = Reader::new(p, 0);
        if (r.u32()?, r.u32()?) != (MAGIC1, MAGIC2) {
            return Err(Error::parse("bad magic"));
        }
        let version = [r.i32()?, r.i32()?, r.i32()?];
        let sl = r.u32()? as usize;
        if sl < 4 {
            return Err(Error::parse("bad save data length"));
        }
        let blob = r.take(sl - 4)?;
        let n = r.i32()?;
        let mut table = Vec::new();
        for _ in 0..n.max(0) {
            table.push((r.name()?, r.u32()?, r.u32()?));
        }
        if p[r.pos..].iter().any(|b| *b != 0) {
            return Err(Error::parse("non-zero padding"));
        }
        let mut br = Reader::new(blob, 0);
        if br.u32()? != OBJHDR {
            return Err(Error::parse("bad root header"));
        }
        let root = read_props(&mut br, None)?;
        let mut objects = Vec::with_capacity(table.len());
        for (i, (type_name, fp, idx)) in table.into_iter().enumerate() {
            if idx as usize != i || fp as usize != br.pos + 4 {
                return Err(Error::parse(format!("object {i} is not where the type table says")));
            }
            if br.u32()? != OBJHDR {
                return Err(Error::parse("bad object header"));
            }
            objects.push(Object { type_name, props: read_props(&mut br, None)? });
        }
        if br.pos != blob.len() {
            return Err(Error::parse("trailing bytes after last object"));
        }
        Ok(Save { version, root, objects })
    }

    pub fn to_plain(&self) -> Vec<u8> {
        let mut blob = OBJHDR.to_le_bytes().to_vec();
        write_props(&mut blob, &self.root);
        let mut table = Vec::new();
        for (i, o) in self.objects.iter().enumerate() {
            let fp = blob.len() as u32 + 4;
            blob.extend_from_slice(&OBJHDR.to_le_bytes());
            write_props(&mut blob, &o.props);
            enc_str(&mut table, Some(&o.type_name));
            table.extend_from_slice(&fp.to_le_bytes());
            table.extend_from_slice(&(i as u32).to_le_bytes());
        }
        let mut out = Vec::with_capacity(blob.len() + table.len() + 40);
        out.extend_from_slice(&MAGIC1.to_le_bytes());
        out.extend_from_slice(&MAGIC2.to_le_bytes());
        for v in self.version {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(blob.len() as u32 + 4).to_le_bytes());
        out.extend_from_slice(&blob);
        out.extend_from_slice(&(self.objects.len() as u32).to_le_bytes());
        out.extend_from_slice(&table);
        let pad = (16 - out.len() % 16) % 16;
        out.resize(out.len() + pad, 0);
        out
    }

    pub fn from_file_bytes(raw: &[u8]) -> Result<Save> {
        Save::from_plain(&super::crypto::decrypt_file(raw)?)
    }

    pub fn to_file_bytes(&self) -> Vec<u8> {
        super::crypto::encrypt_file(&self.to_plain())
    }
}
