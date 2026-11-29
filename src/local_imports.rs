//! Private staging shared by the desktop picker and the project backend.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub const MAX_ATTACHMENTS: usize = 20;

pub fn byte_limit() -> u64 {
    std::env::var("AE_IMPORT_MAX_MIB")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(64)
        .clamp(1, 256)
        * 1024
        * 1024
}

pub fn attachment_limit() -> usize {
    std::env::var("AE_IMPORT_MAX_ATTACHMENTS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(MAX_ATTACHMENTS)
        .clamp(1, MAX_ATTACHMENTS)
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub id: String,
    pub name: String,
    pub digest: String,
    pub bytes: u64,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn safe_segment(name: &str) -> bool {
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !name.is_empty()
        && name.len() <= 180
        && !matches!(name, "." | "..")
        && !name.ends_with(['.', ' '])
        && !name
            .chars()
            .any(|c| c.is_control() || "/\\:<>|\"?*".contains(c))
        && !matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !base
            .strip_prefix("COM")
            .or_else(|| base.strip_prefix("LPT"))
            .is_some_and(|suffix| {
                matches!(
                    suffix,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
}

fn directory(root: &Path) -> io::Result<PathBuf> {
    let base = root.canonicalize()?.join("local-imports");
    safe_dir(&base)?;
    Ok(base)
}

fn safe_dir(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if !is_link(&fs::symlink_metadata(path)?) && fs::symlink_metadata(path)?.is_dir() {
                Ok(())
            } else {
                Err(invalid("Unsafe import directory"))
            }
        }
        Err(error) => Err(error),
    }
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

pub fn ext(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn stream(
    mut source: impl Read,
    mut sink: impl Write,
    cap: u64,
    cancelled: &AtomicBool,
) -> io::Result<(u64, String)> {
    let mut buffer = [0; 64 * 1024];
    let mut size = 0;
    let mut hash = Sha256::new();
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Import cancelled",
            ));
        }
        let count = source.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        size += count as u64;
        if size > cap {
            return Err(invalid("Import exceeds the byte limit"));
        }
        sink.write_all(&buffer[..count])?;
        hash.update(&buffer[..count]);
    }
    Ok((size, hex::encode(hash.finalize())))
}

#[cfg(any(feature = "desktop", test))]
pub fn stage(
    root: &Path,
    name: &str,
    source: impl Read,
    cancelled: &AtomicBool,
) -> io::Result<Receipt> {
    if !safe_segment(name) || name.starts_with('.') {
        return Err(invalid("Unsafe file name"));
    }
    let id = hex::encode(rand::random::<[u8; 16]>());
    let folder = directory(root)?.join(&id);
    fs::create_dir(&folder)?;
    let path = folder.join(name);
    let result = (|| {
        let (bytes, digest) = stream(
            source,
            fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&path)?,
            byte_limit(),
            cancelled,
        )?;
        inspect(&path, name)?;
        Ok(Receipt {
            id,
            name: name.into(),
            digest,
            bytes,
        })
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(folder);
    }
    result
}

pub fn resolve(root: &Path, receipt: &Receipt) -> io::Result<PathBuf> {
    if receipt.id.len() != 32
        || !receipt.id.bytes().all(|b| b.is_ascii_hexdigit())
        || !safe_segment(&receipt.name)
        || receipt.bytes > byte_limit()
    {
        return Err(invalid("Invalid import receipt"));
    }
    let folder = directory(root)?.join(&receipt.id);
    let meta = fs::symlink_metadata(&folder)?;
    if !meta.is_dir() || is_link(&meta) {
        return Err(invalid("Unsafe import folder"));
    }
    let path = folder.join(&receipt.name);
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_file() || is_link(&meta) || meta.len() != receipt.bytes {
        return Err(invalid("Imported file changed"));
    }
    let (bytes, digest) = stream(
        fs::File::open(&path)?,
        io::sink(),
        byte_limit(),
        &AtomicBool::new(false),
    )?;
    if bytes != receipt.bytes || digest != receipt.digest {
        return Err(invalid("Imported file changed"));
    }
    Ok(path)
}

fn archive(path: &Path) -> io::Result<zip::ZipArchive<fs::File>> {
    use io::{Seek, SeekFrom};
    let mut file = fs::File::open(path)?;
    let length = file.metadata()?.len();
    if length > byte_limit() {
        return Err(invalid("ZIP exceeds the input byte limit"));
    }
    let trailer = length.min(65_557);
    file.seek(SeekFrom::Start(length - trailer))?;
    let mut tail = Vec::new();
    (&mut file).take(trailer).read_to_end(&mut tail)?;
    let directory = tail
        .windows(22)
        .enumerate()
        .rev()
        .find_map(|(position, record)| {
            if &record[..4] != b"PK\x05\x06" {
                return None;
            }
            let comment = u16::from_le_bytes(record[20..22].try_into().unwrap()) as usize;
            (position + 22 + comment == tail.len()).then_some(record)
        })
        .ok_or_else(|| invalid("ZIP end-of-directory record is missing"))?;
    let entries = u16::from_le_bytes(directory[10..12].try_into().unwrap());
    let central_bytes = u32::from_le_bytes(directory[12..16].try_into().unwrap());
    if directory[4..8] != [0; 4]
        || directory[8..10] != directory[10..12]
        || entries > 5000
        || central_bytes > 8 * 1024 * 1024
    {
        return Err(invalid(
            "ZIP directory exceeds import limits or spans multiple volumes",
        ));
    }
    file.seek(SeekFrom::Start(0))?;
    let archive = zip::ZipArchive::new(file).map_err(io::Error::other)?;
    if archive.len() != usize::from(entries) {
        return Err(invalid(
            "ZIP directory size differs from its declared entry count",
        ));
    }
    Ok(archive)
}

fn check_archive_entry(file: &zip::read::ZipFile<'_, fs::File>) -> io::Result<()> {
    let name = file.name().trim_end_matches('/');
    if file.enclosed_name().is_none()
        || file.is_symlink()
        || name.len() > 240
        || !name.split('/').all(safe_segment)
    {
        return Err(invalid("ZIP contains an unsafe path or link"));
    }
    if file.size() > byte_limit()
        || file.size() > file.compressed_size().saturating_mul(300).max(1024 * 1024)
    {
        return Err(invalid("ZIP entry exceeds expansion limits"));
    }
    Ok(())
}

pub fn inspect(path: &Path, name: &str) -> io::Result<String> {
    let kind = ext(name);
    let mut file = fs::File::open(path)?;
    let mut sample = Vec::new();
    (&mut file).take(16 * 1024).read_to_end(&mut sample)?;
    let is = |magic: &[u8]| sample.starts_with(magic);
    match kind.as_str() {
        "txt" | "md" | "json" | "lua" | "luau" | "obj" | "gltf" => {
            let text = match std::str::from_utf8(&sample) {
                Ok(text) => text,
                Err(error) if error.error_len().is_none() => {
                    std::str::from_utf8(&sample[..error.valid_up_to()]).unwrap_or("")
                }
                _ => return Err(invalid("Expected UTF-8 text")),
            };
            if text.contains('\0') {
                return Err(invalid("Text contains binary data"));
            }
            if (kind == "json" || kind == "gltf")
                && !text
                    .trim_start_matches('\u{feff}')
                    .trim_start()
                    .starts_with(['{', '['])
            {
                return Err(invalid("Expected a JSON object or array"));
            }
            Ok(text.chars().take(2400).collect())
        }
        "png" | "jpeg" | "jpg" | "webp" | "gif" => {
            let reader = image::ImageReader::new(io::BufReader::new(fs::File::open(path)?))
                .with_guessed_format()?;
            let expected = match kind.as_str() {
                "png" => image::ImageFormat::Png,
                "gif" => image::ImageFormat::Gif,
                "webp" => image::ImageFormat::WebP,
                _ => image::ImageFormat::Jpeg,
            };
            if reader.format() != Some(expected) {
                return Err(invalid("Image type does not match the extension"));
            }
            let (w, h) = reader.into_dimensions().map_err(io::Error::other)?;
            if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 16_777_216 {
                return Err(invalid("Image dimensions exceed the preview limit"));
            }
            Ok(format!("{w} × {h} pixels"))
        }
        "zip" | "docx" => {
            let mut zip = archive(path)?;
            let mut total: u64 = 0;
            let mut names = std::collections::HashSet::new();
            let mut listing = Vec::new();
            for i in 0..zip.len() {
                let entry = zip.by_index(i).map_err(io::Error::other)?;
                check_archive_entry(&entry)?;
                if !names.insert(entry.name().trim_end_matches('/').to_lowercase()) {
                    return Err(invalid("ZIP contains duplicate paths"));
                }
                if !entry.is_dir() && listing.len() < 12 {
                    listing.push(entry.name().to_owned());
                }
                total = total.saturating_add(entry.size());
                if total > byte_limit() * 2 {
                    return Err(invalid("ZIP exceeds the total decompression limit"));
                }
            }
            if kind == "docx" {
                let xml = zip.by_name("word/document.xml").map_err(io::Error::other)?;
                return xml_text(xml, b"w:t");
            }
            Ok(format!(
                "ZIP archive: {} entries, {total} expanded bytes\n{}",
                zip.len(),
                listing.join("\n")
            ))
        }
        "pdf" if is(b"%PDF-") => Ok("PDF document, text extraction requires pdftotext".into()),
        "wav" if is(b"RIFF") && sample.get(8..12) == Some(b"WAVE") => wav_summary(&sample),
        "ogg" if is(b"OggS") => Ok("Ogg audio".into()),
        "mp3"
            if is(b"ID3")
                || (sample.first() == Some(&255)
                    && sample.get(1).is_some_and(|b| b & 0xe0 == 0xe0)) =>
        {
            Ok("MP3 audio".into())
        }
        "mp4" | "mov"
            if sample
                .get(4..8)
                .is_some_and(|m| matches!(m, b"ftyp" | b"moov" | b"mdat" | b"wide")) =>
        {
            Ok("ISO media container".into())
        }
        "webm" if is(b"\x1a\x45\xdf\xa3") => Ok("WebM media container".into()),
        "glb"
            if is(b"glTF\x02\0\0\0")
                && sample.len() >= 12
                && u64::from(u32::from_le_bytes(sample[8..12].try_into().unwrap()))
                    == fs::metadata(path)?.len() =>
        {
            glb_summary(path, &sample)
        }
        "fbx" if is(b"Kaydara FBX Binary") || is(b"; FBX") => Ok("FBX model reference".into()),
        "blend" if is(b"BLENDER") => Ok("Blender project reference".into()),
        "rbxm" | "rbxl" if is(b"<roblox!") => {
            Ok("Roblox binary container; header inspection only".into())
        }
        "rbxmx" | "rbxlx" if sample.windows(7).any(|w| w == b"<roblox") => roblox_xml_summary(path),
        _ => Err(invalid(
            "Unsupported file type or the file header does not match its extension",
        )),
    }
}

fn wav_summary(sample: &[u8]) -> io::Result<String> {
    let mut pos = 12;
    let mut summary = None;
    while let Some(header) = sample.get(pos..pos + 8) {
        let size = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        pos += 8;
        if &header[..4] == b"fmt " && size >= 16 {
            if let Some(format) = sample.get(pos..pos + 16) {
                let channels = u16::from_le_bytes(format[2..4].try_into().unwrap());
                let rate = u32::from_le_bytes(format[4..8].try_into().unwrap());
                let bytes_per_second = u32::from_le_bytes(format[8..12].try_into().unwrap());
                let bits = u16::from_le_bytes(format[14..16].try_into().unwrap());
                if channels == 0 || rate == 0 || bytes_per_second == 0 {
                    return Err(invalid("Invalid WAV format metadata"));
                }
                summary = Some((
                    format!("WAV audio, {channels} channels, {rate} Hz, {bits} bits"),
                    bytes_per_second,
                ));
            }
        }
        if &header[..4] == b"data" {
            if let Some((text, bytes_per_second)) = summary {
                return Ok(format!(
                    "{text}, estimated duration {:.2} s",
                    size as f64 / f64::from(bytes_per_second)
                ));
            }
            break;
        }
        pos = pos.saturating_add(size).saturating_add(size % 2);
        if pos >= sample.len() {
            break;
        }
    }
    Ok(summary
        .map(|(text, _)| text)
        .unwrap_or_else(|| "WAV container, format metadata outside preview range".into()))
}

fn glb_summary(path: &Path, sample: &[u8]) -> io::Result<String> {
    use io::{Seek, SeekFrom};
    let chunk = sample
        .get(12..20)
        .ok_or_else(|| invalid("GLB JSON chunk missing"))?;
    let size = u64::from(u32::from_le_bytes(chunk[..4].try_into().unwrap()));
    if &chunk[4..] != b"JSON" || size > fs::metadata(path)?.len().saturating_sub(20) {
        return Err(invalid("Invalid GLB JSON chunk"));
    }
    if size > 1024 * 1024 {
        return Ok("GLB model, scene metadata exceeds the preview budget".into());
    }
    let mut file = fs::File::open(path)?;
    file.seek(SeekFrom::Start(20))?;
    let json: serde_json::Value =
        serde_json::from_reader(file.take(size)).map_err(io::Error::other)?;
    Ok([
        "scenes",
        "nodes",
        "meshes",
        "skins",
        "animations",
        "materials",
    ]
    .iter()
    .map(|key| format!("{key}: {}", json[key].as_array().map_or(0, Vec::len)))
    .collect::<Vec<_>>()
    .join(", "))
}

fn roblox_xml_summary(path: &Path) -> io::Result<String> {
    use quick_xml::events::Event;
    let mut xml =
        quick_xml::Reader::from_reader(io::BufReader::new(fs::File::open(path)?.take(512 * 1024)));
    let mut buffer = Vec::new();
    let mut classes = std::collections::BTreeMap::new();
    let mut root = false;
    loop {
        match xml.read_event_into(&mut buffer) {
            Ok(Event::Start(event)) if !root => {
                if event.name().as_ref() != b"roblox" {
                    return Err(invalid("Expected Roblox XML root"));
                }
                root = true;
            }
            Ok(Event::Start(event) | Event::Empty(event)) if event.name().as_ref() == b"Item" => {
                for attr in event.attributes() {
                    let attr = attr.map_err(io::Error::other)?;
                    if attr.key.as_ref() == b"class" && attr.value.len() <= 64 {
                        let value = String::from_utf8_lossy(&attr.value).into_owned();
                        *classes.entry(value).or_insert(0usize) += 1;
                    }
                }
            }
            Ok(Event::DocType(_)) => {
                return Err(invalid("XML document type declarations are not supported"))
            }
            Ok(Event::Eof) => break,
            Err(_) if xml.buffer_position() >= 512 * 1024 && root => break,
            Err(e) => return Err(io::Error::other(e)),
            _ => {}
        }
        buffer.clear();
    }
    if !root {
        return Err(invalid("Expected Roblox XML root"));
    }
    let classes = classes
        .iter()
        .take(24)
        .map(|(name, count)| format!("{name}: {count}"))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "Roblox XML class counts from up to 512 KiB: {classes}"
    ))
}

