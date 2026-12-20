use super::*;
pub(in crate::ui) fn settings(i: Inputs, page: Signal<Page>) -> impl IntoElement {
    dynamic(move || settings_content(i, page))
}
type Build = Box<dyn FnOnce() -> AnyElement>;
struct Section {
    label: &'static str,
    icon: &'static str,
    shown: bool,
    build: Build,
}
fn hint(text: &str) -> Option<String> {
    Some(text.to_owned())
}
fn settings_content(i: Inputs, page: Signal<Page>) -> impl IntoElement {
    let s = session::status();
    let query = i.settings_query.get().trim().to_lowercase();
    let show = |words: &[&str]| words.join(" ").to_lowercase().contains(&query);
    let st = &t().settings;
    let state = |f: fn(Inputs, &crate::service::Status) -> AnyElement| -> Build {
        let s = s.clone();
        Box::new(move || f(i, &s))
    };
    let sections = [
        Section {
            label: st.basic.title,
            icon: ICON_GENERAL,
            shown: show(&[
                st.basic.title,
                st.basic.keywords,
                st.basic.start_page,
                st.basic.theme,
                st.basic.light,
                st.basic.dark,
                st.basic.system,
                t().language.title,
                t().language.follow_system,
                st.basic.shortcuts,
                st.basic.dock_icon,
                st.basic.dock_icon_hint,
            ]),
            build: state(general),
        },
        Section {
            label: st.startup.title,
            icon: ICON_STARTUP,
            shown: show(&[
                st.startup.title,
                st.startup.keywords,
                st.system.login,
                st.system.startup_proxy,
                st.system.auto_restart,
            ]),
            build: state(startup),
        },
        Section {
            label: st.network.title,
            icon: ICON_NETWORK,
            shown: show(&[
                st.network.title,
                st.network.keywords,
                st.network.port,
                st.network.follow_profile,
                st.network.fallback,
                st.network.allow_lan,
                st.network.bypass,
                st.system.tun,
                t().common.system_proxy,
                t().common.tun_mode,
                st.system.keywords,
            ]),
            build: {
                let s = s.clone();
                Box::new(move || network(i, page, &s))
            },
        },
        Section {
            label: st.security.title,
            icon: ICON_SECURITY,
            shown: show(&[
                st.security.title,
                st.security.keywords,
                st.system.fail_closed,
                st.system.secure_dns,
                st.system.vault,
            ]),
            build: state(security),
        },
        Section {
            label: st.dns.title,
            icon: ICON_DNS,
            shown: show(&[
                "dns",
                st.dns.keywords,
                st.dns.custom,
                st.dns.main,
                st.dns.fallback,
                st.dns.policy,
                st.dns.flush,
            ]),
            build: state(|i, s| view().pt_3().pb_4().child(dns_card(i, s)).into_element()),
        },
        Section {
            label: t().geo.title,
            icon: ICON_GEO,
            shown: show(&[
                t().geo.title,
                "geoip geosite mmdb",
                t().geo.update,
                t().geo.reset,
            ]),
            build: state(|i, s| view().pt_3().pb_4().child(geo_card(i, s)).into_element()),
        },
        Section {
            label: st.advanced.title,
            icon: ICON_ADVANCED,
            shown: show(&[
                st.advanced.title,
                st.advanced.keywords,
                t().logs.record_level,
                t().groups.probe_target,
                t().groups.timeout,
            ]),
            build: state(advanced),
        },
        Section {
            label: st.folders.title,
            icon: ICON_STORAGE,
            shown: show(&[
                st.folders.title,
                st.folders.backup_hint,
                t().tray.data_folder,
                t().tray.profiles_folder,
                t().tray.app_folder,
                t().files.backup.title,
                t().files.backup.export,
                t().files.backup.restore,
            ]),
            build: state(|i, s| storage(i, s).into_element()),
        },
        Section {
            label: t().update.title,
            icon: ICON_UPDATE,
            shown: show(&[
                t().update.title,
                t().update.keywords,
                t().update.auto_check,
                t().update.channel,
                t().update.stable,
                t().update.beta,
            ]),
            build: Box::new(|| view().pt_3().pb_4().child(update_controls()).into_element()),
        },
        Section {
            label: st.about.title,
            icon: ICON_ABOUT,
            shown: show(&[
                st.about.title,
                st.about.keywords,
                st.about.license,
                st.about.notices,
                st.about.community,
            ]),
            build: {
                let core = s.version.clone();
                Box::new(move || about_card(&core).into_element())
            },
        },
    ];
    let any = sections.iter().any(|section| section.shown);
    let searching = !query.is_empty();
    let open_mask = i.settings_open.get();
    // Render each settings section as its own collapsible card inside a centered reading column.
    let mut panel = view().w_full().gap_3();
    let mut marked_card = false;
    let mut marked_divider = false;
    for (k, section) in sections.into_iter().enumerate() {
        if !section.shown {
            continue;
        }
        let expanded = searching || (open_mask & (1 << k)) != 0;
        let toggle = move || {
            animate_next(false);
            let current = i.settings_open.get_untracked();
            i.settings_open.set(current ^ (1 << k));
        };
        let badge_bg = if expanded {
            tone_rgba(alpha(accent(), 0x1c), alpha(accent(), 0x12))
        } else {
            inset_bg()
        };
        let badge_edge = if expanded {
            tone_rgba(alpha(accent(), 0x30), alpha(accent(), 0x24))
        } else {
            well_edge()
        };
        let header = button()
            .on_press(toggle)
            .accessibility_label(section.label)
            .cursor_pointer()
            .flex_row()
            .items_center()
            .gap_3()
            .h(px(52.))
            .px_4()
            .text_color(rgb(ink()))
            .transition()
            .duration(MOTION_FAST)
            .hover(|v| v.bg(rgb(hover_fill())))
            .active(|v| v.opacity(PRESSED_OPACITY))
            .child(
                view()
                    .w(px(28.))
                    .h(px(28.))
                    .rounded(px(8.))
                    .border_curve(BorderCurve::Continuous)
                    .bg(badge_bg)
                    .border_1()
                    .border_color(badge_edge)
                    .items_center()
                    .justify_center()
                    .text_color(rgb(if expanded { accent() } else { muted() }))
                    .child(section_icon(section.icon)),
            )
            .child(
                text(section.label)
                    .flex_1()
                    .number_of_lines(1)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(TEXT_TITLE)),
            )
            .child(chevron(expanded));
        let mut section_card = view()
            .rounded(px(CARD_RADIUS))
            .border_curve(BorderCurve::Continuous)
            .border_1()
            .border_color(card_edge())
            .border_t_color(card_top_edge())
            .bg(rgb(surface()))
            .shadow(card_shadow())
            .overflow_hidden()
            .child(header);
        if expanded {
            let line = view()
                .when(!marked_divider, |v| v.test_id("settings-header-divider"))
                .child(divider());
            if !marked_card {
                section_card = section_card.test_id("settings-section-card");
                marked_card = true;
            }
            marked_divider = true;
            section_card = section_card
                .child(line)
                .child(view().px_4().child((section.build)()));
        }
        panel = panel.child(section_card);
    }
    // The header badge is replaced by search here, so restart and rollback failures need their own line.
    let failure = s.error.clone().or_else(|| s.network_error.clone());
    let column = view()
        .w_full()
        .max_w(px(840.))
        .gap_4()
        .when_some(failure, |v, e| v.child(super::library::danger_banner(e)))
        .when(any, |v| v.child(panel))
        .when(!any, |v| {
            v.child(card(empty_state_panel(
                include_str!("../../../assets/ui/settings.svg"),
                st.no_match,
                "",
            )))
        });
    view().w_full().items_center().child(column)
}
fn rows_body(rows: Vec<AnyElement>) -> View {
    let mut body = view().py_1();
    for (n, row) in rows.into_iter().enumerate() {
        if n > 0 {
            body = body.child(divider());
        }
        body = body.child(row);
    }
    body
}
fn sub_group(heading: &'static str, rows: Vec<AnyElement>) -> View {
    view()
        .pt_4()
        .gap_1()
        .child(eyebrow_label(heading))
        .child(rows_body(rows))
}
/// Splits localized hotkey prose like `"Ctrl+Alt+C open, Ctrl+Alt+P toggle. Linux note."`
/// into keycap pairs and an optional trailing note, falling back cleanly if format differs.
fn shortcut_items(raw: &str) -> (Vec<(String, String)>, Option<String>) {
    let (main, note) = raw
        .split_once('。')
        .or_else(|| raw.split_once(". "))
        .map_or((raw, None), |(head, tail)| {
            let trimmed = tail.trim();
            (head, (!trimmed.is_empty()).then(|| trimmed.to_owned()))
        });
    let sep = if main.contains('，') { '，' } else { ',' };
    let mut pairs = Vec::new();
    for part in main.split(sep) {
        let part = part.trim();
        let Some((combo, desc)) = part.split_once(' ') else {
            return (Vec::new(), Some(raw.to_owned()));
        };
        if !combo.contains('+') || desc.trim().is_empty() {
            return (Vec::new(), Some(raw.to_owned()));
        }
        pairs.push((combo.to_owned(), desc.trim().to_owned()));
    }
    (pairs, note)
}
fn shortcuts_toggle(
    label: &'static str,
    raw_hint: &'static str,
    active: bool,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    let (pairs, note) = shortcut_items(raw_hint);
    let empty_pairs = pairs.is_empty();
    let hover = hover_fill();
    button()
        .flex_row()
        .items_center()
        .gap_4()
        .py(px(12.))
        .mx(px(-10.))
        .px(px(10.))
        .rounded(px(CONTROL_RADIUS))
        .cursor_pointer()
        .transition()
        .duration(MOTION_FAST)
        .hover(move |s| s.bg(rgb(hover)))
        .active(|s| s.opacity(PRESSED_OPACITY))
        .on_press(press)
        .child(
            view()
                .flex_1()
                .gap(px(6.))
                .child(text(label).text_color(rgb(ink())))
                .when(!empty_pairs, |v| {
                    let mut strip = view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_x(px(14.))
                        .gap_y(px(6.));
                    for (combo, desc) in pairs {
                        strip = strip.child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(6.))
                                .child(kbd_chip(combo))
                                .child(
                                    text(desc)
                                        .text_size(px(TEXT_CAPTION))
                                        .text_color(rgb(muted())),
                                ),
                        );
                    }
                    v.child(strip)
                })
                .when_some(note, |v, n| {
                    v.child(
                        text(n)
                            .text_size(px(if empty_pairs { TEXT_CAPTION } else { 11.5 }))
                            .text_color(rgb(if empty_pairs { muted() } else { faint() })),
                    )
                }),
        )
        .child(toggle_track(active))
}
fn takeover_indicator(label: &'static str, on: bool) -> View {
    let dot_color = if on { mint() } else { faint() };
    view()
        .flex_row()
        .items_center()
        .gap(px(6.))
        .px(px(9.))
        .py(px(4.))
        .rounded(px(PILL_RADIUS))
        .bg(if on {
            tone_rgba(alpha(mint(), 0x1a), alpha(mint(), 0x12))
        } else {
            inset_bg()
        })
        .border_1()
        .border_color(if on {
            tone_rgba(alpha(mint(), 0x32), alpha(mint(), 0x26))
        } else {
            well_edge()
        })
        .child(status_dot(dot_color, 6.))
        .child(
            text(format!(
                "{label} · {}",
                if on { t().common.on } else { t().common.off }
            ))
            .number_of_lines(1)
            .text_size(px(TEXT_CAPTION))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if on { mint() } else { muted() })),
        )
}
fn general(_: Inputs, s: &crate::service::Status) -> AnyElement {
    let st = &t().settings;
    let page = s.prefs.page;
    let current = move || {
        pages()
            .iter()
            .find(|(id, _)| *id == page)
            .map_or("", |(_, label)| *label)
    };
    let mut rows = Vec::new();
    #[cfg(target_os = "macos")]
    rows.push(
        setting_toggle(
            st.basic.dock_icon,
            hint(st.basic.dock_icon_hint),
            s.prefs.keep_in_dock,
            true,
            || {
                session::send(Message::Set(Change::KeepInDock(
                    !session::status().prefs.keep_in_dock,
                )))
            },
        )
        .into_element(),
    );
    rows.extend([
        setting_row(t().language.title, None, language_control(s.prefs.language)).into_element(),
        setting_row(
            st.basic.theme,
            None,
            segmented_bar(vec![
                theme_button(st.basic.light, Some(false), s.prefs.dark).into_element(),
                theme_button(st.basic.dark, Some(true), s.prefs.dark).into_element(),
                theme_button(st.basic.system, None, s.prefs.dark).into_element(),
            ]),
        )
        .into_element(),
        setting_row(
            st.basic.start_page,
            None,
            dropdown(move || current().to_owned())
                .items(
                    pages()
                        .iter()
                        .map(|(_, label)| nsh_base::SelectItem::new(*label, *label))
                        .collect::<Vec<_>>(),
                )
                .value(Some(SharedString::from(current())))
                .on_change(|value: &Option<SharedString>| {
                    if let Some((id, _)) = pages()
                        .iter()
                        .find(|(_, name)| value.as_deref() == Some(*name))
                    {
                        session::send(Message::Set(Change::Open(*id)));
                    }
                })
                .w(px(SETTING_CHOICE_WIDTH)),
        )
        .into_element(),
        shortcuts_toggle(
            st.basic.shortcuts,
            st.basic.shortcuts_hint,
            s.prefs.global_shortcuts,
            || {
                session::send(Message::Set(Change::GlobalShortcuts(
                    !session::status().prefs.global_shortcuts,
                )))
            },
        )
        .into_element(),
    ]);
    rows_body(rows).into_element()
}
fn startup(i: Inputs, s: &crate::service::Status) -> AnyElement {
    let st = &t().settings.system;
    let login = i.login.get();
    rows_body(vec![
        setting_toggle(
            st.login,
            hint(st.login_hint),
            login.unwrap_or(false),
            login.is_some(),
            move || i.toggle_login(),
        )
        .into_element(),
        setting_toggle(
            t().settings.startup.silent,
            hint(if cfg!(target_os = "linux") {
                t().settings.startup.silent_hint_linux
            } else {
                t().settings.startup.silent_hint
            }),
            s.prefs.silent_start,
            true,
            || {
                session::send(Message::Set(Change::SilentStart(
                    !session::status().prefs.silent_start,
                )))
            },
        )
        .into_element(),
        setting_toggle(
            st.startup_proxy,
            hint(st.startup_proxy_hint),
            s.prefs.startup_proxy,
            crate::network::supported(),
            || {
                session::send(Message::Set(Change::StartupProxy(
                    !session::status().prefs.startup_proxy,
                )))
            },
        )
        .into_element(),
        setting_toggle(
            st.auto_restart,
            hint(st.auto_restart_hint),
            s.prefs.auto_restart,
            true,
            || {
                session::send(Message::Set(Change::AutoRestart(
                    !session::status().prefs.auto_restart,
                )))
            },
        )
        .into_element(),
    ])
    .into_element()
}
fn network(i: Inputs, page: Signal<Page>, s: &crate::service::Status) -> AnyElement {
    let st = &t().settings;
    let sys_on = s.network.system();
    let tun_on = s.network.tun();
    let takeover_badges = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(takeover_indicator(t().common.system_proxy, sys_on))
        .when(crate::network::tun_supported(), |v| {
            v.child(takeover_indicator(t().common.tun_mode, tun_on))
        })
        .child(ghost_button(st.network.go_home, true, move || {
            navigate(page, Page::Home)
        }));
    let mut takeover = vec![
        setting_row(
            st.network.takeover,
            hint(st.network.takeover_on_home),
            takeover_badges,
        )
        .into_element(),
    ];
    if cfg!(not(target_os = "macos")) && crate::network::supported() {
        takeover.push(bypass_row(i, s));
    }
    let port = i.port;
    let saved = s
        .prefs
        .mixed_port
        .map(|p| p.to_string())
        .unwrap_or_default();
    let settled = s.phase != Phase::Starting;
    let listening = (s.phase == Phase::Running)
        .then(|| st.network.listening(s.endpoint.replace("127.0.0.1:", "")));
    let port_row = view()
        .child(setting_row(
            st.network.port,
            listening,
            view()
                .w(px(150.))
                .flex_row()
                .child(field(port, st.network.follow_profile)),
        ))
        .child(dynamic(move || {
            view().gap_2().when(port.get() != saved, |v| {
                v.pb_2()
                    .child(subtle(t().settings.network.port_hint))
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .justify_end()
                            .child(action(t().common.cancel, true, {
                                let original = saved.clone();
                                move || {
                                    port.set(original.clone());
                                    i.port_error.set(false);
                                }
                            }))
                            .child(primary_action(
                                t().settings.network.save_port,
                                settled,
                                move || {
                                    let raw = port.get_untracked();
                                    let raw = raw.trim();
                                    let parsed = (raw.len() <= 5
                                        && raw.bytes().all(|c| c.is_ascii_digit()))
                                    .then(|| raw.parse().ok())
                                    .flatten();
                                    let err = !raw.is_empty() && parsed.is_none();
                                    i.port_error.set(err);
                                    if !err {
                                        session::send(Message::Set(Change::MixedPort(parsed)));
                                    }
                                },
                            )),
                    )
            })
        }))
        .when(i.port_error.get(), |v| {
            v.child(
                view()
                    .pb_2()
                    .child(super::library::danger_banner(st.network.port_invalid)),
            )
        });
    view()
        .pb_1()
        .child(rows_body(takeover))
        .child(divider())
        .child(sub_group(
            st.network.ports,
            vec![
                port_row.into_element(),
                setting_toggle(
                    st.network.fallback,
                    hint(st.network.fallback_hint),
                    s.prefs.fallback,
                    true,
                    || {
                        session::send(Message::Set(Change::Fallback(
                            !session::status().prefs.fallback,
                        )))
                    },
                )
                .into_element(),
                setting_toggle(
                    st.network.allow_lan,
                    Some(lan_hint(s)),
                    s.prefs.allow_lan,
                    cfg!(not(target_os = "macos")) && !s.library.busy && s.phase != Phase::Starting,
                    || {
                        session::send(Message::Set(Change::AllowLan(
                            !session::status().prefs.allow_lan,
                        )))
                    },
                )
                .into_element(),
                setting_toggle(
                    st.network.ipv6,
                    hint(st.network.ipv6_hint),
                    s.prefs.ipv6,
                    !s.library.busy && s.phase != Phase::Starting,
                    || session::send(Message::Set(Change::Ipv6(!session::status().prefs.ipv6))),
                )
                .into_element(),
            ],
        ))
        .into_element()
}
/// Hosts that skip the system proxy; saving re-applies a system proxy that is on.
fn bypass_row(i: Inputs, s: &crate::service::Status) -> AnyElement {
    let n = &t().settings.network;
    let value = i.bypass;
    let saved = s.bypass.join(", ");
    let ready =
        s.phase != Phase::Starting && !s.proxy_authorizing && !s.tun_authorizing && !s.recovery;
    view()
        .child(setting_row(
            n.bypass,
            hint(if cfg!(windows) {
                n.bypass_hint_windows
            } else {
                n.bypass_hint_linux
            }),
            view()
                .w(px(240.))
                .flex_row()
                .child(field(value, n.bypass_placeholder)),
        ))
        .child(dynamic(move || {
            view().when(value.get() != saved, |v| {
                v.pb_2().child(
                    view()
                        .flex_row()
                        .gap_2()
                        .justify_end()
                        .child(action(t().common.cancel, true, {
                            let original = saved.clone();
                            move || {
                                value.set(original.clone());
                                i.bypass_error.set(false);
                            }
                        }))
                        .child(primary_action(t().common.save, ready, move || {
                            match crate::network::parse_bypass(&value.get_untracked()) {
                                Ok(list) => {
                                    i.bypass_error.set(false);
                                    session::send(Message::Bypass(list));
                                }
                                Err(_) => i.bypass_error.set(true),
                            }
                        })),
                )
            })
        }))
        .when(i.bypass_error.get(), |v| {
            v.child(
                view()
                    .pb_2()
                    .child(super::library::danger_banner(n.bypass_invalid)),
            )
        })
        .into_element()
}
/// A destructive change waits under its row for a second, explicit press.
fn confirm(
    message: &'static str,
    apply: &'static str,
    cancel: impl Fn() + 'static,
    ok: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .mb_2()
        .p_3()
        .gap_2()
        .rounded(px(SUBCARD_RADIUS))
        .border_curve(BorderCurve::Continuous)
        .bg(rgb(warn_soft()))
        .border_1()
        .border_color(rgb(warn_edge()))
        .child(
            text(message)
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(warn_color())),
        )
        .child(
            view()
                .flex_row()
                .gap_2()
                .justify_end()
                .child(action(t().common.cancel, true, cancel))
                .child(danger_action(apply, true, ok)),
        )
}
fn security(i: Inputs, s: &crate::service::Status) -> AnyElement {
    let st = &t().settings.system;
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut rows = vec![
        view()
            .child(setting_toggle(
                st.fail_closed,
                hint(st.fail_closed_hint),
                s.prefs.fail_closed,
                crate::network::supported(),
                move || {
                    if session::status().prefs.fail_closed {
                        i.confirm_fail_open.set(true);
                    } else {
                        session::send(Message::Set(Change::FailClosed(true)));
                    }
                },
            ))
            .when(s.prefs.fail_closed && i.confirm_fail_open.get(), |v| {
                v.child(confirm(
                    st.fail_closed_confirm,
                    st.fail_closed_disable,
                    move || i.confirm_fail_open.set(false),
                    move || {
                        i.confirm_fail_open.set(false);
                        session::send(Message::Set(Change::FailClosed(false)));
                    },
                ))
            })
            .into_element(),
        setting_toggle(
            st.secure_dns,
            hint(if s.dns.custom {
                st.secure_dns_overridden
            } else {
                st.secure_dns_hint
            }),
            s.prefs.secure_dns && !s.dns.custom,
            !s.library.busy && s.phase != Phase::Starting && !s.dns.custom,
            || {
                session::send(Message::Set(Change::SecureDns(
                    !session::status().prefs.secure_dns,
                )))
            },
        )
        .into_element(),
    ];
    #[cfg(unix)]
    {
        let enabled = s.prefs.vault.is_some();
        let previous = s.prefs.previous_vault;
        let busy = s.library.busy;
        rows.push(
            view()
                .child(setting_toggle(
                    st.vault,
                    hint(if cfg!(target_os = "macos") {
                        st.vault_mac
                    } else {
                        st.vault_linux
                    }),
                    enabled,
                    !busy && !i.vault_busy.get(),
                    move || {
                        if enabled {
                            i.vault_off.set(true);
                            return;
                        }
                        i.vault_busy.set(true);
                        let (tx, rx) = async_channel::bounded(1);
                        std::thread::spawn(move || {
                            let _ = tx.send_blocking(crate::subscriptions::vault::create(previous));
                        });
                        run_task(i.owner, async move {
                            let created = rx.recv().await;
                            i.vault_busy.set(false);
                            match created {
                                Ok(Ok(id)) => session::send(Message::Set(Change::Vault(Some(id)))),
                                _ => i.notify(t().settings.system.vault_unavailable),
                            }
                        });
                    },
                ))
                .when(enabled && i.vault_off.get() && !busy, |v| {
                    v.child(confirm(
                        st.vault_off_confirm,
                        st.vault_off_apply,
                        move || i.vault_off.set(false),
                        move || {
                            i.vault_off.set(false);
                            session::send(Message::Set(Change::Vault(None)));
                        },
                    ))
                })
                .into_element(),
        );
    }
    rows_body(rows).into_element()
}
fn advanced(i: Inputs, s: &crate::service::Status) -> AnyElement {
    let gt = &t().groups;
    let at = &t().settings.advanced;
    let prefs = s.prefs;
    let idle = !s.testing();
    let settled = !s.library.busy && s.phase != Phase::Starting;
    let reset = view()
        .child(setting_row(
            at.reset,
            hint(at.reset_hint),
            danger_action(at.reset_action, settled, move || i.confirm_reset.set(true)),
        ))
        .when(i.confirm_reset.get() && settled, |v| {
            v.child(confirm(
                at.reset_confirm,
                at.reset_action,
                move || i.confirm_reset.set(false),
                move || {
                    i.confirm_reset.set(false);
                    i.port.set(String::new());
                    session::send(Message::Set(Change::Reset));
                    session::send(Message::Bypass(Vec::new()));
                    i.notify(t().settings.advanced.reset_done);
                },
            ))
        });
    let mut rows = vec![
        setting_row(
            t().logs.record_level,
            hint(t().settings.advanced.core_log_hint),
            options_bar(
                crate::logs::Level::ALL.map(|level| (level.label().to_owned(), level)),
                prefs.core_log,
                true,
                |level| session::send(Message::Set(Change::CoreLog(level))),
            ),
        )
        .into_element(),
        setting_row(
            gt.probe_target,
            hint(t().settings.advanced.probe_hint),
            options_bar(
                crate::proxy::ProbeTarget::ALL.map(|t| (t.label().to_owned(), t)),
                prefs.probe_target,
                idle,
                |target| {
                    let ms = session::status().prefs.probe_timeout_ms;
                    session::send(Message::Set(Change::Probe(target, ms)))
                },
            ),
        )
        .into_element(),
        setting_row(
            gt.timeout,
            None,
            options_bar(
                crate::proxy::PROBE_TIMEOUTS.map(|ms| (format!("{} s", f32::from(ms) / 1000.), ms)),
                prefs.probe_timeout_ms,
                idle,
                |ms| {
                    let target = session::status().prefs.probe_target;
                    session::send(Message::Set(Change::Probe(target, ms)))
                },
            ),
        )
        .into_element(),
    ];
    #[cfg(windows)]
    rows.push(
        setting_row(
            at.uwp,
            hint(at.uwp_hint),
            action(at.uwp_action, !i.loopback_busy.get(), move || {
                i.loopback_busy.set(true);
                let (tx, rx) = async_channel::bounded(1);
                std::thread::spawn(move || {
                    let _ = tx.send_blocking(crate::platform::exempt_loopback());
                });
                run_task(i.owner, async move {
                    let result = rx.recv().await;
                    i.loopback_busy.set(false);
                    let at = &t().settings.advanced;
                    use crate::platform::Loopback;
                    let msg = match result {
                        Ok(Ok(Loopback::Exempted)) => at.uwp_done,
                        Ok(Ok(Loopback::NoApps)) => at.uwp_none,
                        Ok(Ok(Loopback::Cancelled)) => at.uwp_cancelled,
                        Ok(Ok(Loopback::Partial)) => at.uwp_partial,
                        Ok(Err(e)) => e,
                        Err(_) => at.uwp_failed,
                    };
                    i.notify(msg);
                });
            }),
        )
        .into_element(),
    );
    rows.push(reset.into_element());
    rows_body(rows).into_element()
}
fn storage(i: Inputs, s: &crate::service::Status) -> impl IntoElement {
    let ready = !s.library.busy && s.phase != Phase::Starting;
    let rows = [
        (t().tray.data_folder, "data"),
        (t().tray.profiles_folder, "profiles"),
        (t().tray.app_folder, "bin"),
    ]
    .into_iter()
    .map(|(label, key)| setting_nav(label, move || reveal(key)).into_element())
    .collect();
    view().pb_4().child(rows_body(rows)).child(divider()).child(
        view()
            .pt_4()
            .gap_3()
            .child(
                view()
                    .gap(px(3.))
                    .child(eyebrow_label(t().files.backup.title))
                    .child(
                        text(t().settings.folders.backup_hint)
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(muted())),
                    ),
            )
            .child(metric_well(super::library::backup_controls(i, ready))),
    )
}
const ICON_GENERAL: &str =
    "M4 21V14M4 10V3M12 21V12M12 8V3M20 21V16M20 12V3M1 14H7M9 8H15M17 16H23";
