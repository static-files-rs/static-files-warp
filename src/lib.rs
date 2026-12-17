//! [`warp`] filter for [`static-files`](https://docs.rs/static-files/0.3.4/static_files/) embedded resources.
//!
//! # Compatibility
//!
//! Incompatible `static-files` releases are supported through additive Cargo
//! features (`static-files-02`, `static-files-03`, ...). The crate version
//! tracks the supported [`warp`] major/minor line.

mod compat;

use std::{convert::Infallible, sync::Arc};

use warp::{
    http::{
        header::{self, HeaderValue},
        HeaderMap, Method, StatusCode,
    },
    path::FullPath,
    reply::Response,
    Filter, Reply,
};

pub use compat::{
    decide_response, if_match_matches, if_none_match_matches, normalize_path, resolve_resource,
    DefaultResourceFiles, PathError, ResourceFile, ResourceFilesCollection, ResponseDecision,
    INDEX_HTML, METHOD_NOT_ALLOWED_BODY, NOT_FOUND_BODY,
};

const EMPTY_BODY: &[u8] = &[];

/// [`warp`] filter serving embedded static resources.
pub struct ResourceFiles<C = DefaultResourceFiles> {
    path: String,
    files: Arc<C>,
    resolve_defaults: bool,
    not_found_resolves_to: Option<String>,
}

impl<C> Clone for ResourceFiles<C> {
    fn clone(&self) -> Self {
        Self {
            path: self.path.clone(),
            files: Arc::clone(&self.files),
            resolve_defaults: self.resolve_defaults,
            not_found_resolves_to: self.not_found_resolves_to.clone(),
        }
    }
}

impl<C> ResourceFiles<C> {
    /// Creates a filter mounted at `path` (for example `/` or `/static`).
    #[must_use]
    pub fn new(path: &str, files: C) -> Self {
        Self {
            path: path.trim_end_matches('/').to_string(),
            files: Arc::new(files),
            resolve_defaults: true,
            not_found_resolves_to: None,
        }
    }

    /// Disables resolving `.../` to `.../index.html`.
    #[must_use]
    pub fn do_not_resolve_defaults(mut self) -> Self {
        self.resolve_defaults = false;
        self
    }

    /// Resolves missing resources to `path`.
    #[must_use]
    pub fn resolve_not_found_to<S: Into<String>>(mut self, path: S) -> Self {
        self.not_found_resolves_to = Some(path.into());
        self
    }

    /// Resolves missing resources to `index.html`.
    #[must_use]
    pub fn resolve_not_found_to_root(self) -> Self {
        self.resolve_not_found_to(INDEX_HTML)
    }
}

/// Convenience constructor returning a warp filter mounted at `/`.
pub fn resource_files<C>(files: C) -> impl Filter<Extract = (Response,), Error = Infallible> + Clone
where
    C: ResourceFilesCollection + Send + Sync + 'static,
{
    ResourceFiles::new("/", files).into_filter()
}

