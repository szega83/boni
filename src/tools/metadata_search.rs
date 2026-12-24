//! Search image metadata for the text selected in the search dialog.

use super::Fields;
use std::path::Path;

fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    hay.windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

/// The parts of a picture file that hold each kind of metadata.
#[derive(Default)]
struct Sections {
    iptc: Vec<Vec<u8>>,
    exif: Vec<Vec<u8>>,
    comment: Vec<Vec<u8>>,
}

fn be16(b: &[u8]) -> usize {
    ((b[0] as usize) << 8) | b[1] as usize
}

/// The IPTC data (resource 0x0404) of a Photoshop APP13 segment, which holds many other resources too (paths, thumbnails).
fn iptc_resources(seg: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![];
    let mut pos = b"Photoshop 3.0\0".len();
    while pos + 12 <= seg.len() && &seg[pos..pos + 4] == b"8BIM" {
        let id = be16(&seg[pos + 4..]);
        let name_len = seg[pos + 6] as usize;
        // the name (with its length byte) is padded to an even size
        let mut at = pos + 7 + name_len + (1 + name_len) % 2;
        if at + 4 > seg.len() {
            break;
        }
        let size = u32::from_be_bytes([seg[at], seg[at + 1], seg[at + 2], seg[at + 3]]) as usize;
        at += 4;
        let end = at.saturating_add(size).min(seg.len());
        if id == 0x0404 {
            out.push(seg[at..end].to_vec());
        }
        pos = end + (size % 2);
    }
    out
}

/// JPEG: the marker segments before the picture data.
fn jpeg_sections(buf: &[u8]) -> Sections {
    let mut s = Sections::default();
    let mut pos = 2;
    while pos + 4 <= buf.len() && buf[pos] == 0xff {
        let marker = buf[pos + 1];
        if marker == 0xff {
            pos += 1; // fill byte
            continue;
        }
        if marker == 0xda || marker == 0xd9 {
            break;
        }
        if marker == 0x01 || marker == 0x00 || (0xd0..=0xd7).contains(&marker) {
            pos += 2;
            continue;
        }
        let len = be16(&buf[pos + 2..]);
        if len < 2 {
            break;
        }
        let end = (pos + 2 + len).min(buf.len());
        let seg = &buf[pos + 4..end.max(pos + 4)];
        match marker {
            0xe1 if seg.starts_with(b"Exif\0\0") => s.exif.push(seg.to_vec()),
            0xed if seg.starts_with(b"Photoshop 3.0") => s.iptc.extend(iptc_resources(seg)),
            0xfe => s.comment.push(seg.to_vec()),
            _ => {}
        }
        pos += 2 + len;
    }
    s
}

/// PNG: text chunks are the comments, eXIf is the EXIF data. They may come after the picture data, so the whole file is
/// walked chunk by chunk (jumping over the picture data without reading it). Only the chunks of the selected fields are
/// read, one at a time, and nothing is kept: the memory used does not depend on the size of the file.
fn png_has_text(f: &mut std::fs::File, text: &str, fields: Fields) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let mut pos = 8u64;
    for _ in 0..100_000 {
        let mut head = [0u8; 8];
        if f.seek(SeekFrom::Start(pos)).is_err() || f.read_exact(&mut head).is_err() {
            break;
        }
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
        let kind = &head[4..8];
        if kind == b"IEND" {
            break;
        }
        let wanted = (fields.exif && kind == b"eXIf")
            || (fields.comment && matches!(kind, b"tEXt" | b"iTXt" | b"zTXt"));
        if wanted && len <= (1 << 20) {
            let mut data = vec![0u8; len as usize];
            if f.read_exact(&mut data).is_err() {
                break;
            }
            if contains_text(&[data], text) {
                return true;
            }
        }
        pos += 8 + len + 4;
    }
    false
}

fn contains_text(parts: &[Vec<u8>], text: &str) -> bool {
    let needle = text.as_bytes();
    let utf16: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    parts
        .iter()
        .any(|p| contains_ci(p, needle) || contains_ci(p, &utf16))
}

pub(super) fn file_has_text(path: &Path, text: &str, fields: Fields) -> bool {
    use std::io::Read;
    // picture metadata (EXIF / IPTC / comments) sits at the start of the file (PNG text may also follow the picture data)
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut buf = vec![];
    if (&mut f).take(1 << 20).read_to_end(&mut buf).is_err() || !fields.any() {
        return false;
    }
    if buf.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return png_has_text(&mut f, text, fields);
    }
    if !buf.starts_with(&[0xff, 0xd8]) {
        // other formats (TIFF, WebP, ...) keep their metadata in structures that are not parsed: the start of the file
        // is searched whichever of the three kinds is selected
        return contains_text(&[buf], text);
    }
    let s = jpeg_sections(&buf);
    (fields.iptc && contains_text(&s.iptc, text))
        || (fields.exif && contains_text(&s.exif, text))
        || (fields.comment && contains_text(&s.comment, text))
}
