use super::*;
use crate::connections::Flow;

const LINK_ICON: &str = include_str!("../../../assets/ui/link.svg");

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

fn protocol_color(network: &str) -> u32 {
    if network.eq_ignore_ascii_case("TCP") {
        accent()
    } else if network.eq_ignore_ascii_case("UDP") {
        upload_tint()
    } else {
        muted()
    }
}

fn chain_color(chain: &str) -> u32 {
    let upper = chain.to_ascii_uppercase();
    if upper == "DIRECT" || upper.starts_with("DIRECT") {
        mint()
    } else if upper == "REJECT" || upper.starts_with("REJECT") {
        danger_color()
    } else {
        ink()
    }
}

fn metric(flow: &Flow, index: usize) -> u64 {
    match index {
        1 => flow.down,
        2 => flow.up,
        3 => flow.download_rate.unwrap_or_default(),
        4 => flow.upload_rate.unwrap_or_default(),
        _ => 0,
    }
}

fn matches_flow(flow: &Flow, q: &str) -> bool {
    [&flow.process, &flow.host, &flow.ip, &flow.chain, &flow.rule]
        .iter()
        .any(|v| v.to_lowercase().contains(q))
}

fn telemetry_cell(label: &str, dot_color: u32, value: AnyElement) -> View {
    view()
        .flex_1()
        .min_w(px(0.))
        .px_3()
        .gap(px(4.))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.))
                .child(status_dot(dot_color, 6.5))
                .child(
                    text(label.to_owned())
                        .number_of_lines(1)
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(muted())),
                ),
        )
        .child(value)
}

