use super::*;
use crate::proxy::{GLOBAL, Group, ProxyMode, Request, Snapshot};
use crate::ui::regions::{node_flag, node_region, region_flag, without_flag};

const CHECK_ICON: &str = include_str!("../../../assets/ui/check.svg");
const PIN_ICON: &str = include_str!("../../../assets/ui/pin.svg");
const LOADER_ICON: &str = include_str!("../../../assets/ui/loader-circle.svg");

fn columns(width: f32) -> usize {
    ((width - 26. + 8.) / 180.).floor().max(1.) as usize
}

fn kind_label(kind: &str) -> &str {
    let gt = &t().groups;
    if kind.eq_ignore_ascii_case("Selector") || kind.eq_ignore_ascii_case("select") {
        gt.kind_select
    } else if kind.eq_ignore_ascii_case("URLTest") || kind.eq_ignore_ascii_case("url-test") {
        gt.kind_urltest
    } else if kind.eq_ignore_ascii_case("Fallback") {
        gt.kind_fallback
    } else if kind.eq_ignore_ascii_case("LoadBalance") || kind.eq_ignore_ascii_case("load-balance")
    {
        gt.kind_loadbalance
    } else if kind.eq_ignore_ascii_case("Relay") {
        gt.kind_relay
    } else {
        kind
    }
}

/// If `member` is itself a proxy group in `data`, follows its `now` chain (loop-safely)
/// down to the active leaf node and returns `(direct_group, resolved_leaf, leaf_delay)`.
fn resolve_nested_group<'a>(
    member: &'a str,
    data: &'a Snapshot,
) -> Option<(&'a Group, &'a str, Option<u64>)> {
    let first = data.groups.iter().find(|g| g.name == member)?;
    let mut visited = Vec::with_capacity(8);
    visited.push(first.name.as_str());
    let mut now = first.now.as_str();
    while !now.is_empty() {
        let Some(next) = data.groups.iter().find(|g| g.name == now) else {
            break;
        };
        if visited.len() >= 8 || visited.contains(&next.name.as_str()) {
            break;
        }
        visited.push(next.name.as_str());
        now = next.now.as_str();
    }
    let delay = (!now.is_empty())
        .then(|| data.nodes.get(now).and_then(|v| v.delay))
        .flatten();
    Some((first, now, delay))
}

fn effective_delay(member: &str, data: &Snapshot) -> Option<u64> {
    data.nodes
        .get(member)
        .and_then(|v| v.delay)
        .or_else(|| resolve_nested_group(member, data).and_then(|(_, _, d)| d))
}

// Measured nodes first by delay, then timeouts, then untested. Ties keep profile order.
#[cfg(test)]
fn sort_members(
    members: &mut [&String],
    nodes: &std::collections::BTreeMap<String, crate::proxy::Node>,
    by_delay: bool,
) {
    if by_delay {
        members.sort_by_key(|n| match nodes.get(n.as_str()).and_then(|v| v.delay) {
            Some(t) if t > 0 => (0, t),
            Some(_) => (1, 0),
            None => (2, 0),
        });
    }
}

fn sort_members_resolved(members: &mut [&String], data: &Snapshot, by_delay: bool) {
    if by_delay {
        members.sort_by_key(|n| match effective_delay(n.as_str(), data) {
            Some(t) if t > 0 => (0, t),
            Some(_) => (1, 0),
            None => (2, 0),
        });
    }
}

pub(super) fn options_bar<T: Copy + PartialEq + 'static>(
    items: impl IntoIterator<Item = (String, T)>,
    current: T,
    enabled: bool,
    pick: impl Fn(T) + Copy + 'static,
) -> impl IntoElement {
    segmented_bar(
        items
            .into_iter()
            .map(|(label, value)| {
                segment_button(&label, value == current, enabled, move || pick(value))
                    .into_element()
            })
            .collect(),
    )
}

fn toggle(set: Signal<std::collections::HashSet<String>>, key: &str) {
    let mut values = set.get_untracked();
    if !values.remove(key) {
        values.insert(key.to_owned());
    }
    set.set(values);
}

fn clear_filter_flips(set: Signal<std::collections::HashSet<String>>) {
    let mut values = set.get_untracked();
    let before = values.len();
    values.retain(|k| !k.starts_with("filter:"));
    if values.len() != before {
        set.set(values);
    }
}

