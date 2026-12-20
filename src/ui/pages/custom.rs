//! The user's own rules, rule sets and proxy groups. They live beside the profile and are
//! injected when the configuration is generated, so a subscription update never loses them.
use super::*;
use crate::routing::{BEHAVIORS, Custom, FORMATS, GROUP_KINDS, Group, KINDS, RuleSet};

const ROUTE_ICON: &str = include_str!("../../../assets/ui/route.svg");
const ARROW_RIGHT_ICON: &str = include_str!("../../../assets/ui/arrow-right.svg");
const REFRESH_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></svg>"#;
const TRASH_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/></svg>"#;
const LAYERS_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/></svg>"#;

fn tip(label: impl Into<String>) -> View {
    view()
        .px_2()
        .py_1()
        .rounded(px(CHIP_RADIUS))
        .bg(rgb(surface_elevated()))
        .border_1()
        .border_color(card_edge())
        .shadow(thumb_shadow())
        .child(
            text(label.into())
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(ink())),
        )
}

fn inline_badge(label: impl Into<String>, color: u32) -> View {
    view()
        .flex_shrink_0()
        .justify_center()
        .child(semantic_badge(label, color))
}

fn target_color(target: &str) -> u32 {
    let upper = target.trim().to_ascii_uppercase();
    if upper == "DIRECT" || upper.starts_with("DIRECT") {
        mint()
    } else if upper == "REJECT" || upper.starts_with("REJECT") {
        danger_color()
    } else {
        accent()
    }
}

fn kind_color(kind: &str) -> u32 {
    let upper = kind.trim().to_ascii_uppercase();
    if upper.starts_with("PROCESS") {
        accent()
    } else if upper.starts_with("DOMAIN") || upper == "GEOSITE" {
        upload_tint()
    } else if upper.starts_with("IP-") || upper == "GEOIP" {
        warn_color()
    } else if upper == "RULE-SET" {
        mint()
    } else {
        muted()
    }
}

#[derive(Clone, Copy)]
pub(in crate::ui) struct CustomForm {
    kind: Signal<String>,
    value: Signal<String>,
    target: Signal<String>,
    set_name: Signal<String>,
    set_url: Signal<String>,
    behavior: Signal<String>,
    format: Signal<String>,
    /// `Some(None)` creates a group, `Some(Some(i))` edits the i-th one.
    group: Signal<Option<Option<usize>>>,
    group_name: Signal<String>,
    group_kind: Signal<String>,
    members: Signal<Vec<String>>,
    test_url: Signal<String>,
    interval: Signal<String>,
    error: Signal<String>,
}

impl CustomForm {
    pub(in crate::ui) fn new() -> Self {
        Self {
            kind: signal(KINDS[0].into()),
            value: signal(String::new()),
            target: signal(String::new()),
            set_name: signal(String::new()),
            set_url: signal(String::new()),
            behavior: signal(BEHAVIORS[0].into()),
            format: signal(FORMATS[0].into()),
            group: signal(None),
            group_name: signal(String::new()),
            group_kind: signal(GROUP_KINDS[0].into()),
            members: signal(Vec::new()),
            test_url: signal(String::new()),
            interval: signal("300".into()),
            error: signal(String::new()),
        }
    }
}

struct Lists {
    id: u64,
    rules: Vec<Custom>,
    rule_sets: Vec<RuleSet>,
    groups: Vec<Group>,
}

impl Lists {
    fn active() -> Option<Self> {
        let s = session::status();
        let p = s.library.cards.iter().find(|v| v.active)?;
        Some(Self {
            id: p.id,
            rules: p.routes.custom.clone(),
            rule_sets: p.routes.rule_sets.clone(),
            groups: p.routes.groups.clone(),
        })
    }
    fn save(self) {
        session::send(Message::Subscription(Operation::Custom {
            id: self.id,
            rules: self.rules,
            rule_sets: self.rule_sets,
            groups: self.groups,
        }));
    }
}

fn choice(
    current: Signal<String>,
    items: impl IntoIterator<Item = (String, String)>,
    label: impl Fn(&str) -> String + 'static,
) -> nsh_base::SelectElement {
    dropdown(move || label(&current.get()))
        .items(
            items
                .into_iter()
                .map(|(value, title)| nsh_base::SelectItem::new(value, title))
                .collect::<Vec<_>>(),
        )
        .value(move || Some(SharedString::from(current.get())))
        .on_change(move |v: &Option<SharedString>| {
            current.set(v.as_deref().unwrap_or_default().to_owned())
        })
        .h(px(BTN_H))
        .rounded(px(CONTROL_RADIUS))
}