#[allow(dead_code)]
/// Scan large text references with bounded memory and keep the best matching chunks.
pub fn relevant_text(path: &Path, query: &str, limit: usize) -> io::Result<String> {
    let lower = query.to_lowercase();
    let terms: std::collections::HashSet<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|term| term.chars().count() >= 4)
        .take(24)
        .collect();
    let mut source = fs::File::open(path)?;
    let mut buffer = [0u8; 4096];
    let mut best = Vec::new();
    let mut offset = 0;
    loop {
        let n = source.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        let text = String::from_utf8_lossy(&buffer[..n]);
        let normalized = text.to_lowercase();
        let score = terms
            .iter()
            .filter(|term| normalized.contains(**term))
            .count();
        if best.len() < 2 || best.iter().any(|(previous, _, _)| *previous < score) {
            best.push((score, offset, text.into_owned()));
            best.sort_by_key(|(score, position, _)| (std::cmp::Reverse(*score), *position));
            best.truncate(2);
        }
        offset += n;
    }
    let mut excerpt = String::new();
    for (_, offset, text) in best {
        if limit >= 80 {
            excerpt.push_str(&format!("[byte {offset}] "));
        }
        let window = (limit / 2).saturating_sub(16).max(1);
        let start = text
            .split_inclusive('\n')
            .scan(0, |offset, line| {
                let previous = *offset;
                *offset += line.len();
                Some((previous, line))
            })
            .find_map(|(position, line)| {
                let normalized = line.to_lowercase();
                if normalized.len() != line.len() {
                    return terms
                        .iter()
                        .any(|term| normalized.contains(term))
                        .then_some(position);
                }
                terms
                    .iter()
                    .filter_map(|term| normalized.find(term))
                    .min()
                    .map(|at| position + at)
            })
            .unwrap_or(0);
        let mut start = start.saturating_sub(window / 4);
        while !text.is_char_boundary(start) {
            start -= 1;
        }
        excerpt.extend(text[start..].chars().take(window));
        excerpt.push('\n');
    }
    Ok(excerpt)
}

