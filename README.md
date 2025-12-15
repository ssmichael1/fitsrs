# fits2

`fits2` is a pure-Rust toolkit for working with Flexible Image Transport System (FITS) files. The
crate focuses on composable building blocks so you can parse headers, stream HDUs, and emit new
files without locking yourself into a single data model.

## Goals

- Ergonomic builders for emitting compliant headers and data blocks.
- Lazy decoding so large datasets stay on disk until accessed.
- Explicit typing via `Bitpix`, column schemas, and keyword enums to reduce runtime surprises.
- Optional helpers (`gzip`, `memmap`, `ndarray`) layered behind feature flags.

## Module overview

- `header`: 80-character cards, keyword/value handling, validation, and padding management.
- `hdu`: Primary, image, and table HDUs plus shared traits for header/data coupling.
- `parser`: Low-level tokenization from byte streams, checksum verification, and strictness modes.
- `writer`: Builders for serializing headers, data blocks, and alignment helpers.
- `io`: Buffers, compression shims, and memory-mapped file adapters.
- `data`: Bitpix typing, column descriptors, and row views for tables.
- `error`: Central error enumeration derived from `thiserror`.

## Status

This is only a skeleton right now. Upcoming work includes:

1. Implementing full header parsing/serialization.
2. Adding HDU iterators plus typed accessors.
3. Supporting binary table formats and vector columns.

Contributions, issue reports, and FITS edge-case examples are very welcome.