const ICON_STARTUP: &str = "M12 2V12M18.4 6.6A9 9 0 1 1 5.6 6.6";
const ICON_NETWORK: &str =
    "M12 2A10 10 0 1 0 12 22A10 10 0 1 0 12 2ZM2 12H22M12 2A15 15 0 0 1 12 22A15 15 0 0 1 12 2Z";
const ICON_SECURITY: &str = "M12 22S20 18 20 12V5L12 2L4 5V12C4 18 12 22 12 22Z";
const ICON_DNS: &str = "M3 4H21V10H3ZM3 14H21V20H3ZM7 7H7.01M7 17H7.01";
const ICON_GEO: &str = "M12 22S19 15 19 9A7 7 0 0 0 5 9C5 15 12 22 12 22ZM12 11.5A2.5 2.5 0 1 0 12 6.5A2.5 2.5 0 1 0 12 11.5Z";
const ICON_ADVANCED: &str = "M16 18L22 12L16 6M8 6L2 12L8 18";
const ICON_STORAGE: &str = "M12 8C16.97 8 21 6.66 21 5S16.97 2 12 2S3 3.34 3 5S7.03 8 12 8ZM3 5V19C3 20.66 7.03 22 12 22S21 20.66 21 19V5M3 12C3 13.66 7.03 15 12 15S21 13.66 21 12";
const ICON_UPDATE: &str =
    "M21 12A9 9 0 0 1 5.6 18.4L3 16M3 12A9 9 0 0 1 18.4 5.6L21 8M21 3V8H16M3 21V16H8";