fn group_default_open(idx: usize, name: &str, mode: ProxyMode, filtering_active: bool) -> bool {
    if filtering_active {
        true
    } else if mode == ProxyMode::Global {
        name == GLOBAL
    } else {
        idx < 2 || name == GLOBAL
    }
}

fn group_flip_key(name: &str, filtering_active: bool) -> String {
    if filtering_active {
        format!("filter:{name}")
    } else {
        name.to_owned()
    }
}

fn is_group_open(
    idx: usize,
    name: &str,
    mode: ProxyMode,
    filtering_active: bool,
    flips: &std::collections::HashSet<String>,
) -> bool {
    let default_open = group_default_open(idx, name, mode, filtering_active);
    let key = group_flip_key(name, filtering_active);
    default_open ^ flips.contains(&key)
}

pub(in crate::ui) fn mode_bar(mode: ProxyMode, running: bool) -> impl IntoElement + use<> {
    segmented_bar(
        ProxyMode::ALL
            .into_iter()
            .map(|m| {
                segment_button(m.label(), mode == m, running, move || {
                    session::send(Message::Proxy(Request::Mode(m)))
                })
                .into_element()
            })
            .collect(),
    )
}

/// The mode control stretched across its parent, with equal segments.
pub(in crate::ui) fn mode_bar_wide(mode: ProxyMode, running: bool) -> impl IntoElement + use<> {
    segmented_bar(
        ProxyMode::ALL
            .into_iter()
            .map(|m| {
                segment_button(m.label(), mode == m, running, move || {
                    session::send(Message::Proxy(Request::Mode(m)))
                })
                .flex_1()
                .into_element()
            })
            .collect(),
    )
}