fn xml_text(xml: impl Read, tag: &[u8]) -> io::Result<String> {
    let mut reader = quick_xml::Reader::from_reader(io::BufReader::new(xml.take(256 * 1024)));
    let mut buffer = Vec::new();
    let mut text = String::new();
    let mut inside = false;
    while text.len() < 6000 {
        use quick_xml::events::Event;
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Start(node)) if node.name().as_ref() == tag => inside = true,
            Ok(Event::End(node)) if node.name().as_ref() == tag => {
                inside = false;
                text.push(' ');
            }
            Ok(Event::Text(node)) if inside => {
                text.push_str(&node.decode().map_err(io::Error::other)?)
            }
            Ok(Event::DocType(_)) => {
                return Err(invalid("XML document type declarations are not supported"))
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(io::Error::other(error)),
            _ => {}
        }
        buffer.clear();
    }
    Ok(text.chars().take(2400).collect())
}

fn vault_file(name: &str) -> bool {
    matches!(
        ext(name).as_str(),
        "md" | "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "gif"
            | "pdf"
            | "wav"
            | "mp3"
            | "ogg"
            | "mp4"
            | "mov"
            | "webm"
            | "txt"
            | "json"
            | "canvas"
    )
}

/// Preserve notes and supported assets while excluding vault configuration and plugins.
pub fn extract_vault(path: &Path, vault: &Path, id: &str) -> io::Result<usize> {
    extract_archive(path, vault, id, true)
}

