use super::*;

const COPY_ICON: &str = include_str!("../../../assets/ui/copy.svg");
const GLOBE_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>"#;
const SHIELD_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>"#;
const ALERT_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/></svg>"#;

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

fn takeover_tile(
    icon_svg: &'static str,
    label: &'static str,
    detail: &'static str,
    tile_color: u32,
    active: bool,
    enabled: bool,
    press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let bg = if active {
        tone_rgba(alpha(tile_color, 0x12), alpha(tile_color, 0x09))
    } else {
        rgb(surface_alt())
    };
    let border = if active {
        tone_rgba(alpha(tile_color, 0x38), alpha(tile_color, 0x28))
    } else {
        hairline()
    };
    let hover_bg = if active {
        tone_rgba(alpha(tile_color, 0x1b), alpha(tile_color, 0x0f))
    } else {
        rgb(hover_fill())
    };
    let hover_border = if active {
        tone_rgba(alpha(tile_color, 0x4c), alpha(tile_color, 0x38))
    } else {
        control_edge()
    };
    let icon_bg = if active {
        tone_rgba(alpha(tile_color, 0x26), alpha(tile_color, 0x16))
    } else {
        inset_bg()
    };
    let icon_border = if active {
        tone_rgba(alpha(tile_color, 0x38), alpha(tile_color, 0x26))
    } else {
        hairline()
    };
    button()
        .disabled(!enabled)
        .on_press(press)
        .flex_row()
        .flex_1()
        .min_w(px(210.))
        .px(px(12.))
        .py(px(10.))
        .gap_3()
        .items_center()
        .bg(bg)
        .border_1()
        .border_color(border)
        .rounded(px(SUBCARD_RADIUS))
        .border_curve(BorderCurve::Continuous)
        .transition()
        .duration(MOTION_FAST)
        .when(!enabled, |b| b.opacity(DISABLED_OPACITY))
        .when(enabled, move |b| {
            b.cursor_pointer()
                .hover(move |s| s.bg(hover_bg).border_color(hover_border))
                .active(|s| s.opacity(PRESSED_OPACITY).scale(0.99))
        })
        .child(
            view()
                .flex_shrink_0()
                .w(px(34.))
                .h(px(34.))
                .rounded(px(CONTROL_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .bg(icon_bg)
                .border_1()
                .border_color(icon_border)
                .items_center()
                .justify_center()
                .child(symbol(
                    icon_svg,
                    16.,
                    if active { tile_color } else { muted() },
                )),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .gap(px(1.))
                .child(
                    text(label)
                        .number_of_lines(1)
                        .text_size(px(TEXT_BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(ink())),
                )
                .child(
                    text(detail)
                        .number_of_lines(1)
                        .text_size(px(TEXT_CAPTION))
                        .font_weight(if active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(rgb(if active { tile_color } else { muted() })),
                ),
        )
        .child(toggle_track(active))
}

pub(in crate::ui) fn home(page: Signal<Page>, inputs: Inputs) -> impl IntoElement {
    let mut s = session::status().as_ref().clone();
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
    let has_err = s.error.is_some() || s.network_error.is_some();
    let hero_color = if has_err {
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
    let hero_tint = if has_err {
        Some(danger_color())
    } else if running && (!has_takeover || warning.is_some()) {
        Some(warn_color())
    } else if running {
        Some(mint())
    } else if s.phase == Phase::Starting || s.library.busy {
        Some(accent())
    } else {
        None
    };

    let subtitle: AnyElement = if running && !s.endpoint.is_empty() {
        let label = t().home.hint_running(s.mode.label(), &s.endpoint);
        let addr = copy_address(&s).unwrap_or_else(|| s.endpoint.clone());
        let hover = hover_fill();
        let hover_border = control_edge();
        view()
            .flex_row()
            .items_center()
            .child(
                button()
                    .accessibility_label(t().home.copy_endpoint)
                    .tooltip(tip(t().home.copy_endpoint))
                    .cursor_pointer()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .px(px(10.))
                    .py(px(4.))
                    .rounded(px(PILL_RADIUS))
                    .bg(inset_bg())
                    .border_1()
                    .border_color(well_edge())
                    .transition()
                    .duration(MOTION_FAST)
                    .hover(move |v| v.bg(rgb(hover)).border_color(hover_border))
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
                    .child(status_dot(hero_color, 5.5))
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

    let dot_halo = view()
        .flex_shrink_0()
        .w(px(20.))
        .h(px(20.))
        .rounded(px(PILL_RADIUS))
        .bg(tone_rgba(alpha(hero_color, 0x26), alpha(hero_color, 0x1a)))
        .items_center()
        .justify_center()
        .child(status_dot(hero_color, 8.5).when(busy_dot(&s), |d| d.animate_pulse()));

    let state = view()
        .flex_1()
        .min_w(px(190.))
        .gap(px(8.))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .items_center()
                .child(dot_halo)
                .child(
                    text(phase)
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(18.))
                        .letter_spacing(px(-0.3))
                        .text_color(rgb(ink())),
                )
                .when(running && s.started_at != 0, |v| {
                    let started_at = s.started_at;
                    v.child(
                        view()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(PILL_RADIUS))
                            .bg(inset_bg())
                            .border_1()
                            .border_color(well_edge())
                            .child(
                                text(move || {
                                    let _ = inputs.home_tick.get();
                                    let time =
                                        crate::subscriptions::now().saturating_sub(started_at);
                                    format!(
                                        "{:02}:{:02}:{:02}",
                                        time / 3600,
                                        time / 60 % 60,
                                        time % 60
                                    )
                                })
                                .tabular_nums()
                                .text_size(px(TEXT_CAPTION))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(muted())),
                            ),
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
    for (key, icon_svg, tile_color, label, active) in [
        (
            "system",
            GLOBE_ICON,
            accent(),
            t().common.system_proxy,
            s.network.system(),
        ),
        (
            "tun",
            SHIELD_ICON,
            mint(),
            t().common.tun_mode,
            s.network.tun(),
        ),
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
        switches = switches.child(takeover_tile(
            icon_svg,
            label,
            detail,
            tile_color,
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

    let err = s.error.clone().or_else(|| s.network_error.clone());
    let show_proxy_status =
        s.system_proxy.is_some() || (cfg!(target_os = "macos") && s.network.system());
    let show_note = !(cfg!(windows)
        && !s.recovery
        && ((!running && !empty) || (running && s.network.system() && !s.network.tun())));
    let has_footer = err.is_some() || show_proxy_status || show_note;

    let mut footer = view().gap_2();
    if let Some(e) = err {
        let err_color = danger_color();
        footer = footer.child(
            view()
                .p_3()
                .gap_2()
                .rounded(px(SUBCARD_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .border_1()
                .border_color(tone_rgba(alpha(err_color, 0x42), alpha(err_color, 0x34)))
                .bg(rgb(danger_soft()))
                .child(
                    view()
                        .flex_row()
                        .items_start()
                        .gap_2()
                        .child(view().pt(px(1.)).child(symbol(ALERT_ICON, 15., err_color)))
                        .child(
                            text(e)
                                .flex_1()
                                .text_size(px(TEXT_SMALL))
                                .text_color(rgb(err_color)),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(action(t().home.diagnose_now, true, move || {
                            inputs.test_view.set(2);
                            navigate(page, Page::Test);
                        }))
                        .child(ghost_button(t().home.view_logs, true, move || {
                            inputs.log_core.set(true);
                            navigate(page, Page::Logs);
                        })),
                ),
        );
    }
    if show_proxy_status {
        footer = footer.child(system_proxy_status(
            s.system_proxy.as_ref(),
            s.network.system(),
        ));
    }
    if show_note {
        let note_text = {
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
        };
        footer = footer.child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .py(px(10.))
                .rounded(px(SUBCARD_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .bg(inset_bg())
                .border_1()
                .border_color(well_edge())
                .child(status_dot(hero_color, 5.5))
                .child(
                    text(note_text)
                        .flex_1()
                        .number_of_lines(2)
                        .text_color(rgb(muted()))
                        .text_size(px(TEXT_CAPTION)),
                ),
        );
    }

    let status = view()
        .flex_1()
        .justify_between()
        .gap_3()
        .child(hero)
        .when(has_footer, |v| v.child(footer));
    dashboard::layout(page, inputs, &s, hero_tint, status.into_element())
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
        .bg(if warn { rgb(warn_soft()) } else { inset_bg() })
        .border_1()
        .border_color(if warn { rgb(warn_edge()) } else { well_edge() })
        .flex_row()
        .gap_2()
        .items_start()
        .child(
            view()
                .flex_shrink_0()
                .w(px(18.))
                .h(px(18.))
                .rounded(px(PILL_RADIUS))
                .bg(tone_rgba(alpha(color, 0x24), alpha(color, 0x18)))
                .items_center()
                .justify_center()
                .child(status_dot(color, 7.)),
        )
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
