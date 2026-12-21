#![no_main]

use libfuzzer_sys::fuzz_target;
use omniform_core::archive::{
    extract_tar, extract_zip, validate_member_name, DEFAULT_MAX_EXTRACT_BYTES,
};
use omniform_core::data::{
    format_json, format_xml, inspect_font_header, toml_to_json, yaml_to_json,
};
use std::fs;
use std::process;

fuzz_target!(|data: &[u8]| {
    let _ = inspect_font_header(data);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = validate_member_name(text);
        let _ = format_json(text, true);
        let _ = format_xml(text);
        let _ = yaml_to_json(text);
        let _ = toml_to_json(text);
    }
    let dir = std::env::temp_dir().join(format!("omniform-fuzz-tmp-{}", process::id()));
    let _ = fs::create_dir_all(&dir);
    let archive = dir.join("fuzz.bin");
    let out = dir.join("out");
    if fs::write(&archive, data).is_ok() {
        let _ = extract_tar(&archive, &out, DEFAULT_MAX_EXTRACT_BYTES);
        let _ = extract_zip(&archive, &out, DEFAULT_MAX_EXTRACT_BYTES);
    }
    let _ = fs::remove_dir_all(&out);
});