pub(in crate::ui) fn proxies(i: Inputs, page: Signal<Page>) -> impl IntoElement {
    let s = session::status();
    let running = s.phase == Phase::Running;
    let mut data = session::groups().unwrap_or_default();
    let mode = if running { s.mode } else { data.mode };
    let modes = mode_bar(mode, running);
    let f = i.proxy;
    let gt = &t().groups;

    let tools = view()
        .flex_row()
        .items_center()
        .flex_wrap()
        .gap_2()
        .child(modes)
        .child(view().flex_1())
        .child(button_group(vec![
            task_action(
                gt.test_delay,
                running && !s.testing(),
                s.delay_group.as_deref() == Some(GLOBAL),
                false,
                || session::send(Message::Proxy(Request::Delay(GLOBAL.into()))),
            )
            .into_element(),
            compact(t().common.refresh, !s.yaml.is_empty(), || {
                refresh(Page::Proxy)
            })
            .into_element(),
            compact(
                t().custom.new_group,
                !s.yaml.is_empty() && !s.library.busy,
                move || custom::new_group(i),
            )
            .into_element(),
        ]))
        .child(probe_settings(i, &s));

    let search = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(f.search(gt.search))
        .child(dynamic(move || {
            view().when(!f.query.get().is_empty(), |v| {
                v.child(compact(t().common.clear, true, move || {
                    f.query.set(String::new());
                    clear_filter_flips(i.flips);
                }))
            })
        }));

    let by_delay = i.node_sort.get() == 1;
    let hide = i.hide_timeouts.get();
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for (name, node) in &data.nodes {
        if let Some(code) = node_region(name, Some(&node.kind)) {
            *counts.entry(code).or_default() += 1;
        }
    }
    let servers: usize = counts.values().sum();
    let mut regions: Vec<_> = counts.into_iter().collect();
    // Most nodes first; names that give no region go last.
    regions.sort_by_key(|(code, n)| (code.is_empty(), std::cmp::Reverse(*n)));
    let region = i
        .region
        .get()
        .filter(|r| regions.iter().any(|(code, _)| code == r));

    data.groups.retain(|g| g.shown(mode));
    if mode == ProxyMode::Global {
        // Hoist GLOBAL to the top so Global mode edits the actual active outbound group.
        data.groups.sort_by_key(|g| g.name != GLOBAL);
    }
    if data.groups.is_empty() && !data.nodes.is_empty() {
        data.groups.push(crate::proxy::Group {
            name: gt.all_nodes.into(),
            kind: gt.all_kind.into(),
            members: data.nodes.keys().cloned().collect(),
            ..Default::default()
        });
    }

    let snap_for_fold = data.clone();
    let region_for_fold = region.clone();
    let fold_all_chip = dynamic(move || {
        let q = f.query.get().trim().to_lowercase();
        let filtering = hide || region_for_fold.is_some();
        let filtering_active = !q.is_empty() || filtering;
        let flips = i.flips.get();
        let visible: Vec<(usize, String)> = snap_for_fold
            .groups
            .iter()
            .enumerate()
            .filter(|(_, g)| {
                let matching = g.name.to_lowercase().contains(&q);
                let has_members = g.members.iter().any(|n| {
                    group_member_matches(
                        n,
                        matching,
                        &q,
                        hide,
                        region_for_fold.as_deref(),
                        &snap_for_fold,
                    )
                });
                has_members || (matching && !filtering)
            })
            .map(|(idx, g)| (idx, g.name.clone()))
            .collect();
        let any_open = visible
            .iter()
            .any(|(idx, name)| is_group_open(*idx, name, mode, filtering_active, &flips));
        let label = if any_open {
            t().groups.collapse_all
        } else {
            t().groups.expand_all
        };
        pill_chip(false, move || {
            let want_open = !any_open;
            let mut next = i.flips.get_untracked();
            for (idx, name) in &visible {
                let default_open = group_default_open(*idx, name, mode, filtering_active);
                let key = group_flip_key(name, filtering_active);
                if default_open != want_open {
                    next.insert(key);
                } else {
                    next.remove(&key);
                }
            }
            animate_next(true);
            i.flips.set(next);
        })
        .child(text(label))
    });

    // A subscription can span dozens of regions, so they scroll sideways in one row
    // instead of wrapping into rows that push the nodes off screen.
    let mut places = view().flex_row().items_center().gap_2().child(
        pill_chip(region.is_none(), move || {
            i.region.set(None);
            clear_filter_flips(i.flips);
        })
        .child(text(gt.all(servers)).tabular_nums()),
    );
    if regions.len() > 1 {
        for (code, n) in regions {
            let active = region.as_deref() == Some(code.as_str());
            let flag = region_flag(&code);
            places = places.child(
                pill_chip(active, move || {
                    let next = (!active).then(|| code.clone());
                    if next.is_none() {
                        clear_filter_flips(i.flips);
                    }
                    i.region.set(next);
                })
                .child(emoji(flag, TEXT_SMALL))
                .child(text(n.to_string()).tabular_nums()),
            );
        }
    }
    let chips = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(
            pill_chip(by_delay, move || i.node_sort.set(usize::from(!by_delay)))
                .child(text(gt.sort_delay)),
        )
        .child(
            pill_chip(hide, move || {
                if hide {
                    clear_filter_flips(i.flips);
                }
                i.hide_timeouts.set(!hide);
            })
            .child(text(gt.hide_timeouts)),
        )
        .child(fold_all_chip)
        .child(view().w(px(1.)).h(px(16.)).bg(hairline()))
        .child(scroll().horizontal().flex_1().min_w(px(220.)).child(places));

    let mut out = view().gap_4().child(toolbar(
        view()
            .gap_3()
            .child(tools)
            .when(!s.yaml.is_empty(), |v| v.child(search))
            .when(!data.nodes.is_empty(), |v| v.child(chips)),
    ));
    if s.yaml.is_empty() {
        return out.child(no_subscription(page));
    }
    if let Some(e) = session::error() {
        let banner = if session::groups_stale() {
            t().groups.stale(e)
        } else {
            e
        };
        let err_color = danger_color();
        out = out.child(
            view()
                .px_3()
                .py_2()
                .rounded(px(SUBCARD_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .border_1()
                .border_color(alpha(err_color, 0x42))
                .bg(rgba((err_color << 8) | 22))
                .child(warning(banner)),
        );
    }
    if !running {
        out = out.child(preview_banner(page, &s));
    } else if mode == ProxyMode::Direct {
        let warn = warn_color();
        out = out.child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_3()
                .px_4()
                .py_3()
                .rounded(px(CARD_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .border_1()
                .border_color(alpha(warn, 0x45))
                .bg(rgb(warn_soft()))
                .child(status_dot(warn, 8.))
                .child(
                    text(gt.direct_mode_hint)
                        .flex_1()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(ink())),
                )
                .child(compact(gt.switch_to_rule, true, || {
                    session::send(Message::Proxy(Request::Mode(ProxyMode::Rule)))
                })),
        );
    }

    let sources = running.then(providers_card);
    out.child(
        view()
            .on_layout(move |frame: &nsh_core::Bounds<nsh_core::Points>| {
                let count = columns(frame.size.width.0);
                if i.columns.get_untracked() != count {
                    i.columns.set(count);
                }
            })
            .child(dynamic(move || {
                let mine = custom::group_names();
                let cols = i.columns.get();
                let q = f.query.get().trim().to_lowercase();
                let flips = i.flips.get();
                let all = i.more.get();
                let filtering = hide || region.is_some();
                let filtering_active = !q.is_empty() || filtering;
                let has_global =
                    mode == ProxyMode::Global && data.groups.iter().any(|g| g.name == GLOBAL);
                let mut showed_rule_divider = false;
                let mut list = view().gap_3();
                let mut found = false;

                for (idx, g) in data.groups.iter().enumerate() {
                    let matching = g.name.to_lowercase().contains(&q);
                    let mut members: Vec<_> = g
                        .members
                        .iter()
                        .filter(|n| {
                            group_member_matches(n, matching, &q, hide, region.as_deref(), &data)
                        })
                        .collect();
                    if members.is_empty() && (!matching || filtering) {
                        continue;
                    }
                    sort_members_resolved(&mut members, &data, by_delay);
                    found = true;

                    if has_global && g.name != GLOBAL && !showed_rule_divider {
                        showed_rule_divider = true;
                        list = list.child(
                            view()
                                .pt_2()
                                .gap_1()
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            text(t().groups.other_groups)
                                                .text_size(px(TEXT_CAPTION))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(muted())),
                                        )
                                        .child(view().flex_1().child(divider())),
                                )
                                .child(
                                    text(t().groups.global_mode_hint)
                                        .text_size(px(TEXT_CAPTION))
                                        .text_color(rgb(faint())),
                                ),
                        );
                    }

                    let open = is_group_open(idx, &g.name, mode, filtering_active, &flips);
                    let flip_key = group_flip_key(&g.name, filtering_active);
                    let localized_kind = kind_label(&g.kind).to_owned();
                    let resolved_now = resolve_nested_group(&g.now, &data)
                        .and_then(|(_, leaf, _)| (!leaf.is_empty()).then_some(leaf))
                        .unwrap_or(g.now.as_str());
                    let now_flag = node_flag(
                        resolved_now,
                        data.nodes.get(resolved_now).map(|v| v.kind.as_str()),
                    )
                    .or_else(|| node_flag(&g.now, data.nodes.get(&g.now).map(|v| v.kind.as_str())));

                    let caption = |value: String| {
                        text(value)
                            .text_color(rgb(muted()))
                            .text_size(px(TEXT_CAPTION))
                            .number_of_lines(1)
                    };
                    let now_summary = if resolved_now != g.now && !resolved_now.is_empty() {
                        format!("{} → {}", without_flag(&g.now), without_flag(resolved_now))
                    } else {
                        without_flag(&g.now).to_owned()
                    };
                    let desc = match (&now_flag, g.now.is_empty()) {
                        (_, true) => view().flex_1().child(caption(localized_kind)),
                        (Some(flag), _) => view()
                            .flex_1()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .child(caption(format!("{localized_kind}  ·")))
                            .child(emoji(flag.clone(), TEXT_CAPTION))
                            .child(caption(now_summary).flex_1()),
                        (None, _) => view()
                            .flex_1()
                            .child(caption(format!("{localized_kind}  ·  {now_summary}"))),
                    };
                    let mut head = view().flex_row().gap_2().items_center().child(
                        button()
                            .flex_row()
                            .flex_1()
                            .items_center()
                            .gap_2()
                            .h(px(34.))
                            .px_2()
                            .mx(px(-8.))
                            .rounded(px(CONTROL_RADIUS))
                            .border_curve(BorderCurve::Continuous)
                            .cursor_pointer()
                            .hover(|v| v.bg(rgb(hover_fill())))
                            .on_press(move || {
                                animate_next(true);
                                toggle(i.flips, &flip_key);
                            })
                            .child(chevron(open))
                            .child(
                                text(g.name.clone())
                                    .number_of_lines(1)
                                    .max_w(px(240.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(TEXT_TITLE)),
                            )
                            .child(
                                text(members.len().to_string())
                                    .tabular_nums()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded(px(PILL_RADIUS))
                                    .bg(inset_bg())
                                    .text_size(px(TEXT_CAPTION))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(muted())),
                            )
                            .when(mine.contains(&g.name), |v| {
                                v.child(status_badge(t().rules.custom.into(), accent(), false))
                            })
                            .child(desc),
                    );
                    let can = running && !g.members.is_empty() && g.kind != gt.all_kind;
                    if can {
                        if g.fixed {
                            let unpin_id = g.name.clone();
                            head = head.child(compact(gt.unpin, !s.testing(), move || {
                                session::send(Message::Proxy(Request::Unpin(unpin_id.clone())))
                            }));
                        }
                        let delay_id = g.name.clone();
                        head = head.child(task_action(
                            gt.test_delay,
                            !s.testing(),
                            s.delay_group.as_ref() == Some(&delay_id),
                            false,
                            move || session::send(Message::Proxy(Request::Delay(delay_id.clone()))),
                        ));
                    }
                    let is_active_global = has_global && g.name == GLOBAL;
                    let mut tile = view().gap_3().child(head);
                    if open {
                        let more = members.len() > cols * 10;
                        let expanded = all.contains(&g.name);
                        if !expanded {
                            members.truncate(cols * 10);
                        }
                        if members.is_empty() {
                            tile = tile.child(subtle(if running {
                                gt.no_nodes
                            } else {
                                gt.providers_idle
                            }));
                        }
                        for chunk in members.chunks(cols) {
                            let mut row = view().flex_row().gap_2();
                            for n in chunk {
                                row = row.child(node(g, n, &data, running, &s));
                            }
                            for _ in chunk.len()..cols {
                                row = row.child(view().flex_1());
                            }
                            tile = tile.child(row);
                        }
                        if more {
                            let name = g.name.clone();
                            tile = tile.child(compact(
                                if expanded { gt.collapse } else { gt.expand },
                                true,
                                move || {
                                    animate_next(true);
                                    toggle(i.more, &name)
                                },
                            ));
                        }
                    }
                    let framed = if is_active_global {
                        card_tinted(surface(), selected_ring(), tile)
                    } else {
                        card(tile)
                    };
                    list = list.child(framed);
                }
                list.when(!found, |v| {
                    v.child(card(subtle(if q.is_empty() && !hide && region.is_none() {
                        gt.none
                    } else {
                        gt.no_match
                    })))
                })
            })),
    )
    .when_some(sources, |v, c| v.child(c))
    .child(custom::groups_card(i))
}

