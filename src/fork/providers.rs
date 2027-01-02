//! Offline `proxy-providers` counting, inline preview expansion, and card summary helpers.

use serde_yaml::Value as YamlValue;
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
};

/// Nodes a profile lists itself (inline provider payloads included) and the remote
/// node sources it only references. A profile built purely from `proxy-providers`
/// has no top-level proxies, so counting those alone would report an empty profile.
pub(crate) fn profile_counts(v: &YamlValue) -> (usize, usize) {
    let listed = |v: Option<&YamlValue>| v.and_then(YamlValue::as_sequence).map_or(0, Vec::len);
    let mut nodes = listed(v.get("proxies"));
    let mut sources = 0;
    let entries = v.get("proxy-providers").and_then(YamlValue::as_mapping);
    for entry in entries.into_iter().flat_map(|m| m.values()) {
        match entry.get("type").and_then(YamlValue::as_str) {
            Some("inline") => nodes += listed(entry.get("payload")),
            Some("http") => sources += 1,
            _ => {}
        }
    }
    (nodes, sources)
}

/// Counts for a stored profile snapshot, read once per path: a changed snapshot is
/// always written to a new file. Profiles without node sources are never parsed.
pub(crate) fn snapshot_counts(path: &Path) -> Option<(usize, usize)> {
    type Counts = HashMap<PathBuf, Option<(usize, usize)>>;
    // More snapshots than anyone keeps at once; past it the retired paths are dropped.
    const KEPT: usize = 256;
    static CACHE: LazyLock<Mutex<Counts>> = LazyLock::new(Mutex::default);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = cache.get(path) {
        return *known;
    }
    if cache.len() >= KEPT {
        cache.clear();
    }
    let counts = crate::subscriptions::read_snapshot(path)
        .ok()
        .filter(|raw| raw.contains("proxy-providers"))
        .and_then(|raw| serde_yaml::from_str::<YamlValue>(&raw).ok())
        .and_then(|mut v| v.apply_merge().ok().map(|()| profile_counts(&v)));
    cache.insert(path.to_owned(), counts);
    counts
}

/// Counted before inline node sources were: look at the snapshot again.
pub(crate) fn card_nodes(stored: Option<usize>, path: &Path) -> Option<usize> {
    stored
        .filter(|&n| n > 0)
        .or_else(|| snapshot_counts(path).map(|(nodes, _)| nodes))
        .or(stored)
}

/// How many remote node sources each profile refers to, leaving out those with none.
pub(crate) fn catalog_sources<'a>(
    items: impl IntoIterator<Item = (u64, &'a Path)>,
) -> BTreeMap<u64, usize> {
    items
        .into_iter()
        .filter_map(|(id, path)| Some((id, snapshot_counts(path)?.1)))
        .filter(|&(_, sources)| sources > 0)
        .collect()
}

/// Expands `type: inline` `proxy-providers` into offline preview nodes and
/// appends referenced provider members to groups declaring `use`.
pub(crate) fn expand_inline_providers(
    value: &serde_json::Value,
    data: &mut crate::proxy::Snapshot,
) {
    let mut inline_providers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (prov_name, prov) in value["proxy-providers"].as_object().into_iter().flatten() {
        if !prov["type"]
            .as_str()
            .is_some_and(|t| t.eq_ignore_ascii_case("inline"))
        {
            continue;
        }
        let mut names = Vec::new();
        for p in prov["payload"].as_array().into_iter().flatten() {
            let Some(name) = p["name"].as_str() else {
                continue;
            };
            let kind = p["type"].as_str().unwrap_or("—").to_owned();
            data.nodes
                .entry(name.to_owned())
                .or_insert_with(|| crate::proxy::Node {
                    kind,
                    udp: p["udp"].as_bool().unwrap_or_default(),
                    delay: None,
                });
            names.push(name.to_owned());
        }
        inline_providers.insert(prov_name.clone(), names);
    }
    if inline_providers.is_empty() {
        return;
    }
    let mut groups = data.groups.iter_mut();
    for p in value["proxy-groups"].as_array().into_iter().flatten() {
        let Some(name) = p["name"].as_str() else {
            continue;
        };
        let Some(group) = groups.next() else {
            break;
        };
        debug_assert_eq!(group.name, name);
        let Some(used) = p["use"].as_array() else {
            continue;
        };
        for prov_name in used.iter().filter_map(serde_json::Value::as_str) {
            if let Some(extra) = inline_providers.get(prov_name) {
                for item in extra {
                    if !group.members.contains(item) {
                        group.members.push(item.clone());
                    }
                }
            }
        }
    }
}

