use super::*;

const LOG_PAGE: usize = 200;
const LOG_ICON: &str = include_str!("../../../assets/ui/scroll-text.svg");
const DOWNLOAD_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>"#;

type LogRow = (u64, &'static str, String);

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

fn level_color(level: &str) -> u32 {
    match level {
        "ERROR" => danger_color(),
        "WARN" => warn_color(),
        "DEBUG" => faint(),
        "INFO" => accent(),
        _ => muted(),
    }
}

fn level_chip(label: &'static str, active: bool, press: impl Fn() + 'static) -> impl IntoElement {
    let color = level_color(label);
    let show_dot = matches!(label, "DEBUG" | "INFO" | "WARN" | "ERROR");
    let inactive_hover = hover_fill();
    let hover_fg = ink();
    let active_bg = tone_rgba(alpha(color, 0x22), alpha(color, 0x16));
    let active_edge = tone_rgba(alpha(color, 0x46), alpha(color, 0x36));
    let clear_edge = rgba(0x00000000);
    let fg = if active {
        if show_dot { color } else { ink() }
    } else {
        muted()
    };
    button()
        .cursor_pointer()
        .on_press(press)
        .flex_row()
        .items_center()
        .gap(px(5.))
        .h(px(26.))
        .px(px(9.))
        .rounded(px(PILL_RADIUS))
        .border_1()
        .border_color(if active { active_edge } else { clear_edge })
        .when(active, |b| b.bg(active_bg))
        .text_color(rgb(fg))
        .text_size(px(11.5))
        .transition()
        .duration(MOTION_FAST)
        .when(!active, |b| {
            b.hover(move |s| s.bg(rgb(inactive_hover)).text_color(rgb(hover_fg)))
                .active(|s| s.opacity(PRESSED_OPACITY))
        })
        .when(show_dot, |b| b.child(status_dot(color, 5.5)))
        .child(text(label).number_of_lines(1).font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        }))
}

fn clear_logs(core: Option<bool>) {
    match core {
        Some(true) => session::clear_core_logs(),
        Some(false) => session::clear_events(),
        None => session::clear(),
    }
}

/// Counts every matching record in source order, but owns messages only for rows on screen.
pub(crate) fn visible_rows<'a>(
    entries: impl IntoIterator<Item = (u64, &'static str, &'a str)>,
    level: Option<&str>,
    query: &str,
    limit: usize,
) -> (usize, Vec<LogRow>) {
    let capacity = limit.min(LOG_PAGE);
    let mut rows = Vec::with_capacity(capacity);
    let mut total = 0;
    for (time, entry_level, msg) in entries {
        if level.is_some_and(|level| level != entry_level) {
            continue;
        }
        if !query.is_empty() && !msg.to_lowercase().contains(query) {
            continue;
        }
        total += 1;
        if rows.len() < limit {
            rows.push((time, entry_level, msg.to_owned()));
        }
    }
    (total, rows)
}

