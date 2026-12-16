//! Versioned compatibility layer shared by framework integrations.
//!
//! Incompatible `static-files` APIs are isolated behind Cargo features
//! (`static-files-02`, `static-files-03`, ...). Adding support for a new
//! incompatible release is an additive feature/module change; changing the
//! default or removing a supported release requires a breaking version bump.

use std::{collections::HashMap, fmt, sync::Arc};

pub const INDEX_HTML: &str = "index.html";
pub const NOT_FOUND_BODY: &[u8] = b"Not found";
pub const METHOD_NOT_ALLOWED_BODY: &[u8] = b"This resource only supports GET and HEAD.";

/// Resource file with static data and metadata.
pub trait ResourceFile {
    fn data(&self) -> &'static [u8];
    fn modified(&self) -> u64;
    fn mime_type(&self) -> &str;
}

/// Basic abstraction for a dictionary of resources.
pub trait ResourceFilesCollection {
    type Resource: ResourceFile;

    fn get_resource(&self, path: &str) -> Option<&Self::Resource>;

    fn contains_key(&self, path: &str) -> bool;
}

impl<R> ResourceFilesCollection for Arc<R>
where
    R: ResourceFilesCollection,
{
    type Resource = R::Resource;

    fn get_resource(&self, path: &str) -> Option<&Self::Resource> {
        let r: &R = self;
        r.get_resource(path)
    }

    fn contains_key(&self, path: &str) -> bool {
        let r: &R = self;
        r.contains_key(path)
    }
}

impl<R> ResourceFilesCollection for std::rc::Rc<R>
where
    R: ResourceFilesCollection,
{
    type Resource = R::Resource;

    fn get_resource(&self, path: &str) -> Option<&Self::Resource> {
        let r: &R = self;
        r.get_resource(path)
    }

    fn contains_key(&self, path: &str) -> bool {
        let r: &R = self;
        r.contains_key(path)
    }
}

#[cfg(feature = "static-files-02")]
mod static_files_02_compat {
    use super::*;
    use static_files_02::Resource;

    impl ResourceFile for Resource {
        fn data(&self) -> &'static [u8] {
            self.data
        }

        fn modified(&self) -> u64 {
            self.modified
        }

        fn mime_type(&self) -> &str {
            self.mime_type
        }
    }

    impl ResourceFilesCollection for HashMap<&'static str, Resource> {
        type Resource = Resource;

        fn get_resource(&self, path: &str) -> Option<&Self::Resource> {
            self.get(path)
        }

        fn contains_key(&self, path: &str) -> bool {
            self.contains_key(path)
        }
    }
}

#[cfg(feature = "static-files-03")]
mod static_files_03_compat {
    use super::*;
    use static_files_03::Resource;

    impl ResourceFile for Resource {
        fn data(&self) -> &'static [u8] {
            self.data
        }

        fn modified(&self) -> u64 {
            self.modified
        }

        fn mime_type(&self) -> &str {
            self.mime_type
        }
    }

    impl ResourceFilesCollection for HashMap<&'static str, Resource> {
        type Resource = Resource;

        fn get_resource(&self, path: &str) -> Option<&Self::Resource> {
            self.get(path)
        }

        fn contains_key(&self, path: &str) -> bool {
            self.contains_key(path)
        }
    }
}

#[cfg(feature = "static-files-03")]
pub type DefaultResourceFiles = HashMap<&'static str, static_files_03::Resource>;

#[cfg(all(feature = "static-files-02", not(feature = "static-files-03")))]
pub type DefaultResourceFiles = HashMap<&'static str, static_files_02::Resource>;

#[cfg(not(any(feature = "static-files-02", feature = "static-files-03")))]
compile_error!(
    "Enable at least one versioned static-files feature (`static-files-02` or `static-files-03`)"
);

/// Invalid URI path segment or percent encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    BadEncoding,
    BadStart(char),
    BadChar(char),
    BadEnd(char),
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PathError::BadEncoding => write!(f, "invalid percent encoding in request path"),
            PathError::BadStart(c) => write!(f, "path segment started with invalid character: {c}"),
            PathError::BadChar(c) => write!(f, "path segment contained invalid character: {c}"),
            PathError::BadEnd(c) => write!(f, "path segment ended with invalid character: {c}"),
        }
    }
}

