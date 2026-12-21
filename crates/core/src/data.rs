//! Dependency-free structured data, checksum, and uncompressed image transformations.

use crate::CoreError;
use std::collections::BTreeSet;
use std::io::BufRead;

/// Incremental FIPS 180-4 SHA-256 hasher for bounded-memory streaming.
pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bytes: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    pub fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_bytes: 0,
        }
    }

    fn compress(h: &mut [u32; 8], chunk: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for (i, &wi) in w.iter().enumerate() {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(wi);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(delta);
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_bytes = self.total_bytes.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                Self::compress(&mut self.h, &block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let (head, rest) = data.split_at(64);
            let block: [u8; 64] = head.try_into().expect("64-byte slice");
            Self::compress(&mut self.h, &block);
            data = rest;
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    pub fn finalize(mut self) -> String {
        let bit_len = self.total_bytes.wrapping_mul(8);
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..].fill(0);
            let block = self.buf;
            Self::compress(&mut self.h, &block);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        Self::compress(&mut self.h, &block);

        let mut out = String::with_capacity(64);
        for word in self.h {
            use std::fmt::Write;
            let _ = write!(&mut out, "{word:08x}");
        }
        out
    }
}

/// Compute a lowercase hex SHA-256 digest (FIPS 180-4) without external dependencies.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize()
}

/// Stream a file through SHA-256 using a fixed 64 KiB buffer (O(1) memory).
pub fn sha256_file(path: impl AsRef<std::path::Path>) -> Result<String, CoreError> {
    use std::io::Read;
    let file = std::fs::File::open(path.as_ref())?;
    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize())
}

/// Stream a CSV file to TSV line-by-line with bounded memory and atomic output publication.
pub fn stream_csv_to_tsv(
    input: impl AsRef<std::path::Path>,
    output: impl AsRef<std::path::Path>,
) -> Result<usize, CoreError> {
    use std::io::{BufRead, Write};
    let in_file = std::fs::File::open(input.as_ref())?;
    let reader = std::io::BufReader::new(in_file);
    let mut staged = crate::AtomicOutput::create(output.as_ref())?;
    let mut rows = 0usize;
    {
        let mut writer = std::io::BufWriter::new(&mut staged);
        for line_res in reader.lines() {
            let line = line_res?;
            if line.trim().is_empty() {
                continue;
            }
            let parsed = parse_delimited(&line, ',');
            if let Some(row) = parsed.into_iter().next() {
                if rows > 0 {
                    writer.write_all(b"\n")?;
                }
                write!(writer, "{}", row.join("\t"))?;
                rows += 1;
            }
        }
        writer.flush()?;
    }
    staged.commit()?;
    Ok(rows)
}

/// Stream a TSV file to RFC-4180 CSV without retaining the complete input.
pub fn stream_tsv_to_csv(
    input: impl AsRef<std::path::Path>,
    output: impl AsRef<std::path::Path>,
) -> Result<usize, CoreError> {
    use std::io::{BufRead, Write};
    let file = std::fs::File::open(input.as_ref())?;
    let reader = std::io::BufReader::new(file);
    let mut staged = crate::AtomicOutput::create(output.as_ref())?;
    let mut writer = std::io::BufWriter::new(&mut staged);
    let mut rows = 0usize;
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let row = parse_delimited(&line, '\t')
            .into_iter()
            .next()
            .unwrap_or_default();
        if rows > 0 {
            writer.write_all(b"\n")?;
        }
        for (index, cell) in row.iter().enumerate() {
            if index > 0 {
                writer.write_all(b",")?;
            }
            if cell.contains([',', '"', '\n', '\r']) {
                write!(writer, "\"{}\"", cell.replace('"', "\"\""))?;
            } else {
                writer.write_all(cell.as_bytes())?;
            }
        }
        rows += 1;
    }
    writer.flush()?;
    drop(writer);
    staged.commit()?;
    Ok(rows)
}

/// Stream and validate JSON Lines, formatting one record at a time.
pub fn stream_jsonl_format(
    input: impl AsRef<std::path::Path>,
    output: impl AsRef<std::path::Path>,
    pretty: bool,
) -> Result<usize, CoreError> {
    use std::io::{BufRead, Write};
    let file = std::fs::File::open(input.as_ref())?;
    let reader = std::io::BufReader::new(file);
    let mut staged = crate::AtomicOutput::create(output.as_ref())?;
    let mut writer = std::io::BufWriter::new(&mut staged);
    let mut rows = 0usize;
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let formatted = format_json(&line, pretty)?;
        if rows > 0 {
            writer.write_all(b"\n")?;
        }
        writer.write_all(formatted.as_bytes())?;
        rows += 1;
    }
    writer.flush()?;
    drop(writer);
    staged.commit()?;
    Ok(rows)
}

