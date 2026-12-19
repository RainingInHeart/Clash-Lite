use super::*;
use crate::ipinfo::Route;
use crate::preferences::Dashboard;
use crate::service::Status;

const LOADER_ICON: &str = include_str!("../../assets/ui/loader-circle.svg");

pub(super) fn editor(state: Signal<Option<Dashboard>>, draft: Dashboard) -> impl IntoElement {
    let close = move || state.set(None);
    let save = move |layout| {
        state.set(Some(layout));
        session::send(Message::Set(Change::Dashboard(layout)));
    };
    let d = &t().dashboard;
    let mut options = view()
        .test_id("card-options")
        .child(title(d.customize))
        .child(subtle(d.customize_hint));
    macro_rules! option {
        ($label:expr,$key:ident) => {
            options = options.child(setting_switch($label, draft.$key, true, move || {
                if let Some(mut layout) = state.get_untracked() {
                    layout.$key = !layout.$key;
                    save(layout);
                }
            }));
        };
    }
    option!(d.traffic, traffic);
    option!(d.groups, groups);
    option!(d.subscription, subscription);
    option!(d.ip, ip);
    option!(d.sites, sites);
    option!(d.protection, protection);
    modal_shell(
        420.,
        None,
        true,
        close,
        options.child(divider()).child(
            view()
                .flex_row()
                .gap_2()
                .pt_3()
                .child(action(d.reset, true, move || save(Dashboard::default())))
                .child(view().flex_1())
                .child(primary_action(t().common.close, true, close)),
        ),
    )
}

pub(super) fn rate(value: u64) -> String {
    if value < 1024 {
        format!("{value} B/s")
    } else {
        crate::bandwidth::speed(value)
    }
}

/// The chart sits in one recessed well with its time axis; live rates and totals
/// sit cleanly on the card surface beneath a subtle hairline divider.
fn traffic(page: Signal<Page>, i: Inputs, s: &session::HomeTraffic) -> View {
    let d = &t().dashboard;
    let legend = |color: u32, label: &str| {
        view()
            .flex_row()
            .items_center()
            .gap(px(6.))
            .child(status_dot(color, 7.))
            .child(
                text(label.to_owned())
                    .text_size(px(TEXT_CAPTION))
                    .text_color(rgb(muted())),
            )
    };
    let chart = if s.samples.is_empty() {
        view()
            .h(px(CHART_HEIGHT))
            .items_center()
            .justify_center()
            .child(subtle(d.waiting))
            .into_element()
    } else {
        let plot = traffic_plot(&s.samples, edge(), accent(), upload_tint());
        // Live frames rarely repeat. Use the same SVG drawing without retaining
        // each plot in the shared image cache.
        canvas(nsh_core::svg::drawing(&plot).unwrap_or_default())
            .w_full()
            .h(px(CHART_HEIGHT))
            .into_element()
    };
    let axis = |label: String| {
        text(label)
            .tabular_nums()
            .text_size(px(TEXT_CAPTION))
            .text_color(rgb(faint()))
    };
    let plot = inset(
        view().gap_2().child(chart).child(
            view()
                .flex_row()
                .justify_between()
                .child(axis(d.ago(CHART_SECONDS)))
                .child(axis(d.ago(CHART_SECONDS / 2)))
                .child(axis(d.now.into())),
        ),
    );
    let live = |label: &'static str, value: Option<u64>| {
        figure(
            label,
            text(value.map_or("—".into(), rate))
                .tabular_nums()
                .into_element(),
        )
    };
    let strip = view()
        .flex_row()
        .flex_wrap()
        .gap_y(px(12.))
        .pt_1()
        // Pairs wrap together, so a narrow card shows two rows of two.
        .child(
            view()
                .flex_row()
                .flex_1()
                .min_w(px(220.))
                .child(live(d.live_down, s.rate.map(|r| r.down)))
                .child(live(d.live_up, s.rate.map(|r| r.up))),
        )
        .child(
            view()
                .flex_row()
                .flex_1()
                .min_w(px(220.))
                .child(figure(d.today, totals(s.traffic.today)))
                .child(figure(d.month, totals(s.traffic.month))),
        );
    let hover = hover_fill();
    let history_btn = button()
        .cursor_pointer()
        .flex_row()
        .items_center()
        .gap(px(3.))
        .px_2()
        .py(px(3.))
        .rounded(px(PILL_RADIUS))
        .bg(inset_bg())
        .transition()
        .duration(MOTION_FAST)
        .hover(move |v| v.bg(rgb(hover)))
        .active(|v| v.opacity(PRESSED_OPACITY))
        .on_press(move || {
            i.test_view.set(3);
            navigate(page, Page::Test);
        })
        .child(
            text(d.history_entry)
                .text_size(px(TEXT_CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(muted())),
        )
        .child(chevron(false));
    view()
        .gap_3()
        .child(section_header(
            d.traffic,
            (!s.samples.is_empty()).then(|| d.samples(s.samples.len())),
            Some(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(legend(accent(), d.download))
                    .child(legend(upload_tint(), d.upload))
                    .child(history_btn)
                    .into_element(),
            ),
        ))
        .child(plot)
        .child(divider())
        .child(strip)
}

