#![no_main]

use libfuzzer_sys::fuzz_target;
use omniform_core::data::{format_json, format_xml, toml_to_json, yaml_to_json};

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = format_json(text, false);
        let _ = format_json(text, true);
        let _ = format_xml(text);
        let _ = yaml_to_json(text);
        let _ = toml_to_json(text);
    }
});
