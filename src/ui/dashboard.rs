use super::*;
use crate::ipinfo::Route;
use crate::preferences::Dashboard;
use crate::service::Status;

const LOADER_ICON: &str = include_str!("../../assets/ui/loader-circle.svg");

fn exit_delay_color(ms: u64) -> u32 {
    match ms {
        1..=149 => mint(),
        150..=399 => warn_color(),
        _ => tone(0xd98080, 0xb84c54),
    }
}

pub(super) fn editor(state: Signal<Option<Dashboard>>, draft: Dashboard) -> impl IntoElement {
    let close = move || state.set(None);
    let save = move |layout| {
        state.set(Some(layout));
        session::send(Message::Set(Change::Dashboard(layout)));
    };
    let d = &t().dashboard;
    let mut switches = view().gap_1();
    let mut first = true;
    macro_rules! option {
        ($label:expr,$key:ident) => {
            if !first {
                switches = switches.child(divider());
            }
            first = false;
            switches = switches.child(setting_switch($label, draft.$key, true, move || {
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
    let options = view()
        .test_id("card-options")
        .gap_3()
        .child(
            view()
                .gap_1()
                .child(title(d.customize))
                .child(subtle(d.customize_hint)),
        )
        .child(metric_well(switches));
    modal_shell(
        420.,
        None,
        true,
        close,
        options.child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .pt_1()
                .child(ghost_button(d.reset, true, move || {
                    save(Dashboard::default())
                }))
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

/// Header, left-aligned hero download/upload KPIs, recessed sparkline well with
/// peak scale guide, and a recessed today/month cumulative summary bar.
fn traffic(page: Signal<Page>, i: Inputs, s: &session::HomeTraffic) -> View {
    let d = &t().dashboard;
    let legend = |color: u32, label: &str| {
        view()
            .flex_row()
            .items_center()
            .gap(px(5.))
            .child(status_dot(color, 6.))
            .child(
                text(label.to_owned())
                    .text_size(px(11.5))
                    .text_color(rgb(muted())),
            )
    };
    let peak = s
        .samples
        .iter()
        .map(|(down, up)| (*down).max(*up))
        .max()
        .unwrap_or(0);
    let chart_body: AnyElement = if s.samples.is_empty() {
        view()
            .relative()
            .w_full()
            .h(px(CHART_HEIGHT))
            .items_center()
            .justify_center()
            .child(
                view()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(CHART_HEIGHT * 0.5))
                    .h(px(1.))
                    .bg(hairline()),
            )
            .child(
                view()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(1.))
                    .bg(well_edge()),
            )
            .child(subtle(d.waiting))
            .into_element()
    } else {
        let plot = traffic_plot(&s.samples, edge(), accent(), upload_tint());
        // Live frames rarely repeat. Use the same SVG drawing without retaining
        // each plot in the shared image cache.
        view()
            .relative()
            .w_full()
            .h(px(CHART_HEIGHT))
            .child(
                canvas(nsh_core::svg::drawing(&plot).unwrap_or_default())
                    .w_full()
                    .h(px(CHART_HEIGHT)),
            )
            .child(
                view()
                    .absolute()
                    .top(px(0.))
                    .right(px(0.))
                    .pointer_events(PointerEvents::None)
                    .child(
                        text(rate(peak))
                            .tabular_nums()
                            .text_size(px(10.5))
                            .text_color(rgb(faint())),
                    ),
            )
            .when(peak > 0, |v| {
                v.child(
                    view()
                        .absolute()
                        .top(px(CHART_HEIGHT * 0.5 - 15.))
                        .right(px(0.))
                        .pointer_events(PointerEvents::None)
                        .child(
                            text(rate(peak / 2))
                                .tabular_nums()
                                .text_size(px(10.5))
                                .text_color(rgb(faint())),
                        ),
                )
            })
            .into_element()
    };
    let axis = |label: String| {
        text(label)
            .tabular_nums()
            .text_size(px(11.))
            .text_color(rgb(faint()))
    };
    let chart_well = metric_well(
        view().gap(px(6.)).child(chart_body).child(
            view()
                .flex_row()
                .justify_between()
                .child(axis(d.ago(CHART_SECONDS)))
                .child(axis(d.ago(CHART_SECONDS / 2)))
                .child(axis(d.now.into())),
        ),
    );
    let live_kpi = |label: &'static str, value: Option<u64>, dot_color: u32| {
        view()
            .flex_1()
            .min_w(px(110.))
            .gap(px(2.))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .child(status_dot(dot_color, 7.))
                    .child(
                        text(label)
                            .number_of_lines(1)
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(muted())),
                    ),
            )
            .child(
                text(value.map_or("—".into(), rate))
                    .tabular_nums()
                    .number_of_lines(1)
                    .text_size(px(19.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(if value.is_some() { ink() } else { faint() })),
            )
    };
    let kpis = view()
        .flex_row()
        .items_center()
        .gap_4()
        .child(live_kpi(d.live_down, s.rate.map(|r| r.down), accent()))
        .child(view().w(px(1.)).h(px(32.)).bg(hairline()))
        .child(live_kpi(d.live_up, s.rate.map(|r| r.up), upload_tint()));

    let total_cell = |label: &'static str, pair: (u64, u64)| {
        view()
            .flex_1()
            .min_w(px(140.))
            .gap(px(2.))
            .child(
                text(label)
                    .number_of_lines(1)
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(muted())),
            )
            .child(totals_compact(pair))
    };
    let summary_bar = metric_well(
        view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(total_cell(d.today, s.traffic.today))
            .child(view().w(px(1.)).h(px(26.)).bg(hairline()))
            .child(total_cell(d.month, s.traffic.month)),
    );

    let history_btn = ghost_button(d.history_entry, true, move || {
        i.test_view.set(3);
        navigate(page, Page::Test);
    })
    .flex_row()
    .items_center()
    .gap(px(2.))
    .px_2()
    .h(px(26.))
    .child(chevron(false));

    let header = view()
        .flex_row()
        .items_center()
        .flex_wrap()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(title(d.traffic))
                .when(!s.samples.is_empty(), |v| {
                    v.child(
                        text(d.samples(s.samples.len()))
                            .tabular_nums()
                            .number_of_lines(1)
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(faint())),
                    )
                }),
        )
        .child(view().flex_1())
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(legend(accent(), d.download))
                .child(legend(upload_tint(), d.upload))
                .child(history_btn),
        );

    view()
        .gap_3()
        .child(header)
        .child(kpis)
        .child(chart_well)
        .child(summary_bar)
}

