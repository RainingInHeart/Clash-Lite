//! Fork-specific updater endpoints and `X.Y.Z+ui.N` revision semantics.

use semver::Version;
use std::borrow::Cow;

pub(super) const API: &str = env!("CLASHLITE_UPDATER_API");
pub(super) const RELEASES_API: &str = env!("CLASHLITE_UPDATER_RELEASES_API");
#[cfg(not(target_os = "android"))]
pub(super) const LATEST_PAGE: &str = env!("CLASHLITE_UPDATER_LATEST_PAGE");
pub(super) const MANIFEST: &str = env!("CLASHLITE_UPDATER_MANIFEST");

/// GitHub stores assets with `+` rewritten to `.`, so `0.7.0+ui.1` ships as `0.7.0.ui.1`.
pub(super) fn asset_version(version: &str) -> Cow<'_, str> {
    if version.contains('+') {
        Cow::Owned(version.replace('+', "."))
    } else {
        Cow::Borrowed(version)
    }
}

/// The `N` of `X.Y.Z+ui.N`: this fork's interface revision of one upstream release.
fn ui_revision(version: &Version) -> Option<u64> {
    version.build.as_str().strip_prefix("ui.")?.parse().ok()
}

/// Interface revisions of one release differ only in build metadata, which
/// semver precedence ignores. Compare them numerically as a tie-breaker.
pub(super) fn cmp_ui_revision(a: &Version, b: &Version) -> std::cmp::Ordering {
    ui_revision(a).cmp(&ui_revision(b))
}

/// The `+` of an interface revision has to be percent-encoded in download URLs.
pub(super) fn release_url(repository: &str, tag: &str, file: &str) -> String {
    format!(
        "{}/releases/download/{}/{file}",
        repository.trim_end_matches('/'),
        tag.replace('+', "%2B")
    )
}

/// Decodes a tag extracted from GitHub's `/releases/tag/...` redirect URL.
#[cfg(not(target_os = "android"))]
pub(super) fn decode_redirect_tag(segment: &str) -> String {
    segment
        .trim_end_matches('/')
        .replace("%2B", "+")
        .replace("%2b", "+")
}