fn plain(list: &[&'static str]) -> Vec<(String, String)> {
    list.iter().map(|k| ((*k).into(), (*k).into())).collect()
}

/// Rule targets: built-in policies, then the running profile's groups and nodes.
fn targets() -> Vec<(String, String)> {
    let r = &t().rules;
    let mut out = vec![
        ("DIRECT".into(), r.direct.into()),
        ("REJECT".into(), t().custom.reject.into()),
    ];
    out.extend(
        session::route_targets()
            .iter()
            .map(|(name, _)| (name.clone(), name.clone())),
    );
    if let Some(l) = Lists::active() {
        for g in l.groups {
            if !out.iter().any(|(n, _)| *n == g.name) {
                out.push((g.name.clone(), g.name));
            }
        }
    }
    out
}

pub(in crate::ui) fn rules_card(i: Inputs, ready: bool) -> impl IntoElement {
    let c = i.custom;
    let ct = &t().custom;
    let Some(lists) = Lists::active() else {
        return view().into_element();
    };
    let row_hover = tone(0x1e212a, 0xf4f6fa);
    let mut rows = view().gap(px(2.));
    for (k, rule) in lists.rules.iter().enumerate() {
        rows = rows.child(divider()).child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .px_2()
                .mx(px(-8.))
                .py(px(8.))
                .rounded(px(CONTROL_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .transition()
                .duration(MOTION_FAST)
                .hover(move |s| s.bg(rgb(row_hover)))
                .child(
                    text((k + 1).to_string())
                        .tabular_nums()
                        .min_w(px(24.))
                        .text_size(px(TEXT_CAPTION))
                        .text_color(rgb(faint())),
                )
                .child(inline_badge(rule.kind.as_str(), kind_color(&rule.kind)))
                .child(
                    text(rule.value.clone())
                        .flex_1()
                        .min_w(px(0.))
                        .number_of_lines(1)
                        .truncate()
                        .font_family("ui-monospace")
                        .text_size(px(TEXT_SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(ink())),
                )
                .child(symbol(ARROW_RIGHT_ICON, 13., faint()))
                .child(inline_badge(
                    rule.target.as_str(),
                    target_color(&rule.target),
                ))
                .child(
                    icon_action_btn(TRASH_ICON, ready, move || {
                        if let Some(mut l) = Lists::active() {
                            if k < l.rules.len() {
                                l.rules.remove(k);
                            }
                            l.save();
                        }
                    })
                    .accessibility_label(t().common.remove)
                    .tooltip(tip(t().common.remove)),
                ),
        );
    }

    let rule_form = toolbar_tray(
        view()
            .w_full()
            .flex_row()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(choice(c.kind, plain(&KINDS), str::to_owned).w(px(188.)))
            .child(
                view()
                    .min_w(px(180.))
                    .flex_1()
                    .flex_row()
                    .child(field(c.value, ct.value)),
            )
            .child(
                choice(c.target, targets(), |v| {
                    if v.is_empty() {
                        t().rules.choose_target.into()
                    } else {
                        v.to_owned()
                    }
                })
                .searchable(true)
                .w(px(180.)),
            )
            .child(primary_action(ct.add, ready, move || {
                let rule = Custom {
                    kind: c.kind.get_untracked(),
                    value: c.value.get_untracked().trim().to_owned(),
                    target: c.target.get_untracked(),
                };
                if rule.value.is_empty() || rule.target.is_empty() {
                    c.error.set(t().rules.missing_fields.into());
                    return;
                }
                let Some(mut l) = Lists::active() else {
                    return;
                };
                c.error.set(String::new());
                c.value.set(String::new());
                l.rules.push(rule);
                l.save();
            })),
    );

    let header = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(title(ct.rules_title))
        .child(inline_badge(lists.rules.len().to_string(), muted()));

    card(
        view()
            .gap_3()
            .child(header)
            .child(subtle(ct.rules_hint))
            .child(rule_form)
            .when(lists.rules.is_empty(), |v| {
                v.child(empty_state_panel(ROUTE_ICON, ct.rules_empty, ct.rules_hint))
            })
            .when(!lists.rules.is_empty(), |v| v.child(rows))
            .when(!c.error.get().is_empty(), |v| {
                v.child(warning(c.error.get()))
            })
            .child(library::feedback()),
    )
    .into_element()
}

pub(in crate::ui) fn sets_card(i: Inputs, ready: bool) -> impl IntoElement {
    use crate::proxy::ProviderKind;
    let c = i.custom;
    let ct = &t().custom;
    let gt = &t().groups;
    let Some(lists) = Lists::active() else {
        return view().into_element();
    };
    let running = session::status().phase == Phase::Running;
    let providers = running.then(session::providers).flatten();
    let loading_providers = running && providers.is_none();
    let busy = session::provider_busy();
    let rule_providers: Vec<_> = providers
        .as_deref()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|p| p.kind == ProviderKind::Rule)
        .collect();
    let total_sets = lists.rule_sets.len()
        + rule_providers
            .iter()
            .filter(|p| !lists.rule_sets.iter().any(|s| s.name == p.name))
            .count();

    let meta_well = |url: Option<&str>, live: Option<&crate::proxy::Provider>| {
        let mut line = view().flex_row().items_center().flex_wrap().gap_3();
        if let Some(p) = live {
            let has_time = !p.updated.is_empty();
            let updated = if has_time {
                gt.updated(&p.updated)
            } else {
                gt.not_downloaded.to_owned()
            };
            line = line
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.))
                        .child(status_dot(if has_time { mint() } else { warn_color() }, 6.))
                        .child(
                            text(gt.rule_count(p.count))
                                .tabular_nums()
                                .number_of_lines(1)
                                .text_size(px(TEXT_CAPTION))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(ink())),
                        ),
                )
                .child(view().w(px(1.)).h(px(12.)).bg(hairline()))
                .child(
                    text(updated)
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_size(px(TEXT_CAPTION))
                        .text_color(rgb(muted())),
                );
        }
        if let Some(raw_url) = url {
            if live.is_some() {
                line = line.child(view().w(px(1.)).h(px(12.)).bg(hairline()));
            }
            line = line.child(
                text(raw_url.to_owned())
                    .flex_1()
                    .min_w(px(140.))
                    .number_of_lines(1)
                    .truncate()
                    .font_family("ui-monospace")
                    .text_size(px(11.5))
                    .text_color(rgb(faint())),
            );
        }
        metric_well(line).px_3().py_2()
    };

    let mut sets = view().gap_2();
    for (k, set) in lists.rule_sets.iter().enumerate() {
        let live = rule_providers.iter().copied().find(|p| p.name == set.name);
        let updating = live.is_some_and(|p| busy.as_deref() == Some(p.name.as_str()));
        let remote_name = live.filter(|p| p.vehicle == "HTTP").map(|p| p.name.clone());
        sets = sets.child(
            view()
                .p_3()
                .gap_2()
                .rounded(px(SUBCARD_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .bg(rgb(surface_alt()))
                .border_1()
                .border_color(hairline())
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text(set.name.clone())
                                .flex_1()
                                .min_w(px(0.))
                                .number_of_lines(1)
                                .text_size(px(TEXT_BODY))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(ink())),
                        )
                        .child(inline_badge(set.behavior.as_str(), muted()))
                        .child(inline_badge(set.format.to_ascii_uppercase(), accent()))
                        .when_some(remote_name, |v, name| {
                            v.child(task_action(
                                t().common.update,
                                busy.is_none(),
                                updating,
                                false,
                                move || session::update_provider(ProviderKind::Rule, name.clone()),
                            ))
                        })
                        .child(ghost_button(t().common.remove, ready, move || {
                            if let Some(mut l) = Lists::active() {
                                if let Some(set) = l.rule_sets.get(k).cloned() {
                                    l.rule_sets.remove(k);
                                    // Rules that point at a removed set would fail validation.
                                    l.rules
                                        .retain(|r| !(r.kind == "RULE-SET" && r.value == set.name));
                                }
                                l.save();
                            }
                        })),
                )
                .child(meta_well(Some(&set.url), live)),
        );
    }

    for p in rule_providers
        .iter()
        .copied()
        .filter(|p| !lists.rule_sets.iter().any(|s| s.name == p.name))
    {
        let updating = busy.as_deref() == Some(p.name.as_str());
        let remote = p.vehicle == "HTTP";
        let name = p.name.clone();
        sets = sets.child(
            view()
                .p_3()
                .gap_2()
                .rounded(px(SUBCARD_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .bg(rgb(surface_alt()))
                .border_1()
                .border_color(hairline())
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(inline_badge(gt.rule_provider, accent()))
                        .child(
                            text(p.name.clone())
                                .flex_1()
                                .min_w(px(0.))
                                .number_of_lines(1)
                                .text_size(px(TEXT_BODY))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(ink())),
                        )
                        .when(!p.vehicle.is_empty(), |v| {
                            v.child(inline_badge(p.vehicle.as_str(), muted()))
                        })
                        .when(remote, |v| {
                            v.child(task_action(
                                t().common.update,
                                busy.is_none(),
                                updating,
                                false,
                                move || session::update_provider(ProviderKind::Rule, name.clone()),
                            ))
                        }),
                )
                .child(meta_well(None, Some(p))),
        );
    }

    if loading_providers {
        sets = sets.child(metric_well(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(status_dot(accent(), 6.5).animate_pulse())
                .child(subtle(gt.providers_loading)),
        ));
    }

    let set_form = toolbar_tray(
        view()
            .w_full()
            .flex_row()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(
                view()
                    .w(px(140.))
                    .flex_row()
                    .child(field(c.set_name, ct.set_name)),
            )
            .child(
                view()
                    .min_w(px(220.))
                    .flex_1()
                    .flex_row()
                    .child(field(c.set_url, ct.set_url)),
            )
            .child(choice(c.behavior, plain(&BEHAVIORS), str::to_owned).w(px(120.)))
            .child(choice(c.format, plain(&FORMATS), str::to_owned).w(px(96.)))
            .child(primary_action(ct.add, ready, move || {
                let set = RuleSet {
                    name: c.set_name.get_untracked().trim().to_owned(),
                    url: c.set_url.get_untracked().trim().to_owned(),
                    behavior: c.behavior.get_untracked(),
                    format: c.format.get_untracked(),
                };
                if set.name.is_empty() || set.url.is_empty() {
                    c.error.set(t().rules.missing_fields.into());
                    return;
                }
                let Some(mut l) = Lists::active() else {
                    return;
                };
                c.error.set(String::new());
                c.set_name.set(String::new());
                c.set_url.set(String::new());
                l.rule_sets.push(set);
                l.save();
            })),
    );

    let header = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(title(ct.sets_title))
        .child(inline_badge(total_sets.to_string(), muted()))
        .child(view().flex_1())
        .when(running, |v| {
            v.child(
                icon_action_btn(REFRESH_ICON, busy.is_none(), session::reload_providers)
                    .accessibility_label(gt.reload)
                    .tooltip(tip(gt.reload)),
            )
        });

    let is_empty = lists.rule_sets.is_empty() && rule_providers.is_empty() && !loading_providers;

    card(
        view()
            .gap_3()
            .child(header)
            .child(subtle(ct.sets_hint))
            .child(set_form)
            .when(is_empty, |v| {
                v.child(empty_state_panel(LAYERS_ICON, ct.sets_empty, ct.sets_hint))
            })
            .when(!is_empty, |v| v.child(sets))
            .when(!c.error.get().is_empty(), |v| {
                v.child(warning(c.error.get()))
            })
            .child(library::feedback()),
    )
    .into_element()
}