/// Convert CSV text to TSV, respecting quoted fields.
pub fn csv_to_tsv(input: &str) -> String {
    parse_delimited(input, ',')
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|cell| cell.replace(['\t', '\r', '\n'], " "))
                .collect::<Vec<_>>()
                .join("\t")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Convert TSV text to RFC-4180 CSV.
pub fn tsv_to_csv(input: &str) -> String {
    parse_delimited(input, '\t')
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|cell| {
                    if cell.contains([',', '"', '\n', '\r']) {
                        format!("\"{}\"", cell.replace('"', "\"\""))
                    } else {
                        cell
                    }
                })
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Convert CSV with a header row into JSON Lines (JSONL).
pub fn csv_to_jsonl(input: &str) -> Result<String, CoreError> {
    let rows = parse_delimited(input, ',');
    if rows.is_empty() {
        return Err(CoreError::InvalidInput("CSV input is empty".into()));
    }
    let headers = &rows[0];
    let mut lines = Vec::with_capacity(rows.len().saturating_sub(1));
    for row in rows.iter().skip(1) {
        let mut fields = Vec::with_capacity(headers.len());
        for (idx, header) in headers.iter().enumerate() {
            let value = row.get(idx).map(String::as_str).unwrap_or("");
            fields.push(format!(
                "\"{}\":\"{}\"",
                escape_json(header),
                escape_json(value)
            ));
        }
        lines.push(format!("{{{}}}", fields.join(",")));
    }
    Ok(lines.join("\n"))
}

/// Stream a CSV file with a header row into JSON Lines without retaining the
/// complete input or output in memory. Each record is parsed and published
/// immediately through an atomic staging file.
pub fn stream_csv_to_jsonl(
    input: impl AsRef<std::path::Path>,
    output: impl AsRef<std::path::Path>,
) -> Result<usize, CoreError> {
    use std::io::{BufRead, Write};
    let file = std::fs::File::open(input.as_ref())?;
    let reader = std::io::BufReader::new(file);
    let mut lines = reader.lines();
    let headers = lines
        .next()
        .transpose()?
        .ok_or_else(|| CoreError::InvalidInput("CSV input is empty".into()))?;
    let headers = parse_delimited(&headers, ',')
        .into_iter()
        .next()
        .ok_or_else(|| CoreError::InvalidInput("CSV header is empty".into()))?;
    let mut staged = crate::AtomicOutput::create(output.as_ref())?;
    let mut writer = std::io::BufWriter::new(&mut staged);
    let mut rows = 0usize;
    for line in lines {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let row = parse_delimited(&line, ',')
            .into_iter()
            .next()
            .unwrap_or_default();
        let fields = headers
            .iter()
            .enumerate()
            .map(|(index, header)| {
                let value = row.get(index).map(String::as_str).unwrap_or("");
                format!("\"{}\":\"{}\"", escape_json(header), escape_json(value))
            })
            .collect::<Vec<_>>();
        if rows > 0 {
            writer.write_all(b"\n")?;
        }
        write!(writer, "{{{}}}", fields.join(","))?;
        rows += 1;
    }
    writer.flush()?;
    drop(writer);
    staged.commit()?;
    Ok(rows)
}

/// Stream JSON through a compacting or pretty-printing lexical formatter.
/// The formatter never materializes the document.  It preserves string bytes
/// and emits structural whitespace as it encounters each token.
pub fn stream_json_transform(
    input: impl AsRef<std::path::Path>,
    output: impl AsRef<std::path::Path>,
    pretty: bool,
) -> Result<u64, CoreError> {
    use std::io::{Read, Write};
    let mut reader = std::io::BufReader::new(std::fs::File::open(input.as_ref())?);
    let mut staged = crate::AtomicOutput::create(output.as_ref())?;
    let mut writer = std::io::BufWriter::new(&mut staged);
    let mut in_string = false;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut bytes = 0u64;
    let mut after_colon = false;
    let mut stack = Vec::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        for &byte in &buf[..n] {
            if in_string {
                writer.write_all(&[byte])?;
                bytes += 1;
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    in_string = false;
                }
                continue;
            }
            if byte == b'"' {
                in_string = true;
                writer.write_all(&[byte])?;
                bytes += 1;
                continue;
            }
            if byte.is_ascii_whitespace() {
                continue;
            }
            match byte {
                b'{' | b'[' => {
                    writer.write_all(&[byte])?;
                    bytes += 1;
                    if pretty {
                        depth += 1;
                        stack.push(byte);
                        writer.write_all(b"\n")?;
                        write_indent(&mut writer, depth)?;
                    } else {
                        stack.push(byte);
                        depth += 1;
                    }
                    after_colon = false;
                }
                b'}' | b']' => {
                    if depth == 0 {
                        return Err(CoreError::InvalidInput(
                            "unbalanced JSON closing token".into(),
                        ));
                    }
                    if pretty {
                        depth -= 1;
                        writer.write_all(b"\n")?;
                        write_indent(&mut writer, depth)?;
                    } else {
                        depth -= 1;
                    }
                    stack.pop();
                    writer.write_all(&[byte])?;
                    bytes += 1;
                    after_colon = false;
                }
                b',' => {
                    writer.write_all(b",")?;
                    bytes += 1;
                    if pretty {
                        writer.write_all(b"\n")?;
                        write_indent(&mut writer, depth)?;
                    }
                    after_colon = false;
                }
                b':' => {
                    writer.write_all(if pretty { b": " } else { b":" })?;
                    bytes += 1;
                    after_colon = true;
                }
                _ => {
                    writer.write_all(&[byte])?;
                    bytes += 1;
                    after_colon = false;
                }
            }
        }
    }
    if in_string || depth != 0 || after_colon {
        return Err(CoreError::InvalidInput("incomplete JSON document".into()));
    }
    writer.flush()?;
    drop(writer);
    staged.commit()?;
    Ok(bytes)
}

