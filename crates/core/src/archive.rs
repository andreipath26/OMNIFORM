//! Dependency-free TAR and ZIP (stored) archive engine with traversal and bomb defenses.

use crate::{AtomicOutput, CoreError};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

pub const DEFAULT_MAX_EXTRACT_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
    Hardlink,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntry {
    pub name: String,
    pub size: u64,
    pub kind: EntryKind,
    pub safe: bool,
}

/// Validate an archive member path against traversal, absolute paths, and format controls.
pub fn validate_member_name(name: &str) -> Result<PathBuf, CoreError> {
    if name.is_empty() {
        return Err(CoreError::InvalidInput(
            "archive member name is empty".into(),
        ));
    }
    if name.contains('\0') {
        return Err(CoreError::InvalidInput(
            "archive member contains NUL".into(),
        ));
    }
    if name
        .chars()
        .any(|c| matches!(c as u32, 0x202A..=0x202E | 0x2066..=0x2069))
    {
        return Err(CoreError::InvalidInput(
            "archive member contains Unicode format controls".into(),
        ));
    }
    if name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
        return Err(CoreError::InvalidInput(format!(
            "unsafe absolute archive member: {name}"
        )));
    }
    let normalized = name.replace('\\', "/");
    let mut rel = PathBuf::new();
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                return Err(CoreError::InvalidInput(format!(
                    "archive member attempts parent traversal: {name}"
                )));
            }
            seg => rel.push(seg),
        }
    }
    if rel.as_os_str().is_empty() || rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(CoreError::InvalidInput(format!(
            "archive member has no safe relative path: {name}"
        )));
    }
    Ok(rel)
}

/// Create a POSIX ustar `.tar` archive from the given input files atomically.
pub fn create_tar(output: impl AsRef<Path>, inputs: &[PathBuf]) -> Result<usize, CoreError> {
    let mut out = AtomicOutput::create(output)?;
    let mut count = 0usize;
    for input in inputs {
        let name = input
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| CoreError::InvalidInput("input file has invalid name".into()))?;
        validate_member_name(name)?;
        let mut file = fs::File::open(input)?;
        let size = file.metadata()?.len();
        write_tar_header(&mut out, name, size)?;
        let mut buffer = [0_u8; 1024 * 1024];
        let mut written = 0_u64;
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            out.write_all(&buffer[..count])?;
            written += count as u64;
        }
        debug_assert_eq!(written, size);
        let rem = (size as usize) % 512;
        if rem != 0 {
            let pad = vec![0u8; 512 - rem];
            out.write_all(&pad)?;
        }
        count += 1;
    }
    out.write_all(&[0u8; 1024])?;
    out.commit()?;
    Ok(count)
}

/// List entries in a `.tar` archive without extracting anything.
pub fn list_tar(archive: impl AsRef<Path>) -> Result<Vec<ArchiveEntry>, CoreError> {
    let bytes = fs::read(archive)?;
    parse_tar(&bytes, None, DEFAULT_MAX_EXTRACT_BYTES).map(|(entries, _)| entries)
}

/// Safely extract a `.tar` archive into `dest_dir`, rejecting links, traversal, and oversized payloads.
pub fn extract_tar(
    archive: impl AsRef<Path>,
    dest_dir: impl AsRef<Path>,
    max_total_bytes: u64,
) -> Result<Vec<PathBuf>, CoreError> {
    let bytes = fs::read(archive)?;
    let dest = dest_dir.as_ref();
    fs::create_dir_all(dest)?;
    parse_tar(&bytes, Some(dest), max_total_bytes).map(|(_, paths)| paths)
}