fn open_group(c: CustomForm, edit: Option<(usize, &Group)>) {
    let g = edit.map(|(_, g)| g);
    c.group_name
        .set(g.map(|g| g.name.clone()).unwrap_or_default());
    c.group_kind
        .set(g.map_or(GROUP_KINDS[0], |g| g.kind.as_str()).into());
    c.members
        .set(g.map(|g| g.members.clone()).unwrap_or_default());
    c.test_url.set(g.map(|g| g.url.clone()).unwrap_or_default());
    c.interval
        .set(g.map_or(300, |g| g.interval.max(30)).to_string());
    c.error.set(String::new());
    c.group.set(Some(edit.map(|(k, _)| k)));
}

pub(in crate::ui) fn new_group(i: Inputs) {
    open_group(i.custom, None)
}

/// Names of the groups this device adds to the active profile.
pub(in crate::ui) fn group_names() -> std::collections::HashSet<String> {
    Lists::active()
        .map(|l| l.groups.into_iter().map(|g| g.name).collect())
        .unwrap_or_default()
}

pub(in crate::ui) fn groups_card(i: Inputs) -> impl IntoElement {
    let c = i.custom;
    let ct = &t().custom;
    let s = session::status();
    let ready = !s.library.busy;
    let row_hover = tone(0x1e212a, 0xf4f6fa);
    let Some(lists) = Lists::active() else {
        return view().into_element();
    };
    let mut body = view().gap_2().child(
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(title(ct.groups_title))
            .child(inline_badge(lists.groups.len().to_string(), muted()))
            .child(view().flex_1())
            .child(action(ct.new_group, ready, move || open_group(c, None))),
    );
    body = body.child(subtle(ct.groups_hint));
    for (k, g) in lists.groups.iter().enumerate() {
        let edit = g.clone();
        body = body.child(divider()).child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .px_2()
                .mx(px(-8.))
                .py(px(7.))
                .rounded(px(CONTROL_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .transition()
                .duration(MOTION_FAST)
                .hover(move |s| s.bg(rgb(row_hover)))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(3.))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    text(g.name.clone())
                                        .number_of_lines(1)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(ink())),
                                )
                                .child(inline_badge(g.kind.as_str(), accent())),
                        )
                        .child(
                            text(g.members.join(", "))
                                .number_of_lines(1)
                                .text_size(px(TEXT_CAPTION))
                                .text_color(rgb(muted())),
                        ),
                )
                .child(ghost_button(t().common.edit, ready, move || {
                    open_group(c, Some((k, &edit)))
                }))
                .child(ghost_button(t().common.remove, ready, move || {
                    if let Some(mut l) = Lists::active() {
                        if let Some(g) = l.groups.get(k).cloned() {
                            l.groups.remove(k);
                            l.rules.retain(|r| r.target != g.name);
                            for other in &mut l.groups {
                                other.members.retain(|m| *m != g.name);
                            }
                            l.groups.retain(|g| !g.members.is_empty());
                        }
                        l.save();
                    }
                })),
        );
    }
    let editor = c
        .group
        .get()
        .map(|editing| popup(group_editor(c, editing, ready), move || c.group.set(None)));
    card(body.when_some(editor, |v, e| v.child(e))).into_element()
}