const ICON_ABOUT: &str = "M12 22A10 10 0 1 0 12 2A10 10 0 1 0 12 22ZM12 16V12M12 8H12.01";
fn section_icon(path: &str) -> impl IntoElement {
    svg(nsh_core::element::ImageSrc::svg_markup(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    )))
    .w(px(16.))
    .h(px(16.))
}
/// Wide enough for the longest page and language names in every locale.
const SETTING_CHOICE_WIDTH: f32 = 168.;
const SOURCE_URL: &str = env!("CARGO_PKG_REPOSITORY");
const RELEASES_URL: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
const WEBSITE_URL: &str = "https://clashlite.github.io/ClashLite-web/";
const COMMUNITY_URL: &str = "https://t.me/+aDylVteIMMJhZGU1";
/// Bundled programs and assets whose licenses ask to be credited where users can see them.
const NOTICES: [(&str, &str); 5] = [
    ("Concord", "GPL-3.0-or-later"),
    ("Lucide", "ISC"),
    ("Twemoji", "CC-BY 4.0"),
    ("Devicon", "MIT"),
    ("Simple Icons", "CC0 1.0"),
];
fn about_card(core_version: &str) -> impl IntoElement {
    let a = &t().settings.about;
    let link = |label: &'static str, url: &'static str| {
        ghost_button(label, true, move || commands::open_url(url))
    };
    let mut notice_rows = view().gap_2();
    for (n, (name, license)) in NOTICES.into_iter().enumerate() {
        notice_rows = notice_rows.child(info_row(name, license, n > 0));
    }
    let identity = metric_well(
        view()
            .gap_3()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        svg(nsh_core::element::ImageSrc::svg_markup(LOGO))
                            .w(px(44.))
                            .h(px(44.)),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .gap(px(2.))
                            .child(
                                text("Clash Lite")
                                    .text_size(px(TEXT_TITLE))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(ink())),
                            )
                            .child(subtle(a.tagline)),
                    )
                    .child(semantic_badge(
                        a.version(env!("CARGO_PKG_VERSION")),
                        accent(),
                    )),
            )
            .child(info_row(
                a.core,
                if core_version.is_empty() {
                    "—".to_owned()
                } else {
                    format!("Concord {core_version}")
                },
                true,
            ))
            .child(info_row(a.license, "PolyForm Noncommercial 1.0.0", true))
            .child(
                text(a.license_note)
                    .text_size(px(TEXT_CAPTION))
                    .text_color(rgb(faint())),
            ),
    );
    view()
        .pt_3()
        .pb_4()
        .gap_3()
        .child(identity)
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_1()
                .child(link(a.source, SOURCE_URL))
                .child(link(a.website, WEBSITE_URL))
                .child(link(a.community, COMMUNITY_URL))
                .child(link(t().update.releases, RELEASES_URL)),
        )
        .child(divider())
        .child(
            view()
                .pt_1()
                .gap_2()
                .child(eyebrow_label(a.notices))
                .child(metric_well(notice_rows)),
        )
}
fn language_control(choice: crate::i18n::Language) -> impl IntoElement {
    use crate::i18n::{Language, languages};
    let mut options = vec![(Language::SYSTEM, t().language.follow_system)];
    options.extend(languages().map(|(tag, name)| (Language::fixed(tag), name)));
    let current = options
        .iter()
        .find(|(value, _)| *value == choice)
        .map_or(t().language.follow_system, |(_, name)| *name);
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(emoji(language_flag(choice.tag()), 18.))
        .child(
            dropdown(move || current.to_owned())
                .items(
                    options
                        .iter()
                        .map(|(_, name)| nsh_base::SelectItem::new(*name, *name))
                        .collect::<Vec<_>>(),
                )
                .value(Some(SharedString::from(current)))
                .on_change(move |value: &Option<SharedString>| {
                    if let Some((lang, _)) = options
                        .iter()
                        .find(|(_, name)| value.as_deref() == Some(*name))
                    {
                        session::send(Message::Set(Change::Language(*lang)))
                    }
                })
                .w(px(SETTING_CHOICE_WIDTH)),
        )
}
/// Flags are emoji text, kept out of the translations so every locale shows the same set.
fn language_flag(tag: Option<&str>) -> &'static str {
    match tag {
        Some("zh-CN") => "🇨🇳",
        Some("en") => "🇺🇸",
        _ => "🌐",
    }
}
fn lan_hint(s: &crate::service::Status) -> String {
    let lan = &t().settings.lan;
    if cfg!(target_os = "macos") {
        return lan.mac.into();
    }
    if !s.prefs.allow_lan {
        return lan.off.into();
    }
    let state = match (
        s.phase == Phase::Running,
        crate::core::lan_address(),
        s.http_port,
    ) {
        (true, Some(ip), Some(port)) => lan.address(ip, port),
        _ => lan.pending.into(),
    };
    format!("{state}{}", lan.private_only)
}
impl Inputs {
    pub(in crate::ui) fn reset_dns(self, dns: &crate::dns::Settings) {
        self.dns_main
            .set(crate::dns::format_servers(&dns.nameserver));
        self.dns_fallback
            .set(crate::dns::format_servers(&dns.fallback));
        self.dns_policy.set(crate::dns::format_policy(&dns.policy));
        self.dns_error.set(String::new());
    }
    fn edited_dns(self, base: &crate::dns::Settings) -> Result<crate::dns::Settings, &'static str> {
        let next = crate::dns::Settings {
            custom: base.custom,
            nameserver: crate::dns::parse_servers(&self.dns_main.get_untracked())?,
            fallback: crate::dns::parse_servers(&self.dns_fallback.get_untracked())?,
            policy: crate::dns::parse_policy(&self.dns_policy.get_untracked())?,
            fake_ip: base.fake_ip,
        };
        next.validate()?;
        Ok(next)
    }
}
fn labeled_field(
    label: &'static str,
    value: Signal<String>,
    hint: &'static str,
) -> impl IntoElement {
    view()
        .gap(px(6.))
        .child(eyebrow_label(label))
        .child(view().flex_row().child(field(value, hint)))
}
fn dns_card(i: Inputs, s: &crate::service::Status) -> impl IntoElement {
    let saved = s.dns.clone();
    let running = s.phase == Phase::Running;
    let ready = !s.library.busy && s.phase != Phase::Starting;
    let d = &t().settings.dns;
    let mut body = view().gap_3().child(
        view()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(eyebrow_label(d.title))
            .child(semantic_badge(
                if saved.custom {
                    t().common.on
                } else {
                    t().common.off
                },
                if saved.custom { mint() } else { muted() },
            )),
    );
    body = body.child(setting_toggle(
        d.custom,
        hint(if saved.custom {
            d.custom_on
        } else {
            d.custom_off
        }),
        saved.custom,
        ready,
        {
            let saved = saved.clone();
            move || {
                if saved.custom {
                    session::send(Message::Dns(crate::dns::Settings {
                        custom: false,
                        ..saved.clone()
                    }));
                    return;
                }
                match i.edited_dns(&crate::dns::Settings {
                    custom: true,
                    ..saved.clone()
                }) {
                    Ok(next) => {
                        i.dns_error.set(String::new());
                        session::send(Message::Dns(next));
                    }
                    Err(e) => i.dns_error.set(e.into()),
                }
            }
        },
    ));
    body = body.child(metric_well(
        view()
            .gap_3()
            .child(labeled_field(
                d.main,
                i.dns_main,
                "223.5.5.5, https://dns.example/dns-query",
            ))
            .child(labeled_field(d.fallback, i.dns_fallback, d.optional))
            .child(labeled_field(
                d.policy,
                i.dns_policy,
                "+.corp.example=192.0.2.1; geosite:cn=223.5.5.5",
            )),
    ));
    if crate::dns::FAKE_IP_SUPPORTED {
        let fake = saved.fake_ip;
        let base = saved.clone();
        body = body.child(setting_toggle(
            d.fake_ip,
            hint(d.fake_ip_hint),
            fake,
            ready && saved.custom,
            move || {
                session::send(Message::Dns(crate::dns::Settings {
                    fake_ip: !fake,
                    ..base.clone()
                }))
            },
        ));
    }
    let edited = i.dns_main.get() != crate::dns::format_servers(&saved.nameserver)
        || i.dns_fallback.get() != crate::dns::format_servers(&saved.fallback)
        || i.dns_policy.get() != crate::dns::format_policy(&saved.policy);
    let error = i.dns_error.get();
    body.when(!error.is_empty(), |v| {
        v.child(super::library::danger_banner(error))
    })
    .child(
        view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(action(d.flush, running, || {
                session::send(Message::FlushDns)
            }))
            .child(view().flex_1())
            .when(edited, |v| {
                let original = saved.clone();
                let base = saved.clone();
                v.child(ghost_button(t().common.cancel, true, move || {
                    i.reset_dns(&original)
                }))
                .child(primary_action(d.save, ready, move || {
                    match i.edited_dns(&base) {
                        Ok(next) => {
                            i.dns_error.set(String::new());
                            session::send(Message::Dns(next));
                        }
                        Err(e) => i.dns_error.set(e.into()),
                    }
                }))
            }),
    )
    .when_some(s.notice.clone(), |v, n| v.child(subtle(n)))
}
#[test]
fn shortcut_hint_splits_keycap_pairs_and_preserves_fallback() {
    let (zh_pairs, zh_note) = shortcut_items(
        "Ctrl+Alt+C 打开窗口，Ctrl+Alt+P 开关系统代理，Ctrl+Alt+M 切换代理模式。Linux 桌面可能会弹窗确认或让你改键。",
    );
    assert_eq!(zh_pairs.len(), 3);
    assert_eq!(zh_pairs[0], ("Ctrl+Alt+C".into(), "打开窗口".into()));
    assert!(zh_note.is_some());

    let (en_pairs, en_note) = shortcut_items(
        "Ctrl+Alt+C opens the window, Ctrl+Alt+P toggles the system proxy, Ctrl+Alt+M switches the proxy mode. Linux desktops may ask you to confirm or pick other keys.",
    );
    assert_eq!(en_pairs.len(), 3);
    assert_eq!(
        en_pairs[2],
        ("Ctrl+Alt+M".into(), "switches the proxy mode".into())
    );
    assert!(en_note.is_some());

    let (fb_pairs, fb_note) = shortcut_items("Plain fallback sentence");
    assert!(fb_pairs.is_empty());
    assert_eq!(fb_note.as_deref(), Some("Plain fallback sentence"));
}
#[test]
fn every_language_flag_is_in_the_bundled_font() {
    let kept: Vec<_> = include_str!("../../../assets/emoji/emoji.txt")
        .lines()
        .map(|l| l.split('#').next().unwrap_or_default().trim())
        .filter(|l| !l.is_empty())
        .collect();
    let globe = language_flag(None);
    assert!(kept.contains(&globe));
    for (tag, _) in crate::i18n::languages() {
        let flag = language_flag(Some(tag));
        assert_ne!(flag, globe, "{tag} needs a flag");
        assert!(kept.contains(&flag), "{tag}: {flag} is not in emoji.txt");
    }
}

