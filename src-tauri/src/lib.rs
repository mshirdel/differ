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
    left_segments: Vec<DiffSegment>,
    right_segments: Vec<DiffSegment>,
    left_terminated: bool,
    right_terminated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiffSegment {
    text: String,
    changed: bool,
    code_point_hint: Option<String>,
}

struct RowSide<'a> {
    line: Option<usize>,
    text: Option<&'a str>,
    terminated: bool,
}

impl<'a> RowSide<'a> {
    fn line(number: usize, text: &'a str, terminated: bool) -> Self {
        Self {
            line: Some(number),
            text: Some(text),
            terminated,
        }
    }

    fn empty() -> Self {
        Self {
            line: None,
            text: None,
            terminated: false,
        }
    }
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
    let changes = diff
        .iter_all_changes()
        .map(|change| {
            let value = change.value();
            (
                change.tag(),
                value.strip_suffix('\n').unwrap_or(value).to_owned(),
                value.ends_with('\n'),
            )
        })
        .collect::<Vec<_>>();
    let mut left_line = 1;
    let mut right_line = 1;
    let mut rows = Vec::new();
    let mut index = 0;
    while index < changes.len() {
        if changes[index].0 == ChangeTag::Equal {
            let (_, text, terminated) = &changes[index];
            rows.push(make_row(
                "equal",
                RowSide::line(left_line, text, *terminated),
                RowSide::line(right_line, text, *terminated),
            ));
            left_line += 1;
            right_line += 1;
            index += 1;
            continue;
        }

        let start = index;
        while index < changes.len() && changes[index].0 != ChangeTag::Equal {
            index += 1;
        }
        let group = &changes[start..index];
        let deletes = group
            .iter()
            .filter(|change| change.0 == ChangeTag::Delete)
            .collect::<Vec<_>>();
        let inserts = group
            .iter()
            .filter(|change| change.0 == ChangeTag::Insert)
            .collect::<Vec<_>>();
        let paired = deletes.len().min(inserts.len());
        for pair_index in 0..paired {
            let left_change = deletes[pair_index];
            let right_change = inserts[pair_index];
            rows.push(make_row(
                "change",
                RowSide::line(left_line, &left_change.1, left_change.2),
                RowSide::line(right_line, &right_change.1, right_change.2),
            ));
            left_line += 1;
            right_line += 1;
        }
        for change in deletes.iter().skip(paired) {
            rows.push(make_row(
                "remove",
                RowSide::line(left_line, &change.1, change.2),
                RowSide::empty(),
            ));
            left_line += 1;
        }
        for change in inserts.iter().skip(paired) {
            rows.push(make_row(
                "add",
                RowSide::empty(),
                RowSide::line(right_line, &change.1, change.2),
            ));
            right_line += 1;
        }
    }

    Ok(FileDiff {
        left_path,
        right_path,
        rows,
    })
}

fn make_row(kind: &'static str, left: RowSide<'_>, right: RowSide<'_>) -> DiffRow {
    let (left_segments, right_segments) = match (left.text, right.text) {
        (Some(left), Some(right)) if kind == "change" => inline_segments(left, right),
        (Some(left), _) => (plain_segments(left), Vec::new()),
        (_, Some(right)) => (Vec::new(), plain_segments(right)),
        _ => (Vec::new(), Vec::new()),
    };
    DiffRow {
        kind,
        left_line: left.line,
        right_line: right.line,
        left_text: left.text.map(str::to_owned),
        right_text: right.text.map(str::to_owned),
        left_segments,
        right_segments,
        left_terminated: left.terminated,
        right_terminated: right.terminated,
    }
}

fn plain_segments(text: &str) -> Vec<DiffSegment> {
    if text.is_empty() {
        return Vec::new();
    }
    vec![DiffSegment {
        text: text.to_owned(),
        changed: false,
        code_point_hint: None,
    }]
}

fn inline_segments(left: &str, right: &str) -> (Vec<DiffSegment>, Vec<DiffSegment>) {
    let diff = TextDiff::from_chars(left, right);
    let mut left_segments = Vec::new();
    let mut right_segments = Vec::new();
    for change in diff.iter_all_changes() {
        let text = change.value();
        match change.tag() {
            ChangeTag::Equal => {
                push_segment(&mut left_segments, text, false);
                push_segment(&mut right_segments, text, false);
            }
            ChangeTag::Delete => push_segment(&mut left_segments, text, true),
            ChangeTag::Insert => push_segment(&mut right_segments, text, true),
        }
    }
    (left_segments, right_segments)
}

fn push_segment(segments: &mut Vec<DiffSegment>, text: &str, changed: bool) {
    for character in text.chars() {
        let hint = changed.then(|| format!("U+{:04X}", character as u32));
        if let Some(last) = segments
            .last_mut()
            .filter(|last| last.changed == changed && !changed)
        {
            last.text.push(character);
        } else {
            segments.push(DiffSegment {
                text: character.to_string(),
                changed,
                code_point_hint: hint,
            });
        }
    }
}

