//! One zip for a folder of pictures: the master of a PNG sequence, made by the deck itself (#1225 unit 9).
//!
//! Store-only by design: a PNG is compressed already, so a deflate pass costs time and saves nothing. Entries sit at the
//! archive's root under their own file name, sorted by name, with one fixed date, so the same folder makes the same bytes.
//! No ZIP64: the pictures together, and every offset in the archive, must fit a 32-bit number, and a folder over
//! 4 GiB - 1 is refused by name. A failed archive leaves no half-written file behind.
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

/// A zip without ZIP64 holds at most this many bytes of addresses and sizes: 4 GiB - 1.
const LIMIT: u64 = u32::MAX as u64;
/// the most entries such a zip can name
const ENTRIES: usize = u16::MAX as usize;
/// read in pieces, so a large picture never sits in memory whole
const PIECE: usize = 1 << 20;
/// the one date every entry carries (1980-01-01 00:00, the earliest a zip can write), so a rerun gives the same bytes
const DATE: u16 = 0x0021;
const TIME: u16 = 0;

/// Writes a store-only zip of the files at `folder`'s root to `file`, sorted by name, and answers how many entries it
/// holds. Every refusal is a sentence by name; on any failure the half-written zip is removed.
pub fn archive(folder: &Path, file: &Path) -> Result<usize, String> {
    if file.exists() {
        return Err(format!("The master zip {} already exists; a new render takes a new name.", file.display()));
    }
    let pictures = pictures(folder)?;
    match write(&pictures, file) {
        Ok(count) => Ok(count),
        Err(why) => {
            let _ = fs::remove_file(file);
            Err(why)
        }
    }
}

/// One file to store: its path, the name it takes at the archive's root, and what its bytes came to.
struct Picture {
    path: PathBuf,
    name: String,
    crc: u32,
    size: u64,
}

/// The folder's files, sorted by name, read through once for their CRC and size; refusals for a missing folder, a file
/// where the folder should be, an empty folder, a file whose name is not UTF-8, something deeper than a file, and a
/// total over the ZIP64 limit.
fn pictures(folder: &Path) -> Result<Vec<Picture>, String> {
    let meta = fs::metadata(folder).map_err(|_| format!("There is no folder at {} to zip.", folder.display()))?;
    if !meta.is_dir() {
        return Err(format!("{} is a file, not a folder to zip.", folder.display()));
    }
    let mut found = Vec::new();
    let listing = fs::read_dir(folder).map_err(|e| format!("Cannot read the folder {}: {e}", folder.display()))?;
    for entry in listing {
        let entry = entry.map_err(|e| format!("Cannot read the folder {}: {e}", folder.display()))?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        if !kind.is_file() {
            return Err(format!("{} holds {}, which is not a picture file; a master zip holds one folder of pictures, nothing deeper.", folder.display(), entry.file_name().to_string_lossy()));
        }
        let name = entry.file_name().to_str().ok_or_else(|| format!("{} has a name that is not UTF-8; a zip entry needs one.", path.display()))?.to_string();
        found.push(Picture { path, name, crc: 0, size: 0 });
    }
    if found.is_empty() {
        return Err(format!("The folder {} is empty, so there is no picture to zip.", folder.display()));
    }
    if found.len() > ENTRIES {
        return Err(format!("The folder {} holds {} files; a zip without ZIP64 names at most {ENTRIES}.", folder.display(), found.len()));
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    let mut total: u64 = 0;
    for picture in &mut found {
        let (crc, size) = crc_and_size(&picture.path)?;
        picture.crc = crc;
        picture.size = size;
        total = total.saturating_add(size);
    }
    room(total)?;
    Ok(found)
}

/// Refuses a total the archive cannot address.
fn room(total: u64) -> Result<(), String> {
    if total > LIMIT {
        return Err(format!("The pictures add up to {total} bytes; a zip without ZIP64 holds at most {LIMIT} (4 GiB - 1)."));
    }
    Ok(())
}

fn crc_and_size(path: &Path) -> Result<(u32, u64), String> {
    let mut file = File::open(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let mut hasher = crc32fast::Hasher::new();
    let mut buffer = vec![0u8; PIECE];
    let mut size = 0u64;
    loop {
        let read = file.read(&mut buffer).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size += read as u64;
    }
    Ok((hasher.finalize(), size))
}

/// The local headers and their bytes, then the central directory, then the end record.
fn write(pictures: &[Picture], file: &Path) -> Result<usize, String> {
    if let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|e| format!("Cannot make {}: {e}", dir.display()))?;
    }
    let mut out = BufWriter::new(File::create(file).map_err(|e| format!("Cannot make {}: {e}", file.display()))?);
    let mut central: Vec<u8> = Vec::new();
    let mut at: u64 = 0;
    for picture in pictures {
        let here = u32::try_from(at).map_err(|_| format!("The archive would pass {LIMIT} bytes (4 GiB - 1), which a zip without ZIP64 cannot address."))?;
        out.write_all(&local(picture)?).and_then(|_| out.write_all(picture.name.as_bytes())).map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
        copy(&picture.path, &mut out, picture.size)?;
        central.extend_from_slice(&middle(picture, here)?);
        central.extend_from_slice(picture.name.as_bytes());
        at += 30 + picture.name.len() as u64 + picture.size;
    }
    let directory = u32::try_from(at).map_err(|_| format!("The archive would pass {LIMIT} bytes (4 GiB - 1), which a zip without ZIP64 cannot address."))?;
    let size = u32::try_from(central.len()).map_err(|_| format!("The central directory would pass {LIMIT} bytes (4 GiB - 1)."))?;
    out.write_all(&central).map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
    out.write_all(&end(pictures.len(), size, directory)).map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
    out.flush().map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
    Ok(pictures.len())
}