/// Formats the localized remote node source count from `locales/features/fork/`.
pub fn sources_label(count: usize) -> String {
    let template = crate::i18n::feature_tr(crate::i18n::feature_locales::FORK, "files.sources")
        .unwrap_or("Node sources: {n}");
    crate::i18n::feature_format(template, &[("n", &count.to_string())])
}

impl crate::service::Library {
    /// What a card holds: its own nodes, and the remote node sources it refers to.
    /// "0 nodes" is only true of a card without either.
    pub fn node_summary(&self, card: &crate::subscriptions::Card) -> Option<String> {
        let sources = self.sources.get(&card.id).copied().unwrap_or_default();
        let parts = [
            card.nodes
                .filter(|&n| n > 0 || sources == 0)
                .map(|n| crate::i18n::t().files.nodes(n)),
            (sources > 0).then(|| sources_label(sources)),
        ];
        let text = parts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
        (!text.is_empty()).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_inline_and_remote_node_sources_behind_yaml_anchors() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sources.yaml");
        std::fs::write(
            &file,
            "\
p: &p
  type: http
  interval: 3600
proxies: []
proxy-providers:
  RemoteA:
    <<: *p
    url: https://example.com/a.yaml
  RemoteB:
    type: http
    url: https://example.com/b.yaml
  Inline:
    type: inline
    payload:
      - {name: HK 01, type: vless, server: 127.0.0.1, port: 443}
      - {name: JP 01, type: trojan, server: 127.0.0.1, port: 443}
rules:
  - MATCH,DIRECT
",
        )
        .unwrap();
        assert_eq!(snapshot_counts(&file), Some((2, 2)));

        // Without node sources the count kept at import already is the whole answer.
        let plain = dir.path().join("plain.yaml");
        std::fs::write(&plain, "proxies: [{name: A}]\n").unwrap();
        assert_eq!(snapshot_counts(&plain), None);
        assert_eq!(snapshot_counts(&dir.path().join("missing.yaml")), None);
    }

    #[test]
    fn preview_expands_inline_proxy_providers_into_groups() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("gist.yaml");
        std::fs::write(
            &file,
            "\
p: &p
  type: http
proxies: []
proxy-providers:
  RemoteA:
    <<: *p
    url: https://example.com/a.yaml
  InlineSelf:
    type: inline
    payload:
      - {name: Self HK, type: vless, udp: true}
proxy-groups:
  - name: Select
    type: select
    use: [RemoteA, InlineSelf]
",
        )
        .unwrap();
        let snap = crate::proxy::preview(&file).unwrap();
        assert_eq!(snap.groups.len(), 1);
        assert_eq!(snap.groups[0].members, vec!["Self HK"]);
        assert_eq!(snap.nodes["Self HK"].kind, "vless");
        assert!(snap.nodes["Self HK"].udp);
    }

    #[test]
    fn cards_count_the_node_sources_of_profiles_without_own_nodes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sources.yaml");
        std::fs::write(
            &path,
            "\
proxies: []
proxy-providers:
  A: {type: http, url: https://example.com/a.yaml}
  B: {type: http, url: https://example.com/b.yaml}
",
        )
        .unwrap();
        let gone = dir.path().join("gone.yaml");
        let card = |id, path: &Path, nodes| crate::subscriptions::Card {
            draft: None,
            missing_targets: Vec::new(),
            interval: None,
            via: crate::subscriptions::FetchVia::Auto,
            user_agent: None,
            timeout_secs: None,
            routes: crate::routing::Routes::default(),
            id,
            name: format!("p{id}"),
            origin: format!("https://example.com/{id}.yaml"),
            local: None,
            remote: true,
            active: false,
            updated: 1,
            nodes: card_nodes(nodes, path),
            usage: None,
        };
        let mut library = crate::service::Status::default().library;
        library.cards = vec![
            card(1, &path, Some(0)),
            card(2, &gone, Some(12)),
            card(3, &gone, Some(0)),
        ];
        library.sources = catalog_sources([
            (1, path.as_path()),
            (2, gone.as_path()),
            (3, gone.as_path()),
        ]);
        assert_eq!(library.sources, [(1, 2)].into());
        let said: Vec<_> = library
            .cards
            .iter()
            .map(|card| library.node_summary(card))
            .collect();
        let f = &crate::i18n::t().files;
        assert_eq!(
            said,
            [Some(sources_label(2)), Some(f.nodes(12)), Some(f.nodes(0)),]
        );
        assert_eq!(sources_label(2), "Node sources: 2");
    }
}