fn group_member_matches(
    n: &str,
    group_matching: bool,
    q: &str,
    hide_timeouts: bool,
    region: Option<&str>,
    data: &Snapshot,
) -> bool {
    let meta = data.nodes.get(n);
    let nested = resolve_nested_group(n, data);
    let resolved_delay = effective_delay(n, data);
    let text_match = group_matching
        || n.to_lowercase().contains(q)
        || meta.is_some_and(|v| v.kind.to_lowercase().contains(q))
        || nested.is_some_and(|(_, leaf, _)| !leaf.is_empty() && leaf.to_lowercase().contains(q));
    let region_target = nested
        .and_then(|(_, leaf, _)| (!leaf.is_empty()).then_some(leaf))
        .unwrap_or(n);
    let region_kind = data
        .nodes
        .get(region_target)
        .map(|v| v.kind.as_str())
        .or_else(|| meta.map(|v| v.kind.as_str()));
    text_match
        && !(hide_timeouts && resolved_delay == Some(0))
        && region.is_none_or(|r| node_region(region_target, region_kind).as_deref() == Some(r))
}

/// The test URL and timeout, which change rarely, in a panel off the toolbar.
fn probe_settings(i: Inputs, s: &crate::service::Status) -> impl IntoElement {
    let gt = &t().groups;
    let prefs = s.prefs;
    let hover = hover_fill();
    let section = |label: &'static str, control: AnyElement| {
        view()
            .gap_2()
            .child(
                text(label)
                    .text_size(px(TEXT_CAPTION))
                    .text_color(rgb(muted())),
            )
            .child(control)
    };
    nsh_base::popover()
        .open(Some(i.probe_open.get()))
        .on_open_change(move |e: &nsh_base::PopoverEvent| {
            if let nsh_base::PopoverEvent::OpenChange(open, _) = e {
                i.probe_open.set(*open);
            }
        })
        .align(Align::End)
        .offset(px(6.))
        .margin(px(8.))
        .trigger(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .h(px(BTN_H))
                .px_3()
                .rounded(px(CONTROL_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .border_1()
                .border_color(control_edge())
                .bg(rgb(control()))
                .cursor_pointer()
                .transition()
                .duration(MOTION_FAST)
                .hover(move |v| v.bg(rgb(hover)))
                .child(
                    text(gt.probe_settings)
                        .text_size(px(TEXT_SMALL))
                        .font_weight(FontWeight::MEDIUM),
                )
                .child(chevron(true)),
        )
        .child(
            view()
                .gap_4()
                .p_4()
                .rounded(px(CARD_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .bg(rgb(surface_elevated()))
                .border_1()
                .border_color(card_edge())
                .shadow_lg()
                .child(section(
                    gt.probe_target,
                    segmented_bar(
                        crate::proxy::ProbeTarget::ALL
                            .into_iter()
                            .map(|target| {
                                segment_button_with_icon(
                                    target.label(),
                                    super::super::site_icons::probe_mark(target),
                                    prefs.probe_target == target,
                                    !s.testing(),
                                    move || {
                                        let ms = session::status().prefs.probe_timeout_ms;
                                        session::send(Message::Set(Change::Probe(target, ms)));
                                    },
                                )
                                .into_element()
                            })
                            .collect(),
                    )
                    .into_element(),
                ))
                .child(section(
                    gt.timeout,
                    options_bar(
                        crate::proxy::PROBE_TIMEOUTS
                            .map(|ms| (format!("{} s", f32::from(ms) / 1000.), ms)),
                        prefs.probe_timeout_ms,
                        !s.testing(),
                        move |ms| {
                            let target = session::status().prefs.probe_target;
                            session::send(Message::Set(Change::Probe(target, ms)))
                        },
                    )
                    .into_element(),
                )),
        )
}

fn preview_banner(page: Signal<Page>, s: &crate::service::Status) -> impl IntoElement {
    let gt = &t().groups;
    let starting = s.phase == Phase::Starting;
    card(
        view()
            .flex_row()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(icon_badge(Page::Proxy, accent(), ICON_BADGE_SIZE))
            .child(view().flex_1().min_w(px(180.)).child(subtle(if starting {
                t().home.hint_starting
            } else {
                gt.preview
            })))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(action(t().common.back_home, true, move || {
                        navigate(page, Page::Home)
                    }))
                    .child(task_action(
                        gt.start_service,
                        can_start(s),
                        starting,
                        true,
                        || session::send(Message::Run(Action::Start)),
                    )),
            ),
    )
}

fn no_subscription(page: Signal<Page>) -> impl IntoElement {
    let gt = &t().groups;
    card(
        view()
            .items_center()
            .gap_3()
            .py(px(48.))
            .child(icon_badge(Page::Files, accent(), ICON_BADGE_SIZE))
            .child(
                text(gt.empty_title)
                    .text_size(px(TEXT_TITLE))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                text(gt.empty)
                    .text_center()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(muted())),
            )
            .child(action(t().common.import_subscription, true, move || {
                navigate(page, Page::Files)
            })),
    )
}

fn providers_card() -> AnyElement {
    use crate::proxy::ProviderKind;
    let gt = &t().groups;
    let Some(list) = session::providers() else {
        return card(subtle(gt.providers_loading)).into_element();
    };
    if list.is_empty() {
        return view().into_element();
    }
    let busy = session::provider_busy();
    let mut body = view().gap_2().child(
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(title(gt.providers))
            .child(view().flex_1())
            .child(compact(
                gt.reload,
                busy.is_none(),
                session::reload_providers,
            )),
    );
    for p in list {
        let kind = match p.kind {
            ProviderKind::Proxy => gt.proxy_provider,
            ProviderKind::Rule => gt.rule_provider,
        };
        let count = match p.kind {
            ProviderKind::Proxy => gt.node_count(p.count),
            ProviderKind::Rule => gt.rule_count(p.count),
        };
        let updated = if p.updated.is_empty() {
            gt.not_downloaded.to_owned()
        } else {
            gt.updated(&p.updated)
        };
        let updating = busy.as_deref() == Some(p.name.as_str());
        let remote = p.vehicle == "HTTP";
        let (k, name) = (p.kind, p.name.clone());
        body = body.child(divider()).child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .py_1()
                .child(status_badge(kind.into(), muted(), false))
                .child(text(p.name).number_of_lines(1).flex_1())
                .child(
                    text(format!("{count}  ·  {updated}"))
                        .tabular_nums()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(muted())),
                )
                .when(remote, |v| {
                    v.child(task_action(
                        t().common.update,
                        busy.is_none(),
                        updating,
                        false,
                        move || session::update_provider(k, name.clone()),
                    ))
                }),
        );
    }
    card(body).into_element()
}