fn parse_tar(
    bytes: &[u8],
    extract_to: Option<&Path>,
    max_total_bytes: u64,
) -> Result<(Vec<ArchiveEntry>, Vec<PathBuf>), CoreError> {
    let mut entries = Vec::new();
    let mut written = Vec::new();
    let mut offset = 0usize;
    let mut total_bytes = 0u64;

    while offset + 512 <= bytes.len() {
        let header = &bytes[offset..offset + 512];
        if header.iter().all(|&b| b == 0) {
            break;
        }
        let name = read_cstr(&header[0..100]);
        let prefix = read_cstr(&header[345..500]);
        let full_name = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let size = parse_octal(&header[124..136])?;
        let typeflag = header[156];
        let kind = match typeflag {
            b'0' | 0 => EntryKind::File,
            b'5' => EntryKind::Directory,
            b'2' => EntryKind::Symlink,
            b'1' => EntryKind::Hardlink,
            _ => EntryKind::Other,
        };
        let safe = matches!(kind, EntryKind::File | EntryKind::Directory)
            && validate_member_name(&full_name).is_ok();

        entries.push(ArchiveEntry {
            name: full_name.clone(),
            size,
            kind,
            safe,
        });

        offset += 512;
        let padded = ((size as usize).div_ceil(512)) * 512;
        if offset + (size as usize) > bytes.len() {
            return Err(CoreError::InvalidInput(
                "truncated tar entry payload".into(),
            ));
        }

        if let Some(dest_root) = extract_to {
            if matches!(kind, EntryKind::Symlink | EntryKind::Hardlink) {
                return Err(CoreError::InvalidInput(format!(
                    "rejected link member in tar: {full_name}"
                )));
            }
            let rel = validate_member_name(&full_name)?;
            total_bytes = total_bytes
                .checked_add(size)
                .ok_or_else(|| CoreError::InvalidInput("tar total size overflow".into()))?;
            if total_bytes > max_total_bytes {
                return Err(CoreError::InvalidInput(
                    "tar archive exceeds extraction size budget".into(),
                ));
            }
            let target = dest_root.join(rel);
            match kind {
                EntryKind::Directory => fs::create_dir_all(&target)?,
                EntryKind::File => {
                    let payload = &bytes[offset..offset + (size as usize)];
                    crate::atomic_write(&target, payload)?;
                    written.push(target);
                }
                _ => {
                    return Err(CoreError::InvalidInput(format!(
                        "unsupported tar entry type for: {full_name}"
                    )));
                }
            }
        }
        offset = offset.saturating_add(padded);
    }

    Ok((entries, written))
}

fn write_tar_header(out: &mut AtomicOutput, name: &str, size: u64) -> Result<(), CoreError> {
    let name_bytes = name.as_bytes();
    if name_bytes.len() > 100 {
        return Err(CoreError::InvalidInput(
            "tar member name exceeds 100 bytes".into(),
        ));
    }
    let mut header = [0u8; 512];
    header[..name_bytes.len()].copy_from_slice(name_bytes);
    header[100..108].copy_from_slice(b"0000644\0");
    header[108..116].copy_from_slice(b"0000000\0");
    header[116..124].copy_from_slice(b"0000000\0");
    let size_str = format!("{size:011o}\0");
    header[124..136].copy_from_slice(size_str.as_bytes());
    header[136..148].copy_from_slice(b"00000000000\0");
    header[148..156].fill(b' ');
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");

    let checksum: u32 = header.iter().map(|&b| u32::from(b)).sum();
    let cksum_str = format!("{checksum:06o}\0 ");
    header[148..156].copy_from_slice(cksum_str.as_bytes());
    out.write_all(&header)?;
    Ok(())
}

