//! Compact little-endian binary reader/writer with strict bounds checking.

use std::fmt;

use rts_sim::types::MapId;

/// Protocol encode/decode error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtoError {
    UnexpectedEof,
    InvalidOpcode(u8),
    InvalidEnumValue(&'static str, u8),
    UnknownMap(String),
    InvalidUtf8,
    LengthLimitExceeded(&'static str, usize, usize),
    InvalidFowRle(&'static str),
    BaseTickMismatch { expected: u32, got: u32 },
    TrailingBytes(usize),
    NonFiniteFloat,
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof => write!(f, "unexpected end of packet"),
            Self::InvalidOpcode(op) => write!(f, "invalid opcode 0x{op:02x}"),
            Self::InvalidEnumValue(name, v) => write!(f, "invalid {name} enum value {v}"),
            Self::UnknownMap(id) => write!(f, "unknown map {id:?}"),
            Self::InvalidUtf8 => write!(f, "invalid UTF-8 string"),
            Self::LengthLimitExceeded(field, got, max) => {
                write!(f, "{field} length {got} exceeds max {max}")
            }
            Self::InvalidFowRle(msg) => write!(f, "invalid FoW RLE stream: {msg}"),
            Self::BaseTickMismatch { expected, got } => {
                write!(
                    f,
                    "delta base_tick mismatch: expected {expected}, got {got}"
                )
            }
            Self::TrailingBytes(n) => write!(f, "{n} unexpected trailing bytes"),
            Self::NonFiniteFloat => write!(f, "NaN or infinite float"),
        }
    }
}

impl std::error::Error for ProtoError {}

/// Little-endian binary packet writer.
#[derive(Debug, Default)]
pub struct WireWriter {
    buf: Vec<u8>,
}

impl WireWriter {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    #[inline]
    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    #[inline]
    pub fn write_i8(&mut self, v: i8) {
        self.buf.push(v as u8);
    }

    #[inline]
    pub fn write_bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    #[inline]
    pub fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_i16(&mut self, v: i16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Writes a length-prefixed short UTF-8 string (`u8` len, truncated cleanly to <= 64 bytes).
    pub fn write_short_str(&mut self, s: &str) {
        let mut end = s.len().min(64);
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        let slice = &s.as_bytes()[..end];
        self.write_u8(slice.len() as u8);
        self.write_bytes(slice);
    }

    /// Writes a length-prefixed message UTF-8 string (`u16` len, truncated cleanly to <= 1024 bytes).
    pub fn write_msg_str(&mut self, s: &str) {
        let mut end = s.len().min(1024);
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        let slice = &s.as_bytes()[..end];
        self.write_u16(slice.len() as u16);
        self.write_bytes(slice);
    }

    /// Writes a `u32` length-prefixed byte blob.
    pub fn write_blob(&mut self, bytes: &[u8]) {
        self.write_u32(bytes.len() as u32);
        self.write_bytes(bytes);
    }

    /// Writes a `u16` count-prefixed list of `u32` entity IDs.
    pub fn write_u32_vec(&mut self, ids: &[u32]) {
        let len = ids.len().min(u16::MAX as usize);
        self.write_u16(len as u16);
        for &id in &ids[..len] {
            self.write_u32(id);
        }
    }
}

/// Little-endian binary packet reader with bounds validation.
pub struct WireReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> WireReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    #[inline]
    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    #[inline]
    pub fn ensure_eof(&self) -> Result<(), ProtoError> {
        let rem = self.remaining();
        if rem == 0 {
            Ok(())
        } else {
            Err(ProtoError::TrailingBytes(rem))
        }
    }

    #[inline]
    pub fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], ProtoError> {
        if self.remaining() < n {
            return Err(ProtoError::UnexpectedEof);
        }
        let slice = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    #[inline]
    pub fn read_u8(&mut self) -> Result<u8, ProtoError> {
        Ok(self.read_bytes(1)?[0])
    }

    #[inline]
    pub fn read_i8(&mut self) -> Result<i8, ProtoError> {
        Ok(self.read_u8()? as i8)
    }

    #[inline]
    pub fn read_bool(&mut self) -> Result<bool, ProtoError> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(ProtoError::InvalidEnumValue("bool", other)),
        }
    }

    #[inline]
    pub fn read_u16(&mut self) -> Result<u16, ProtoError> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    #[inline]
    pub fn read_i16(&mut self) -> Result<i16, ProtoError> {
        let b = self.read_bytes(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    #[inline]
    pub fn read_u32(&mut self) -> Result<u32, ProtoError> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    pub fn read_u64(&mut self) -> Result<u64, ProtoError> {
        let b = self.read_bytes(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    #[inline]
    /// Rejects NaN and infinity: `clamp` passes NaN through, so one would reach unit positions.
    pub fn read_f32(&mut self) -> Result<f32, ProtoError> {
        let b = self.read_bytes(4)?;
        let v = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if v.is_finite() {
            Ok(v)
        } else {
            Err(ProtoError::NonFiniteFloat)
        }
    }

    /// Reads a [`MapId::id`].
    pub fn read_map_id(&mut self) -> Result<MapId, ProtoError> {
        let id = self.read_short_str()?;
        MapId::from_id(&id).ok_or(ProtoError::UnknownMap(id))
    }

    pub fn read_short_str(&mut self) -> Result<String, ProtoError> {
        let len = self.read_u8()? as usize;
        if len > 64 {
            return Err(ProtoError::LengthLimitExceeded("short_str", len, 64));
        }
        let bytes = self.read_bytes(len)?;
        std::str::from_utf8(bytes)
            .map(ToOwned::to_owned)
            .map_err(|_| ProtoError::InvalidUtf8)
    }

    pub fn read_msg_str(&mut self) -> Result<String, ProtoError> {
        let len = self.read_u16()? as usize;
        if len > 1024 {
            return Err(ProtoError::LengthLimitExceeded("msg_str", len, 1024));
        }
        let bytes = self.read_bytes(len)?;
        std::str::from_utf8(bytes)
            .map(ToOwned::to_owned)
            .map_err(|_| ProtoError::InvalidUtf8)
    }

    pub fn read_blob(&mut self, max_len: usize) -> Result<Vec<u8>, ProtoError> {
        let len = self.read_u32()? as usize;
        if len > max_len {
            return Err(ProtoError::LengthLimitExceeded("blob", len, max_len));
        }
        Ok(self.read_bytes(len)?.to_vec())
    }

    pub fn read_u32_vec(&mut self, max_len: usize) -> Result<Vec<u32>, ProtoError> {
        let len = self.read_u16()? as usize;
        if len > max_len {
            return Err(ProtoError::LengthLimitExceeded("u32_vec", len, max_len));
        }
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push(self.read_u32()?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_f32_rejects_non_finite_values() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let bytes = bad.to_le_bytes();
            assert_eq!(
                WireReader::new(&bytes).read_f32(),
                Err(ProtoError::NonFiniteFloat)
            );
        }
    }
}