fn node(
    g: &Group,
    n: &str,
    data: &Snapshot,
    running: bool,
    status: &crate::service::Status,
) -> impl IntoElement {
    let can_test = running && !status.testing();
    let meta = data.nodes.get(n);
    let nested = resolve_nested_group(n, data);
    let is_nested_group = nested.is_some();
    let busy = if is_nested_group {
        status.delay_group.as_deref() == Some(n)
    } else {
        status.delay_node.as_deref() == Some(n)
    };
    let ms = effective_delay(n, data);
    let color = match ms {
        Some(t) if t > 0 => latency(t),
        Some(_) => danger_color(),
        None => faint(),
    };
    let selected = g.now == n;
    let group = g.name.clone();
    let id = n.to_string();
    let enabled = running && g.selectable();
    let direct_flag = node_flag(n, meta.map(|v| v.kind.as_str()));
    let flag = direct_flag.clone().or_else(|| {
        nested.and_then(|(_, leaf, _)| {
            (!leaf.is_empty())
                .then(|| node_flag(leaf, data.nodes.get(leaf).map(|v| v.kind.as_str())))
                .flatten()
        })
    });
    let shown = if direct_flag.is_some() {
        without_flag(n)
    } else {
        n
    };

    let mut top = view()
        .flex_row()
        .items_center()
        .gap(px(6.))
        .when_some(flag, |v, flag| v.child(emoji(flag, TEXT_BODY)))
        .child(
            text(shown.to_string())
                .text_size(px(TEXT_SMALL))
                .font_weight(if selected {
                    FontWeight::BOLD
                } else {
                    FontWeight::SEMIBOLD
                })
                .number_of_lines(1)
                .flex_1(),
        );
    if selected {
        top = top.child(
            view()
                .w(px(16.))
                .h(px(16.))
                .rounded(px(PILL_RADIUS))
                .items_center()
                .justify_center()
                .bg(rgb(accent()))
                .child(symbol(
                    if g.fixed { PIN_ICON } else { CHECK_ICON },
                    11.,
                    0xffffff,
                )),
        );
    }

    let meta_text = if let Some((target_group, leaf, _)) = nested {
        let k = kind_label(&target_group.kind);
        if leaf.is_empty() {
            k.to_owned()
        } else {
            format!("{k} · {}", without_flag(leaf))
        }
    } else {
        let kind = meta.map_or(n, |v| v.kind.as_str());
        if meta.is_some_and(|v| v.udp) {
            format!("{kind} · UDP")
        } else {
            kind.to_owned()
        }
    };
    let bottom = text(meta_text)
        .number_of_lines(1)
        .text_size(px(TEXT_CAPTION))
        .text_color(rgb(if selected { muted() } else { faint() }));

    let probe = n.to_owned();
    let test = button()
        .flex_row()
        .items_center()
        .gap_1()
        .h(px(30.))
        .px_2()
        .mr_1()
        .rounded(px(CHIP_RADIUS + 1.))
        .disabled(!can_test)
        .transition()
        .duration(MOTION_FAST)
        .when(can_test, |b| {
            b.cursor_pointer()
                .hover(|s| s.bg(inset_bg()))
                .active(|s| s.opacity(PRESSED_OPACITY))
        })
        .on_press(move || {
            session::send(Message::Proxy(if is_nested_group {
                Request::Delay(probe.clone())
            } else {
                Request::NodeDelay(probe.clone())
            }))
        })
        .when(busy, |b| {
            b.child(
                svg(nsh_core::element::ImageSrc::svg_markup(LOADER_ICON))
                    .w(px(14.))
                    .h(px(14.))
                    .text_color(rgb(accent()))
                    .animate_spin(),
            )
        })
        .child(
            text(match ms {
                None => "—".into(),
                Some(0) => t().probes.timeout.into(),
                Some(t) => format!("{t} ms"),
            })
            .tabular_nums()
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(TEXT_CAPTION))
            .text_color(rgb(color)),
        );

    let hover = hover_fill();
    view()
        .flex_1()
        .flex_row()
        .items_center()
        .h(px(58.))
        .rounded(px(SUBCARD_RADIUS))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .bg(rgb(if selected {
            selected_fill()
        } else {
            surface_alt()
        }))
        .border_color(if selected {
            selected_ring()
        } else {
            rgba(0x00000000)
        })
        .transition()
        .duration(MOTION_FAST)
        .when(enabled && !selected, move |v| {
            v.hover(move |s| s.bg(rgb(hover)))
        })
        .when(selected, |v| {
            v.child(
                view()
                    .absolute()
                    .left(px(0.))
                    .top(px(19.))
                    .w(px(3.))
                    .h(px(20.))
                    .rounded(px(2.))
                    .bg(rgb(accent())),
            )
        })
        .child(
            button()
                .flex_1()
                .flex_col()
                .h_full()
                .justify_center()
                .gap(px(3.))
                .pl_3()
                .pr_1()
                .text_color(rgb(ink()))
                .disabled(!enabled)
                .when(enabled, |b| {
                    b.cursor_pointer()
                        .active(|s| s.opacity(PRESSED_OPACITY).scale(0.99))
                })
                .on_press(move || {
                    session::send(Message::Proxy(Request::Select(group.clone(), id.clone())))
                })
                .child(top)
                .child(bottom),
        )
        .child(test)
}