impl std::error::Error for PathError {}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(segment: &str) -> Result<String, PathError> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return Err(PathError::BadEncoding);
            }
            let high = hex_value(bytes[index + 1]).ok_or(PathError::BadEncoding)?;
            let low = hex_value(bytes[index + 2]).ok_or(PathError::BadEncoding)?;
            out.push((high << 4) | low);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).map_err(|_| PathError::BadEncoding)
}

fn decode_request_path(path: &str) -> Result<String, PathError> {
    let path = path.split('?').next().unwrap_or(path);
    let decoded = path
        .trim_start_matches('/')
        .split('/')
        .map(percent_decode)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(decoded.join("/"))
}

/// Normalize a request path into a resource key.
///
/// Mirrors the historical actix guard rules: `..` pops a segment, dot/star
/// prefixed segments and trailing `:`/`<`/`>` are rejected, and empty segments
/// are collapsed.
pub fn normalize_path(path: &str) -> Result<String, PathError> {
    let path = path.split('?').next().unwrap_or(path);
    let mut buf = Vec::new();
    for raw_segment in path.trim_start_matches('/').split('/') {
        let segment = percent_decode(raw_segment)?;
        if segment.is_empty() {
            continue;
        } else if segment == ".." {
            buf.pop();
        } else if segment.starts_with('.') {
            return Err(PathError::BadStart('.'));
        } else if segment.starts_with('*') {
            return Err(PathError::BadStart('*'));
        } else if segment.ends_with(':') {
            return Err(PathError::BadEnd(':'));
        } else if segment.ends_with('>') {
            return Err(PathError::BadEnd('>'));
        } else if segment.ends_with('<') {
            return Err(PathError::BadEnd('<'));
        } else if cfg!(windows) && segment.contains('\\') {
            return Err(PathError::BadChar('\\'));
        } else {
            buf.push(segment);
        }
    }
    Ok(buf.join("/"))
}

/// Resolve a request path to a resource, applying index and fallback rules.
pub fn resolve_resource<'a, C>(
    files: &'a C,
    request_path: &str,
    resolve_defaults: bool,
    not_found_resolves_to: Option<&str>,
) -> Result<Option<&'a C::Resource>, PathError>
where
    C: ResourceFilesCollection,
{
    let decoded = decode_request_path(request_path)?;

    let mut item = files.get_resource(decoded.as_str());

    let normalized = if item.is_none() {
        Some(normalize_path(request_path)?)
    } else {
        None
    };

    if item.is_none() && resolve_defaults && (decoded.is_empty() || decoded.ends_with('/')) {
        let index_key = if decoded.is_empty() {
            INDEX_HTML.to_string()
        } else {
            format!("{decoded}{INDEX_HTML}")
        };
        item = files.get_resource(index_key.as_str());
    }

    if item.is_none() {
        if let Some(normalized) = normalized.as_deref() {
            item = files.get_resource(normalized);
        }
    }

    if item.is_none() && resolve_defaults {
        let is_root =
            decoded.is_empty() || (decoded.ends_with('/') && decoded.trim_matches('/').is_empty());
        if is_root {
            item = files.get_resource(INDEX_HTML);
        }
    }

    if item.is_none() {
        if let Some(fallback) = not_found_resolves_to {
            item = files.get_resource(fallback.trim_start_matches('/'));
        }
    }

    Ok(item)
}

/// Host-agnostic HTTP response decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseDecision<'a> {
    /// HTTP status code.
    pub status: u16,
    /// Response body bytes.
    pub body: &'static [u8],
    /// MIME content type.
    pub content_type: &'a str,
    /// Quoted ETag header value.
    pub etag: String,
}

/// Compute the HTTP status and body for a found resource.
pub fn decide_response<'a, R>(
    resource: &'a R,
    if_match: Option<&str>,
    if_none_match: Option<&str>,
) -> ResponseDecision<'a>
where
    R: ResourceFile + ?Sized,
{
    let etag = format!("\"{:x}:{:x}\"", resource.data().len(), resource.modified());
    let precondition_failed = if_match.is_some_and(|value| !if_match_matches(value, &etag));
    let not_modified = if_none_match.is_some_and(|value| if_none_match_matches(value, &etag));

    if precondition_failed {
        ResponseDecision {
            status: 412,
            body: &[],
            content_type: resource.mime_type(),
            etag,
        }
    } else if not_modified {
        ResponseDecision {
            status: 304,
            body: &[],
            content_type: resource.mime_type(),
            etag,
        }
    } else {
        ResponseDecision {
            status: 200,
            body: resource.data(),
            content_type: resource.mime_type(),
            etag,
        }
    }
}