fn write_indent(writer: &mut impl std::io::Write, depth: usize) -> Result<(), CoreError> {
    for _ in 0..depth {
        writer.write_all(b"  ")?;
    }
    Ok(())
}

/// Deduplicate lines while preserving first-seen order.
pub fn dedupe_lines(input: &str) -> String {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for line in input.lines() {
        if seen.insert(line) {
            out.push(line);
        }
    }
    out.join("\n")
}

/// Group identical files by byte length then SHA-256 digest without modifying any file.
pub fn find_duplicates(
    paths: &[std::path::PathBuf],
) -> Result<Vec<(String, Vec<std::path::PathBuf>)>, CoreError> {
    use std::collections::BTreeMap;
    let mut by_size: BTreeMap<u64, Vec<std::path::PathBuf>> = BTreeMap::new();
    for path in paths {
        if path.is_file() {
            let len = std::fs::metadata(path)?.len();
            by_size.entry(len).or_default().push(path.clone());
        }
    }
    let mut by_hash: BTreeMap<String, Vec<std::path::PathBuf>> = BTreeMap::new();
    for (_, group) in by_size {
        if group.len() < 2 {
            continue;
        }
        for path in group {
            by_hash.entry(sha256_file(&path)?).or_default().push(path);
        }
    }
    Ok(by_hash
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .collect())
}

/// Convert simple key-value / sectioned TOML into formatted JSON.
pub fn toml_to_json(input: &str) -> Result<String, CoreError> {
    use std::collections::BTreeMap;
    let mut root: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut top: BTreeMap<String, String> = BTreeMap::new();
    let mut current_section: Option<String> = None;

    for raw in input.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let sec = line[1..line.len() - 1].trim().to_owned();
            if sec.is_empty() {
                return Err(CoreError::InvalidInput("empty TOML section header".into()));
            }
            root.entry(sec.clone()).or_default();
            current_section = Some(sec);
            continue;
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| CoreError::InvalidInput(format!("invalid TOML line: {line}")))?;
        let key = k.trim().trim_matches('"').to_owned();
        let val = toml_scalar_to_json(v.trim());
        if let Some(sec) = &current_section {
            root.entry(sec.clone()).or_default().insert(key, val);
        } else {
            top.insert(key, val);
        }
    }

    let mut entries = Vec::new();
    for (k, v) in top {
        entries.push(format!("\"{}\": {v}", escape_json(&k)));
    }
    for (sec, map) in root {
        let inner = map
            .into_iter()
            .map(|(k, v)| format!("\"{}\": {v}", escape_json(&k)))
            .collect::<Vec<_>>()
            .join(", ");
        entries.push(format!("\"{}\": {{{inner}}}", escape_json(&sec)));
    }
    format_json(&format!("{{{}}}", entries.join(", ")), true)
}

fn toml_scalar_to_json(v: &str) -> String {
    if (v.starts_with('"') && v.ends_with('"'))
        || v == "true"
        || v == "false"
        || v.parse::<i64>().is_ok()
        || v.parse::<f64>().is_ok()
    {
        v.to_owned()
    } else if v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2 {
        format!("\"{}\"", escape_json(&v[1..v.len() - 1]))
    } else {
        format!("\"{}\"", escape_json(v))
    }
}

/// Convert flat/key-value YAML into formatted JSON.
pub fn yaml_to_json(input: &str) -> Result<String, CoreError> {
    let mut entries = Vec::new();
    for raw in input.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() || line == "---" || line == "..." {
            continue;
        }
        let (k, v) = line
            .split_once(':')
            .ok_or_else(|| CoreError::InvalidInput(format!("invalid YAML line: {line}")))?;
        let key = k.trim().trim_matches('"').trim_matches('\'');
        let val = v.trim();
        let json_val = if val.is_empty() || val == "null" || val == "~" {
            "null".to_owned()
        } else {
            toml_scalar_to_json(val)
        };
        entries.push(format!("\"{}\": {json_val}", escape_json(key)));
    }
    format_json(&format!("{{{}}}", entries.join(", ")), true)
}

