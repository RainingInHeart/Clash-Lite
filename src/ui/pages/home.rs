use super::*;

const COPY_ICON: &str = include_str!("../../../assets/ui/copy.svg");

fn copy_address(s: &crate::service::Status) -> Option<String> {
    if let Some(port) = s.http_port {
        return Some(format!("http://127.0.0.1:{port}"));
    }
    let addr = s
        .endpoint
        .split_whitespace()
        .find(|part| part.starts_with("127.0.0.1:"))?;
    Some(format!("socks5://{addr}"))
}

pub(in crate::ui) fn home(page: Signal<Page>, inputs: Inputs) -> impl IntoElement {
    let mut s = session::status();
    if let Some(layout) = inputs.dashboard.get() {
        s.prefs.dashboard = layout;
    }
    let running = s.phase == Phase::Running;
    let has_takeover = s.network.system() || s.network.tun();
    let warning = commands::takeover_warning(&s);
    let empty = s.yaml.is_empty();
    let phase = match s.phase {
        Phase::Running if has_takeover => t().home.running,
        Phase::Running => t().home.running_local_only,
        Phase::Starting => t().home.starting,
        Phase::Idle if s.library.busy => t().phase.processing,
        Phase::Idle if empty => t().phase.no_profile,
        Phase::Idle if s.error.is_some() => t().phase.stopped,
        Phase::Idle if s.available && !empty => t().home.ready,
        Phase::Idle => t().home.idle,
        Phase::Connecting => t().home.connecting,
    };
    let hero_color = if s.error.is_some() || s.network_error.is_some() {
        danger_color()
    } else if running && (!has_takeover || warning.is_some()) {
        warn_color()
    } else if running {
        mint()
    } else if s.phase == Phase::Starting || s.library.busy || (s.available && !empty) {
        accent()
    } else {
        muted()
    };

    let subtitle: AnyElement = if running && !s.endpoint.is_empty() {
        let label = t().home.hint_running(s.mode.label(), &s.endpoint);
        let addr = copy_address(&s).unwrap_or_else(|| s.endpoint.clone());
        let hover = hover_fill();
        view()
            .flex_row()
            .items_center()
            .child(
                button()
                    .accessibility_label(t().home.copy_endpoint)
                    .cursor_pointer()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(px(PILL_RADIUS))
                    .bg(inset_bg())
                    .transition()
                    .duration(MOTION_FAST)
                    .hover(move |v| v.bg(rgb(hover)))
                    .active(|v| v.opacity(PRESSED_OPACITY))
                    .on_press(move || {
                        let value = addr.clone();
                        run_task(inputs.owner, async move {
                            let res = nsh_core::element::set_clipboard_text(value).await;
                            inputs.notify(
                                if matches!(res, nsh_core::element::ClipboardWrite::Failed) {
                                    t().files.copy_failed
                                } else {
                                    t().home.endpoint_copied
                                },
                            );
                        });
                    })
                    .child(
                        text(label)
                            .tabular_nums()
                            .number_of_lines(1)
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(muted())),
                    )
                    .child(symbol(COPY_ICON, 12., faint())),
            )
            .into_element()
    } else {
        let hint = if running {
            t().home.hint_running(s.mode.label(), &s.endpoint)
        } else if s.phase == Phase::Starting {
            t().home.hint_starting.into()
        } else if s.library.busy {
            t().home.hint_processing.into()
        } else if empty {
            t().home.hint_empty.into()
        } else {
            s.prefs.mixed_port.map_or_else(
                || t().home.profile_ports.to_string(),
                |p| t().home.mixed_port(p),
            )
        };
        text(hint)
            .tabular_nums()
            .text_color(rgb(muted()))
            .text_size(px(TEXT_SMALL))
            .into_element()
    };

    let state = view()
        .flex_1()
        .min_w(px(200.))
        .gap(px(6.))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .items_center()
                .child(status_dot(hero_color, 9.).when(busy_dot(&s), |d| d.animate_pulse()))
                .child(title(phase))
                .when(running && s.started_at != 0, |v| {
                    let started_at = s.started_at;
                    v.child(
                        text(move || {
                            let _ = inputs.home_tick.get();
                            let time = crate::subscriptions::now().saturating_sub(started_at);
                            format!("{:02}:{:02}:{:02}", time / 3600, time / 60 % 60, time % 60)
                        })
                        .tabular_nums()
                        .text_size(px(TEXT_SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(muted())),
                    )
                }),
        )
        .child(subtitle);

    let hero_row = view()
        .flex_row()
        .items_center()
        .flex_wrap()
        .gap_3()
        .child(state)
        .child(if empty && s.phase == Phase::Idle {
            task_action(
                t().common.import_subscription,
                true,
                s.library.busy,
                true,
                move || navigate(page, Page::Files),
            )
        } else {
            power_button(
                running,
                can_start(&s),
                s.phase == Phase::Starting,
                move || {
                    session::send(Message::Run(if running {
                        Action::Stop
                    } else {
                        Action::Start
                    }))
                },
            )
        });

    let mut switches = view().flex_row().flex_wrap().gap_2();
    for (key, label, active) in [
        ("system", t().common.system_proxy, s.network.system()),
        ("tun", t().common.tun_mode, s.network.tun()),
    ] {
        if key == "tun" && !crate::network::tun_supported() {
            continue;
        }
        let enabled = commands::can_toggle(&s, key, active);
        let detail =
            if (key == "tun" && s.tun_authorizing) || (key == "system" && s.proxy_authorizing) {
                Some(t().home.waiting_auth)
            } else if key == "system" && cfg!(target_os = "macos") {
                Some(if active {
                    warning.unwrap_or(t().home.takeover_active)
                } else {
                    t().home.takeover_off
                })
            } else {
                None
            };
        let detail = detail.unwrap_or(if active {
            t().common.on
        } else {
            t().common.off
        });
        switches = switches.child(switch_with_detail(
            label,
            detail,
            active,
            enabled,
            move || {
                if let Some(msg) = commands::command(key, &session::status()) {
                    session::send(msg);
                }
            },
        ));
    }

    let hero = view()
        .gap_3()
        .child(hero_row)
        .child(mode_bar_wide(s.mode, running))
        .child(switches);

    let status = view()
        .gap_3()
        .child(hero)
        .when_some(
            s.error.clone().or_else(|| s.network_error.clone()),
            |v, e| {
                let err_color = danger_color();
                v.child(
                    view()
                        .p_3()
                        .gap_2()
                        .rounded(px(SUBCARD_RADIUS))
                        .border_curve(BorderCurve::Continuous)
                        .border_1()
                        .border_color(alpha(err_color, 0x42))
                        .bg(rgba((err_color << 8) | 22))
                        .child(text(e).text_size(px(TEXT_SMALL)).text_color(rgb(err_color)))
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .gap_2()
                                .child(compact(t().home.diagnose_now, true, move || {
                                    inputs.test_view.set(2);
                                    navigate(page, Page::Test);
                                }))
                                .child(compact(t().home.view_logs, true, move || {
                                    inputs.log_core.set(true);
                                    navigate(page, Page::Logs);
                                })),
                        ),
                )
            },
        )
        .when(
            s.system_proxy.is_some() || (cfg!(target_os = "macos") && s.network.system()),
            |v| {
                v.child(system_proxy_status(
                    s.system_proxy.as_ref(),
                    s.network.system(),
                ))
            },
        )
        .when(
            !(cfg!(windows)
                && !s.recovery
                && ((!running && !empty) || (running && s.network.system() && !s.network.tun()))),
            |v| {
                v.child(
                    text({
                        let n = &t().home.note;
                        if s.recovery {
                            n.recovery
                        } else if cfg!(target_os = "macos") {
                            if warning == Some(t().phase.takeover_unknown) {
                                n.mac_unknown
                            } else if warning.is_some() {
                                n.mac_external
                            } else if s.network.tun() {
                                n.mac_tun
                            } else if s.network.system() {
                                n.mac_active
                            } else {
                                n.mac_hint
                            }
                        } else if !cfg!(windows) && s.network.tun() {
                            n.tun
                        } else if crate::network::experimental() {
                            n.experimental
                        } else if !cfg!(windows) && crate::network::supported() {
                            n.desktop
                        } else if !cfg!(windows) {
                            n.manual
                        } else if empty {
                            n.empty
                        } else if !running {
                            n.idle
                        } else if s.network.tun() {
                            n.tun
                        } else if s.network.system() {
                            n.system
                        } else {
                            n.neither
                        }
                    })
                    .number_of_lines(2)
                    .text_color(rgb(muted()))
                    .text_size(px(TEXT_CAPTION)),
                )
            },
        );
    dashboard::layout(page, inputs, &s, status.into_element())
}

