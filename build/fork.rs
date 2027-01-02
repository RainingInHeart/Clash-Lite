//! Fork build customizations isolated from upstream `build.rs`.

const UPSTREAM_REPO: &str = "https://github.com/ClashLite/Clash-Lite";
const UPSTREAM_MANIFEST: &str = "https://clashlite.github.io/ClashLite-web/update.json";

/// Derives updater endpoints from `CARGO_PKG_REPOSITORY` so `Cargo.toml` is the
/// single source of truth for which GitHub repository this build checks.
pub fn emit_updater_env() {
    let repo = std::env::var("CARGO_PKG_REPOSITORY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| UPSTREAM_REPO.to_owned());
    let repo = repo.trim_end_matches('/');
    let slug = repo
        .strip_prefix("https://github.com/")
        .filter(|s| !s.is_empty())
        .unwrap_or("ClashLite/Clash-Lite");
    let manifest = if repo == UPSTREAM_REPO {
        UPSTREAM_MANIFEST
    } else {
        ""
    };
    println!(
        "cargo:rustc-env=CLASHLITE_UPDATER_API=https://api.github.com/repos/{slug}/releases/latest"
    );
    println!(
        "cargo:rustc-env=CLASHLITE_UPDATER_RELEASES_API=https://api.github.com/repos/{slug}/releases?per_page=8"
    );
    println!("cargo:rustc-env=CLASHLITE_UPDATER_LATEST_PAGE={repo}/releases/latest");
    println!("cargo:rustc-env=CLASHLITE_UPDATER_MANIFEST={manifest}");
}

/// Packs `X.Y.Z+ui.N` into the four 16-bit words of Windows `FILEVERSION` and
/// `PRODUCTVERSION` so Windows installers and properties distinguish `+ui.N` builds.
#[cfg(windows)]
pub fn winresource_version(res: &mut winresource::WindowsResource) {
    let part = |key| {
        std::env::var(key)
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0)
    };
    let ui_rev = std::env::var("CARGO_PKG_VERSION")
        .ok()
        .and_then(|v| {
            v.split_once('+')
                .and_then(|(_, meta)| meta.strip_prefix("ui."))
                .and_then(|n| n.split('.').next())
                .and_then(|n| n.parse::<u16>().ok())
        })
        .map(u64::from)
        .unwrap_or(0);
    let packed = (part("CARGO_PKG_VERSION_MAJOR") << 48)
        | (part("CARGO_PKG_VERSION_MINOR") << 32)
        | (part("CARGO_PKG_VERSION_PATCH") << 16)
        | ui_rev;
    res.set_version_info(winresource::VersionInfo::FILEVERSION, packed);
    res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed);
}