const CHART_HEIGHT: f32 = 112.;
/// The chart keeps 61 one-second samples.
const CHART_SECONDS: usize = 60;
/// Content width at which the summary grid gets two columns.
// Keep the 2-column switch below the 860px auto-collapse width band
// (~630px expanded <-> ~753px collapsed) so the bottom cards don't jump
// between 1 column and 2-column rows mid-collapse.
pub(super) const TWO_COLUMNS: usize = 520;

pub(super) fn is_two_columns(width: usize) -> bool {
    width >= TWO_COLUMNS
}

/// A recessed well inside a card that holds one block of data.
pub(super) fn inset(content: impl IntoElement) -> View {
    view()
        .p_3()
        .rounded(px(SUBCARD_RADIUS))
        .border_curve(BorderCurve::Continuous)
        .bg(inset_bg())
        .child(content)
}

/// One column of a figure strip: a caption above its value.
pub(super) fn figure(label: &str, value: AnyElement) -> impl IntoElement {
    view()
        .flex_1()
        .min_w(px(0.))
        .items_center()
        .gap_1()
        .child(
            text(label.to_owned())
                .number_of_lines(1)
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(muted())),
        )
        .child(
            view()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(TEXT_BODY))
                .child(value),
        )
}

/// Downloaded and uploaded bytes over one period.
fn totals((down, up): (u64, u64)) -> AnyElement {
    let amount = |arrow: &'static str, value: u64, color: u32| {
        view()
            .flex_row()
            .items_center()
            .gap(px(3.))
            .child(symbol(arrow, 14., color))
            .child(text(bytes(value)).tabular_nums().number_of_lines(1))
    };
    view()
        .flex_row()
        .gap_3()
        .child(amount(ARROW_DOWN, down, accent()))
        .child(amount(ARROW_UP, up, upload_tint()))
        .into_element()
}

/// The last 30 days of traffic recorded on this device.
pub(super) fn history(s: &Status) -> impl IntoElement + use<> {
    let d = &t().dashboard;
    let days = &s.traffic.days;
    let total = days
        .iter()
        .fold((0u64, 0u64), |a, (_, down, up)| (a.0 + down, a.1 + up));
    let label = |day: i64| {
        let (_, m, d) = crate::logs::civil(day);
        format!("{m}/{d}")
    };
    let plot = history_plot(days, edge(), accent(), upload_tint());
    card(
        view()
            .gap_3()
            .child(section_header(
                d.history_title,
                Some(d.history_total(bytes(total.0), bytes(total.1))),
                None,
            ))
            .child(
                view()
                    .h(px(96.))
                    .items_center()
                    .justify_center()
                    .when(total != (0, 0), |v| {
                        v.child(
                            svg(nsh_core::element::ImageSrc::svg_markup(&plot))
                                .w_full()
                                .h(px(96.)),
                        )
                    })
                    .when(total == (0, 0), |v| v.child(subtle(d.history_empty))),
            )
            .child(
                view()
                    .flex_row()
                    .justify_between()
                    .child(
                        text(days.first().map_or(String::new(), |d| label(d.0)))
                            .tabular_nums()
                            .text_size(px(TEXT_SMALL))
                            .text_color(rgb(muted())),
                    )
                    .child(subtle(d.history_hint))
                    .child(
                        text(days.last().map_or(String::new(), |d| label(d.0)))
                            .tabular_nums()
                            .text_size(px(TEXT_SMALL))
                            .text_color(rgb(muted())),
                    ),
            ),
    )
}