pub(in crate::ui) fn links(i: Inputs, page: Signal<Page>) -> impl IntoElement {
    let f = i.links;
    let running = session::status().phase == Phase::Running;
    let paused = signal(session::PAUSED.load(std::sync::atomic::Ordering::Relaxed));
    let tier = i.links_tier.get();
    let wide = tier & 1 != 0;
    let process_width = if tier & 2 != 0 { 100. } else { 138. };
    let metric_width = if wide { 88. } else { 82. };
    let counts = signal((0usize, 0usize));
    let closing_all = signal(false);
    let upload_color = upload_tint();
    let row_hover = tone(0x1e212a, 0xf4f6fa);
    let close_danger_fg = danger_color();
    let close_danger_bg = danger_soft();

    let tools = toolbar_tray(
        view()
            .w_full()
            .flex_row()
            .items_center()
            .gap_2()
            .flex_wrap()
            .child(f.search(t().links.search))
            .child(view().w(px(1.)).h(px(20.)).bg(hairline()))
            .child(dynamic(move || {
                let current = paused.get();
                let label = if current {
                    t().links.resume
                } else {
                    t().links.pause
                };
                let press = move || {
                    session::PAUSED.store(!current, std::sync::atomic::Ordering::Relaxed);
                    paused.set(!current);
                    if current {
                        i.link_rate.set(session::rate());
                        refresh(Page::Links)
                    }
                };
                if current {
                    primary_action(label, running, press).into_element()
                } else {
                    ghost_button(label, running, press).into_element()
                }
            }))
            .child(dynamic(move || {
                if closing_all.get() {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(ghost_button(t().common.cancel, true, move || {
                            closing_all.set(false)
                        }))
                        .child(danger_action(
                            t().links.confirm_close_all,
                            running,
                            move || {
                                closing_all.set(false);
                                session::send(Message::CloseConnections(None));
                            },
                        ))
                } else {
                    let fg = muted();
                    view().child(
                        button()
                            .disabled(!running)
                            .on_press(move || closing_all.set(true))
                            .px(px(10.))
                            .h(px(BTN_H - 2.))
                            .items_center()
                            .justify_center()
                            .rounded(px(CONTROL_RADIUS - 1.))
                            .border_curve(BorderCurve::Continuous)
                            .text_color(rgb(fg))
                            .text_size(px(TEXT_SMALL))
                            .transition()
                            .duration(MOTION_FAST)
                            .when(running, |b| {
                                b.cursor_pointer()
                                    .hover(move |s| {
                                        s.bg(rgb(close_danger_bg)).text_color(rgb(close_danger_fg))
                                    })
                                    .active(|s| s.opacity(PRESSED_OPACITY))
                            })
                            .when(!running, |b| b.opacity(DISABLED_OPACITY))
                            .child(
                                text(t().links.close_all)
                                    .number_of_lines(1)
                                    .font_weight(FontWeight::MEDIUM),
                            ),
                    )
                }
            })),
    );

    let summary = dynamic(move || {
        let l = &t().links;
        let (shown, total) = counts.get();
        let filtered = !f.query.get().trim().is_empty();
        let rate = i.link_rate.get();
        let speed_val = |v: Option<u64>, icon: &'static str, tint: u32| -> AnyElement {
            let active = v.is_some_and(|n| n > 0);
            let color = if active { tint } else { faint() };
            let label = v.map_or("—".into(), |n| format!("{}/s", bytes(n)));
            view()
                .flex_row()
                .items_center()
                .gap(px(5.))
                .when(active, |el| el.child(symbol(icon, 13., tint)))
                .child(
                    text(label)
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_size(px(18.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(color)),
                )
                .into_element()
        };
        let count_val: AnyElement = if filtered {
            view()
                .flex_row()
                .items_baseline()
                .gap(px(4.))
                .child(
                    text(shown.to_string())
                        .tabular_nums()
                        .text_size(px(18.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(ink())),
                )
                .child(
                    text(format!("/ {total}"))
                        .tabular_nums()
                        .text_size(px(TEXT_SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(muted())),
                )
                .into_element()
        } else {
            text(total.to_string())
                .tabular_nums()
                .number_of_lines(1)
                .text_size(px(18.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(ink()))
                .into_element()
        };
        let dot_active = if !running {
            faint()
        } else if paused.get() {
            warn_color()
        } else {
            mint()
        };
        metric_well(
            view()
                .flex_row()
                .items_center()
                .py(px(2.))
                .child(telemetry_cell(
                    if filtered { l.matched } else { l.active },
                    dot_active,
                    count_val,
                ))
                .child(view().w(px(1.)).h(px(34.)).bg(hairline()))
                .child(telemetry_cell(
                    l.down_speed,
                    accent(),
                    speed_val(rate.as_ref().map(|r| r.down), ARROW_DOWN, accent()),
                ))
                .child(view().w(px(1.)).h(px(34.)).bg(hairline()))
                .child(telemetry_cell(
                    l.up_speed,
                    upload_color,
                    speed_val(rate.as_ref().map(|r| r.up), ARROW_UP, upload_color),
                )),
        )
    });

    let table_ref = element_ref();
    let details = i.flow_detail.get().map(|flow| {
        let close = move || i.flow_detail.set(None);
        modal_shell(
            580.,
            None,
            true,
            close,
            flow_detail(i, page, running, &flow, close),
        )
    });

    view()
        .flex_1()
        .gap_3()
        .when_some(details, |v, popup| v.child(popup))
        .child(view().gap_3().child(tools).child(summary))
        .child(dynamic(move || {
            let q = f.query.get().trim().to_lowercase();
            let (order, desc) = i.sort.get();
            let data = signal_with(
                (Vec::<std::sync::Arc<Flow>>::new(), None::<String>, 0usize),
                nsh_core::element::reactive::SignalEquals::Never,
            );
            let filter = q.clone();
            effect(move || {
                let _ = i.flow_rev.get();
                let q = &filter;
                let (flows, error) = session::flows();
                let mut flows = flows.as_ref().clone();
                let total = flows.len();
                if !q.is_empty() {
                    flows.retain(|flow| matches_flow(flow, q));
                }
                if order != 0 {
                    flows.sort_by_key(|v| metric(v, order));
                    if desc {
                        flows.reverse();
                    }
                }
                counts.set((flows.len(), total));
                data.set((flows, error, total));
            });
            let head_label = |name: &'static str| {
                text(name)
                    .number_of_lines(1)
                    .text_size(px(TEXT_CAPTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .letter_spacing(px(0.2))
                    .text_color(rgb(muted()))
            };
            let header = |k: usize, name: &'static str| {
                let arrow = if desc { ARROW_DOWN } else { ARROW_UP };
                let active = k == order;
                let hover_fg = if active { accent() } else { ink() };
                button()
                    .cursor_pointer()
                    .w(px(metric_width))
                    .items_end()
                    .justify_center()
                    .min_h(px(22.))
                    .text_color(rgb(if active { accent() } else { muted() }))
                    .transition()
                    .duration(MOTION_FAST)
                    .hover(move |s| s.text_color(rgb(hover_fg)))
                    .on_press(move || {
                        i.sort.set(next_sort((order, desc), k));
                        table_ref.scroll_to_index(0, Percentage(0.), px(0.), false);
                    })
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                text(name)
                                    .number_of_lines(1)
                                    .text_size(px(TEXT_CAPTION))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .letter_spacing(px(0.2)),
                            )
                            .when(active, |v| v.child(symbol(arrow, 12., accent()))),
                    )
            };
            let l = &t().links;
            let mut head = view()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .bg(rgb(surface_alt()))
                .border_b_1()
                .border_b_color(hairline())
                .h(px(36.))
                .child(view().w(px(process_width)).child(head_label(l.process)))
                .child(view().flex_1().child(head_label(l.host)))
                .child(view().flex_1().child(head_label(if wide {
                    l.chain
                } else {
                    l.chain_rule
                })));
            if wide {
                head = head
                    .child(view().flex_1().child(head_label(l.rule)))
                    .child(header(1, l.download))
                    .child(header(2, l.upload));
            }
            head = head
                .child(header(3, if wide { l.down_speed } else { l.down }))
                .child(header(4, if wide { l.up_speed } else { l.up }))
                .child(view().w(px(24.)));
            let table = view()
                .flex_1()
                .border_1()
                .border_color(card_edge())
                .border_t_color(card_top_edge())
                .rounded(px(CARD_RADIUS))
                .border_curve(BorderCurve::Continuous)
                .bg(rgb(surface()))
                .shadow(card_shadow())
                .overflow_hidden()
                .child(head);
            let message = dynamic(move || {
                data.with(|(flows, error, total)| {
                    let mut message = view();
                    if !running || flows.is_empty() {
                        let (headline, detail) = if !running {
                            (t().links.not_running.to_owned(), String::new())
                        } else if let Some(e) = error.as_deref() {
                            (e.to_owned(), String::new())
                        } else if *total > 0 {
                            (t().links.no_match.to_owned(), String::new())
                        } else {
                            (t().links.none.to_owned(), String::new())
                        };
                        message = message
                            .absolute()
                            .inset_0()
                            .items_center()
                            .justify_center()
                            .child(empty_state_panel(LINK_ICON, headline, detail));
                    }
                    message
                })
            });
            let mut body = view().flex_1();
            let count = move || data.with(|d| d.0.len());
            if running {
                let rows = nsh_core::element::list(count, move |at| {
                    dynamic(move || {
                        let Some(flow) = data.with(|d| d.0.get(at.index()).cloned()) else {
                            return view();
                        };
                        let proc = flow.process.clone();
                        let context = proc.clone();
                        let open_route = move || {
                            if !context.is_empty() {
                                i.edit_app(&context);
                                navigate(page, Page::Rules);
                            }
                        };
                        let cell = |s: &str| {
                            text(s.to_string())
                                .number_of_lines(1)
                                .text_size(px(TEXT_CAPTION))
                        };
                        let rate_cell = |r: Option<u64>, tint: u32| {
                            let active = r.is_some_and(|v| v > 0);
                            let label = r
                                .filter(|v| *v > 0)
                                .map_or("—".into(), |v| format!("{}/s", bytes(v)));
                            view().w(px(metric_width)).items_end().child(
                                text(label)
                                    .number_of_lines(1)
                                    .tabular_nums()
                                    .text_size(px(TEXT_CAPTION))
                                    .font_weight(if active {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(rgb(if active { tint } else { faint() })),
                            )
                        };
                        let byte_cell = |val: u64, color: u32| {
                            view().w(px(metric_width)).items_end().child(
                                text(bytes(val))
                                    .number_of_lines(1)
                                    .tabular_nums()
                                    .text_size(px(TEXT_CAPTION))
                                    .text_color(rgb(color)),
                            )
                        };
                        let proto = flow.network.trim();
                        let proto_label = if proto.is_empty() {
                            "—".to_owned()
                        } else {
                            proto.to_ascii_uppercase()
                        };
                        let detail_flow = flow.clone();
                        let mut cells = button()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .accessibility_label(t().links.open_detail)
                            .on_press(move || i.flow_detail.set(Some(detail_flow.clone())))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .w(px(process_width))
                                    .child(icons::mark(i, &proc, &flow.path, "", 19.))
                                    .child(
                                        cell(if proc.is_empty() { "—" } else { &proc })
                                            .flex_1()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(if proc.is_empty() {
                                                faint()
                                            } else {
                                                ink()
                                            })),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .gap(px(2.))
                                    .when(wide, |v| v.flex_row().items_center().gap(px(6.)))
                                    .child(
                                        cell(&flow.host)
                                            .when(wide, |t| t.flex_1().min_w(px(0.)))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(ink())),
                                    )
                                    .child(inline_badge(proto_label, protocol_color(proto))),
                            )
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .gap(px(2.))
                                    .child(
                                        cell(&flow.chain)
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(chain_color(&flow.chain))),
                                    )
                                    .when(!wide, |v| {
                                        v.child(
                                            cell(if flow.rule.is_empty() {
                                                "—"
                                            } else {
                                                &flow.rule
                                            })
                                            .text_color(rgb(faint())),
                                        )
                                    }),
                            );
                        if wide {
                            cells = cells
                                .child(
                                    view().flex_1().min_w(px(0.)).child(
                                        cell(if flow.rule.is_empty() {
                                            "—"
                                        } else {
                                            &flow.rule
                                        })
                                        .text_color(rgb(muted())),
                                    ),
                                )
                                .child(byte_cell(flow.down, ink()))
                                .child(byte_cell(flow.up, ink()));
                        }
                        cells = cells
                            .child(
                                view()
                                    .gap(px(2.))
                                    .child(rate_cell(flow.download_rate, accent()))
                                    .when(!wide, |v| v.child(byte_cell(flow.down, muted()))),
                            )
                            .child(
                                view()
                                    .gap(px(2.))
                                    .child(rate_cell(flow.upload_rate, upload_color))
                                    .when(!wide, |v| v.child(byte_cell(flow.up, muted()))),
                            );
                        let id = flow.id.clone();
                        let row = view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .h(px(if wide { 41. } else { 54. }))
                            .transition()
                            .duration(MOTION_FAST)
                            .hover(move |v| v.bg(rgb(row_hover)))
                            .on_context_menu(move |_: &nsh_core::element::ContextMenuEvent| {
                                open_route()
                            })
                            .child(cells)
                            .child(
                                button()
                                    .cursor_pointer()
                                    .w(px(24.))
                                    .h(px(24.))
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(CHIP_RADIUS))
                                    .text_color(rgb(faint()))
                                    .tooltip(tip(t().links.close))
                                    .transition()
                                    .duration(MOTION_FAST)
                                    .hover(move |v| {
                                        v.bg(rgb(close_danger_bg)).text_color(rgb(close_danger_fg))
                                    })
                                    .active(|v| v.opacity(PRESSED_OPACITY))
                                    .accessibility_label(t().links.close)
                                    .disabled(id.is_empty())
                                    .on_press(move || {
                                        session::send(Message::CloseConnections(Some(id.clone())))
                                    })
                                    .child(
                                        svg(nsh_core::element::ImageSrc::svg_markup(WIN_CLOSE))
                                            .w(px(13.))
                                            .h(px(13.)),
                                    ),
                            );
                        view().child(divider()).child(row)
                    })
                })
                .element_ref(&table_ref)
                .scrollbar(true)
                .w_full()
                .flex_1();
                body = body.child(rows);
            }
            table.child(body.child(message))
        }))
}