const CHART_HEIGHT: f32 = 96.;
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

/// Compact downloaded and uploaded bytes over one period for the recessed telemetry strip.
fn totals_compact((down, up): (u64, u64)) -> AnyElement {
    let amount = |arrow: &'static str, value: u64, color: u32| {
        view()
            .flex_row()
            .items_center()
            .gap(px(2.))
            .child(symbol(arrow, 12., color))
            .child(
                text(bytes(value))
                    .tabular_nums()
                    .number_of_lines(1)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(ink())),
            )
    };
    view()
        .flex_row()
        .items_center()
        .gap_2()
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
    let peak = days
        .iter()
        .map(|(_, down, up)| (*down).max(*up))
        .max()
        .unwrap_or(0);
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
            .child(metric_well(
                view()
                    .gap_2()
                    .child(
                        view()
                            .relative()
                            .h(px(96.))
                            .items_center()
                            .justify_center()
                            .when(total != (0, 0), |v| {
                                v.child(
                                    svg(nsh_core::element::ImageSrc::svg_markup(&plot))
                                        .w_full()
                                        .h(px(96.)),
                                )
                                .child(
                                    view()
                                        .absolute()
                                        .top(px(0.))
                                        .right(px(0.))
                                        .pointer_events(PointerEvents::None)
                                        .child(
                                            text(bytes(peak))
                                                .tabular_nums()
                                                .text_size(px(10.5))
                                                .text_color(rgb(faint())),
                                        ),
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
                                    .text_size(px(11.))
                                    .text_color(rgb(faint())),
                            )
                            .child(
                                text(d.history_hint)
                                    .text_size(px(11.))
                                    .text_color(rgb(faint())),
                            )
                            .child(
                                text(days.last().map_or(String::new(), |d| label(d.0)))
                                    .tabular_nums()
                                    .text_size(px(11.))
                                    .text_color(rgb(faint())),
                            ),
                    ),
            )),
    )
}

fn card_icon(id: Page) -> impl IntoElement {
    let color = accent();
    view()
        .flex_shrink_0()
        .w(px(26.))
        .h(px(26.))
        .rounded(px(8.))
        .border_curve(BorderCurve::Continuous)
        .bg(tone_rgba(alpha(color, 0x1a), alpha(color, 0x12)))
        .border_1()
        .border_color(tone_rgba(alpha(color, 0x28), alpha(color, 0x1e)))
        .items_center()
        .justify_center()
        .text_color(rgb(color))
        .child(glyph(id))
}