fn heading(page: Signal<Page>, id: Page, label: &'static str) -> impl IntoElement {
    button()
        .flex_row()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .on_press(move || navigate(page, id))
        .hover(|v| v.opacity(PRESSED_OPACITY))
        .child(view().text_color(rgb(accent())).child(glyph(id)))
        .child(title(label))
        .child(view().flex_1())
        .child(chevron(false))
}

fn quota_bar(u: &crate::subscriptions::Usage, now: u64) -> Option<View> {
    if u.total == 0 {
        return None;
    }
    let ratio = (u.used() as f32 / u.total as f32).clamp(0., 1.);
    let expired = u.expire.is_some_and(|exp| exp <= now);
    let fill = if expired || ratio >= 0.95 {
        danger_color()
    } else if ratio >= 0.80 {
        warn_color()
    } else {
        accent()
    };
    Some(
        view()
            .h(px(4.))
            .w_full()
            .rounded(px(2.))
            .bg(inset_bg())
            .overflow_hidden()
            .child(
                view()
                    .h(px(4.))
                    .w(relative(ratio))
                    .rounded(px(2.))
                    .bg(rgb(fill)),
            ),
    )
}

fn subscription(page: Signal<Page>, s: &Status) -> AnyElement {
    let current = s.library.cards.iter().find(|c| c.active);
    let ready = !s.library.busy && s.phase != Phase::Starting;
    let d = &t().dashboard;
    let name = if s.yaml.is_empty() {
        d.not_imported.to_string()
    } else {
        s.yaml.clone()
    };

    let mut header =
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                view()
                    .flex_1()
                    .child(heading(page, Page::Files, d.subscription)),
            );
    if let Some(c) = current {
        let id = c.id;
        header = header.child(task_action(
            t().common.update,
            ready,
            s.library.busy,
            false,
            move || session::send(Message::Subscription(Operation::Update(id))),
        ));
    }

    let profile_control: AnyElement = if s.library.cards.len() > 1 {
        let active_id = current.map(|c| c.id.to_string()).unwrap_or_default();
        let active_label = name.clone();
        let items: Vec<_> = s
            .library
            .cards
            .iter()
            .map(|c| nsh_base::SelectItem::new(c.id.to_string(), c.name.clone()))
            .collect();
        dropdown(move || active_label.clone())
            .accessibility_label(d.switch_profile)
            .items(items)
            .value(Some(SharedString::from(active_id)))
            .disabled(!ready)
            .on_change(|v: &Option<SharedString>| {
                if let Some(id) = v.as_deref().and_then(|raw| raw.parse::<u64>().ok()) {
                    session::send(Message::Subscription(Operation::Select(id)));
                }
            })
            .into_element()
    } else {
        button()
            .cursor_pointer()
            .flex_row()
            .items_center()
            .hover(|v| v.opacity(PRESSED_OPACITY))
            .on_press(move || navigate(page, Page::Files))
            .child(
                text(name)
                    .number_of_lines(1)
                    .text_size(px(TEXT_TITLE))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .into_element()
    };

    let mut body = view().gap_2().child(header).child(profile_control);
    if let Some(c) = current {
        let source = if c.remote { d.remote } else { d.local };
        let nodes = card_nodes_summary(c, s.phase == Phase::Running)
            .map_or(String::new(), |summary| format!("  ·  {summary}"));
        body = body.child(
            text(format!("{source}{nodes}  ·  {}", age(c.updated)))
                .tabular_nums()
                .text_color(rgb(muted()))
                .text_size(px(TEXT_SMALL)),
        );
        let now = crate::subscriptions::now();
        if let Some(u) = c.usage {
            let line = usage_line(&u, now);
            if !line.is_empty() {
                body = body.child(
                    text(line)
                        .tabular_nums()
                        .text_color(rgb(muted()))
                        .text_size(px(TEXT_CAPTION)),
                );
            }
            if let Some(bar) = quota_bar(&u, now) {
                body = body.child(bar);
            }
        }
    } else {
        body = body.child(subtle(d.manage_hint));
    }
    card(body).flex_1().min_w(px(0.)).into_element()
}