fn detail_row(label: &str, value: String, mono: bool, divided: bool) -> View {
    view().gap_2().when(divided, |v| v.child(divider())).child(
        view()
            .flex_row()
            .items_start()
            .justify_between()
            .gap_4()
            .child(
                text(label.to_owned())
                    .flex_shrink_0()
                    .w(px(88.))
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(muted())),
            )
            .child(
                text(value)
                    .flex_1()
                    .min_w(px(0.))
                    .text_right()
                    .tabular_nums()
                    .when(mono, |t| t.font_family("ui-monospace"))
                    .text_size(px(if mono { 12. } else { TEXT_SMALL }))
                    .text_color(rgb(ink())),
            ),
    )
}

/// Every field the core reports for one connection, as it was when opened.
fn flow_detail<F: Fn() + Copy + 'static>(
    i: Inputs,
    page: Signal<Page>,
    running: bool,
    flow: &Flow,
    close: F,
) -> impl IntoElement + use<F> {
    let l = &t().links;
    let or_dash = |s: &str| {
        if s.is_empty() {
            "—".to_owned()
        } else {
            s.to_owned()
        }
    };
    let inbound = [flow.inbound.as_str(), flow.network.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let proto = flow.network.trim();
    let id = flow.id.clone();
    let proc = flow.process.clone();
    let can_route = !proc.is_empty();
    let upload_color = upload_tint();
    let dest_color = chain_color(&flow.chain);
    let dest_badge_color = if dest_color == ink() {
        accent()
    } else {
        dest_color
    };

    let header = view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            view()
                .w(px(38.))
                .h(px(38.))
                .rounded(px(11.))
                .border_curve(BorderCurve::Continuous)
                .bg(inset_bg())
                .border_1()
                .border_color(hairline())
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .child(icons::mark(i, &flow.process, &flow.path, "", 22.)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .gap(px(2.))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(title(l.detail_title))
                        .when(!proto.is_empty(), |v| {
                            v.child(inline_badge(
                                proto.to_ascii_uppercase(),
                                protocol_color(proto),
                            ))
                        }),
                )
                .child(
                    text(or_dash(&flow.host))
                        .number_of_lines(1)
                        .truncate()
                        .font_family("ui-monospace")
                        .text_size(px(12.))
                        .text_color(rgb(muted())),
                ),
        );

    let traffic_summary = metric_well(
        view()
            .flex_row()
            .items_center()
            .child(telemetry_cell(
                l.download,
                accent(),
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(5.))
                    .child(symbol(ARROW_DOWN, 13., accent()))
                    .child(
                        text(bytes(flow.down))
                            .tabular_nums()
                            .text_size(px(17.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(ink())),
                    )
                    .into_element(),
            ))
            .child(view().w(px(1.)).h(px(32.)).bg(hairline()))
            .child(telemetry_cell(
                l.upload,
                upload_color,
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(5.))
                    .child(symbol(ARROW_UP, 13., upload_color))
                    .child(
                        text(bytes(flow.up))
                            .tabular_nums()
                            .text_size(px(17.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(ink())),
                    )
                    .into_element(),
            )),
    );

    let chain_section = view()
        .gap_2()
        .child(eyebrow_label(l.chain_rule))
        .child(metric_well(
            view()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            text(l.chain)
                                .text_size(px(TEXT_SMALL))
                                .text_color(rgb(muted())),
                        )
                        .child(inline_badge(or_dash(&flow.chain), dest_badge_color)),
                )
                .child(divider())
                .child(detail_row(l.rule, or_dash(&flow.rule), true, false)),
        ));

    let endpoint_section = view()
        .gap_2()
        .child(eyebrow_label(l.host))
        .child(metric_well(
            view()
                .gap_2()
                .child(detail_row(l.host, or_dash(&flow.host), true, false))
                .child(detail_row(l.ip, or_dash(&flow.ip), true, true))
                .child(detail_row(l.source, or_dash(&flow.source), true, true))
                .child(detail_row(l.inbound, or_dash(&inbound), false, true))
                .child(detail_row(l.started, or_dash(&flow.start), true, true)),
        ));

    let process_section = view()
        .gap_2()
        .child(eyebrow_label(l.process))
        .child(metric_well(
            view()
                .gap_2()
                .child(detail_row(l.process, or_dash(&flow.process), false, false))
                .child(detail_row(l.path, or_dash(&flow.path), true, true)),
        ));

    let details = view()
        .gap_3()
        .child(traffic_summary)
        .child(chain_section)
        .child(endpoint_section)
        .child(process_section);

    view()
        .gap_3()
        .child(header)
        .child(scroll().child(details))
        .child(dialog_footer(vec![
            ghost_button(t().common.close, true, close).into_element(),
            danger_action(l.close, running && !id.is_empty(), move || {
                session::send(Message::CloseConnections(Some(id.clone())));
                close();
            })
            .into_element(),
            primary_action(l.route_process, can_route, move || {
                if !proc.is_empty() {
                    close();
                    i.edit_app(&proc);
                    navigate(page, Page::Rules);
                }
            })
            .into_element(),
        ]))
}

/// A header cycles through descending, ascending and the core's own order.
fn next_sort((order, desc): (usize, bool), key: usize) -> (usize, bool) {
    if order != key {
        (key, true)
    } else if desc {
        (key, false)
    } else {
        (0, true)
    }
}

#[test]
fn sort_header_returns_to_original_order() {
    let first = next_sort((0, true), 2);
    assert_eq!(first, (2, true));
    let second = next_sort(first, 2);
    assert_eq!(second, (2, false));
    assert_eq!(next_sort(second, 2), (0, true));
    assert_eq!(next_sort(second, 3), (3, true));
}

#[test]
fn flow_filters_and_sort_values() {
    let f = Flow {
        host: "Example.org:443".into(),
        process: "Browser.exe".into(),
        ip: "192.0.2.10".into(),
        down: 2048,
        upload_rate: Some(25),
        ..Default::default()
    };
    for q in ["example", "browser", "192.0.2"] {
        assert!(matches_flow(&f, q));
    }
    assert_eq!(metric(&f, 1), 2048);
    assert_eq!(metric(&f, 4), 25);
}
