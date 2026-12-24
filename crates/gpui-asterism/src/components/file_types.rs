//! Which files a [`FileInput`](super::FileInput) takes: HTML's `accept`
//! lists, and the MIME types a browser gives files by their extension.

use std::path::Path;

/// The files an `accept` list names, as `validateFiles` in Astryx's
/// `FileInput.tsx` reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Accept(Vec<Kind>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    /// The end of a name, its dot included.
    Extension(String),
    /// The start of a MIME type, its slash included.
    Family(String),
    Type(String),
}

impl Accept {
    /// Reads a list such as `image/*,.pdf`; `None` for an empty one, which
    /// takes every file.
    pub(super) fn parse(list: &str) -> Option<Self> {
        if list.is_empty() {
            return None;
        }
        let kinds = list.split(',').map(|kind| {
            let kind = kind.trim().to_lowercase();
            if kind.starts_with('.') {
                Kind::Extension(kind)
            } else if let Some(family) = kind.strip_suffix('*').filter(|f| f.ends_with('/')) {
                Kind::Family(family.to_owned())
            } else {
                Kind::Type(kind)
            }
        });
        Some(Self(kinds.collect()))
    }

    /// Whether the file called `name` is one of them.
    pub(super) fn takes(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        let mime = mime_type(&name);
        self.0.iter().any(|kind| match kind {
            Kind::Extension(extension) => name.ends_with(extension.as_str()),
            Kind::Family(family) => mime.starts_with(family.as_str()),
            Kind::Type(kind) => mime == kind,
        })
    }
}

/// The MIME type Chrome gives a file of this lowercase name, or an empty one
/// for a type it does not know (`kPrimaryMappings` and `kSecondaryMappings`
/// in Chromium's `net/base/mime_util.cc`, with the office and archive types
/// it asks the system for).
fn mime_type(name: &str) -> &'static str {
    let extension = Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    match extension {
        "apng" => "image/apng",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "gif" => "image/gif",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "ico" => "image/x-icon",
        "jpg" | "jpeg" | "jfif" | "pjp" | "pjpeg" => "image/jpeg",
        "png" => "image/png",
        "svg" | "svgz" => "image/svg+xml",
        "tif" | "tiff" => "image/tiff",
        "webp" => "image/webp",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "m4a" => "audio/x-m4a",
        "mid" | "midi" => "audio/midi",
        "mp3" => "audio/mpeg",
        "oga" | "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "weba" => "audio/webm",
        "avi" => "video/x-msvideo",
        "m4v" | "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        "mov" | "qt" => "video/quicktime",
        "mpeg" | "mpg" => "video/mpeg",
        "ogm" | "ogv" => "video/ogg",
        "webm" => "video/webm",
        "css" => "text/css",
        "csv" => "text/csv",
        "ehtml" | "htm" | "html" | "shtm" | "shtml" => "text/html",
        "ics" => "text/calendar",
        "js" | "mjs" => "text/javascript",
        "md" | "markdown" => "text/markdown",
        "text" | "txt" => "text/plain",
        "vcf" => "text/x-vcard",
        "xml" => "text/xml",
        "otf" => "font/otf",
        "ttf" => "font/ttf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "7z" => "application/x-7z-compressed",
        "bz2" => "application/x-bzip2",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "epub" => "application/epub+zip",
        "gz" | "tgz" => "application/gzip",
        "json" => "application/json",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "odt" => "application/vnd.oasis.opendocument.text",
        "pdf" => "application/pdf",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "ps" | "eps" | "ai" => "application/postscript",
        "rar" => "application/vnd.rar",
        "rtf" => "application/rtf",
        "tar" => "application/x-tar",
        "wasm" => "application/wasm",
        "xhtml" | "xht" | "xhtm" => "application/xhtml+xml",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "zip" => "application/zip",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn takes(accept: &str, name: &str) -> bool {
        Accept::parse(accept).is_none_or(|accept| accept.takes(name))
    }

    #[test]
    fn accept_lists_read_as_in_html() {
        assert!(takes(".pdf,.doc", "Report.PDF"));
        assert!(takes(" .PDF , .doc", "report.pdf"));
        assert!(!takes(".pdf", "report.pdf.exe"));
        assert!(takes("image/*", "beach.JPG"));
        assert!(!takes("image/*", "notes.txt"));
        assert!(takes("image/png,application/pdf", "report.pdf"));
        assert!(!takes("image/png", "beach.jpg"));
    }

    #[test]
    fn a_file_of_no_known_type_is_taken_by_name_only() {
        assert!(!takes("image/*", "README"));
        assert!(!takes("application/zip", "data.unknown"));
        assert!(takes(".unknown", "data.unknown"));
    }

    #[test]
    fn an_empty_list_takes_every_file() {
        assert!(takes("", "README"));
    }
}