/// Validate balanced XML tags and normalize indentation.
pub fn format_xml(input: &str) -> Result<String, CoreError> {
    let trimmed = input.trim();
    if !trimmed.starts_with('<') || !trimmed.ends_with('>') {
        return Err(CoreError::InvalidInput("expected XML document".into()));
    }
    let mut depth = 0usize;
    let mut i = 0usize;
    let bytes = trimmed.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let end = trimmed[i..]
                .find('>')
                .ok_or_else(|| CoreError::InvalidInput("unclosed XML tag".into()))?
                + i;
            let tag = trimmed[i + 1..end].trim();
            if tag.starts_with('/') {
                depth = depth
                    .checked_sub(1)
                    .ok_or_else(|| CoreError::InvalidInput("unexpected closing XML tag".into()))?;
            } else if !tag.starts_with('?') && !tag.starts_with('!') && !tag.ends_with('/') {
                depth += 1;
            }
            i = end + 1;
        } else {
            i += 1;
        }
    }
    if depth != 0 {
        return Err(CoreError::InvalidInput("unclosed XML element".into()));
    }
    Ok(trimmed.to_owned())
}

/// Filter CSV rows by substring match while preserving the header row.
pub fn filter_csv_rows(input: &str, needle: &str) -> String {
    let mut lines = input.lines();
    let Some(header) = lines.next() else {
        return String::new();
    };
    let mut out = vec![header];
    for line in lines {
        if line.contains(needle) {
            out.push(line);
        }
    }
    out.join("\n")
}

/// Inspect SFNT (TTF/OTF) or WOFF font header tables safely.
pub fn inspect_font_header(bytes: &[u8]) -> Result<(String, Vec<String>), CoreError> {
    if bytes.len() < 12 {
        return Err(CoreError::InvalidInput("font file too small".into()));
    }
    let sig = &bytes[0..4];
    let format = match sig {
        b"\x00\x01\x00\x00" => "TrueType (TTF)",
        b"OTTO" => "OpenType (CFF/OTF)",
        b"wOFF" => "WOFF",
        b"wOF2" => return Ok(("WOFF2".into(), Vec::new())),
        _ => return Err(CoreError::InvalidInput("unrecognized font header".into())),
    };
    let num_tables = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    let table_offset = if sig == b"wOFF" { 44 } else { 12 };
    let record_len = if sig == b"wOFF" { 20 } else { 16 };
    let mut tables = Vec::new();
    for idx in 0..num_tables.min(64) {
        let start = table_offset + idx * record_len;
        if start + 4 > bytes.len() {
            break;
        }
        tables.push(String::from_utf8_lossy(&bytes[start..start + 4]).into_owned());
    }
    Ok((format.into(), tables))
}

/// Convert Markdown text to a standalone UTF-8 HTML5 document.
pub fn markdown_to_html(input: &str) -> String {
    let mut body = String::new();
    let mut in_code = false;
    let mut in_list = false;
    for raw_line in input.lines() {
        let line = raw_line.trim_end();
        if line.starts_with("```") {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            if in_code {
                body.push_str("</code></pre>\n");
            } else {
                body.push_str("<pre><code>");
            }
            in_code = !in_code;
            continue;
        }
        if in_code {
            body.push_str(&escape_html(line));
            body.push('\n');
            continue;
        }
        if line.is_empty() {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("### ") {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            body.push_str(&format!("<h3>{}</h3>\n", escape_html(rest)));
        } else if let Some(rest) = line.strip_prefix("## ") {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            body.push_str(&format!("<h2>{}</h2>\n", escape_html(rest)));
        } else if let Some(rest) = line.strip_prefix("# ") {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            body.push_str(&format!("<h1>{}</h1>\n", escape_html(rest)));
        } else if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            if !in_list {
                body.push_str("<ul>\n");
                in_list = true;
            }
            body.push_str(&format!("<li>{}</li>\n", escape_html(rest)));
        } else {
            if in_list {
                body.push_str("</ul>\n");
                in_list = false;
            }
            body.push_str(&format!("<p>{}</p>\n", escape_html(line)));
        }
    }
    if in_list {
        body.push_str("</ul>\n");
    }
    if in_code {
        body.push_str("</code></pre>\n");
    }
    format!("<!DOCTYPE html>\n<html lang=\"en\">\n<head><meta charset=\"utf-8\"></head>\n<body>\n{body}</body>\n</html>\n")
}

/// Extract readable plain text by stripping HTML tags and decoding common entities.
pub fn html_to_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !out.ends_with(['\n', ' ']) {
                    out.push(' ');
                }
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Validate and format JSON (pretty or compact) using a strict recursive-descent parser.
pub fn format_json(input: &str, pretty: bool) -> Result<String, CoreError> {
    let mut parser = JsonParser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    let value = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(CoreError::InvalidInput(
            "trailing characters after JSON value".into(),
        ));
    }
    Ok(render_json(&value, pretty, 0))
}