/// Follows the selection from the active top-level group down to the server that carries traffic.
pub(super) fn exit_node(
    snapshot: &crate::proxy::Snapshot,
    mode: crate::proxy::ProxyMode,
) -> Option<(Vec<String>, String)> {
    let first = if mode == crate::proxy::ProxyMode::Global {
        snapshot
            .groups
            .iter()
            .find(|g| g.name == crate::proxy::GLOBAL)
            .or_else(|| snapshot.groups.iter().find(|g| g.shown(mode)))?
    } else {
        snapshot.groups.iter().find(|g| g.shown(mode))?
    };
    let mut path = vec![first.name.clone()];
    let mut now = first.now.clone();
    while let Some(next) = snapshot.groups.iter().find(|g| g.name == now) {
        if path.len() > 8 || path.contains(&next.name) {
            break;
        }
        path.push(next.name.clone());
        now = next.now.clone();
    }
    (!now.is_empty()).then_some((path, now))
}

fn exit(page: Signal<Page>, s: &Status) -> Option<AnyElement> {
    let running = s.phase == Phase::Running;
    if !running || s.mode == crate::proxy::ProxyMode::Direct {
        return None;
    }
    let snapshot = session::groups()?;
    let (path, name) = exit_node(&snapshot, s.mode)?;
    let node = snapshot.nodes.get(&name);
    let flag = regions::node_flag(&name, node.map(|n| n.kind.as_str()));
    let delay = node.and_then(|n| n.delay);
    let busy = s.delay_node.as_deref() == Some(name.as_str());
    let can_test = !s.testing();
    let probe_name = name.clone();
    let hover = hover_fill();
    let delay_color = match delay {
        Some(ms) if ms > 0 => pages::latency(ms),
        Some(_) => danger_color(),
        None => accent(),
    };
    let delay_text = match delay {
        Some(ms) if ms > 0 => format!("{ms} ms"),
        Some(_) => t().probes.timeout.into(),
        None => t().dashboard.test_exit.into(),
    };
    Some(
        view()
            .flex_row()
            .items_center()
            .gap_1()
            .px_3()
            .py_2()
            .rounded(px(SUBCARD_RADIUS))
            .border_curve(BorderCurve::Continuous)
            .bg(rgb(surface_alt()))
            .transition()
            .duration(MOTION_FAST)
            .hover(move |v| v.bg(rgb(hover)))
            .child(
                button()
                    .flex_1()
                    .min_w(px(0.))
                    .cursor_pointer()
                    .gap(px(2.))
                    .on_press(move || navigate(page, Page::Proxy))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .when_some(flag, |v, f| v.child(emoji(f, TEXT_TITLE)))
                            .child(
                                text(regions::without_flag(&name).to_owned())
                                    .flex_1()
                                    .number_of_lines(1)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(TEXT_BODY)),
                            ),
                    )
                    .child(
                        text(t().dashboard.exit_via(path.join(" → ")))
                            .number_of_lines(1)
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(muted())),
                    ),
            )
            .child(
                button()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .h(px(26.))
                    .rounded(px(PILL_RADIUS))
                    .bg(inset_bg())
                    .disabled(!can_test)
                    .when(can_test, |b| {
                        b.cursor_pointer()
                            .hover(|v| v.opacity(PRESSED_OPACITY))
                            .active(|v| v.opacity(DISABLED_OPACITY))
                    })
                    .on_press(move || {
                        session::send(Message::Proxy(crate::proxy::Request::NodeDelay(
                            probe_name.clone(),
                        )))
                    })
                    .when(busy, |b| {
                        b.child(
                            svg(nsh_core::element::ImageSrc::svg_markup(LOADER_ICON))
                                .w(px(13.))
                                .h(px(13.))
                                .text_color(rgb(accent()))
                                .animate_spin(),
                        )
                    })
                    .child(
                        text(delay_text)
                            .tabular_nums()
                            .font_weight(FontWeight::MEDIUM)
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(delay_color)),
                    ),
            )
            .into_element(),
    )
}