fn copy(path: &Path, out: &mut impl Write, size: u64) -> Result<(), String> {
    let mut file = File::open(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let mut buffer = vec![0u8; PIECE];
    let mut written = 0u64;
    loop {
        let read = file.read(&mut buffer).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        if read == 0 {
            break;
        }
        out.write_all(&buffer[..read]).map_err(|e| format!("Cannot write the zip: {e}"))?;
        written += read as u64;
    }
    if written != size {
        return Err(format!("{} changed while it was zipped: {size} bytes before, {written} now.", path.display()));
    }
    Ok(())
}

/// The local file header: 30 bytes, before the name and the bytes.
fn local(picture: &Picture) -> Result<[u8; 30], String> {
    let name = u16::try_from(picture.name.len()).map_err(|_| format!("{} is too long for a zip entry name.", picture.path.display()))?;
    let size = u32::try_from(picture.size).map_err(|_| format!("{} is over 4 GiB - 1, which a stored zip entry cannot hold.", picture.path.display()))?;
    let mut header = [0u8; 30];
    header[0..4].copy_from_slice(&0x0403_4b50u32.to_le_bytes());
    header[4..6].copy_from_slice(&20u16.to_le_bytes());
    header[6..8].copy_from_slice(&0x0800u16.to_le_bytes());
    header[8..10].copy_from_slice(&0u16.to_le_bytes());
    header[10..12].copy_from_slice(&TIME.to_le_bytes());
    header[12..14].copy_from_slice(&DATE.to_le_bytes());
    header[14..18].copy_from_slice(&picture.crc.to_le_bytes());
    header[18..22].copy_from_slice(&size.to_le_bytes());
    header[22..26].copy_from_slice(&size.to_le_bytes());
    header[26..28].copy_from_slice(&name.to_le_bytes());
    header[28..30].copy_from_slice(&0u16.to_le_bytes());
    Ok(header)
}

/// The central directory entry: 46 bytes, before the name.
fn middle(picture: &Picture, at: u32) -> Result<[u8; 46], String> {
    let name = u16::try_from(picture.name.len()).map_err(|_| format!("{} is too long for a zip entry name.", picture.path.display()))?;
    let size = u32::try_from(picture.size).map_err(|_| format!("{} is over 4 GiB - 1, which a stored zip entry cannot hold.", picture.path.display()))?;
    let mut header = [0u8; 46];
    header[0..4].copy_from_slice(&0x0201_4b50u32.to_le_bytes());
    header[4..6].copy_from_slice(&20u16.to_le_bytes());
    header[6..8].copy_from_slice(&20u16.to_le_bytes());
    header[8..10].copy_from_slice(&0x0800u16.to_le_bytes());
    header[10..12].copy_from_slice(&0u16.to_le_bytes());
    header[12..14].copy_from_slice(&TIME.to_le_bytes());
    header[14..16].copy_from_slice(&DATE.to_le_bytes());
    header[16..20].copy_from_slice(&picture.crc.to_le_bytes());
    header[20..24].copy_from_slice(&size.to_le_bytes());
    header[24..28].copy_from_slice(&size.to_le_bytes());
    header[28..30].copy_from_slice(&name.to_le_bytes());
    header[30..32].copy_from_slice(&0u16.to_le_bytes());
    header[32..34].copy_from_slice(&0u16.to_le_bytes());
    header[34..36].copy_from_slice(&0u16.to_le_bytes());
    header[36..38].copy_from_slice(&0u16.to_le_bytes());
    header[38..42].copy_from_slice(&0u32.to_le_bytes());
    header[42..46].copy_from_slice(&at.to_le_bytes());
    Ok(header)
}

/// The end of central directory record: 22 bytes, no comment.
fn end(count: usize, size: u32, at: u32) -> [u8; 22] {
    let count = count as u16;
    let mut header = [0u8; 22];
    header[0..4].copy_from_slice(&0x0605_4b50u32.to_le_bytes());
    header[4..6].copy_from_slice(&0u16.to_le_bytes());
    header[6..8].copy_from_slice(&0u16.to_le_bytes());
    header[8..10].copy_from_slice(&count.to_le_bytes());
    header[10..12].copy_from_slice(&count.to_le_bytes());
    header[12..16].copy_from_slice(&size.to_le_bytes());
    header[16..20].copy_from_slice(&at.to_le_bytes());
    header[20..22].copy_from_slice(&0u16.to_le_bytes());
    header
}

#[cfg(test)]
mod tests {
    use super::{room, LIMIT};

    #[test]
    fn the_zip64_limit_is_where_it_says() {
        assert!(room(LIMIT).is_ok());
        let why = room(LIMIT + 1).unwrap_err();
        assert!(why.contains("4 GiB - 1"), "{why}");
    }
}