pub(in crate::ui) fn logs(i: Inputs) -> impl IntoElement {
    let f = i.logs;
    let core = i.log_core.get();
    let all = t().common.all;
    let levels: &[&'static str] = if core {
        &[all, "DEBUG", "INFO", "WARN", "ERROR"]
    } else {
        &[all, "INFO", "WARN", "ERROR"]
    };
    let tab = f.tab.get().min(levels.len() - 1);
    let q = f.query.get().trim().to_lowercase();

    let source = segmented_bar(
        [(t().logs.core_logs, true), (t().logs.app_events, false)]
            .into_iter()
            .map(|(label, value)| {
                segment_button(label, core == value, true, move || {
                    i.log_core.set(value);
                    f.tab.set(0);
                    f.page.set(0);
                })
                .into_element()
            })
            .collect(),
    );
    let clear_label = if core {
        t().logs.clear_core
    } else {
        t().logs.clear_events
    };

    let tier1 = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_2()
        .flex_wrap()
        .child(source)
        .child(f.search(t().logs.search))
        .child(view().w(px(1.)).h(px(20.)).bg(hairline()))
        .child(
            icon_action_btn(DOWNLOAD_ICON, true, move || export(i, core))
                .accessibility_label(t().logs.export)
                .tooltip(tip(t().logs.export)),
        )
        .child(ghost_button(clear_label, true, move || {
            f.page.set(0);
            clear_logs(Some(core));
        }));

    let mut level_bar = view().flex_row().items_center().flex_wrap().gap(px(4.));
    for (k, &label) in levels.iter().enumerate() {
        level_bar = level_bar.child(level_chip(label, k == tab, move || {
            f.tab.set(k);
            f.page.set(0);
        }));
    }

    let level = (tab != 0).then(|| levels[tab]);
    let limit = LOG_PAGE * (f.page.get() + 1);
    let (status_dot_color, retention_caption, right_picker, total, matching) = if core {
        let s = session::status();
        let chosen = s.prefs.core_log;
        let picker = segmented_bar(
            crate::logs::Level::ALL
                .into_iter()
                .map(|level| {
                    segment_button(level.label(), level == chosen, true, move || {
                        session::send(Message::Set(crate::preferences::Change::CoreLog(level)))
                    })
                    .into_element()
                })
                .collect(),
        );
        let (dot, caption) = if s.phase != Phase::Running {
            (faint(), t().logs.not_running)
        } else if chosen == crate::logs::Level::Off {
            (warn_color(), t().logs.off)
        } else {
            (mint(), t().logs.live)
        };
        let entries = session::core_logs();
        let (total, matching) = visible_rows(
            entries
                .iter()
                .map(|e| (e.time, e.level.badge(), e.text.as_str())),
            level,
            &q,
            limit,
        );
        (
            dot,
            caption,
            Some(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(t().logs.record_level)
                            .number_of_lines(1)
                            .text_size(px(TEXT_CAPTION))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(faint())),
                    )
                    .child(picker)
                    .into_element(),
            ),
            total,
            matching,
        )
    } else {
        let entries = session::events();
        let (total, matching) = visible_rows(
            entries
                .iter()
                .map(|(time, level, msg)| (*time, *level, msg.as_str())),
            level,
            &q,
            limit,
        );
        (accent(), t().logs.session, None, total, matching)
    };

    let tier2 = view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap_2()
        .child(level_bar)
        .when_some(right_picker, |v, p| v.child(p));

    let tray = toolbar_tray(
        view()
            .w_full()
            .gap_2()
            .px(px(2.))
            .py(px(2.))
            .child(tier1)
            .child(divider())
            .child(tier2),
    );

    let console_bg = tone(0x0e1014, 0xf7f8fb);
    let console_row_hover = tone_rgba(alpha(0xffffff, 0x05), alpha(0x0f172a, 0x04));

    let mut rows = view().p_2().gap(px(1.));
    let mut found = false;
    for (time, level, msg) in matching {
        found = true;
        let badge_color = level_color(level);
        let msg_color = match level {
            "DEBUG" => muted(),
            "ERROR" => tone(0xfca5a5, 0x991b1b),
            _ => ink(),
        };
        rows = rows.child(
            view()
                .flex_row()
                .items_start()
                .gap_3()
                .px_3()
                .py(px(6.))
                .rounded(px(CHIP_RADIUS))
                .transition()
                .duration(MOTION_FAST)
                .hover(move |s| s.bg(console_row_hover))
                .child(
                    text(crate::traffic::clock(time))
                        .tabular_nums()
                        .flex_shrink_0()
                        .w(px(62.))
                        .pt(px(2.))
                        .font_family("ui-monospace")
                        .text_size(px(11.5))
                        .text_color(rgb(faint())),
                )
                .child(
                    view().flex_shrink_0().w(px(58.)).items_start().child(
                        semantic_badge(level, badge_color)
                            .min_w(px(52.))
                            .justify_center(),
                    ),
                )
                .child(
                    view().flex_1().min_w(px(0.)).child(
                        text(msg)
                            .w_full()
                            .font_family("ui-monospace")
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(rgb(msg_color)),
                    ),
                ),
        );
    }

    let list = rows
        .when(!found, |v| {
            v.child(empty_state_panel(
                LOG_ICON,
                t().common.no_records,
                retention_caption,
            ))
        })
        .when(total > limit, |v| {
            v.child(view().px_2().pt_2().child(divider())).child(
                view()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px_3()
                    .py_2()
                    .child(subtle(t().common.showing(limit, total)))
                    .child(ghost_button(t().common.show_more, true, move || {
                        f.page.set(f.page.get_untracked() + 1)
                    })),
            )
        });

    let console_header = view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py(px(8.))
        .bg(inset_bg())
        .border_b_1()
        .border_b_color(hairline())
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .flex_1()
                .min_w(px(0.))
                .child(status_dot(status_dot_color, 6.5))
                .child(
                    text(retention_caption)
                        .number_of_lines(1)
                        .truncate()
                        .text_size(px(11.5))
                        .text_color(rgb(muted())),
                ),
        )
        .child(
            view().flex_shrink_0().justify_center().child(
                metric_well(
                    text(total.to_string())
                        .tabular_nums()
                        .number_of_lines(1)
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(muted())),
                )
                .px_2()
                .py(px(1.))
                .rounded(px(CHIP_RADIUS)),
            ),
        );

    view().flex_1().gap_3().child(tray).child(
        view()
            .flex_1()
            .rounded(px(CARD_RADIUS))
            .border_curve(BorderCurve::Continuous)
            .bg(rgb(console_bg))
            .border_1()
            .border_color(well_edge())
            .shadow(card_shadow())
            .overflow_hidden()
            .child(console_header)
            .child(scroll().flex_1().child(list)),
    )
}