fn groups(page: Signal<Page>, s: &Status) -> AnyElement {
    let running = s.phase == Phase::Running;
    let mode = s.mode;
    let d = &t().dashboard;
    let mut body = view()
        .gap_2()
        .child(heading(page, Page::Proxy, d.groups))
        .when_some(exit(page, s), |v, e| v.child(e));

    if mode == crate::proxy::ProxyMode::Direct && running {
        body = body.child(subtle(t().groups.direct_mode_hint));
        return card(body).flex_1().min_w(px(0.)).into_element();
    }

    let snapshot = if running { session::groups() } else { None };
    let preview = if running {
        session::group_preview()
    } else {
        Vec::new()
    };
    let mut visible: Vec<_> = snapshot
        .iter()
        .flat_map(|snap| snap.groups.iter())
        .filter(|g| g.shown(mode))
        .collect();
    if mode == crate::proxy::ProxyMode::Global {
        visible.sort_by_key(|g| g.name != crate::proxy::GLOBAL);
    }
    visible.truncate(3);

    if visible.is_empty() && preview.is_empty() {
        body = body.child(subtle(if running { d.no_groups } else { d.groups_idle }));
    }
    for g in visible {
        let group_name = g.name.clone();
        let current = if g.now.is_empty() {
            d.auto.to_owned()
        } else {
            g.now.clone()
        };
        if g.selectable() && !g.members.is_empty() {
            let selected_val = g.now.clone();
            let label_val = current.clone();
            let items: Vec<_> = g
                .members
                .iter()
                .map(|m| nsh_base::SelectItem::new(m.clone(), m.clone()))
                .collect();
            let searchable = g.members.len() > 8;
            let picker = dropdown(move || label_val.clone())
                .items(items)
                .searchable(searchable)
                .search_placeholder(t().groups.search)
                .value((!selected_val.is_empty()).then(|| SharedString::from(selected_val)))
                .on_change(move |v: &Option<SharedString>| {
                    if let Some(node) = v {
                        session::send(Message::Proxy(crate::proxy::Request::Select(
                            group_name.clone(),
                            node.to_string(),
                        )));
                    }
                })
                .w(px(164.));
            body = body.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .child(text(g.name.clone()).number_of_lines(1)),
                    )
                    .child(picker),
            );
        } else {
            body = body.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .min_h(px(28.))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .child(text(g.name.clone()).number_of_lines(1)),
                    )
                    .child(
                        view().flex_1().items_end().child(
                            text(current)
                                .number_of_lines(1)
                                .text_color(rgb(accent()))
                                .text_size(px(TEXT_SMALL)),
                        ),
                    ),
            );
        }
    }
    card(body).flex_1().min_w(px(0.)).into_element()
}

#[derive(Clone, Copy)]
pub(super) struct IpLookup {
    result: Signal<Option<Result<crate::ipinfo::IpInfo, String>>>,
    busy: Signal<bool>,
    key: Signal<String>,
    queried: Signal<bool>,
}
impl IpLookup {
    pub(super) fn new() -> Self {
        Self {
            result: signal(None),
            busy: signal(false),
            key: signal(String::new()),
            queried: signal(false),
        }
    }

    fn refresh(self, owner: Owner, route: Route) {
        if self.busy.get_untracked() {
            return;
        }
        self.queried.set(true);
        self.busy.set(true);
        let key = self.key.get_untracked();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = tx.send_blocking(crate::ipinfo::lookup(route));
        });
        run_task(owner, async move {
            let result = rx
                .recv()
                .await
                .unwrap_or_else(|_| Err(t().probes.test_interrupted.into()));
            if key == self.key.get_untracked() {
                self.result.set(Some(result));
            }
            self.busy.set(false);
        });
    }
}