fn system_proxy_detail(proxy: &crate::network::SystemProxy) -> String {
    let mut parts = Vec::new();
    if !proxy.endpoints.is_empty() {
        parts.push(
            t().system_proxy
                .current(proxy.endpoints.join(t().common.list_separator)),
        );
    }
    if proxy.automatic {
        parts.push(t().system_proxy.automatic.into());
    }
    if proxy.incomplete {
        parts.push(t().system_proxy.incomplete.into());
    }
    if parts.is_empty() {
        t().system_proxy.no_address.into()
    } else {
        parts.join(" · ")
    }
}

pub(in crate::ui) fn system_proxy_status(
    proxy: Option<&crate::network::SystemProxy>,
    takeover_on: bool,
) -> impl IntoElement {
    use crate::network::ProxyOwner;
    let (warn, color, label, detail) = match proxy {
        None => (
            true,
            warn_color(),
            t().system_proxy.unknown,
            t().system_proxy.unknown_detail.to_string(),
        ),
        Some(proxy) => match proxy.owner {
            ProxyOwner::None if takeover_on => (
                true,
                warn_color(),
                t().system_proxy.inactive,
                t().system_proxy.inactive_detail.to_string(),
            ),
            ProxyOwner::None => (
                false,
                muted(),
                t().system_proxy.off,
                t().system_proxy.mac_none.to_string(),
            ),
            ProxyOwner::Ours => (
                false,
                accent(),
                t().system_proxy.managed,
                system_proxy_detail(proxy),
            ),
            ProxyOwner::Unknown => (
                true,
                warn_color(),
                t().system_proxy.owner_unknown,
                t().system_proxy
                    .owner_unknown_detail(system_proxy_detail(proxy)),
            ),
            ProxyOwner::External => (
                true,
                warn_color(),
                t().system_proxy.external_app,
                system_proxy_detail(proxy),
            ),
        },
    };
    view()
        .p_3()
        .rounded(px(SUBCARD_RADIUS))
        .border_curve(BorderCurve::Continuous)
        .bg(if warn {
            rgb(warn_soft())
        } else {
            rgb(surface_alt())
        })
        .border_1()
        .border_color(if warn {
            rgb(warn_edge())
        } else {
            rgba(0x00000000)
        })
        .flex_row()
        .gap_2()
        .items_start()
        .child(status_dot(color, 8.))
        .child(
            view()
                .flex_1()
                .gap(px(2.))
                .child(
                    text(label)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(if warn { warn_color() } else { ink() })),
                )
                .child(
                    text(detail)
                        .tabular_nums()
                        .text_size(px(TEXT_CAPTION))
                        .text_color(rgb(muted()))
                        .number_of_lines(2),
                ),
        )
}