pub fn extract_project(path: &Path, project: &Path, id: &str) -> io::Result<usize> {
    extract_archive(path, project, id, false)
}

fn extract_archive(path: &Path, root: &Path, id: &str, vault: bool) -> io::Result<usize> {
    let root = root.canonicalize()?;
    let destination = root.join(format!("Imported-{id}"));
    let stage = root.join(format!(".import-{id}"));
    fs::create_dir(&stage)?;
    let result = (|| {
        let mut zip = archive(path)?;
        let mut left = byte_limit() * 2;
        let mut count = 0;
        let mut names = std::collections::HashSet::new();
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(io::Error::other)?;
            check_archive_entry(&entry)?;
            if !names.insert(entry.name().trim_end_matches('/').to_lowercase()) {
                return Err(invalid("ZIP contains duplicate paths"));
            }
            let kind = ext(entry.name());
            let asset = !vault
                && matches!(
                    kind.as_str(),
                    "docx"
                        | "lua"
                        | "luau"
                        | "fbx"
                        | "obj"
                        | "glb"
                        | "gltf"
                        | "blend"
                        | "rbxl"
                        | "rbxlx"
                        | "rbxm"
                        | "rbxmx"
                        | "bin"
                        | "mtl"
                );
            if entry.is_dir()
                || entry.name().split('/').any(|part| part.starts_with('.'))
                || !(vault_file(entry.name()) || asset)
            {
                continue;
            }
            let target = stage.join(
                entry
                    .enclosed_name()
                    .ok_or_else(|| invalid("Unsafe ZIP path"))?,
            );
            fs::create_dir_all(
                target
                    .parent()
                    .ok_or_else(|| invalid("Invalid note path"))?,
            )?;
            let (size, _) = stream(
                &mut entry,
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(target)?,
                left,
                &AtomicBool::new(false),
            )?;
            left -= size;
            if !vault || kind == "md" {
                count += 1;
            }
        }
        if count == 0 {
            return Err(invalid(if vault {
                "ZIP contains no Markdown notes"
            } else {
                "ZIP contains no supported project files"
            }));
        }
        if destination.exists() {
            return Err(invalid("This archive import already exists"));
        }
        fs::rename(&stage, &destination)?;
        Ok(count)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result
}

pub fn save_copy(source: &Path, destination: &Path, receipt: &Receipt) -> io::Result<()> {
    let temp = destination.with_file_name(format!(".drz-import-{}.tmp", receipt.id));
    let output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        let (size, digest) = stream(
            fs::File::open(source)?,
            output,
            byte_limit(),
            &AtomicBool::new(false),
        )?;
        if size != receipt.bytes || digest != receipt.digest {
            return Err(invalid("Import changed during copy"));
        }
        fs::hard_link(&temp, destination)
    })();
    let _ = fs::remove_file(temp);
    result
}