#[test]
fn compact_rows() {
    assert_eq!([520., 750., 1330.].map(columns), [2, 4, 7]);
}

#[test]
fn delay_order_puts_timeouts_and_untested_last() {
    let node = |delay| crate::proxy::Node {
        delay,
        ..Default::default()
    };
    let nodes: std::collections::BTreeMap<String, _> = [
        ("a", node(None)),
        ("b", node(Some(0))),
        ("c", node(Some(300))),
        ("D", node(Some(80))),
        ("e", node(Some(300))),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let names: Vec<String> = ["a", "b", "c", "D", "e"].map(str::to_owned).into();
    let mut members: Vec<&String> = names.iter().collect();
    sort_members(&mut members, &nodes, true);
    assert_eq!(members, ["D", "c", "e", "b", "a"]);
}

#[test]
fn nested_group_resolution_follows_chains_and_stops_on_cycles() {
    let mut snap = Snapshot {
        groups: vec![
            Group {
                name: "Proxy".into(),
                kind: "Selector".into(),
                now: "Auto".into(),
                members: vec!["Auto".into(), "HK 01".into()],
                fixed: false,
            },
            Group {
                name: "Auto".into(),
                kind: "URLTest".into(),
                now: "HK 01".into(),
                members: vec!["HK 01".into()],
                fixed: false,
            },
        ],
        ..Snapshot::default()
    };
    snap.nodes.insert(
        "HK 01".into(),
        crate::proxy::Node {
            kind: "vless".into(),
            udp: true,
            delay: Some(42),
        },
    );
    let (g, leaf, delay) = resolve_nested_group("Auto", &snap).unwrap();
    assert_eq!(g.kind, "URLTest");
    assert_eq!(leaf, "HK 01");
    assert_eq!(delay, Some(42));
    assert_eq!(effective_delay("Auto", &snap), Some(42));

    // Cycle protection
    snap.groups[0].now = "Auto".into();
    snap.groups[1].now = "Proxy".into();
    assert!(resolve_nested_group("Proxy", &snap).is_some());
}
