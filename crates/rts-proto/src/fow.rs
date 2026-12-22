//! Compact Fog of War RLE encoding and incremental diff patches.

use serde::{Deserialize, Serialize};

use crate::codec::{ProtoError, WireReader, WireWriter};

/// Single contiguous run of changed FoW cells (7 bytes on wire).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FowPatchRun {
    pub start_idx: u32,
    pub len: u16,
    pub state: u8,
}

impl FowPatchRun {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u32(self.start_idx);
        w.write_u16(self.len);
        w.write_u8(self.state);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        let start_idx = r.read_u32()?;
        let len = r.read_u16()?;
        let state = r.read_u8()?;
        if state > 2 {
            return Err(ProtoError::InvalidEnumValue("FowState", state));
        }
        Ok(Self {
            start_idx,
            len,
            state,
        })
    }
}

/// Encodes a flat `FowState` byte grid (`0..=2`) into compact RLE bytes.
///
/// Format:
/// - `header: u8` = `(state << 6) | (extended << 5) | count_bits`
/// - Short run (`extended = 0`): `run_len = (header & 0x1F) + 1` (1..=32 cells in 1 byte)
/// - Extended run (`extended = 1`): next byte `lo: u8`; `run_len = (((header & 0x1F) << 8) | lo) + 1` (1..=8192 cells in 2 bytes)
pub fn encode_fow_rle(grid: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(grid.len() / 16 + 16);
    let mut i = 0;
    while i < grid.len() {
        let state = grid[i].min(2);
        let mut run_len = 1usize;
        while i + run_len < grid.len() && grid[i + run_len].min(2) == state && run_len < 8192 {
            run_len += 1;
        }
        let encoded_len = run_len - 1;
        if encoded_len < 32 {
            out.push((state << 6) | (encoded_len as u8));
        } else {
            let hi = ((encoded_len >> 8) & 0x1F) as u8;
            let lo = (encoded_len & 0xFF) as u8;
            out.push((state << 6) | 0x20 | hi);
            out.push(lo);
        }
        i += run_len;
    }
    out
}

/// Encodes a uniform `FowState` grid of `cell_count` identical cells into compact RLE bytes
/// without allocating the intermediate flat `Vec<u8>`.
pub fn encode_fow_rle_uniform(cell_count: usize, state: u8) -> Vec<u8> {
    let state = state.min(2);
    let mut out = Vec::with_capacity((cell_count / 8192 + 1) * 2);
    let mut rem = cell_count;
    while rem > 0 {
        let run_len = rem.min(8192);
        let encoded_len = run_len - 1;
        if encoded_len < 32 {
            out.push((state << 6) | (encoded_len as u8));
        } else {
            let hi = ((encoded_len >> 8) & 0x1F) as u8;
            let lo = (encoded_len & 0xFF) as u8;
            out.push((state << 6) | 0x20 | hi);
            out.push(lo);
        }
        rem -= run_len;
    }
    out
}

/// Decodes an RLE-encoded FoW stream into a flat grid of `expected_len` cells.
pub fn decode_fow_rle(rle: &[u8], expected_len: usize) -> Result<Vec<u8>, ProtoError> {
    let mut out = Vec::with_capacity(expected_len);
    let mut pos = 0;
    while pos < rle.len() {
        let header = rle[pos];
        pos += 1;
        let state = (header >> 6) & 0x03;
        if state > 2 {
            return Err(ProtoError::InvalidFowRle("state > 2"));
        }
        let extended = (header & 0x20) != 0;
        let run_len = if extended {
            if pos >= rle.len() {
                return Err(ProtoError::InvalidFowRle("truncated extended run"));
            }
            let lo = rle[pos] as usize;
            pos += 1;
            ((((header & 0x1F) as usize) << 8) | lo) + 1
        } else {
            (header & 0x1F) as usize + 1
        };
        if out.len() + run_len > expected_len {
            return Err(ProtoError::InvalidFowRle(
                "decoded length exceeds grid size",
            ));
        }
        out.resize(out.len() + run_len, state);
    }
    if out.len() != expected_len {
        return Err(ProtoError::InvalidFowRle(
            "decoded length shorter than grid size",
        ));
    }
    Ok(out)
}

/// Computes compact changed runs between `prev` and `curr` FoW grids.
///
/// Uses 8-byte (`u64`) word-wise fast-skipping over identical regions so scanning a
/// 384×384 (147 KB) grid where >99% of cells are unchanged finishes in ~15 µs.
pub fn compute_fow_patch(prev: &[u8], curr: &[u8]) -> Vec<FowPatchRun> {
    debug_assert_eq!(prev.len(), curr.len());
    let len = prev.len().min(curr.len());
    let mut runs = Vec::new();
    let mut i = 0;
    while i < len {
        // Fast-skip identical 8-byte chunks (if bytes are equal, `.min(2)` is also equal).
        while i + 8 <= len {
            let a = u64::from_ne_bytes(prev[i..i + 8].try_into().unwrap());
            let b = u64::from_ne_bytes(curr[i..i + 8].try_into().unwrap());
            if a == b {
                i += 8;
            } else {
                break;
            }
        }
        if i >= len {
            break;
        }
        let next_state = curr[i].min(2);
        if prev[i].min(2) != next_state {
            let start = i;
            let mut run_len = 1usize;
            while i + run_len < len
                && run_len < u16::MAX as usize
                && curr[i + run_len].min(2) == next_state
                && prev[i + run_len].min(2) != next_state
            {
                run_len += 1;
            }
            runs.push(FowPatchRun {
                start_idx: start as u32,
                len: run_len as u16,
                state: next_state,
            });
            i += run_len;
        } else {
            i += 1;
        }
    }
    runs
}

/// Applies incremental FoW patch runs in-place onto `grid`.
pub fn apply_fow_patch(grid: &mut [u8], patch: &[FowPatchRun]) -> Result<(), ProtoError> {
    for run in patch {
        if run.state > 2 {
            return Err(ProtoError::InvalidEnumValue("FowState", run.state));
        }
        let start = run.start_idx as usize;
        let end = start.saturating_add(run.len as usize);
        if end > grid.len() {
            return Err(ProtoError::InvalidFowRle("patch run out of bounds"));
        }
        grid[start..end].fill(run.state);
    }
    Ok(())
}
