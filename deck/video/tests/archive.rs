//! The master zip against its own bytes: a store-only archive the deck writes, parsed back by hand (the deck has no zip
//! reader), plus every refusal, each a sentence (#1225 unit 9).
//!
//! Set `DECK_VIDEO_KEEP_ZIP=<folder>` to keep the archive and its pictures there, for a run of Windows' Expand-Archive.
use deck_video::archive;
use std::path::{Path, PathBuf};

/// a picture with the PNG signature, as ffmpeg's sequence writes them
const A: &[u8] = b"\x89PNG\r\n\x1a\nfirst picture";
/// an empty file: a stored entry of no bytes is still a valid one
const C: &[u8] = b"";

fn b_bytes() -> Vec<u8> {
    (0..512u32).map(|i| (i % 256) as u8).collect()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("deck-video-archive-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// three pictures in a folder of their own: a, b and an empty c
fn pictures(dir: &Path) -> PathBuf {
    let folder = dir.join("seq");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.png"), A).unwrap();
    std::fs::write(folder.join("b.png"), b_bytes()).unwrap();
    std::fs::write(folder.join("c.png"), C).unwrap();
    folder
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// CRC-32 (IEEE), the same one a zip stores: written out here so the test owns its answer
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

struct Entry {
    name: String,
    method: u16,
    crc: u32,
    size: u32,
    at: u32,
}

/// The end record, the central directory and its entries, read straight from the bytes.
fn listing(zip: &[u8]) -> Vec<Entry> {
    assert!(zip.len() > 22, "{} bytes is no zip", zip.len());
    let eocd = zip.len() - 22;
    assert_eq!(&zip[eocd..eocd + 4], b"PK\x05\x06", "the end of central directory is the last record");
    assert_eq!(u16_at(zip, eocd + 20), 0, "no archive comment");
    let count = u16_at(zip, eocd + 10);
    assert_eq!(u16_at(zip, eocd + 8), count, "one disk");
    let size = u32_at(zip, eocd + 12) as usize;
    let mut at = u32_at(zip, eocd + 16) as usize;
    assert_eq!(at + size, eocd, "the directory ends where the end record begins");
    let mut entries = Vec::new();
    for _ in 0..count {
        assert_eq!(&zip[at..at + 4], b"PK\x01\x02", "a central directory entry");
        let name_len = u16_at(zip, at + 28) as usize;
        let extra = u16_at(zip, at + 30) as usize;
        let comment = u16_at(zip, at + 32) as usize;
        assert_eq!((u16_at(zip, at + 34), extra, comment), (0, 0, 0), "no extra fields, no comments");
        let name = String::from_utf8(zip[at + 46..at + 46 + name_len].to_vec()).unwrap();
        entries.push(Entry { name, method: u16_at(zip, at + 10), crc: u32_at(zip, at + 16), size: u32_at(zip, at + 24), at: u32_at(zip, at + 42) });
        at += 46 + name_len + extra + comment;
    }
    entries
}

/// One entry's stored bytes, checked against its local header.
fn stored<'a>(zip: &'a [u8], entry: &Entry) -> &'a [u8] {
    let at = entry.at as usize;
    assert_eq!(&zip[at..at + 4], b"PK\x03\x04", "a local file header at the entry's offset");
    assert_eq!(u16_at(zip, at + 6), 0x0800, "names are UTF-8");
    assert_eq!(u16_at(zip, at + 8), entry.method, "stored, not deflated");
    let name_len = u16_at(zip, at + 26) as usize;
    let extra = u16_at(zip, at + 28) as usize;
    assert_eq!((u32_at(zip, at + 14), u32_at(zip, at + 18), u32_at(zip, at + 22)), (entry.crc, entry.size, entry.size), "the local header agrees on CRC and sizes");
    let start = at + 30 + name_len + extra;
    &zip[start..start + entry.size as usize]
}

fn keep(zip: &Path, folder: &Path) {
    let Some(dir) = std::env::var_os("DECK_VIDEO_KEEP_ZIP") else { return };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(zip, dir.join("proof.zip")).unwrap();
    let into = dir.join("pictures");
    std::fs::create_dir_all(&into).unwrap();
    for entry in std::fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), into.join(entry.file_name())).unwrap();
    }
}

#[test]
fn the_zip_lists_and_holds_exactly_the_pictures_it_was_given() {
    let dir = scratch("roundtrip");
    let folder = pictures(&dir);
    let zip = dir.join("master.zip");
    assert_eq!(archive(&folder, &zip).unwrap(), 3);
    let bytes = std::fs::read(&zip).unwrap();

    let entries = listing(&bytes);
    assert_eq!(entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["a.png", "b.png", "c.png"], "sorted by name, at the archive's root");
    let want: [(&str, Vec<u8>); 3] = [("a.png", A.to_vec()), ("b.png", b_bytes()), ("c.png", C.to_vec())];
    for (entry, (_, picture)) in entries.iter().zip(&want) {
        assert_eq!(entry.size as usize, picture.len(), "{} size", entry.name);
        assert_eq!(entry.crc, crc32(picture), "{} CRC", entry.name);
        assert_eq!(stored(&bytes, entry), picture.as_slice(), "{} bytes", entry.name);
    }
    // the same folder twice makes the same bytes: one fixed date and one order
    let again = dir.join("again.zip");
    assert_eq!(archive(&folder, &again).unwrap(), 3);
    assert_eq!(std::fs::read(&again).unwrap(), bytes, "the same pictures make the same archive");
    keep(&zip, &folder);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn refusals_are_sentences_by_name() {
    let dir = scratch("refusals");
    let zip = dir.join("out.zip");
    let why = archive(&dir.join("nope"), &zip).unwrap_err();
    assert!(why.contains("There is no folder") && why.contains("nope"), "{why}");
    let file = dir.join("a-file");
    std::fs::write(&file, b"x").unwrap();
    let why = archive(&file, &zip).unwrap_err();
    assert!(why.contains("is a file, not a folder"), "{why}");
    let empty = dir.join("empty");
    std::fs::create_dir(&empty).unwrap();
    let why = archive(&empty, &zip).unwrap_err();
    assert!(why.contains("is empty"), "{why}");
    assert!(!zip.exists(), "a refusal makes no file");
    let folder = pictures(&dir);
    let deeper = folder.join("deeper");
    std::fs::create_dir(&deeper).unwrap();
    let why = archive(&folder, &zip).unwrap_err();
    assert!(why.contains("deeper") && why.contains("not a picture file"), "{why}");
    std::fs::remove_dir(&deeper).unwrap();
    assert_eq!(archive(&folder, &zip).unwrap(), 3);
    let why = archive(&folder, &zip).unwrap_err();
    assert!(why.contains("already exists"), "{why}");
    assert_eq!(listing(&std::fs::read(&zip).unwrap()).len(), 3, "the earlier archive is untouched");
    let _ = std::fs::remove_dir_all(dir);
}