fn heading(page: Signal<Page>, id: Page, label: &'static str) -> impl IntoElement {
    button()
        .flex_row()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .on_press(move || navigate(page, id))
        .hover(|v| v.opacity(PRESSED_OPACITY))
        .child(card_icon(id))
        .child(title(label))
        .child(view().flex_1())
        .child(chevron(false))
}

fn static_heading(id: Page, label: &'static str) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(card_icon(id))
        .child(title(label))
}

fn quota_bar(ratio: f32, fill: u32, has_used: bool) -> View {
    view()
        .h(px(6.))
        .w_full()
        .rounded(px(PILL_RADIUS))
        .bg(tone_rgba(alpha(0xffffff, 0x0b), alpha(0x0f172a, 0x0c)))
        .overflow_hidden()
        .when(has_used, |v| {
            v.child(
                view()
                    .h(px(6.))
                    .min_w(px(4.))
                    .w(relative(ratio))
                    .rounded(px(PILL_RADIUS))
                    .bg(rgb(fill)),
            )
        })
}

fn expiry_badge(expire: u64, now: u64) -> (String, u32) {
    let f = &t().files;
    let (y, m, d) = crate::logs::civil((expire / 86400) as i64);
    let date = format!("{y}-{m:02}-{d:02}");
    if expire <= now {
        (f.expired(date), danger_color())
    } else {
        (f.expires(date), muted())
    }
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

    let source_badge = current.map(|c| {
        if c.remote {
            semantic_badge(d.remote, accent()).self_center()
        } else {
            semantic_badge(d.local, muted()).self_center()
        }
    });

    let profile_control: AnyElement = if s.library.cards.len() > 1 {
        let active_id = current.map(|c| c.id.to_string()).unwrap_or_default();
        let active_label = name.clone();
        let items: Vec<_> = s
            .library
            .cards
            .iter()
            .map(|c| nsh_base::SelectItem::new(c.id.to_string(), c.name.clone()))
            .collect();
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                dropdown(move || active_label.clone())
                    .flex_1()
                    .accessibility_label(d.switch_profile)
                    .items(items)
                    .value(Some(SharedString::from(active_id)))
                    .disabled(!ready)
                    .on_change(|v: &Option<SharedString>| {
                        if let Some(id) = v.as_deref().and_then(|raw| raw.parse::<u64>().ok()) {
                            session::send(Message::Subscription(Operation::Select(id)));
                        }
                    }),
            )
            .when_some(source_badge, |v, badge| v.child(badge))
            .into_element()
    } else {
        let hover = hover_fill();
        button()
            .cursor_pointer()
            .flex_row()
            .items_center()
            .gap_2()
            .h(px(36.))
            .px_3()
            .rounded(px(CONTROL_RADIUS))
            .border_curve(BorderCurve::Continuous)
            .bg(rgb(surface_alt()))
            .border_1()
            .border_color(hairline())
            .transition()
            .duration(MOTION_FAST)
            .hover(move |v| v.bg(rgb(hover)).border_color(control_edge()))
            .active(|v| v.opacity(PRESSED_OPACITY))
            .on_press(move || navigate(page, Page::Files))
            .child(
                text(name)
                    .flex_1()
                    .number_of_lines(1)
                    .text_size(px(TEXT_BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(ink())),
            )
            .when_some(source_badge, |v, badge| v.child(badge))
            .into_element()
    };

    let detail_panel = if let Some(c) = current {
        let now = crate::subscriptions::now();
        let nodes = card_nodes_summary(c, s.phase == Phase::Running);
        let source_text = if c.remote { d.remote } else { d.local };
        let mut inner = view().gap_2();

        if let Some(u) = c.usage {
            let expired = u.expire.is_some_and(|exp| exp <= now);
            if u.total > 0 {
                let ratio = (u.used() as f32 / u.total as f32).clamp(0., 1.);
                let fill = if expired || ratio >= 0.95 {
                    danger_color()
                } else if ratio >= 0.80 {
                    warn_color()
                } else {
                    accent()
                };
                inner = inner
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                view()
                                    .flex_row()
                                    .items_baseline()
                                    .gap(px(4.))
                                    .child(
                                        text(bytes(u.used()))
                                            .tabular_nums()
                                            .text_size(px(15.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(ink())),
                                    )
                                    .child(
                                        text(format!("/ {}", bytes(u.total)))
                                            .tabular_nums()
                                            .text_size(px(TEXT_CAPTION))
                                            .text_color(rgb(muted())),
                                    ),
                            )
                            .child(
                                semantic_badge(format!("{:.1}%", ratio * 100.), fill).self_center(),
                            ),
                    )
                    .child(quota_bar(ratio, fill, u.used() > 0))
                    .child(divider());
            } else if u.used() > 0 {
                let line = usage_line(&u, now);
                if !line.is_empty() {
                    inner = inner
                        .child(
                            text(line)
                                .tabular_nums()
                                .text_size(px(TEXT_SMALL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(ink())),
                        )
                        .child(divider());
                }
            }
        }

        inner = inner.child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(nodes.unwrap_or_else(|| source_text.to_owned()))
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_size(px(TEXT_CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(ink())),
                )
                .child(
                    text(age(c.updated))
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_size(px(TEXT_CAPTION))
                        .text_color(rgb(muted())),
                ),
        );

        if let Some(expire) = c.usage.and_then(|u| u.expire) {
            let (exp_label, exp_color) = expiry_badge(expire, now);
            inner = inner.child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        text(if c.remote { d.remote } else { d.local })
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(faint())),
                    )
                    .child(if exp_color == danger_color() {
                        semantic_badge(exp_label, danger_color())
                            .self_center()
                            .into_element()
                    } else {
                        text(exp_label)
                            .tabular_nums()
                            .number_of_lines(1)
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(exp_color))
                            .into_element()
                    }),
            );
        }
        metric_well(inner)
    } else {
        metric_well(subtle(d.manage_hint))
    };

    let body = view()
        .gap_3()
        .child(header)
        .child(profile_control)
        .child(detail_panel);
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
        Some(ms) if ms > 0 => exit_delay_color(ms),
        Some(_) => tone(0xd98080, 0xb84c54),
        None => accent(),
    };
    let delay_text = match delay {
        Some(ms) if ms > 0 => format!("{ms} ms"),
        Some(_) => t().probes.timeout.into(),
        None => t().dashboard.test_exit.into(),
    };
    Some(
        metric_well(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    button()
                        .flex_1()
                        .min_w(px(0.))
                        .px_2()
                        .py_1()
                        .mx(px(-8.))
                        .my(px(-4.))
                        .rounded(px(CONTROL_RADIUS))
                        .cursor_pointer()
                        .gap(px(2.))
                        .transition()
                        .duration(MOTION_FAST)
                        .hover(move |v| v.bg(rgb(hover)))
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
                                        .text_size(px(TEXT_BODY))
                                        .text_color(rgb(ink())),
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
                        .child(semantic_badge(delay_text, delay_color).self_center()),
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
        .gap_3()
        .child(heading(page, Page::Proxy, d.groups))
        .when_some(exit(page, s), |v, e| v.child(e));

    if mode == crate::proxy::ProxyMode::Direct && running {
        body = body.child(metric_well(subtle(t().groups.direct_mode_hint)));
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
        body = body.child(metric_well(subtle(if running {
            d.no_groups
        } else {
            d.groups_idle
        })));
        return card(body).flex_1().min_w(px(0.)).into_element();
    }

    let mut rows = view().gap_1();
    let hover = hover_fill();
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
                .w(px(168.));
            rows = rows.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .h(px(36.))
                    .px_2()
                    .mx(px(-8.))
                    .rounded(px(CONTROL_RADIUS))
                    .transition()
                    .duration(MOTION_FAST)
                    .hover(move |v| v.bg(rgb(hover)))
                    .child(
                        view().flex_1().min_w(px(0.)).child(
                            text(g.name.clone())
                                .number_of_lines(1)
                                .text_size(px(TEXT_SMALL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(ink())),
                        ),
                    )
                    .child(picker),
            );
        } else {
            rows = rows.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .h(px(36.))
                    .px_2()
                    .mx(px(-8.))
                    .rounded(px(CONTROL_RADIUS))
                    .child(
                        view().flex_1().min_w(px(0.)).child(
                            text(g.name.clone())
                                .number_of_lines(1)
                                .text_size(px(TEXT_SMALL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(ink())),
                        ),
                    )
                    .child(semantic_badge(current, accent()).self_center()),
            );
        }
    }
    body = body.child(rows);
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
        .child(static_heading(Page::Links, t().dashboard.ip))
        .when(route == Some(Route::Local), |v| {
            v.child(semantic_badge(it.local, muted()).self_center())
        })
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
    let panel = match (route, result) {
        (None, _) => metric_well(subtle(it.unavailable)),
        (Some(Route::Local), None) => metric_well(subtle(it.local_hint)),
        (Some(_), None) => metric_well(subtle(it.hint)),
        (_, Some(Err(e))) => metric_well(
            text(e)
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(tone(0xd98080, 0xb84c54))),
        ),
        (_, Some(Ok(info))) => {
            let (kind, tint) = if info.hosting == Some(true) {
                (it.hosting, accent())
            } else if info.mobile {
                (it.mobile, accent())
            } else {
                (it.unclassified, muted())
            };
            let location = info.location(crate::i18n::current_tag() == "zh-CN");
            metric_well(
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
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(ink())),
                                    ),
                            )
                            .child(subtle(location)),
                    )
                    .child(
                        view()
                            .items_end()
                            .gap_1()
                            .child(semantic_badge(kind, tint).self_end())
                            .child(ip_risk(info.risk)),
                    ),
            )
        }
    };
    card(view().gap_3().child(header).child(panel))
        .flex_1()
        .min_w(px(0.))
        .into_element()
}