fn ip(i: Inputs, s: &Status) -> AnyElement {
    let it = &t().exit_ip;
    let lookup = i.ip;
    let route = Route::current(s);
    let key = format!(
        "{:?}|{}|{}|{:?}|{:?}",
        route,
        s.started_at,
        s.yaml,
        s.mode,
        session::groups()
            .and_then(|g| exit_node(&g, s.mode))
            .map(|(_, node)| node)
    );
    if key != lookup.key.get_untracked() {
        lookup.key.set(key);
        if lookup.queried.get_untracked() {
            if let Some(r) = route {
                lookup.busy.set(false);
                lookup.refresh(i.owner, r);
            } else {
                lookup.result.set(None);
            }
        } else {
            lookup.result.set(None);
        }
    }
    let result = lookup.result.get();
    let header = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(icon_badge(Page::Links, accent(), 30.))
        .child(title(t().dashboard.ip))
        .when(route == Some(Route::Local), |v| v.child(subtle(it.local)))
        .child(view().flex_1())
        .when_some(route, |v, route| {
            v.child(task_action(
                if result.is_some() {
                    it.refresh
                } else {
                    it.query
                },
                true,
                lookup.busy.get(),
                false,
                move || lookup.refresh(i.owner, route),
            ))
        });
    let mut body = view().gap_2().child(header);
    body = match (route, result) {
        (None, _) => body.child(subtle(it.unavailable)),
        (Some(Route::Local), None) => body.child(subtle(it.local_hint)),
        (Some(_), None) => body.child(subtle(it.hint)),
        (_, Some(Err(e))) => body.child(text(e).text_color(rgb(danger_color()))),
        (_, Some(Ok(info))) => {
            let (kind, tint) = if info.hosting == Some(true) {
                (it.hosting, accent())
            } else if info.mobile {
                (it.mobile, accent())
            } else {
                (it.unclassified, muted())
            };
            let location = info.location(crate::i18n::current_tag() == "zh-CN");
            body.child(
                view()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        view()
                            .gap_1()
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .when_some(regions::country_flag(&info.country), |v, flag| {
                                        v.child(emoji(flag, 18.))
                                    })
                                    .child(
                                        text(info.ip.to_string())
                                            .tabular_nums()
                                            .text_size(px(TEXT_TITLE))
                                            .font_weight(FontWeight::BOLD),
                                    ),
                            )
                            .child(subtle(location)),
                    )
                    .child(
                        view()
                            .items_end()
                            .gap_1()
                            .child(ip_badge(kind, tint))
                            .child(ip_risk(info.risk)),
                    ),
            )
        }
    };
    card(body).flex_1().min_w(px(0.)).into_element()
}

fn ip_risk(score: Option<u8>) -> impl IntoElement {
    let it = &t().exit_ip;
    let (label, color) = match score {
        Some(n) => {
            let color = match n {
                0..=24 => mint(),
                25..=49 => warn_color(),
                50..=74 => tone(0xffa16e, 0xb85012),
                _ => danger_color(),
            };
            (format!("{} {n}/100", it.risk), color)
        }
        None => (format!("{} {}", it.risk, it.unknown), muted()),
    };
    ip_badge(label, color)
}

fn ip_badge(label: impl Into<String>, color: u32) -> impl IntoElement {
    text(label.into())
        .tabular_nums()
        .text_size(px(TEXT_CAPTION))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(color))
        .bg(rgba((color << 8) | 22))
        .rounded(px(PILL_RADIUS))
        .px_2()
        .py_1()
}

fn sites(page: Signal<Page>, i: Inputs, ready: bool) -> AnyElement {
    let any_busy = (0..pages::SITES.len()).any(|idx| i.checks.summary(idx).0 == t().probes.testing);
    let header = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            view()
                .flex_1()
                .child(heading(page, Page::Test, t().dashboard.sites)),
        )
        .child(task_action(
            t().probes.test_all,
            ready && !any_busy,
            any_busy,
            false,
            move || i.checks.run_all(),
        ));
    let mut body = view().gap_1().child(header);
    let hover = hover_fill();
    // Google, ChatGPT, and GitHub represent everyday proxy reachability targets.
    for index in [2, 6, 3] {
        let (name, host) = pages::SITES[index];
        let (label, color) = i.checks.summary(index);
        body = body.child(
            button()
                .flex_row()
                .gap_2()
                .items_center()
                .h(px(30.))
                .px_2()
                .mx(px(-8.))
                .rounded(px(CONTROL_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .disabled(!ready)
                .transition()
                .duration(MOTION_FAST)
                .when(ready, move |b| {
                    b.cursor_pointer()
                        .hover(move |v| v.bg(rgb(hover)))
                        .active(|v| v.opacity(PRESSED_OPACITY))
                })
                .on_press(move || i.checks.run(index))
                .child(icons::mark(i, "", "", host, 18.))
                .child(text(name))
                .child(view().flex_1())
                .child(
                    text(if ready && label == t().probes.untested {
                        t().dashboard.tap_test.into()
                    } else {
                        label
                    })
                    .tabular_nums()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(color)),
                ),
        );
    }
    card(body).flex_1().min_w(px(0.)).into_element()
}