#[cfg(feature = "desktop")]
pub fn stage_folder(root: &Path, folder: &Path, cancelled: &AtomicBool) -> io::Result<Receipt> {
    use zip::write::SimpleFileOptions;
    let folder = folder.canonicalize()?;
    let scratch = directory(root)?.join(hex::encode(rand::random::<[u8; 16]>()));
    fs::create_dir(&scratch)?;
    let archive = scratch.join("Vault.zip");
    let result = (|| {
        let mut writer = zip::ZipWriter::new(
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&archive)?,
        );
        let mut left = byte_limit();
        for (index, entry) in walkdir::WalkDir::new(&folder)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
            .enumerate()
        {
            if cancelled.load(Ordering::Relaxed) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "Import cancelled",
                ));
            }
            if index >= 5000 {
                return Err(invalid("Vault folder contains too many entries"));
            }
            let entry = entry.map_err(io::Error::other)?;
            if !entry.file_type().is_file() || !vault_file(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let relative = entry
                .path()
                .strip_prefix(&folder)
                .map_err(io::Error::other)?;
            let name = relative
                .to_str()
                .ok_or_else(|| invalid("Vault note name must be Unicode"))?
                .replace('\\', "/");
            let name = if folder
                .file_name()
                .is_some_and(|name| name == "Ae Studio Academy")
            {
                format!("Ae Studio Academy/{name}")
            } else {
                name
            };
            if !name.split('/').all(safe_segment) || name.len() > 240 {
                return Err(invalid("Unsafe vault note path"));
            }
            writer
                .start_file(
                    name,
                    SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
                )
                .map_err(io::Error::other)?;
            let (size, _) = stream(fs::File::open(entry.path())?, &mut writer, left, cancelled)?;
            left -= size;
        }
        writer.finish().map_err(io::Error::other)?;
        stage(root, "Vault.zip", fs::File::open(&archive)?, cancelled)
    })();
    let _ = fs::remove_dir_all(scratch);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn inspects_glb_wav_and_roblox_xml_without_executing_content() {
        let temp = std::env::temp_dir().join(format!("drz-formats-{}", rand::random::<u64>()));
        fs::create_dir(&temp).unwrap();
        let result = std::panic::catch_unwind(|| {
            let flag = AtomicBool::new(false);
            let roblox = br#"<roblox><Item class="Model"/><Item class="Script"><Properties><ProtectedString name="Source">error("must not run")</ProtectedString></Properties></Item></roblox>"#;
            let receipt = stage(&temp, "Example.rbxmx", &roblox[..], &flag).unwrap();
            let description = inspect(&resolve(&temp, &receipt).unwrap(), &receipt.name).unwrap();
            assert!(description.contains("Model: 1") && description.contains("Script: 1"));
            assert!(!description.contains("must not run"));
            let scene = br#"{"asset":{"version":"2.0"},"meshes":[{}],"animations":[{},{}]} "#;
            let mut glb = b"glTF\x02\0\0\0".to_vec();
            glb.extend_from_slice(&((20 + scene.len()) as u32).to_le_bytes());
            glb.extend_from_slice(&(scene.len() as u32).to_le_bytes());
            glb.extend_from_slice(b"JSON");
            glb.extend_from_slice(scene);
            let receipt = stage(&temp, "Scene.glb", &glb[..], &flag).unwrap();
            let description = inspect(&resolve(&temp, &receipt).unwrap(), &receipt.name).unwrap();
            assert!(description.contains("meshes: 1") && description.contains("animations: 2"));
            let wav = sample_wav();
            let receipt = stage(&temp, "Tone.wav", &wav[..], &flag).unwrap();
            let description = inspect(&resolve(&temp, &receipt).unwrap(), &receipt.name).unwrap();
            assert!(description.contains("8000 Hz") && description.contains("0.01 s"));
        });
        fs::remove_dir_all(temp).unwrap();
        result.unwrap();
    }

    fn sample_wav() -> Vec<u8> {
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&196_u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&8000_u32.to_le_bytes());
        wav.extend_from_slice(&16000_u32.to_le_bytes());
        wav.extend_from_slice(&2_u16.to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&160_u32.to_le_bytes());
        wav.resize(204, 0);
        wav
    }

    #[test]
    fn stages_checks_and_extracts_without_overwriting() {
        let temp = std::env::temp_dir().join(format!("drz-test-{}", rand::random::<u64>()));
        fs::create_dir(&temp).unwrap();
        let result = std::panic::catch_unwind(|| {
            let make_zip = |name| {
                let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
                zip.start_file(name, SimpleFileOptions::default()).unwrap();
                zip.write_all(b"# Reference").unwrap();
                zip.finish().unwrap().into_inner()
            };
            let flag = AtomicBool::new(false);
            assert!(stage(
                &temp,
                "malicious.zip",
                make_zip("../outside.md").as_slice(),
                &flag
            )
            .is_err());
            assert!(stage(&temp, "fake.png", b"not an image".as_slice(), &flag).is_err());
            let receipt = stage(
                &temp,
                "Vault.zip",
                make_zip("Notes/game.md").as_slice(),
                &flag,
            )
            .unwrap();
            let input = resolve(&temp, &receipt).unwrap();
            assert_eq!(extract_vault(&input, &temp, &receipt.id).unwrap(), 1);
            assert!(extract_vault(&input, &temp, &receipt.id).is_err());
            let note = temp
                .join(format!("Imported-{}", receipt.id))
                .join("Notes/game.md");
            assert_eq!(fs::read_to_string(note).unwrap(), "# Reference");
            fs::write(input, b"modified").unwrap();
            assert!(resolve(&temp, &receipt).is_err());
            flag.store(true, Ordering::Relaxed);
            assert_eq!(
                stage(&temp, "cancel.txt", b"test".as_slice(), &flag)
                    .err()
                    .unwrap()
                    .kind(),
                io::ErrorKind::Interrupted
            );
        });
        fs::remove_dir_all(temp).unwrap();
        result.unwrap();
    }
}
