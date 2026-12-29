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
        BETA_API,
        "https://api.github.com/repos/RainingInHeart/Clash-Lite/releases?per_page=8"
    );
    assert_eq!(
        LATEST_PAGE,
        "https://github.com/RainingInHeart/Clash-Lite/releases/latest"
    );
    assert!(MANIFEST.is_empty());
}

#[test]
fn ui_revisions_upgrade_monotonically_and_yield_to_upstream_bumps() {
    let make_release = |ver: &str| {
        serde_json::json!({
            "tag_name": format!("v{ver}"),
            "draft": false,
            "prerelease": false,
            "body": "## 本版更新\n- **UI**：卡片升级",
            "assets": [{
                "name": filename(ver, false).unwrap(),
                "size": 64,
                "digest": format!("sha256:{}", "ab".repeat(32)),
            }]
        })
    };
    let r_ui1 = make_release("0.5.0+ui.1").to_string().into_bytes();
    let r_ui2 = make_release("0.5.0+ui.2").to_string().into_bytes();
    let r_ui10 = make_release("0.5.0+ui.10").to_string().into_bytes();
    let r_plain_050 = make_release("0.5.0").to_string().into_bytes();
    let r_plain_051 = make_release("0.5.1").to_string().into_bytes();
    let r_051_ui1 = make_release("0.5.1+ui.1").to_string().into_bytes();

    // Plain upstream 0.5.0 -> 0.5.0+ui.1 upgrades.
    assert!(matches!(
        select(&r_ui1, "0.5.0"),
        Ok(State::Available(ref p)) if p.version == "0.5.0+ui.1"
    ));
    // Same UI revision -> Current.
    assert!(matches!(select(&r_ui1, "0.5.0+ui.1"), Ok(State::Current)));
    // Plain 0.5.0 never downgrades 0.5.0+ui.1.
    assert!(matches!(
        select(&r_plain_050, "0.5.0+ui.1"),
        Ok(State::Current)
    ));
    // 0.5.0+ui.1 -> 0.5.0+ui.2 -> 0.5.0+ui.10 (numeric, not lexicographic!).
    assert!(matches!(
        select(&r_ui2, "0.5.0+ui.1"),
        Ok(State::Available(ref p)) if p.version == "0.5.0+ui.2"
    ));
    assert!(matches!(
        select(&r_ui10, "0.5.0+ui.2"),
        Ok(State::Available(ref p)) if p.version == "0.5.0+ui.10"
    ));
    assert!(matches!(select(&r_ui2, "0.5.0+ui.10"), Ok(State::Current)));
    // Upstream bump (with or without +ui.N) upgrades 0.5.0+ui.10.
    assert!(matches!(
        select(&r_plain_051, "0.5.0+ui.10"),
        Ok(State::Available(ref p)) if p.version == "0.5.1"
    ));
    assert!(matches!(
        select(&r_051_ui1, "0.5.0+ui.10"),
        Ok(State::Available(ref p)) if p.version == "0.5.1+ui.1"
    ));

    // Release list selection picks ui.10 over ui.2 numerically.
    let list = serde_json::to_vec(&serde_json::json!([
        make_release("0.5.0+ui.2"),
        make_release("0.5.0+ui.10"),
    ]))
    .unwrap();
    let State::Available(best) = select_list(&list, "0.5.0+ui.1", false).unwrap() else {
        panic!("expected ui.10 from list")
    };
    assert_eq!(best.version, "0.5.0+ui.10");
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
}