fn read_cstr(slice: &[u8]) -> String {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

fn parse_octal(slice: &[u8]) -> Result<u64, CoreError> {
    let s = read_cstr(slice);
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(trimmed, 8)
        .map_err(|_| CoreError::InvalidInput(format!("invalid tar octal field: {trimmed}")))
}

/// Create a stored (uncompressed) `.zip` archive from the given input files atomically.
pub fn create_zip(output: impl AsRef<Path>, inputs: &[PathBuf]) -> Result<usize, CoreError> {
    let mut out = AtomicOutput::create(output)?;
    let mut central = Vec::new();
    let mut offset = 0u32;
    let mut count = 0u16;

    for input in inputs {
        let name = input
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| CoreError::InvalidInput("input file has invalid name".into()))?;
        validate_member_name(name)?;
        let data = fs::read(input)?;
        let crc = crc32(&data);
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();
        let nlen = name_bytes.len() as u16;

        // Local file header
        out.write_all(&0x0403_4b50u32.to_le_bytes())?;
        out.write_all(&20u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?; // method 0 = store
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(&crc.to_le_bytes())?;
        out.write_all(&size.to_le_bytes())?;
        out.write_all(&size.to_le_bytes())?;
        out.write_all(&nlen.to_le_bytes())?;
        out.write_all(&0u16.to_le_bytes())?;
        out.write_all(name_bytes)?;
        out.write_all(&data)?;

        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&nlen.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);

        offset = offset
            .checked_add(30 + u32::from(nlen) + size)
            .ok_or_else(|| CoreError::InvalidInput("zip archive exceeds 4 GiB".into()))?;
        count = count
            .checked_add(1)
            .ok_or_else(|| CoreError::InvalidInput("too many zip entries".into()))?;
    }

    let cd_size = central.len() as u32;
    out.write_all(&central)?;
    // End of central directory
    out.write_all(&0x0605_4b50u32.to_le_bytes())?;
    out.write_all(&0u16.to_le_bytes())?;
    out.write_all(&0u16.to_le_bytes())?;
    out.write_all(&count.to_le_bytes())?;
    out.write_all(&count.to_le_bytes())?;
    out.write_all(&cd_size.to_le_bytes())?;
    out.write_all(&offset.to_le_bytes())?;
    out.write_all(&0u16.to_le_bytes())?;
    out.commit()?;
    Ok(usize::from(count))
}

/// List entries in a stored `.zip` archive by walking local file headers.
pub fn list_zip(archive: impl AsRef<Path>) -> Result<Vec<ArchiveEntry>, CoreError> {
    let bytes = fs::read(archive)?;
    parse_zip(&bytes, None, DEFAULT_MAX_EXTRACT_BYTES).map(|(entries, _)| entries)
}

/// Safely extract a stored `.zip` archive into `dest_dir`.
pub fn extract_zip(
    archive: impl AsRef<Path>,
    dest_dir: impl AsRef<Path>,
    max_total_bytes: u64,
) -> Result<Vec<PathBuf>, CoreError> {
    let bytes = fs::read(archive)?;
    let dest = dest_dir.as_ref();
    fs::create_dir_all(dest)?;
    parse_zip(&bytes, Some(dest), max_total_bytes).map(|(_, paths)| paths)
}