pub(super) fn layout(page: Signal<Page>, i: Inputs, s: &Status, status: AnyElement) -> AnyElement {
    let prefs = s.prefs.dashboard;
    let mut items = Vec::new();
    if prefs.groups {
        items.push(groups(page, s));
    }
    if prefs.subscription {
        items.push(subscription(page, s));
    }
    if prefs.ip {
        items.push(ip(i, s));
    }
    if prefs.sites {
        items.push(sites(
            page,
            i,
            s.phase == Phase::Running && s.http_port.is_some(),
        ));
    }
    if prefs.protection {
        let on = |v| if v { t().common.on } else { t().common.off };
        let d = &t().dashboard;
        let sys = &t().settings.system;
        let (dns_label, dns_value) = if s.dns.custom {
            (t().settings.dns.title, d.custom_dns_active)
        } else {
            (sys.secure_dns, on(s.prefs.secure_dns))
        };
        items.push(
            card(
                view()
                    .gap_2()
                    .child(heading(page, Page::Settings, d.protection))
                    .child(info_row(dns_label, dns_value, false))
                    .child(info_row(sys.fail_closed, on(s.prefs.fail_closed), true))
                    .child(info_row(
                        d.port,
                        s.http_port.map_or("—".into(), |n| n.to_string()),
                        true,
                    )),
            )
            .flex_1()
            .min_w(px(0.))
            .test_id("home-protection")
            .into_element(),
        );
    }

    let service = card(status).test_id("home-service");
    let mut grid = view().gap_4();
    if prefs.traffic {
        let chart = card(dynamic(move || {
            let _ = i.home_tick.get();
            traffic(page, i, &session::home_traffic())
        }))
        .test_id("home-traffic");
        grid = if i.home_top_split.get() {
            grid.child(
                view()
                    .flex_row()
                    .gap_4()
                    .child(service.flex_1().min_w(px(0.)))
                    .child(chart.flex_1().min_w(px(0.))),
            )
        } else {
            grid.child(service).child(chart)
        };
    } else {
        grid = grid.child(service);
    }

    if i.home_two_col.get() && items.len() > 1 {
        // Paired 2-column horizontal rows keep adjacent cards aligned with equal heights.
        let mut iter = items.into_iter();
        while let Some(left) = iter.next() {
            if let Some(right) = iter.next() {
                grid = grid.child(view().flex_row().gap_4().child(left).child(right));
            } else {
                grid = grid.child(left);
            }
        }
    } else {
        for item in items {
            grid = grid.child(item);
        }
    }
    grid.into_element()
}

#[cfg(test)]
mod tests {
    use super::exit_node;
    use crate::proxy::{GLOBAL, Group, ProxyMode, Snapshot};

    fn group(name: &str, now: &str) -> Group {
        Group {
            name: name.into(),
            kind: "Selector".into(),
            now: now.into(),
            ..Group::default()
        }
    }

    #[test]
    fn exit_node_follows_nested_groups_and_stops_on_loops() {
        let mut s = Snapshot {
            groups: vec![group("Proxy", "Auto"), group("Auto", "HK 01")],
            ..Snapshot::default()
        };
        let (path, node) = exit_node(&s, ProxyMode::Rule).unwrap();
        assert_eq!(path, ["Proxy", "Auto"]);
        assert_eq!(node, "HK 01");

        // In Global mode, GLOBAL takes priority over the first rule group.
        s.groups.push(group(GLOBAL, "JP 02"));
        let (global_path, global_node) = exit_node(&s, ProxyMode::Global).unwrap();
        assert_eq!(global_path, [GLOBAL]);
        assert_eq!(global_node, "JP 02");

        s.groups = vec![group("A", "B"), group("B", "A")];
        let (path, _) = exit_node(&s, ProxyMode::Rule).unwrap();
        assert_eq!(path, ["A", "B"]);

        s.groups = vec![group("Empty", "")];
        assert!(exit_node(&s, ProxyMode::Rule).is_none());
    }
}
