//! What this fork adds to the updater: its own repository and `X.Y.Z+ui.N` revisions.
use super::*;

#[test]
fn fork_endpoints_target_custom_repo_and_skip_web_manifest() {
    assert_eq!(
        env!("CARGO_PKG_REPOSITORY"),
        "https://github.com/RainingInHeart/Clash-Lite"
    );
    assert_eq!(
        API,
        "https://api.github.com/repos/RainingInHeart/Clash-Lite/releases/latest"
    );
    assert_eq!(
        RELEASES_API,
        "https://api.github.com/repos/RainingInHeart/Clash-Lite/releases?per_page=8"
    );
    #[cfg(not(target_os = "android"))]
    assert_eq!(
        LATEST_PAGE,
        "https://github.com/RainingInHeart/Clash-Lite/releases/latest"
    );
    assert!(MANIFEST.is_empty());
}

#[test]
fn ui_revisions_upgrade_monotonically_and_yield_to_upstream_bumps() {
    let make_release = |ver: &str, prerelease: bool| {
        serde_json::json!({
            "tag_name": format!("v{ver}"),
            "draft": false,
            "prerelease": prerelease,
            "body": "## 本版更新\n- **UI**：卡片升级",
            "assets": [{
                "name": filename(ver, false).unwrap(),
                "size": 64,
                "digest": format!("sha256:{}", "ab".repeat(32)),
            }]
        })
    };
    let r_ui1 = make_release("0.7.0+ui.1", false).to_string().into_bytes();
    let r_ui2 = make_release("0.7.0+ui.2", false).to_string().into_bytes();
    let r_ui10 = make_release("0.7.0+ui.10", false).to_string().into_bytes();
    let r_plain_070 = make_release("0.7.0", false).to_string().into_bytes();
    let r_fix_070 = make_release("0.7.0-fix", false).to_string().into_bytes();
    let r_fix_ui1 = make_release("0.7.0-fix+ui.1", false)
        .to_string()
        .into_bytes();
    let r_plain_071 = make_release("0.7.1", false).to_string().into_bytes();
    let r_071_ui1 = make_release("0.7.1+ui.1", false).to_string().into_bytes();

    // Plain upstream 0.7.0 -> 0.7.0+ui.1 upgrades and is never marked preview.
    let Ok(State::Available(p)) = select(&r_ui1, "0.7.0") else {
        panic!("expected 0.7.0+ui.1 upgrade");
    };
    assert_eq!(p.version, "0.7.0+ui.1");
    assert!(!p.is_preview());
    // Same UI revision -> Current.
    assert!(matches!(select(&r_ui1, "0.7.0+ui.1"), Ok(State::Current)));
    // Plain 0.7.0 never downgrades 0.7.0+ui.1.
    assert!(matches!(
        select(&r_plain_070, "0.7.0+ui.1"),
        Ok(State::Current)
    ));
    // 0.7.0+ui.1 -> 0.7.0+ui.2 -> 0.7.0+ui.10 (numeric, not lexicographic!).
    assert!(matches!(
        select(&r_ui2, "0.7.0+ui.1"),
        Ok(State::Available(ref p)) if p.version == "0.7.0+ui.2"
    ));
    assert!(matches!(
        select(&r_ui10, "0.7.0+ui.2"),
        Ok(State::Available(ref p)) if p.version == "0.7.0+ui.10"
    ));
    assert!(matches!(select(&r_ui2, "0.7.0+ui.10"), Ok(State::Current)));
    // Upstream -fix beats plain +ui.N and is still stable (not preview).
    let Ok(State::Available(p_fix)) = select(&r_fix_070, "0.7.0+ui.10") else {
        panic!("expected 0.7.0-fix upgrade");
    };
    assert_eq!(p_fix.version, "0.7.0-fix");
    assert!(!p_fix.is_preview());
    let Ok(State::Available(p_fix_ui)) = select(&r_fix_ui1, "0.7.0-fix") else {
        panic!("expected 0.7.0-fix+ui.1 upgrade");
    };
    assert_eq!(p_fix_ui.version, "0.7.0-fix+ui.1");
    assert!(!p_fix_ui.is_preview());
    // Upstream bump (with or without +ui.N) upgrades 0.7.0-fix+ui.1.
    assert!(matches!(
        select(&r_plain_071, "0.7.0-fix+ui.1"),
        Ok(State::Available(ref p)) if p.version == "0.7.1"
    ));
    assert!(matches!(
        select(&r_071_ui1, "0.7.0-fix+ui.1"),
        Ok(State::Available(ref p)) if p.version == "0.7.1+ui.1"
    ));

    // Release list selection picks ui.10 over ui.2 numerically.
    let list = serde_json::to_vec(&serde_json::json!([
        make_release("0.7.0+ui.2", false),
        make_release("0.7.0+ui.10", false),
    ]))
    .unwrap();
    let Some(State::Available(best)) = select_page(&list, "0.7.0+ui.1", false, None).unwrap()
    else {
        panic!("expected ui.10 from list")
    };
    assert_eq!(best.version, "0.7.0+ui.10");
    assert!(!best.is_preview());

    // Prerelease alpha on preview channel still reports is_preview() == true.
    let preview_list =
        serde_json::to_vec(&serde_json::json!([make_release("0.7.1-alpha.2", true)])).unwrap();
    let Some(State::Available(preview)) =
        select_page(&preview_list, "0.7.0+ui.1", true, None).unwrap()
    else {
        panic!("expected preview alpha from list")
    };
    assert_eq!(preview.version, "0.7.1-alpha.2");
    assert!(preview.is_preview());
}

#[test]
fn ui_revision_download_percent_encodes_plus_in_tag_and_verifies_payload() {
    let mut data = vec![7; 4096];
    data[..4].copy_from_slice(b"PK\x03\x04");
    let sha: String = Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let asset_name = filename("9.10.0+ui.2", false).unwrap();
    assert!(!asset_name.contains('+'));
    let release = serde_json::json!({
        "tag_name": "v9.10.0+ui.2",
        "draft": false,
        "prerelease": false,
        "assets": [{
            "name": asset_name,
            "size": data.len(),
        }]
    });
    let dir = tempfile::tempdir().unwrap();
    let (worker, _, server) = mock(vec![
        full(release.to_string().into_bytes()),
        full(format!("{sha}  {asset_name}\n").into_bytes()),
        full(data),
    ]);
    let api = format!("{}/releases/latest", worker.repository);
    let State::Available(pkg) = worker.check(dir.path(), &api).unwrap() else {
        panic!("expected available ui.2 package")
    };
    assert_eq!(pkg.tag, "v9.10.0+ui.2");
    assert_eq!(pkg.sha256, sha);
    assert!(matches!(
        worker.download(dir.path(), &pkg),
        Ok(State::Ready(_))
    ));
    let requests = server.join().unwrap();
    assert!(requests[1].contains("/releases/download/v9.10.0%2bui.2/sha256sums.txt"));
    assert!(requests[2].contains(&format!(
        "/releases/download/v9.10.0%2bui.2/{}",
        asset_name.to_ascii_lowercase()
    )));
    assert!(verified(&pkg.path(dir.path()).unwrap(), &pkg));
    #[cfg(not(target_os = "android"))]
    {
        assert_eq!(fork::decode_redirect_tag("v0.7.0%2Bui.1/"), "v0.7.0+ui.1");
        assert_eq!(fork::decode_redirect_tag("v0.7.0%2bui.1"), "v0.7.0+ui.1");
    }
}