fn split_etags(header: &str) -> impl Iterator<Item = &str> {
    header
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn strip_weak(tag: &str) -> &str {
    tag.strip_prefix("W/").unwrap_or(tag).trim()
}

/// Strong comparison for `If-Match`.
pub fn if_match_matches(header: &str, etag: &str) -> bool {
    let header = header.trim();
    if header == "*" {
        return true;
    }
    split_etags(header).any(|tag| !tag.starts_with("W/") && tag == etag)
}

/// Weak comparison for `If-None-Match`.
pub fn if_none_match_matches(header: &str, etag: &str) -> bool {
    let header = header.trim();
    if header == "*" {
        return true;
    }
    split_etags(header).any(|tag| strip_weak(tag) == strip_weak(etag))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Debug, PartialEq)]
    struct TestResource {
        data: &'static [u8],
        modified: u64,
        mime_type: &'static str,
    }

    impl ResourceFile for TestResource {
        fn data(&self) -> &'static [u8] {
            self.data
        }

        fn modified(&self) -> u64 {
            self.modified
        }

        fn mime_type(&self) -> &str {
            self.mime_type
        }
    }

    struct TestCollection(HashMap<&'static str, TestResource>);

    impl ResourceFilesCollection for TestCollection {
        type Resource = TestResource;

        fn get_resource(&self, path: &str) -> Option<&Self::Resource> {
            self.0.get(path)
        }

        fn contains_key(&self, path: &str) -> bool {
            self.0.contains_key(path)
        }
    }

    fn collection() -> TestCollection {
        let mut files = HashMap::new();
        files.insert(
            "index.html",
            TestResource {
                data: b"index",
                modified: 1,
                mime_type: "text/html",
            },
        );
        files.insert(
            "app.js",
            TestResource {
                data: b"js",
                modified: 2,
                mime_type: "text/javascript",
            },
        );
        TestCollection(files)
    }

    #[test]
    fn resolves_root_index() {
        let files = collection();
        let found = resolve_resource(&files, "/", true, None).unwrap().unwrap();
        assert_eq!(found.data(), b"index");
    }

    #[test]
    fn resolves_direct_resource_and_percent_decoding() {
        let files = collection();
        let found = resolve_resource(&files, "/app%2Ejs", true, None)
            .unwrap()
            .unwrap();
        assert_eq!(found.data(), b"js");
    }

    #[test]
    fn normalizes_dot_segments_and_rejects_hidden_segments() {
        let files = collection();
        let found = resolve_resource(&files, "/foo/../app.js", true, None)
            .unwrap()
            .unwrap();
        assert_eq!(found.data(), b"js");
        assert_eq!(
            resolve_resource(&files, "/.env", true, None),
            Err(PathError::BadStart('.'))
        );
        assert_eq!(
            resolve_resource(&files, "/%2e%2e/secret", true, None).unwrap(),
            None
        );
    }

    #[test]
    fn resolves_fallback() {
        let files = collection();
        let found = resolve_resource(&files, "/missing", true, Some("/index.html"))
            .unwrap()
            .unwrap();
        assert_eq!(found.data(), b"index");
    }

    #[test]
    fn computes_etag_preconditions() {
        let files = collection();
        let resource = files.get_resource("app.js").unwrap();
        let ok = decide_response(resource, None, None);
        assert_eq!(ok.status, 200);
        assert_eq!(ok.etag, "\"2:2\"");

        let not_modified = decide_response(resource, None, Some("\"2:2\""));
        assert_eq!(not_modified.status, 304);
        assert!(not_modified.body.is_empty());

        let failed = decide_response(resource, Some("\"nope\""), None);
        assert_eq!(failed.status, 412);
        assert!(failed.body.is_empty());

        let weak_match = decide_response(resource, None, Some("W/\"2:2\""));
        assert_eq!(weak_match.status, 304);
    }
}