fn ip_risk(score: Option<u8>) -> impl IntoElement {
    let it = &t().exit_ip;
    let (label, color) = match score {
        Some(n) => {
            let color = match n {
                0..=24 => mint(),
                25..=49 => warn_color(),
                50..=74 => tone(0xffa16e, 0xb85012),
                _ => tone(0xd98080, 0xb84c54),
            };
            (format!("{} {n}/100", it.risk), color)
        }
        None => (format!("{} {}", it.risk, it.unknown), muted()),
    };
    semantic_badge(label, color).self_end()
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
    let mut rows = view().gap_1();
    let hover = hover_fill();
    // Google, ChatGPT, and GitHub represent everyday proxy reachability targets.
    for index in [2, 6, 3] {
        let (name, host) = pages::SITES[index];
        let (label, color) = i.checks.summary(index);
        let is_untested = label == t().probes.untested;
        let is_testing = label == t().probes.testing;
        let status_view: AnyElement = if is_untested {
            text(if ready {
                t().dashboard.tap_test.into()
            } else {
                label
            })
            .text_size(px(TEXT_CAPTION))
            .text_color(rgb(faint()))
            .into_element()
        } else if is_testing {
            text(label)
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(accent()))
                .into_element()
        } else {
            let badge_color = if color == danger_color() {
                tone(0xd98080, 0xb84c54)
            } else {
                color
            };
            semantic_badge(label, badge_color)
                .self_center()
                .into_element()
        };
        rows = rows.child(
            button()
                .flex_row()
                .gap_2()
                .items_center()
                .h(px(34.))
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
                .child(
                    text(name)
                        .text_size(px(TEXT_SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(ink())),
                )
                .child(view().flex_1())
                .child(status_view),
        );
    }
    card(view().gap_3().child(header).child(rows))
        .flex_1()
        .min_w(px(0.))
        .into_element()
}