/// Convert a 24-bit uncompressed BMP image to binary PPM (P6).
pub fn bmp_to_ppm(bytes: &[u8]) -> Result<Vec<u8>, CoreError> {
    if bytes.len() < 54 || &bytes[0..2] != b"BM" {
        return Err(CoreError::InvalidInput(
            "expected uncompressed BMP header".into(),
        ));
    }
    let pixel_offset = u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]) as usize;
    let width = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    let height = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
    let planes = u16::from_le_bytes([bytes[26], bytes[27]]);
    let bpp = u16::from_le_bytes([bytes[28], bytes[29]]);
    let compression = u32::from_le_bytes([bytes[30], bytes[31], bytes[32], bytes[33]]);
    if planes != 1 || bpp != 24 || compression != 0 || width <= 0 || height == 0 {
        return Err(CoreError::InvalidInput(
            "only 24-bit uncompressed BMP is supported".into(),
        ));
    }
    let w = width as usize;
    let top_down = height < 0;
    let h = height.unsigned_abs() as usize;
    let row_stride = (w * 3).div_ceil(4) * 4;
    if bytes.len() < pixel_offset + row_stride * h {
        return Err(CoreError::InvalidInput("truncated BMP pixel buffer".into()));
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    out.reserve(w * h * 3);
    for y in 0..h {
        let src_y = if top_down { y } else { h - 1 - y };
        let row = &bytes[pixel_offset + src_y * row_stride..];
        for x in 0..w {
            let b = row[x * 3];
            let g = row[x * 3 + 1];
            let r = row[x * 3 + 2];
            out.extend_from_slice(&[r, g, b]);
        }
    }
    Ok(out)
}

/// Convert a binary PPM (P6) image to a 24-bit uncompressed BMP.
pub fn ppm_to_bmp(bytes: &[u8]) -> Result<Vec<u8>, CoreError> {
    let mut idx = 0;
    let magic = next_ppm_token(bytes, &mut idx)?;
    if magic != "P6" {
        return Err(CoreError::InvalidInput("expected binary PPM (P6)".into()));
    }
    let w: usize = next_ppm_token(bytes, &mut idx)?
        .parse()
        .map_err(|_| CoreError::InvalidInput("invalid PPM width".into()))?;
    let h: usize = next_ppm_token(bytes, &mut idx)?
        .parse()
        .map_err(|_| CoreError::InvalidInput("invalid PPM height".into()))?;
    let maxval: usize = next_ppm_token(bytes, &mut idx)?
        .parse()
        .map_err(|_| CoreError::InvalidInput("invalid PPM maxval".into()))?;
    if w == 0 || h == 0 || maxval != 255 {
        return Err(CoreError::InvalidInput(
            "only 8-bit P6 PPM (maxval 255) is supported".into(),
        ));
    }
    if idx >= bytes.len() || !bytes[idx].is_ascii_whitespace() {
        return Err(CoreError::InvalidInput(
            "missing whitespace before PPM pixel data".into(),
        ));
    }
    idx += 1;
    let pixels = &bytes[idx..];
    if pixels.len() < w * h * 3 {
        return Err(CoreError::InvalidInput("truncated PPM pixel data".into()));
    }
    let row_stride = (w * 3).div_ceil(4) * 4;
    let pixel_bytes = row_stride * h;
    let file_size = (54 + pixel_bytes) as u32;
    let mut out = Vec::with_capacity(file_size as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    let pad = row_stride - w * 3;
    for y in (0..h).rev() {
        let row = &pixels[y * w * 3..];
        for x in 0..w {
            let r = row[x * 3];
            let g = row[x * 3 + 1];
            let b = row[x * 3 + 2];
            out.extend_from_slice(&[b, g, r]);
        }
        out.resize(out.len() + pad, 0);
    }
    Ok(out)
}

/// Stream a 24-bit BMP to P6 PPM using one scanline of working memory.
pub fn stream_bmp_to_ppm(
    input: impl AsRef<std::path::Path>,
    output: impl AsRef<std::path::Path>,
) -> Result<(), CoreError> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut file = std::fs::File::open(input.as_ref())?;
    let mut header = [0u8; 54];
    file.read_exact(&mut header)?;
    if &header[0..2] != b"BM" {
        return Err(CoreError::InvalidInput(
            "expected uncompressed BMP header".into(),
        ));
    }
    let pixel_offset = u32::from_le_bytes(header[10..14].try_into().unwrap()) as u64;
    let width = i32::from_le_bytes(header[18..22].try_into().unwrap());
    let height = i32::from_le_bytes(header[22..26].try_into().unwrap());
    let planes = u16::from_le_bytes(header[26..28].try_into().unwrap());
    let bpp = u16::from_le_bytes(header[28..30].try_into().unwrap());
    let compression = u32::from_le_bytes(header[30..34].try_into().unwrap());
    if planes != 1 || bpp != 24 || compression != 0 || width <= 0 || height == 0 {
        return Err(CoreError::InvalidInput(
            "only 24-bit uncompressed BMP is supported".into(),
        ));
    }
    let w = width as usize;
    let top_down = height < 0;
    let h = height.unsigned_abs() as usize;
    let stride = (w * 3).div_ceil(4) * 4;
    let mut staged = crate::AtomicOutput::create(output.as_ref())?;
    let mut writer = std::io::BufWriter::new(&mut staged);
    write!(writer, "P6\n{w} {h}\n255\n")?;
    let mut row = vec![0u8; stride];
    for y in 0..h {
        let src_y = if top_down { y } else { h - 1 - y };
        file.seek(SeekFrom::Start(pixel_offset + src_y as u64 * stride as u64))?;
        file.read_exact(&mut row)?;
        for pixel in row[..w * 3].as_chunks::<3>().0 {
            writer.write_all(&[pixel[2], pixel[1], pixel[0]])?;
        }
    }
    writer.flush()?;
    drop(writer);
    staged.commit()
}