impl<C> ResourceFiles<C>
where
    C: ResourceFilesCollection,
{
    fn relative_path<'a>(&self, request_path: &'a str) -> Option<&'a str> {
        if self.path.is_empty() {
            return Some(request_path);
        }
        if request_path == self.path {
            return Some("/");
        }
        let rest = request_path.strip_prefix(&self.path)?;
        rest.starts_with('/').then_some(rest)
    }

    fn handle(&self, method: &Method, request_path: &str, headers: &HeaderMap) -> Response {
        let head = *method == Method::HEAD;
        if *method != Method::GET && !head {
            let body = if head {
                EMPTY_BODY
            } else {
                METHOD_NOT_ALLOWED_BODY
            };
            return build_response(
                StatusCode::METHOD_NOT_ALLOWED,
                body,
                Some("text/plain"),
                None,
                Some(("allow", "GET, HEAD")),
            );
        }

        let Some(request_path) = self.relative_path(request_path) else {
            return not_found(head);
        };
        let if_match = headers
            .get(header::IF_MATCH)
            .and_then(|value| value.to_str().ok());
        let if_none_match = headers
            .get(header::IF_NONE_MATCH)
            .and_then(|value| value.to_str().ok());

        match resolve_resource(
            self.files.as_ref(),
            request_path,
            self.resolve_defaults,
            self.not_found_resolves_to.as_deref(),
        ) {
            Ok(Some(resource)) => {
                let decision = decide_response(resource, if_match, if_none_match);
                let body = if head { EMPTY_BODY } else { decision.body };
                let status = StatusCode::from_u16(decision.status).unwrap_or(StatusCode::OK);
                build_response(
                    status,
                    body,
                    Some(decision.content_type),
                    Some(decision.etag.as_str()),
                    None,
                )
            }
            Ok(None) => not_found(head),
            Err(_) => build_response(
                StatusCode::BAD_REQUEST,
                if head { EMPTY_BODY } else { b"Bad request" },
                Some("text/plain"),
                None,
                None,
            ),
        }
    }

    /// Converts the resource collection into a warp filter.
    pub fn into_filter(self) -> impl Filter<Extract = (Response,), Error = Infallible> + Clone
    where
        C: Send + Sync + 'static,
    {
        let files = Arc::new(self);
        warp::any()
            .map(move || Arc::clone(&files))
            .and(warp::method())
            .and(warp::path::full())
            .and(warp::header::headers_cloned())
            .map(
                |files: Arc<ResourceFiles<C>>,
                 method: Method,
                 path: FullPath,
                 headers: HeaderMap| {
                    files.handle(&method, path.as_str(), &headers)
                },
            )
    }
}

fn not_found(head: bool) -> Response {
    build_response(
        StatusCode::NOT_FOUND,
        if head { EMPTY_BODY } else { NOT_FOUND_BODY },
        Some("text/plain"),
        None,
        None,
    )
}

fn build_response(
    status: StatusCode,
    body: &'static [u8],
    content_type: Option<&str>,
    etag: Option<&str>,
    extra_header: Option<(&'static str, &'static str)>,
) -> Response {
    let mut response = warp::reply::with_status(body, status).into_response();
    if let Some(content_type) = content_type {
        if let Ok(value) = HeaderValue::from_str(content_type) {
            response.headers_mut().insert(header::CONTENT_TYPE, value);
        }
    }
    if let Some(etag) = etag {
        if let Ok(value) = HeaderValue::from_str(etag) {
            response.headers_mut().insert(header::ETAG, value);
        }
    }
    if let Some((name, value)) = extra_header {
        response.headers_mut().insert(
            warp::http::header::HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(feature = "static-files-02", not(feature = "static-files-03")))]
    use static_files_02::Resource;
    #[cfg(feature = "static-files-03")]
    use static_files_03::Resource;

    fn files() -> DefaultResourceFiles {
        let mut files = DefaultResourceFiles::new();
        files.insert(
            "index.html",
            Resource {
                data: b"<h1>Hello</h1>",
                modified: 7,
                mime_type: "text/html",
            },
        );
        files
    }

    #[tokio::test]
    async fn serves_root_and_conditional_request() {
        let filter = resource_files(files());
        let response = warp::test::request().path("/").reply(&filter).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html"
        );
        assert_eq!(response.headers().get(header::ETAG).unwrap(), "\"e:7\"");

        let not_modified = warp::test::request()
            .path("/")
            .header(header::IF_NONE_MATCH, "\"e:7\"")
            .reply(&filter)
            .await;
        assert_eq!(not_modified.status(), StatusCode::NOT_MODIFIED);
    }

    #[tokio::test]
    async fn rejects_methods_and_missing_paths() {
        let filter = resource_files(files());
        let post = warp::test::request()
            .method("POST")
            .path("/")
            .reply(&filter)
            .await;
        assert_eq!(post.status(), StatusCode::METHOD_NOT_ALLOWED);

        let missing = warp::test::request().path("/nope").reply(&filter).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }
}