pub(super) fn layout(
    page: Signal<Page>,
    i: Inputs,
    s: &Status,
    hero_tint: Option<u32>,
    status: AnyElement,
) -> AnyElement {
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
        let (dns_label, dns_value, dns_color) = if s.dns.custom {
            (t().settings.dns.title, d.custom_dns_active, accent())
        } else {
            (
                sys.secure_dns,
                on(s.prefs.secure_dns),
                if s.prefs.secure_dns { mint() } else { muted() },
            )
        };
        let protection_row = |label: &'static str, value: AnyElement| {
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .min_h(px(26.))
                .child(
                    text(label)
                        .text_size(px(TEXT_SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(ink())),
                )
                .child(value)
        };
        items.push(
            card(
                view()
                    .gap_3()
                    .child(heading(page, Page::Settings, d.protection))
                    .child(metric_well(
                        view()
                            .gap_2()
                            .child(protection_row(
                                dns_label,
                                semantic_badge(dns_value, dns_color)
                                    .self_center()
                                    .into_element(),
                            ))
                            .child(divider())
                            .child(protection_row(
                                sys.fail_closed,
                                semantic_badge(
                                    on(s.prefs.fail_closed),
                                    if s.prefs.fail_closed { mint() } else { muted() },
                                )
                                .self_center()
                                .into_element(),
                            ))
                            .child(divider())
                            .child(protection_row(
                                d.port,
                                text(s.http_port.map_or("—".into(), |n| n.to_string()))
                                    .tabular_nums()
                                    .text_size(px(TEXT_SMALL))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(muted()))
                                    .into_element(),
                            )),
                    )),
            )
            .flex_1()
            .min_w(px(0.))
            .test_id("home-protection")
            .into_element(),
        );
    }

    let service = hero_card(hero_tint, status).test_id("home-service");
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