fn parse_zip(
    bytes: &[u8],
    extract_to: Option<&Path>,
    max_total_bytes: u64,
) -> Result<(Vec<ArchiveEntry>, Vec<PathBuf>), CoreError> {
    let mut entries = Vec::new();
    let mut written = Vec::new();
    let mut pos = 0usize;
    let mut total_bytes = 0u64;

    while pos + 30 <= bytes.len() && bytes[pos..pos + 4] == [0x50, 0x4b, 0x03, 0x04] {
        let method = u16::from_le_bytes([bytes[pos + 8], bytes[pos + 9]]);
        let comp_size = u32::from_le_bytes([
            bytes[pos + 18],
            bytes[pos + 19],
            bytes[pos + 20],
            bytes[pos + 21],
        ]) as usize;
        let uncomp_size = u32::from_le_bytes([
            bytes[pos + 22],
            bytes[pos + 23],
            bytes[pos + 24],
            bytes[pos + 25],
        ]) as u64;
        let nlen = u16::from_le_bytes([bytes[pos + 26], bytes[pos + 27]]) as usize;
        let elen = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let name_start = pos + 30;
        let data_start = name_start + nlen + elen;
        if data_start + comp_size > bytes.len() {
            return Err(CoreError::InvalidInput("truncated zip local entry".into()));
        }
        let name = String::from_utf8_lossy(&bytes[name_start..name_start + nlen]).into_owned();
        let kind = if name.ends_with('/') {
            EntryKind::Directory
        } else {
            EntryKind::File
        };
        let safe = validate_member_name(&name).is_ok();
        entries.push(ArchiveEntry {
            name: name.clone(),
            size: uncomp_size,
            kind,
            safe,
        });

        if let Some(dest_root) = extract_to {
            let rel = validate_member_name(&name)?;
            total_bytes = total_bytes
                .checked_add(uncomp_size)
                .ok_or_else(|| CoreError::InvalidInput("zip total size overflow".into()))?;
            if total_bytes > max_total_bytes {
                return Err(CoreError::InvalidInput(
                    "zip archive exceeds extraction size budget".into(),
                ));
            }
            if method != 0 {
                return Err(CoreError::InvalidInput(format!(
                    "compressed zip method {method} requires external extractor for: {name}"
                )));
            }
            let target = dest_root.join(rel);
            if kind == EntryKind::Directory {
                fs::create_dir_all(&target)?;
            } else {
                let payload = &bytes[data_start..data_start + comp_size];
                crate::atomic_write(&target, payload)?;
                written.push(target);
            }
        }
        pos = data_start + comp_size;
    }

    Ok((entries, written))
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tar_and_zip_round_trip_safely() {
        let dir = std::env::temp_dir().join(format!("omniform-archive-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("hello.txt");
        fs::write(&src, b"omniform archive payload").unwrap();

        let tar_path = dir.join("bundle.tar");
        assert_eq!(
            create_tar(&tar_path, std::slice::from_ref(&src)).unwrap(),
            1
        );
        let tar_entries = list_tar(&tar_path).unwrap();
        assert_eq!(tar_entries.len(), 1);
        assert!(tar_entries[0].safe);
        let tar_out = dir.join("tar_out");
        extract_tar(&tar_path, &tar_out, DEFAULT_MAX_EXTRACT_BYTES).unwrap();
        assert_eq!(
            fs::read(tar_out.join("hello.txt")).unwrap(),
            b"omniform archive payload"
        );

        let zip_path = dir.join("bundle.zip");
        assert_eq!(
            create_zip(&zip_path, std::slice::from_ref(&src)).unwrap(),
            1
        );
        let zip_entries = list_zip(&zip_path).unwrap();
        assert_eq!(zip_entries.len(), 1);
        assert!(zip_entries[0].safe);
        let zip_out = dir.join("zip_out");
        extract_zip(&zip_path, &zip_out, DEFAULT_MAX_EXTRACT_BYTES).unwrap();
        assert_eq!(
            fs::read(zip_out.join("hello.txt")).unwrap(),
            b"omniform archive payload"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_traversal_member_names() {
        assert!(validate_member_name("../escape.txt").is_err());
        assert!(validate_member_name("/etc/passwd").is_err());
        assert!(validate_member_name("C:\\Windows\\win.ini").is_err());
        assert!(validate_member_name("safe/file.txt").is_ok());
    }

    #[test]
    fn rejects_malformed_and_oversized_archives() {
        let dir = std::env::temp_dir().join(format!("omniform-bomb-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("payload.bin");
        fs::write(&src, vec![0x42u8; 2048]).unwrap();

        let tar_path = dir.join("big.tar");
        create_tar(&tar_path, std::slice::from_ref(&src)).unwrap();
        let err = extract_tar(&tar_path, dir.join("out"), 1024).unwrap_err();
        assert!(err.to_string().contains("budget"));

        let zip_path = dir.join("big.zip");
        create_zip(&zip_path, std::slice::from_ref(&src)).unwrap();
        let zerr = extract_zip(&zip_path, dir.join("zout"), 1024).unwrap_err();
        assert!(zerr.to_string().contains("budget"));

        let corrupt = dir.join("corrupt.tar");
        fs::write(&corrupt, vec![0xffu8; 600]).unwrap();
        assert!(list_tar(&corrupt).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
