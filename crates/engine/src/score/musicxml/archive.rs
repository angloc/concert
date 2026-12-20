//! Resolve a single in-memory score through the MusicXML container manifest.
use super::*;
use rawzip::{CompressionMethod, ZipArchive};
use std::io::Read;

const MANIFEST: &str = "META-INF/container.xml";

fn path(name: &str) -> Result<(), String> {
    if name.len() > 1024 {
        return Err("archive path length limit exceeded".into());
    }
    if name.contains(['\\', ':', '\0']) || name.split('/').any(|p| matches!(p, "" | "." | "..")) {
        return Err(format!("invalid archive path {name:?}"));
    }
    Ok(())
}

fn rootfile(manifest: &str) -> Result<String, String> {
    let doc = document(manifest, 4096)?;
    let container = doc.root_element();
    if tag(container) != "container" {
        return Err("expected container".into());
    }
    let mut roots = children(one(container, "rootfiles")?, "rootfile").filter(|n| {
        matches!(
            n.attribute("media-type"),
            None | Some("" | "application/vnd.recordare.musicxml+xml")
        )
    });
    let name = attr(
        roots.next().ok_or("missing MusicXML rootfile")?,
        "full-path",
    )?;
    if roots.next().is_some() {
        return Err("ambiguous MusicXML rootfile".into());
    }
    path(name)?;
    Ok(name.to_owned())
}

pub(crate) fn archive(source: &str, data: &[u8]) -> Result<Score, String> {
    let zip = ZipArchive::from_slice(data).map_err(error)?;
    let mut files = BTreeMap::new();
    let mut entries = zip.entries();
    let mut total = 0u64;
    let mut ranges = Vec::new();
    while let Some(entry) = entries.next_entry().map_err(error)? {
        if files.len() >= 128 {
            return Err("archive member limit exceeded".into());
        }
        let name = std::str::from_utf8(entry.file_path().as_bytes()).map_err(error)?;
        path(name.strip_suffix('/').unwrap_or(name))?;
        total = total.saturating_add(entry.uncompressed_size_hint());
        if total > 32 * 1024 * 1024 {
            return Err("archive size limit exceeded".into());
        }
        let local = zip.get_entry(entry.wayfinder()).map_err(error)?;
        let header = local.local_header();
        if header.file_path().as_bytes() != name.as_bytes()
            || header.compression_method() != entry.compression_method()
            || entry.flags().is_encrypted()
            || header.flags().is_encrypted()
        {
            return Err(format!("inconsistent or encrypted archive entry {name}"));
        }
        ranges.push((entry.local_header_offset(), local.compressed_data_range().1));
        if files
            .insert(name, (entry.compression_method(), local))
            .is_some()
        {
            return Err(format!("duplicate archive member {name}"));
        }
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err("overlapping archive entries".into());
    }
    let load = |name: &str, limit: u64| -> Result<String, String> {
        let (method, file) = files
            .get(name)
            .ok_or_else(|| format!("missing archive member {name}"))?;
        let bytes = file.data();
        let reader: Box<dyn Read + '_> = match *method {
            CompressionMethod::STORE => Box::new(bytes),
            CompressionMethod::DEFLATE => Box::new(flate2::bufread::DeflateDecoder::new(bytes)),
            _ => return Err(format!("unsupported compression for {name}")),
        };
        let mut text = String::new();
        file.verifying_reader(reader)
            .take(limit + 1)
            .read_to_string(&mut text)
            .map_err(|e| format!("{name}: {e}"))?;
        if text.len() as u64 > limit {
            return Err(format!("{name}: inflated size limit exceeded"));
        }
        Ok(text)
    };
    let name = rootfile(&load(MANIFEST, 65536)?).map_err(|e| format!("{MANIFEST}: {e}"))?;
    read(
        &format!("{source}!/{name}"),
        &load(&name, MAX_SCORE_BYTES as u64)?,
    )
    .map_err(|e| format!("{name}: {e}"))
}