fn read_text_file(path: &str) -> Result<String, String> {
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Could not read {}: {error}", display_path(path)))?;
    if !metadata.is_file() {
        return Err(format!("{} is not a regular file.", display_path(path)));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(format!(
            "{} is larger than the 10 MiB text file limit.",
            display_path(path)
        ));
    }

    let bytes = fs::read(path)
        .map_err(|error| format!("Could not read {}: {error}", display_path(path)))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(format!(
            "{} is larger than the 10 MiB text file limit.",
            display_path(path)
        ));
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
        return String::from_utf8(body.to_vec())
            .map_err(|_| "has malformed UTF-8 text.".to_owned());
    }
    if let Some(body) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return decode_utf16(body, true);
    }
    if let Some(body) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16(body, false);
    }
    String::from_utf8(bytes.to_vec())
        .map_err(|_| "has an unknown or malformed text encoding.".to_owned())
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> Result<String, String> {
    if bytes.len() % 2 != 0 {
        return Err("has malformed UTF-16 text (odd byte count).".to_owned());
    }
    let units = bytes.chunks_exact(2).map(|pair| {
        let bytes = [pair[0], pair[1]];
        if little_endian {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    static NEXT_FILE: AtomicUsize = AtomicUsize::new(0);

    struct Pair(PathBuf, PathBuf);

    impl Pair {
        fn new(left: &[u8], right: &[u8]) -> Self {
            let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
            let directory =
                std::env::temp_dir().join(format!("differ-test-{}-{id}", std::process::id()));
            fs::create_dir_all(&directory).unwrap();
            let left_path = directory.join("left.txt");
            let right_path = directory.join("right.txt");
            fs::write(&left_path, left).unwrap();
            fs::write(&right_path, right).unwrap();
            Self(left_path, right_path)
        }

        fn compare(&self) -> FileDiff {
            compare_files(
                self.0.to_string_lossy().into_owned(),
                self.1.to_string_lossy().into_owned(),
            )
            .unwrap()
        }
    }

    impl Drop for Pair {
        fn drop(&mut self) {
            if let Some(directory) = self.0.parent() {
                let _ = fs::remove_dir_all(directory);
            }
        }
    }

    #[test]
    fn pairs_replaced_lines_and_reports_inline_character_changes() {
        let pair = Pair::new(b"keep\nbefore\nend\n", b"keep\nafter\nend\n");
        let diff = pair.compare();
        assert_eq!(diff.rows.len(), 3);
        assert_eq!(diff.rows[1].kind, "change");
        assert_eq!(diff.rows[1].left_text.as_deref(), Some("before"));
        assert_eq!(diff.rows[1].right_text.as_deref(), Some("after"));
        assert!(diff.rows[1]
            .left_segments
            .iter()
            .any(|segment| segment.changed));
        assert!(diff.rows[1]
            .right_segments
            .iter()
            .any(|segment| segment.changed));
    }

    #[test]
    fn compares_newline_styles_equivalently_but_keeps_missing_final_newline_visible() {
        let same_lines = Pair::new("one\r\ntwo\n".as_bytes(), "one\rtwo\r".as_bytes()).compare();
        assert!(same_lines.rows.iter().all(|row| row.kind == "equal"));

        let final_newline = Pair::new(b"same\n", b"same").compare();
        assert_eq!(final_newline.rows.len(), 1);
        assert_eq!(final_newline.rows[0].kind, "change");
        assert_eq!(
            final_newline.rows[0].left_text,
            final_newline.rows[0].right_text
        );
        assert_ne!(
            final_newline.rows[0].left_terminated,
            final_newline.rows[0].right_terminated
        );
    }

    #[test]
    fn keeps_whitespace_and_unicode_code_points_exact() {
        let pair = Pair::new("café\n a\n".as_bytes(), "cafe\u{301}\na\n".as_bytes());
        let diff = pair.compare();
        assert_eq!(diff.rows[0].kind, "change");
        assert_ne!(diff.rows[0].left_text, diff.rows[0].right_text);
        assert_eq!(diff.rows[1].kind, "change");
        assert_eq!(diff.rows[1].left_text.as_deref(), Some(" a"));
        assert_eq!(diff.rows[1].right_text.as_deref(), Some("a"));
        assert!(diff.rows[0]
            .left_segments
            .iter()
            .chain(&diff.rows[0].right_segments)
            .any(|segment| segment.code_point_hint.is_some()));
    }

    #[test]
    fn decodes_bom_utf16_and_rejects_malformed_or_unknown_encodings() {
        let utf16 = [0xff, 0xfe, b'a', 0x00, b'\n', 0x00];
        let pair = Pair::new(&utf16, b"a\n");
        assert!(pair.compare().rows.iter().all(|row| row.kind == "equal"));
        assert_eq!(decode_text(&[0xfe, 0xff, 0x00, b'a']).unwrap(), "a");
        assert!(decode_text(&[0xff, 0xfe, 0x00]).is_err());
        assert!(decode_text(&[0xff, 0xfe, 0x00, 0xd8]).is_err());
        assert!(decode_text(&[0x80]).is_err());
    }
}