fn geo_card(i: Inputs, s: &crate::service::Status) -> impl IntoElement {
    use crate::service::GeoRequest;
    let g = &t().geo;
    let state = s.geo.clone();
    let meta = &state.meta;
    let status = if meta.updated == 0 {
        g.bundled.to_owned()
    } else {
        let (y, m, d) = crate::logs::civil((meta.updated / 86400) as i64);
        g.updated(format!("{y}-{m:02}-{d:02}"))
    };
    let (site, mmdb) = (meta.site_url.clone(), meta.mmdb_url.clone());
    let custom: Vec<String> = [&site, &mmdb]
        .into_iter()
        .filter(|u| !u.is_empty())
        .cloned()
        .collect();
    // Blank fields keep the saved sources, so a later update needn't retype them.
    let source = |typed: String, saved: &str| {
        let typed = typed.trim().to_owned();
        if typed.is_empty() {
            saved.to_owned()
        } else {
            typed
        }
    };
    view()
        .gap_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .child(view().flex_1().child(subtle(g.hint)))
                .child(semantic_badge(
                    status,
                    if meta.updated == 0 { muted() } else { accent() },
                )),
        )
        .child(metric_well(
            view()
                .gap_3()
                .child(labeled_field(g.site_url, i.geo_site, g.site_url))
                .child(labeled_field(g.mmdb_url, i.geo_mmdb, g.mmdb_url))
                .when(!custom.is_empty(), |v| {
                    v.child(
                        text(custom.join("  ·  "))
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(faint())),
                    )
                }),
        ))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(primary_action(
                    if state.busy { g.updating } else { g.update },
                    !state.busy,
                    move || {
                        session::send(Message::Geo(GeoRequest::Update {
                            site: source(i.geo_site.get_untracked(), &site),
                            mmdb: source(i.geo_mmdb.get_untracked(), &mmdb),
                        }))
                    },
                ))
                .child(ghost_button(
                    g.reset,
                    !state.busy && meta.updated != 0,
                    || session::send(Message::Geo(GeoRequest::Reset)),
                )),
        )
        .when_some(state.result, |v, r| {
            v.child(match r {
                Ok(text) => subtle(text).into_element(),
                Err(e) => super::library::danger_banner(e).into_element(),
            })
        })
}
