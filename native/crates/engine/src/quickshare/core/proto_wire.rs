//! Bounded clean-room Protobuf v2 wire encoder and decoder.
//!
//! Avoids adding third-party protobuf/protoc build dependencies while enforcing
//! strict nesting depth and payload length bounds against malformed peers.

use std::fmt;

use super::types::MAX_FRAME_LEN;

pub const MAX_WIRE_DEPTH: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    UnexpectedEof,
    InvalidVarint,
    InvalidWireType(u8),
    InvalidFieldNumber,
    MaxDepthExceeded,
    LengthExceedsLimit,
    InvalidUtf8,
    MissingField(&'static str),
    InvalidValue(&'static str),
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof => write!(f, "unexpected end of protobuf input"),
            Self::InvalidVarint => write!(f, "invalid protobuf varint"),
            Self::InvalidWireType(w) => write!(f, "unsupported protobuf wire type {w}"),
            Self::InvalidFieldNumber => write!(f, "invalid protobuf field number 0"),
            Self::MaxDepthExceeded => write!(f, "protobuf nesting depth exceeds {MAX_WIRE_DEPTH}"),
            Self::LengthExceedsLimit => write!(f, "protobuf field length exceeds limit"),
            Self::InvalidUtf8 => write!(f, "invalid UTF-8 in protobuf string"),
            Self::MissingField(name) => write!(f, "missing required protobuf field `{name}`"),
            Self::InvalidValue(detail) => write!(f, "invalid protobuf field value: {detail}"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Encoder {
    buf: Vec<u8>,
}

impl Encoder {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    fn write_varint_raw(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.buf.push(((value as u8) & 0x7F) | 0x80);
            value >>= 7;
        }
        self.buf.push(value as u8);
    }

    fn write_tag(&mut self, field: u32, wire_type: u8) {
        let key = ((field as u64) << 3) | (wire_type as u64);
        self.write_varint_raw(key);
    }

    pub fn varint(&mut self, field: u32, value: u64) {
        self.write_tag(field, 0);
        self.write_varint_raw(value);
    }

    pub fn int32(&mut self, field: u32, value: i32) {
        self.varint(field, (value as i64) as u64);
    }

    pub fn int64(&mut self, field: u32, value: i64) {
        self.varint(field, value as u64);
    }

    pub fn uint32(&mut self, field: u32, value: u32) {
        self.varint(field, value as u64);
    }

    pub fn bool(&mut self, field: u32, value: bool) {
        self.varint(field, u64::from(value));
    }

    pub fn bytes(&mut self, field: u32, data: &[u8]) {
        self.write_tag(field, 2);
        self.write_varint_raw(data.len() as u64);
        self.buf.extend_from_slice(data);
    }

    pub fn string(&mut self, field: u32, text: &str) {
        self.bytes(field, text.as_bytes());
    }

    pub fn message(&mut self, field: u32, encoded: &[u8]) {
        self.bytes(field, encoded);
    }

    pub fn finish(self) -> Vec<u8> {
        self.buf
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldValue<'a> {
    Varint(u64),
    Fixed64(u64),
    Bytes(&'a [u8]),
    Fixed32(u32),
}

impl<'a> FieldValue<'a> {
    pub fn as_varint(self) -> Result<u64, WireError> {
        match self {
            Self::Varint(v) => Ok(v),
            _ => Err(WireError::InvalidValue("expected varint")),
        }
    }

    pub fn as_i32(self) -> Result<i32, WireError> {
        Ok(self.as_varint()? as i32)
    }

    pub fn as_i64(self) -> Result<i64, WireError> {
        Ok(self.as_varint()? as i64)
    }

    pub fn as_u32(self) -> Result<u32, WireError> {
        u32::try_from(self.as_varint()?).map_err(|_| WireError::InvalidValue("uint32 overflow"))
    }

    pub fn as_bool(self) -> Result<bool, WireError> {
        Ok(self.as_varint()? != 0)
    }

    pub fn as_bytes(self) -> Result<&'a [u8], WireError> {
        match self {
            Self::Bytes(b) => Ok(b),
            _ => Err(WireError::InvalidValue("expected length-delimited bytes")),
        }
    }

    pub fn as_str(self) -> Result<&'a str, WireError> {
        std::str::from_utf8(self.as_bytes()?).map_err(|_| WireError::InvalidUtf8)
    }
}

#[derive(Clone, Debug)]
pub struct Decoder<'a> {
    data: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> Decoder<'a> {
    pub fn new(data: &'a [u8]) -> Result<Self, WireError> {
        Self::with_depth(data, 0)
    }

    pub fn with_depth(data: &'a [u8], depth: usize) -> Result<Self, WireError> {
        if depth > MAX_WIRE_DEPTH {
            return Err(WireError::MaxDepthExceeded);
        }
        if data.len() > MAX_FRAME_LEN {
            return Err(WireError::LengthExceedsLimit);
        }
        Ok(Self {
            data,
            pos: 0,
            depth,
        })
    }

    pub fn nested(&self, bytes: &'a [u8]) -> Result<Self, WireError> {
        Self::with_depth(bytes, self.depth + 1)
    }

    pub fn depth(&self) -> usize {
        self.depth
    }

    fn read_varint(&mut self) -> Result<u64, WireError> {
        let mut result: u64 = 0;
        let mut shift: u32 = 0;
        for _ in 0..10 {
            let byte = *self.data.get(self.pos).ok_or(WireError::UnexpectedEof)?;
            self.pos += 1;
            if shift == 63 && byte > 1 {
                return Err(WireError::InvalidVarint);
            }
            result |= u64::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
        }
        Err(WireError::InvalidVarint)
    }

    fn read_slice(&mut self, len: usize) -> Result<&'a [u8], WireError> {
        if len > MAX_FRAME_LEN {
            return Err(WireError::LengthExceedsLimit);
        }
        let end = self.pos.checked_add(len).ok_or(WireError::UnexpectedEof)?;
        if end > self.data.len() {
            return Err(WireError::UnexpectedEof);
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    pub fn next_field(&mut self) -> Result<Option<(u32, FieldValue<'a>)>, WireError> {
        if self.pos >= self.data.len() {
            return Ok(None);
        }
        let key = self.read_varint()?;
        let wire_type = (key & 0x07) as u8;
        let field_u64 = key >> 3;
        if field_u64 == 0 || field_u64 > u64::from(u32::MAX) {
            return Err(WireError::InvalidFieldNumber);
        }
        let field = field_u64 as u32;
        let value = match wire_type {
            0 => FieldValue::Varint(self.read_varint()?),
            1 => {
                let b = self.read_slice(8)?;
                let arr: [u8; 8] = b.try_into().map_err(|_| WireError::UnexpectedEof)?;
                FieldValue::Fixed64(u64::from_le_bytes(arr))
            }
            2 => {
                let len_u64 = self.read_varint()?;
                let len = usize::try_from(len_u64).map_err(|_| WireError::LengthExceedsLimit)?;
                FieldValue::Bytes(self.read_slice(len)?)
            }
            5 => {
                let b = self.read_slice(4)?;
                let arr: [u8; 4] = b.try_into().map_err(|_| WireError::UnexpectedEof)?;
                FieldValue::Fixed32(u32::from_le_bytes(arr))
            }
            other => return Err(WireError::InvalidWireType(other)),
        };
        Ok(Some((field, value)))
    }

    pub fn decode_packed_varints(bytes: &'a [u8]) -> Result<Vec<u64>, WireError> {
        let mut dec = Self::new(bytes)?;
        let mut out = Vec::new();
        while dec.pos < dec.data.len() {
            out.push(dec.read_varint()?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_wire_codec_roundtrip_and_dos_guards() {
        let mut enc = Encoder::new();
        enc.int32(1, -42);
        enc.int64(2, -1_000_000_000_000);
        enc.string(3, "hallo");
        enc.bytes(4, &[0xDE, 0xAD]);
        enc.bool(5, true);
        let raw = enc.finish();

        let mut dec = Decoder::new(&raw).unwrap();
        assert_eq!(dec.next_field().unwrap().unwrap().1.as_i32().unwrap(), -42);
        assert_eq!(
            dec.next_field().unwrap().unwrap().1.as_i64().unwrap(),
            -1_000_000_000_000
        );
        assert_eq!(
            dec.next_field().unwrap().unwrap().1.as_str().unwrap(),
            "hallo"
        );
        assert_eq!(
            dec.next_field().unwrap().unwrap().1.as_bytes().unwrap(),
            &[0xDE, 0xAD]
        );
        assert!(dec.next_field().unwrap().unwrap().1.as_bool().unwrap());
        assert!(dec.next_field().unwrap().is_none());

        // Reject deprecated group wire type 3
        let mut group_dec = Decoder::new(&[(1 << 3) | 3]).unwrap();
        assert_eq!(group_dec.next_field(), Err(WireError::InvalidWireType(3)));

        // Reject field number 0
        let mut zero_dec = Decoder::new(&[0x00, 0x01]).unwrap();
        assert_eq!(zero_dec.next_field(), Err(WireError::InvalidFieldNumber));

        // Reject exceeding MAX_WIRE_DEPTH
        let mut d = Decoder::new(&[]).unwrap();
        for _ in 0..MAX_WIRE_DEPTH {
            d = d.nested(&[]).unwrap();
        }
        assert_eq!(d.nested(&[]).unwrap_err(), WireError::MaxDepthExceeded);

        // Reject truncated length-delimited field
        let mut trunc = Decoder::new(&[(1 << 3) | 2, 10, 1, 2]).unwrap();
        assert_eq!(trunc.next_field(), Err(WireError::UnexpectedEof));
    }
}