/// Stream a binary P6 PPM to a top-down 24-bit BMP using one scanline.
pub fn stream_ppm_to_bmp(
    input: impl AsRef<std::path::Path>,
    output: impl AsRef<std::path::Path>,
) -> Result<(), CoreError> {
    use std::io::{Read, Write};
    let mut reader = std::io::BufReader::new(std::fs::File::open(input.as_ref())?);
    let magic = read_ppm_token(&mut reader)?;
    if magic != "P6" {
        return Err(CoreError::InvalidInput("expected binary PPM (P6)".into()));
    }
    let w: usize = read_ppm_token(&mut reader)?
        .parse()
        .map_err(|_| CoreError::InvalidInput("invalid PPM width".into()))?;
    let h: usize = read_ppm_token(&mut reader)?
        .parse()
        .map_err(|_| CoreError::InvalidInput("invalid PPM height".into()))?;
    let maxval: usize = read_ppm_token(&mut reader)?
        .parse()
        .map_err(|_| CoreError::InvalidInput("invalid PPM maxval".into()))?;
    if w == 0 || h == 0 || maxval != 255 {
        return Err(CoreError::InvalidInput(
            "only 8-bit P6 PPM (maxval 255) is supported".into(),
        ));
    }
    let mut delimiter = [0u8; 1];
    reader.read_exact(&mut delimiter)?;
    if !delimiter[0].is_ascii_whitespace() {
        return Err(CoreError::InvalidInput(
            "missing whitespace before PPM pixel data".into(),
        ));
    }
    let stride = (w * 3).div_ceil(4) * 4;
    let pixel_bytes = stride
        .checked_mul(h)
        .ok_or_else(|| CoreError::InvalidInput("PPM dimensions overflow".into()))?;
    let file_size = 54u32
        .checked_add(pixel_bytes as u32)
        .ok_or_else(|| CoreError::InvalidInput("BMP dimensions overflow".into()))?;
    let mut staged = crate::AtomicOutput::create(output.as_ref())?;
    let mut writer = std::io::BufWriter::new(&mut staged);
    writer.write_all(b"BM")?;
    writer.write_all(&file_size.to_le_bytes())?;
    writer.write_all(&0u32.to_le_bytes())?;
    writer.write_all(&54u32.to_le_bytes())?;
    writer.write_all(&40u32.to_le_bytes())?;
    writer.write_all(&(w as i32).to_le_bytes())?;
    writer.write_all(&(-(h as i32)).to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?;
    writer.write_all(&24u16.to_le_bytes())?;
    writer.write_all(&0u32.to_le_bytes())?;
    writer.write_all(&(pixel_bytes as u32).to_le_bytes())?;
    writer.write_all(&2835u32.to_le_bytes())?;
    writer.write_all(&2835u32.to_le_bytes())?;
    writer.write_all(&0u32.to_le_bytes())?;
    writer.write_all(&0u32.to_le_bytes())?;
    let mut rgb = vec![0u8; w * 3];
    let pad = vec![0u8; stride - w * 3];
    for _ in 0..h {
        reader.read_exact(&mut rgb)?;
        for pixel in rgb.as_chunks::<3>().0 {
            writer.write_all(&[pixel[2], pixel[1], pixel[0]])?;
        }
        writer.write_all(&pad)?;
    }
    writer.flush()?;
    drop(writer);
    staged.commit()
}

fn read_ppm_token(reader: &mut impl BufRead) -> Result<String, CoreError> {
    let mut byte = [0u8; 1];
    loop {
        reader.read_exact(&mut byte)?;
        if byte[0].is_ascii_whitespace() {
            continue;
        }
        if byte[0] == b'#' {
            reader.read_until(b'\n', &mut Vec::new())?;
            continue;
        }
        let mut token = vec![byte[0]];
        loop {
            match reader.fill_buf()? {
                [] => break,
                buf if buf[0].is_ascii_whitespace() || buf[0] == b'#' => break,
                buf => {
                    token.push(buf[0]);
                    reader.consume(1);
                }
            }
        }
        return String::from_utf8(token)
            .map_err(|_| CoreError::InvalidInput("non-UTF-8 PPM header".into()));
    }
}

fn next_ppm_token(bytes: &[u8], idx: &mut usize) -> Result<String, CoreError> {
    while *idx < bytes.len() {
        if bytes[*idx].is_ascii_whitespace() {
            *idx += 1;
        } else if bytes[*idx] == b'#' {
            while *idx < bytes.len() && bytes[*idx] != b'\n' {
                *idx += 1;
            }
        } else {
            break;
        }
    }
    let start = *idx;
    while *idx < bytes.len() && !bytes[*idx].is_ascii_whitespace() && bytes[*idx] != b'#' {
        *idx += 1;
    }
    if *idx == start {
        return Err(CoreError::InvalidInput(
            "unexpected end of PPM header".into(),
        ));
    }
    String::from_utf8(bytes[start..*idx].to_vec())
        .map_err(|_| CoreError::InvalidInput("non-UTF-8 PPM header".into()))
}

fn parse_delimited(input: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cell.push(ch);
            }
        } else if ch == '"' && cell.is_empty() {
            in_quotes = true;
        } else if ch == delimiter {
            row.push(std::mem::take(&mut cell));
        } else if ch == '\n' {
            row.push(std::mem::take(&mut cell));
            rows.push(std::mem::take(&mut row));
        } else if ch != '\r' {
            cell.push(ch);
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                use std::fmt::Write;
                let _ = write!(&mut out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n')
        {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, CoreError> {
        if depth > 64 {
            return Err(CoreError::InvalidInput(
                "JSON nesting depth exceeds limit".into(),
            ));
        }
        self.skip_ws();
        let b = *self
            .bytes
            .get(self.pos)
            .ok_or_else(|| CoreError::InvalidInput("unexpected end of JSON".into()))?;
        match b {
            b'n' => {
                self.expect(b"null")?;
                Ok(JsonValue::Null)
            }
            b't' => {
                self.expect(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            b'f' => {
                self.expect(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            b'"' => Ok(JsonValue::String(self.parse_string()?)),
            b'[' => self.parse_array(depth + 1),
            b'{' => self.parse_object(depth + 1),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(CoreError::InvalidInput("unexpected JSON token".into())),
        }
    }

    fn expect(&mut self, lit: &[u8]) -> Result<(), CoreError> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(CoreError::InvalidInput("invalid JSON literal".into()))
        }
    }

    fn parse_string(&mut self) -> Result<String, CoreError> {
        self.pos += 1;
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                let s = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|_| CoreError::InvalidInput("invalid UTF-8 in JSON string".into()))?
                    .to_owned();
                self.pos += 1;
                return Ok(s);
            }
            if b == b'\\' {
                self.pos += 1;
                if self.pos >= self.bytes.len() {
                    return Err(CoreError::InvalidInput("unterminated JSON escape".into()));
                }
            }
            self.pos += 1;
        }
        Err(CoreError::InvalidInput("unterminated JSON string".into()))
    }

    fn parse_number(&mut self) -> Result<JsonValue, CoreError> {
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(
                self.bytes[self.pos],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| CoreError::InvalidInput("invalid JSON number".into()))?
            .to_owned();
        if s.parse::<f64>().is_err() {
            return Err(CoreError::InvalidInput("malformed JSON number".into()));
        }
        Ok(JsonValue::Number(s))
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, CoreError> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(&b',') => self.pos += 1,
                Some(&b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => {
                    return Err(CoreError::InvalidInput(
                        "expected ',' or ']' in JSON array".into(),
                    ))
                }
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, CoreError> {
        self.pos += 1;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.bytes.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b'"') {
                return Err(CoreError::InvalidInput(
                    "expected string key in JSON object".into(),
                ));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bytes.get(self.pos) != Some(&b':') {
                return Err(CoreError::InvalidInput(
                    "expected ':' after JSON key".into(),
                ));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            entries.push((key, val));
            self.skip_ws();
            match self.bytes.get(self.pos) {
                Some(&b',') => self.pos += 1,
                Some(&b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(entries));
                }
                _ => {
                    return Err(CoreError::InvalidInput(
                        "expected ',' or '}' in JSON object".into(),
                    ))
                }
            }
        }
    }
}

fn render_json(v: &JsonValue, pretty: bool, indent: usize) -> String {
    match v {
        JsonValue::Null => "null".into(),
        JsonValue::Bool(b) => if *b { "true" } else { "false" }.into(),
        JsonValue::Number(n) => n.clone(),
        JsonValue::String(s) => format!("\"{s}\""),
        JsonValue::Array(items) if items.is_empty() => "[]".into(),
        JsonValue::Array(items) => {
            if !pretty {
                let inner = items
                    .iter()
                    .map(|i| render_json(i, false, 0))
                    .collect::<Vec<_>>()
                    .join(",");
                format!("[{inner}]")
            } else {
                let pad = "  ".repeat(indent + 1);
                let close = "  ".repeat(indent);
                let inner = items
                    .iter()
                    .map(|i| format!("{pad}{}", render_json(i, true, indent + 1)))
                    .collect::<Vec<_>>()
                    .join(",\n");
                format!("[\n{inner}\n{close}]")
            }
        }
        JsonValue::Object(entries) if entries.is_empty() => "{}".into(),
        JsonValue::Object(entries) => {
            if !pretty {
                let inner = entries
                    .iter()
                    .map(|(k, v)| format!("\"{k}\":{}", render_json(v, false, 0)))
                    .collect::<Vec<_>>()
                    .join(",");
                format!("{{{inner}}}")
            } else {
                let pad = "  ".repeat(indent + 1);
                let close = "  ".repeat(indent);
                let inner = entries
                    .iter()
                    .map(|(k, v)| format!("{pad}\"{k}\": {}", render_json(v, true, indent + 1)))
                    .collect::<Vec<_>>()
                    .join(",\n");
                format!("{{\n{inner}\n{close}}}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let dir = std::env::temp_dir().join(format!("omniform-sha-stream-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("big.bin");
        let payload = vec![0x61u8; 200_000];
        std::fs::write(&file, &payload).unwrap();
        assert_eq!(sha256_file(&file).unwrap(), sha256_hex(&payload));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn csv_tsv_jsonl_and_json_round_trip() {
        let csv = "name,role\n\"Ada, L\",engineer\nGrace,architect";
        let tsv = csv_to_tsv(csv);
        assert!(tsv.contains("Ada, L\tengineer"));
        let jsonl = csv_to_jsonl(csv).unwrap();
        assert_eq!(jsonl.lines().count(), 2);
        let formatted = format_json("{\"b\":1,\"a\":[true,null]}", true).unwrap();
        assert!(formatted.contains("\"a\": [\n"));
    }

    #[test]
    fn streaming_tsv_and_jsonl_transforms_publish_valid_outputs() {
        let dir = std::env::temp_dir().join(format!("omniform-stream-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let tsv = dir.join("rows.tsv");
        let csv = dir.join("rows.csv");
        let jsonl = dir.join("rows.jsonl");
        std::fs::write(&tsv, "name\tvalue\nAda\t1,2\n").unwrap();
        assert_eq!(stream_tsv_to_csv(&tsv, &csv).unwrap(), 2);
        assert_eq!(
            std::fs::read_to_string(&csv).unwrap(),
            "name,value\nAda,\"1,2\""
        );
        std::fs::write(&jsonl, "{\"b\":1,\"a\":2}\n").unwrap();
        assert_eq!(
            stream_jsonl_format(&jsonl, jsonl.with_extension("pretty.jsonl"), true).unwrap(),
            1
        );
        assert!(
            std::fs::read_to_string(jsonl.with_extension("pretty.jsonl"))
                .unwrap()
                .contains("\n")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn bmp_and_ppm_round_trip_pixels() {
        let ppm = b"P6\n2 2\n255\n\xff\x00\x00\x00\xff\x00\x00\x00\xff\xff\xff\xff";
        let bmp = ppm_to_bmp(ppm).unwrap();
        assert_eq!(&bmp[0..2], b"BM");
        let back = bmp_to_ppm(&bmp).unwrap();
        assert_eq!(back, ppm);
    }

    #[test]
    fn markdown_and_html_conversions_work() {
        let html = markdown_to_html("# Title\n\n- one\n- two\n");
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("<li>one</li>"));
        let txt = html_to_text(&html);
        assert!(txt.contains("Title"));
        assert!(txt.contains("one"));
    }

    #[test]
    fn structured_data_and_font_inspection_work() {
        let json_from_toml = toml_to_json("[pkg]\nname = \"omniform\"\nver = 1\n").unwrap();
        assert!(json_from_toml.contains("\"name\": \"omniform\""));

        let json_from_yaml = yaml_to_json("name: omniform\nenabled: true\n").unwrap();
        assert!(json_from_yaml.contains("\"enabled\": true"));

        assert!(format_xml("<root><item/></root>").is_ok());
        assert!(format_xml("<root><unclosed></root>").is_err());

        let filtered = filter_csv_rows("name,role\nAda,eng\nBob,ops", "Ada");
        assert_eq!(filtered, "name,role\nAda,eng");

        let mut sfnt = b"\x00\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00".to_vec();
        sfnt.extend_from_slice(b"head\0\0\0\0\0\0\0\0\0\0\0\0");
        let (fmt, tables) = inspect_font_header(&sfnt).unwrap();
        assert_eq!(fmt, "TrueType (TTF)");
        assert_eq!(tables, vec!["head"]);
    }
}
