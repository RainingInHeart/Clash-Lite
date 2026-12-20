use super::*;
use crate::updater::{Action as Update, Package, State};

pub(super) fn update_controls() -> impl IntoElement {
    let s = session::status();
    let u = &t().update;
    let mut update = view().gap_3().child(
        view()
            .child(setting_toggle(
                u.auto_check,
                None,
                s.prefs.auto_update_check,
                true,
                || {
                    session::send(Message::Set(Change::AutoUpdateCheck(
                        !session::status().prefs.auto_update_check,
                    )))
                },
            ))
            .child(divider())
            .child(setting_row(
                u.channel,
                Some(u.channel_hint.to_owned()),
                update_channel(s.prefs.update_channel),
            )),
    );
    let status_panel = match s.update.as_ref() {
        State::Available(pkg) => metric_well(
            view()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(status_dot(accent(), 7.))
                        .child(version_transition(pkg, u.beta))
                        .child(view().flex_1())
                        .child(primary_action(u.download, true, || {
                            session::send(Message::Update(Update::Download))
                        })),
                )
                .child(subtle(u.available(&pkg.version, bytes(pkg.size)))),
        ),
        State::Downloading {
            received,
            speed,
            package,
            retries,
            port,
        } => metric_well(
            view()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(status_dot(accent(), 7.))
                                .child(version_transition(package, u.beta)),
                        )
                        .child(danger_action(u.cancel_download, true, || {
                            session::send(Message::Update(Update::Cancel))
                        })),
                )
                .child(subtle(route(*retries, *port)))
                .child(progress(*received, *speed, package)),
        ),
        State::Ready(pkg) => {
            let install_opt = installer(pkg);
            metric_well(
                view()
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(status_dot(mint(), 7.))
                            .child(version_transition(pkg, u.beta))
                            .child(semantic_badge(u.downloaded, mint())),
                    )
                    .when_some(install_opt, |v, (hint, _)| v.child(subtle(hint)))
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .when_some(install_opt, |v, (_, label)| {
                                v.child(primary_action(label, true, install))
                            })
                            .child(action(u.open_folder, true, || {
                                session::send(Message::Update(Update::Open))
                            })),
                    ),
            )
        }
        state => {
            let busy = matches!(state, State::Checking | State::Verifying(_));
            let failed = matches!(state, State::Missing(_) | State::Failed(_));
            let dot_color = match state {
                State::Checking | State::Verifying(_) => accent(),
                State::Missing(_) | State::Failed(_) => danger_color(),
                State::Current => mint(),
                _ => faint(),
            };
            let channel_badge = match s.prefs.update_channel {
                crate::preferences::UpdateChannel::Beta => semantic_badge(u.beta, warn_color()),
                crate::preferences::UpdateChannel::Stable => semantic_badge(u.stable, accent()),
            };
            let btn_label = match state {
                State::Checking => u.checking,
                State::Verifying(_) => u.verifying,
                State::Missing(_) | State::Failed(_) => u.retry,
                _ => u.check,
            };
            let status = match state {
                State::Idle | State::Checking => u.software,
                State::Empty => u.no_release,
                State::Verifying(_) => u.verify_package,
                State::Missing(_) | State::Failed(_) => u.failed,
                _ => u.latest,
            };
            metric_well(
                view()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_3()
                            .child(status_dot(dot_color, 7.))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(160.))
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        text(status)
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(ink())),
                                    )
                                    .child(semantic_badge(
                                        format!("v{}", env!("CARGO_PKG_VERSION")),
                                        muted(),
                                    ))
                                    .child(channel_badge),
                            )
                            .child(compact(btn_label, !busy, || {
                                session::send(Message::Update(Update::Check))
                            })),
                    )
                    .when(failed, |v| {
                        v.child(super::library::danger_banner(update_label(state)))
                    }),
            )
        }
    };
    update = update.child(status_panel);

    let processing = matches!(
        s.update.as_ref(),
        State::Downloading { .. } | State::Verifying(_)
    );
    let mut links = view().flex_row().flex_wrap().items_center().gap_1();
    if package(&s.update).is_some() || processing {
        links = links
            .child(ghost_button(
                if processing { u.progress } else { u.notes },
                true,
                || session::send(Message::Update(Update::Details)),
            ))
            .when(!processing, |v| {
                v.child(ghost_button(u.check, true, || {
                    session::send(Message::Update(Update::Check))
                }))
            });
    }
    update.child(
        links
            .child(ghost_button(u.releases, true, || {
                crate::commands::open_url(concat!(env!("CARGO_PKG_REPOSITORY"), "/releases"));
            }))
            .child(ghost_button(u.repository, true, || {
                crate::commands::open_url(env!("CARGO_PKG_REPOSITORY"));
            })),
    )
}
fn version_transition(pkg: &Package, beta_label: &'static str) -> View {
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(semantic_badge(
            format!("v{}", env!("CARGO_PKG_VERSION")),
            muted(),
        ))
        .child(
            text("→")
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(faint())),
        )
        .child(semantic_badge(format!("v{}", pkg.version), accent()))
        .child(semantic_badge(bytes(pkg.size), muted()))
        .when(pkg.version.contains('-'), |v| {
            v.child(semantic_badge(beta_label, warn_color()))
        })
}
fn package(state: &State) -> Option<&Package> {
    match state {
        State::Available(pkg) | State::Ready(pkg) | State::Downloading { package: pkg, .. } => {
            Some(pkg)
        }
        _ => None,
    }
}
fn route(retries: u8, port: Option<u16>) -> String {
    let u = &t().update;
    let route = port.map_or_else(
        || u.default_route.to_owned(),
        |p| format!("Clash Lite · 127.0.0.1:{p}"),
    );
    if retries > 0 {
        u.reconnected(route, retries)
    } else {
        route
    }
}
fn progress(received: u64, speed: Option<u64>, package: &Package) -> impl IntoElement {
    let percent = (received as f32 / package.size.max(1) as f32).clamp(0., 1.);
    view()
        .gap_2()
        .child(
            view()
                .h(px(6.))
                .w_full()
                .rounded(px(PILL_RADIUS))
                .bg(tone_rgba(alpha(0x000000, 0x4a), alpha(0x0f172a, 0x10)))
                .overflow_hidden()
                .child(
                    view()
                        .w(relative(percent))
                        .h(px(6.))
                        .rounded(px(PILL_RADIUS))
                        .bg(rgb(accent())),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(format!(
                        "{:.1}%  ·  {} / {}",
                        percent * 100.,
                        bytes(received),
                        bytes(package.size),
                    ))
                    .tabular_nums()
                    .text_size(px(TEXT_CAPTION))
                    .text_color(rgb(muted())),
                )
                .child(
                    text(format!("{}/s", bytes(speed.unwrap_or_default())))
                        .tabular_nums()
                        .text_size(px(TEXT_CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(accent())),
                ),
        )
}
/// The hint and button label for handing a downloaded package to the system installer.
fn installer(pkg: &Package) -> Option<(&'static str, &'static str)> {
    let u = &t().update;
    if !pkg.installer {
        None
    } else if cfg!(windows) {
        Some((u.install_hint, u.install))
    } else if cfg!(target_os = "macos") {
        Some((u.dmg_hint, u.open_dmg))
    } else if cfg!(target_os = "linux") {
        Some(if pkg.appimage() {
            (u.appimage_hint, u.launch)
        } else {
            (u.linux_hint, u.install)
        })
    } else {
        None
    }
}
fn install() {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    session::send(Message::Update(Update::Install));
}
fn update_channel(channel: crate::preferences::UpdateChannel) -> impl IntoElement {
    use crate::preferences::UpdateChannel;
    let u = &t().update;
    let label = move || {
        match channel {
            UpdateChannel::Beta => u.beta,
            UpdateChannel::Stable => u.stable,
        }
        .to_owned()
    };
    view().flex_row().child(
        dropdown(label)
            .items(vec![
                nsh_base::SelectItem::new("stable", u.stable),
                nsh_base::SelectItem::new("beta", u.beta),
            ])
            .value(Some(SharedString::from(match channel {
                UpdateChannel::Beta => "beta",
                UpdateChannel::Stable => "stable",
            })))
            .on_change(|value: &Option<SharedString>| {
                let next = match value.as_deref() {
                    Some("beta") => UpdateChannel::Beta,
                    _ => UpdateChannel::Stable,
                };
                session::send(Message::Set(Change::UpdateChannel(next)));
            }),
    )
}
/// Our release notes end almost every item with this; only platform-specific notes keep theirs.
const EVERY_PLATFORM: [&str; 2] = ["适用于 Windows 和 Linux。", "Applies to Windows and Linux."]; // l10n: data

/// Splits release notes into (title, detail) items; the updater already turned `**title**：` into `title：`.
fn note_items(notes: &str) -> Vec<(Option<&str>, &str)> {
    notes
        .lines()
        .map(str::trim)
        .filter_map(|line| {
            let plain = line.trim_start_matches(|c: char| c.is_ascii_digit());
            let line = plain
                .strip_prefix(". ")
                .or_else(|| plain.strip_prefix("、"))
                .unwrap_or(line);
            let line = ["- ", "• ", "* "]
                .iter()
                .find_map(|p| line.strip_prefix(p))
                .unwrap_or(line);
            let (title, detail) = match line.split_once('：') {
                Some((title, detail)) if title.chars().count() <= 24 => {
                    (Some(title.trim()), detail.trim())
                }
                _ => (None, line),
            };
            let detail = EVERY_PLATFORM
                .iter()
                .find_map(|s| detail.strip_suffix(s))
                .unwrap_or(detail)
                .trim_end();
            (title.is_some() || !detail.is_empty()).then_some((title, detail))
        })
        .collect()
}
fn release_notes(notes: &str) -> impl IntoElement {
    let mut list = view();
    for (n, (heading, detail)) in note_items(notes).into_iter().enumerate() {
        if n > 0 {
            list = list.child(divider());
        }
        list = list.child(
            view()
                .py(px(10.))
                .gap_1()
                .when_some(heading, |v, h| {
                    v.child(
                        text(h.to_owned())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(TEXT_BODY)),
                    )
                })
                .when(!detail.is_empty(), |v| v.child(subtle(detail.to_owned()))),
        );
    }
    list
}
pub(in crate::ui) fn update_dialog() -> impl IntoElement {
    let s = session::status();
    let close = || session::send(Message::Update(Update::Dismiss));
    let u = &t().update;
    if s.update_confirm
        && let State::Ready(pkg) = s.update.as_ref()
    {
        let installs =
            pkg.installer && cfg!(any(windows, target_os = "macos", target_os = "linux"));
        return modal_shell(
            370.,
            None,
            true,
            close,
            view()
                .gap_3()
                .child(title(if installs {
                    u.confirm_install
                } else {
                    u.downloaded
                }))
                .child(metric_well(subtle(if installs {
                    if cfg!(windows) {
                        u.windows_confirm
                    } else if cfg!(target_os = "linux") {
                        if pkg.appimage() {
                            u.appimage_hint
                        } else {
                            u.linux_hint
                        }
                    } else {
                        u.mac_confirm
                    }
                } else {
                    u.open_confirm
                })))
                .child(dialog_footer(vec![
                    action(t().common.cancel, true, close).into_element(),
                    primary_action(t().common.confirm, true, move || {
                        if installs {
                            install();
                            return;
                        }
                        session::send(Message::Update(Update::Open))
                    })
                    .into_element(),
                ])),
        )
        .into_element();
    }
    let pkg = package(&s.update);
    let failed = matches!(s.update.as_ref(), State::Missing(_) | State::Failed(_));
    let header = view()
        .gap_2()
        .child(title(if pkg.is_some() { u.found } else { u.title }))
        .child(match pkg {
            Some(pkg) => version_transition(pkg, u.beta).into_element(),
            None if failed => super::library::danger_banner(update_label(&s.update)).into_element(),
            None => subtle(update_label(&s.update)).into_element(),
        });
    let notes = pkg.map(|p| p.notes.trim()).filter(|n| !n.is_empty());
    let status = match s.update.as_ref() {
        State::Downloading {
            received,
            speed,
            package,
            retries,
            port,
        } => Some(
            metric_well(
                view()
                    .gap_2()
                    .child(subtle(route(*retries, *port)))
                    .child(progress(*received, *speed, package)),
            )
            .into_element(),
        ),
        State::Ready(pkg) => installer(pkg).map(|(hint, _)| {
            metric_well(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(status_dot(mint(), 7.))
                    .child(view().flex_1().child(subtle(hint))),
            )
            .into_element()
        }),
        _ => None,
    };
    let buttons = match s.update.as_ref() {
        State::Available(_) => vec![
            action(u.later, true, close).into_element(),
            primary_action(u.download, true, || {
                session::send(Message::Update(Update::Download))
            })
            .into_element(),
        ],
        State::Downloading { .. } => vec![
            action(u.cancel_download, true, || {
                session::send(Message::Update(Update::Cancel))
            })
            .into_element(),
            primary_action(u.background, true, close).into_element(),
        ],
        State::Verifying(_) => vec![action(u.background, true, close).into_element()],
        State::Ready(pkg) => {
            let mut buttons = vec![
                action(u.later, true, close).into_element(),
                action(u.open_folder, true, || {
                    session::send(Message::Update(Update::Open))
                })
                .into_element(),
            ];
            if let Some((_, label)) = installer(pkg) {
                buttons.push(primary_action(label, true, install).into_element());
            }
            buttons
        }
        State::Missing(_) | State::Failed(_) => vec![
            action(t().common.close, true, close).into_element(),
            primary_action(u.retry, true, || {
                session::send(Message::Update(Update::Check))
            })
            .into_element(),
        ],
        _ => vec![action(t().common.close, true, close).into_element()],
    };
    modal_shell(
        520.,
        None,
        true,
        close,
        view()
            .gap_3()
            .flex_shrink(1.)
            .child(header)
            .when_some(notes, |v, notes| {
                v.child(
                    view()
                        .gap(px(6.))
                        .flex_shrink(1.)
                        .min_h(px(0.))
                        .child(eyebrow_label(u.notes))
                        .child(
                            scroll()
                                .test_id("update-details")
                                .flex_shrink(1.)
                                .min_h(px(0.))
                                .scrollbar(true)
                                .rounded(px(SUBCARD_RADIUS))
                                .border_curve(BorderCurve::Continuous)
                                .bg(inset_bg())
                                .border_1()
                                .border_color(well_edge())
                                .px_3()
                                .child(release_notes(notes)),
                        ),
                )
            })
            .when_some(status, |v, status| v.child(status))
            .child(dialog_footer(buttons)),
    )
    .into_element()
}
#[test]
fn release_notes_split_into_titled_items() {
    assert_eq!(
        note_items(
            "1. 重启：自动重启。适用于 Windows 和 Linux。\n\n- 新功能\n2. 托盘：仅适用于 Linux。"
        ),
        [
            (Some("重启"), "自动重启。"),
            (None, "新功能"),
            (Some("托盘"), "仅适用于 Linux。"),
        ]
    );
    assert_eq!(
        note_items("Faster：quicker checks. Applies to Windows and Linux."),
        [(Some("Faster"), "quicker checks.")]
    );
}
fn update_label(state: &State) -> String {
    use State::*;
    let u = &t().update_state;
    match state {
        Idle => u.idle.into(),
        Checking => u.checking.into(),
        Empty | Current => u.current.into(),
        Missing(version) => u.missing(version),
        Failed(err) => err.clone(),
        Available(pkg) => u.available(&pkg.version),
        Downloading {
            received, package, ..
        } => u.downloading(&package.version, received),
        Verifying(_) => u.verifying.into(),
        Ready(pkg) => u.ready(&pkg.version),
    }
}