/// Saves every line of the chosen source, ignoring the level and search filters.
fn export(i: Inputs, core: bool) {
    let text = if core {
        let entries = session::core_logs();
        crate::logs::export(
            entries
                .iter()
                .map(|e| (e.time, e.level.badge(), e.text.as_str())),
        )
    } else {
        let events = session::events();
        crate::logs::export(
            events
                .iter()
                .map(|(time, level, msg)| (*time, *level, msg.as_str())),
        )
    };
    let count = text.lines().count();
    let l = &t().logs;
    run_task(i.owner, async move {
        let Ok(Some(mut path)) = file_dialog()
            .title(l.export_title)
            .file_name("clash-lite-logs.txt")
            .filter(FileFilter::new("Text", ["txt", "log"]))
            .save_file()
            .await
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("txt");
        }
        match std::fs::write(&path, text) {
            Ok(()) => i.notify(&l.exported(count)),
            Err(_) => i.notify(l.export_failed),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_rows_counts_all_matches_but_owns_only_displayed_messages_in_order() {
        let source = [
            (50u64, "ERROR", "alpha newest"),
            (40, "INFO", "unrelated"),
            (30, "WARN", "Alpha middle"),
            (20, "DEBUG", "ALPHA oldest"),
        ];
        let entries = || {
            source
                .iter()
                .map(|(time, level, message)| (*time, *level, *message))
        };

        let (total, rows) = visible_rows(entries(), None, "alpha", 2);
        assert_eq!(total, 3);
        assert_eq!(
            rows,
            vec![
                (50, "ERROR", "alpha newest".to_owned()),
                (30, "WARN", "Alpha middle".to_owned()),
            ]
        );

        let (total, rows) = visible_rows(entries(), None, "alpha", 10);
        assert_eq!(total, 3);
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows.iter().map(|(time, _, _)| *time).collect::<Vec<_>>(),
            vec![50, 30, 20]
        );
        assert_eq!(source[0].2, "alpha newest");
    }

    #[test]
    fn visible_rows_preserves_level_filtering_and_unfiltered_order() {
        let source = [
            (80u64, "WARN", "Ärger im synthetic log"),
            (70, "INFO", "synthetic start"),
            (60, "ERROR", "synthetic failure"),
        ];
        let entries = || {
            source
                .iter()
                .map(|(time, level, message)| (*time, *level, *message))
        };

        let (total, rows) = visible_rows(entries(), Some("WARN"), "", 200);
        assert_eq!(total, 1);
        assert_eq!(rows[0].0, 80);

        let (total, rows) = visible_rows(entries(), None, "ärger", 200);
        assert_eq!(total, 1);
        assert_eq!(rows[0].2, "Ärger im synthetic log");

        let (total, rows) = visible_rows(entries(), None, "", 2);
        assert_eq!(total, 3);
        assert_eq!(
            rows.iter().map(|(time, _, _)| *time).collect::<Vec<_>>(),
            vec![80, 70]
        );
    }
}
