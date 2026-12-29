//! Local UTF-8 Markdown/text import helpers for `KanonWorkspace`.

use std::borrow::Cow;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// Reads a regular UTF-8 file up to 4 MiB, returning a localized message on error.
pub(crate) fn read_text(path: &Path) -> Result<String, &'static str> {
    let metadata = std::fs::metadata(path).map_err(|_| "无法读取文件。请选择可访问的本地文件。")?;
    if !metadata.is_file() {
        return Err("请选择普通文本文件。");
    }
    if metadata.len() > MAX_BYTES {
        return Err("文件超过 4 MiB。请拆成多个文档后再导入。");
    }
    let file = File::open(path).map_err(|_| "无法读取文件。请选择可访问的本地文件。")?;
    let mut text = String::new();
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|_| "无法读取 UTF-8 文本。请另存为 UTF-8 后重试。")?;
    if text.len() as u64 > MAX_BYTES {
        return Err("文件超过 4 MiB。请拆成多个文档后再导入。");
    }
    Ok(text)
}

/// Neutralizes workspace-local archive markers (`@task(` / `@m{`) from external files
/// so imported Markdown cannot forge relationships to existing IDs.
pub(crate) fn portable_markdown(body: &str) -> Cow<'_, str> {
    let mut markers = body
        .match_indices('@')
        .filter(|(at, _)| {
            let rest = &body[*at..];
            rest.starts_with("@task(") || rest.starts_with("@m{")
        })
        .peekable();
    if markers.peek().is_none() {
        return Cow::Borrowed(body);
    }
    let mut output = String::with_capacity(body.len());
    let mut start = 0;
    for (at, _) in markers {
        output.push_str(&body[start..at]);
        output.push('＠');
        start = at + 1;
    }
    output.push_str(&body[start..]);
    Cow::Owned(output)
}