fn group_editor(c: CustomForm, editing: Option<usize>, ready: bool) -> impl IntoElement {
    let ct = &t().custom;
    let kind = c.group_kind.get();
    let current = c.group_name.get();
    let chosen = c.members.get();
    let mut names: Vec<String> = vec!["DIRECT".into(), "REJECT".into()];
    names.extend(session::route_targets().iter().map(|(n, _)| n.clone()));
    if let Some(l) = Lists::active() {
        names.extend(l.groups.into_iter().map(|g| g.name));
    }
    let mut seen = std::collections::HashSet::new();
    names.retain(|n| *n != current && seen.insert(n.clone()));
    let mut chips = view().flex_row().flex_wrap().gap_2();
    for name in names {
        let on = chosen.contains(&name);
        let label = name.clone();
        chips = chips.child(segment_button(&label, on, true, move || {
            let mut m = c.members.get_untracked();
            match m.iter().position(|v| *v == name) {
                Some(k) => {
                    m.remove(k);
                }
                None => m.push(name.clone()),
            }
            c.members.set(m);
        }));
    }
    view()
        .gap_3()
        .child(title(if editing.is_some() {
            ct.edit_group
        } else {
            ct.new_group
        }))
        .child(
            view()
                .flex_row()
                .gap_2()
                .items_center()
                .child(field(c.group_name, ct.group_name))
                .child(choice(c.group_kind, plain(&GROUP_KINDS), str::to_owned).w(px(150.))),
        )
        .when(kind != "select", |v| {
            v.child(
                view()
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .child(field(c.test_url, ct.test_url))
                    .child(
                        view()
                            .w(px(110.))
                            .flex_row()
                            .child(field(c.interval, ct.interval)),
                    ),
            )
        })
        .child(eyebrow_label(ct.members(chosen.len())))
        .child(metric_well(chips))
        .when(!c.error.get().is_empty(), |v| {
            v.child(warning(c.error.get()))
        })
        .child(dialog_footer(vec![
            ghost_button(t().common.cancel, true, move || c.group.set(None)).into_element(),
            primary_action(t().rules.save, ready, move || {
                let group = Group {
                    name: c.group_name.get_untracked().trim().to_owned(),
                    kind: c.group_kind.get_untracked(),
                    members: c.members.get_untracked(),
                    url: c.test_url.get_untracked().trim().to_owned(),
                    interval: c.interval.get_untracked().trim().parse().unwrap_or(300),
                };
                if group.name.is_empty() || group.members.is_empty() {
                    c.error.set(t().rules.missing_fields.into());
                    return;
                }
                let Some(mut l) = Lists::active() else {
                    return;
                };
                match editing.filter(|k| *k < l.groups.len()) {
                    Some(k) => {
                        let old = std::mem::replace(&mut l.groups[k], group.clone());
                        if old.name != group.name {
                            for r in &mut l.rules {
                                if r.target == old.name {
                                    r.target.clone_from(&group.name);
                                }
                            }
                            for g in &mut l.groups {
                                for m in &mut g.members {
                                    if *m == old.name {
                                        m.clone_from(&group.name);
                                    }
                                }
                            }
                        }
                    }
                    None => l.groups.push(group),
                }
                c.group.set(None);
                l.save();
            })
            .into_element(),
        ]))
}
