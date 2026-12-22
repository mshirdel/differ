use serde::Serialize;
use similar::{ChangeTag, TextDiff};
use std::{fs, path::Path};

const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiffRow {
    kind: &'static str,
    left_line: Option<usize>,
    right_line: Option<usize>,
    left_text: Option<String>,
    right_text: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileDiff {
    left_path: String,
    right_path: String,
    rows: Vec<DiffRow>,
}

#[tauri::command]
fn compare_files(left_path: String, right_path: String) -> Result<FileDiff, String> {
    let left = read_text_file(&left_path)?;
    let right = read_text_file(&right_path)?;
    let left = normalize_line_endings(&left);
    let right = normalize_line_endings(&right);
    let diff = TextDiff::from_lines(left.as_str(), right.as_str());
    let mut left_line = 1;
    let mut right_line = 1;
    let mut rows = Vec::new();

    for change in diff.iter_all_changes() {
        let text = change.to_string();
        let text = text.strip_suffix('\n').unwrap_or(&text).to_owned();
        match change.tag() {
            ChangeTag::Equal => {
                rows.push(DiffRow {
                    kind: "equal",
                    left_line: Some(left_line),
                    right_line: Some(right_line),
                    left_text: Some(text.clone()),
                    right_text: Some(text),
                });
                left_line += 1;
                right_line += 1;
            }
            ChangeTag::Delete => {
                rows.push(DiffRow {
                    kind: "remove",
                    left_line: Some(left_line),
                    right_line: None,
                    left_text: Some(text),
                    right_text: None,
                });
                left_line += 1;
            }
            ChangeTag::Insert => {
                rows.push(DiffRow {
                    kind: "add",
                    left_line: None,
                    right_line: Some(right_line),
                    left_text: None,
                    right_text: Some(text),
                });
                right_line += 1;
            }
        }
    }

    Ok(FileDiff { left_path, right_path, rows })
}

fn read_text_file(path: &str) -> Result<String, String> {
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Could not read {}: {error}", display_path(path)))?;
    if !metadata.is_file() {
        return Err(format!("{} is not a regular file.", display_path(path)));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(format!("{} is larger than the 10 MiB text file limit.", display_path(path)));
    }

    let bytes = fs::read(path)
        .map_err(|error| format!("Could not read {}: {error}", display_path(path)))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(format!("{} is larger than the 10 MiB text file limit.", display_path(path)));
    }
    decode_text(&bytes).map_err(|reason| format!("{}: {reason}", display_path(path)))
}

fn display_path(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_owned()
}

fn decode_text(bytes: &[u8]) -> Result<String, String> {
    if let Some(body) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(body.to_vec()).map_err(|_| "has malformed UTF-8 text.".to_owned());
    }
    if let Some(body) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16(body, true);
    }
    if let Some(body) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16(body, false);
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| "has an unknown or malformed text encoding.".to_owned())
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> Result<String, String> {
    if bytes.len() % 2 != 0 {
        return Err("has malformed UTF-16 text (odd byte count).".to_owned());
    }
    let units = bytes.chunks_exact(2).map(|pair| {
        let bytes = [pair[0], pair[1]];
        if little_endian { u16::from_le_bytes(bytes) } else { u16::from_be_bytes(bytes) }
    });
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .map_err(|_| "has malformed UTF-16 text.".to_owned())
}

fn normalize_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![compare_files])
        .run(tauri::generate_context!())
        .expect("error while running Differ");
}
