//! Internal helpers shared across modules.

/// Pads `len` to the next multiple of `boundary`.
pub fn pad_len(len: usize, boundary: usize) -> usize {
    if len % boundary == 0 {
        len
    } else {
        len + (boundary - len % boundary)
    }
}
