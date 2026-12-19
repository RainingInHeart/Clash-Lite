use super::*;
const LOG_PAGE: usize = 200;
fn clear_logs(core: Option<bool>) {
    match core {
        Some(true) => session::clear_core_logs(),
        Some(false) => session::clear_events(),
        None => session::clear(),
    }
}
pub(in crate::ui) fn logs(i: Inputs) -> impl IntoElement {
    let f = i.logs;
    let core = i.log_core.get();
    let all = t().common.all;
    let levels: &[&str] = if core {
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
    let mut controls = view().gap_3().child(
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .flex_wrap()
            .child(source)
            .child(f.tabs(levels))
            .child(f.search(t().logs.search))
            .child(compact(t().logs.export, true, move || export(i, core)))
            .child(compact(clear_label, true, move || {
                f.page.set(0);
                clear_logs(Some(core));
            })),
    );
    let entries: Vec<(u64, &'static str, String)> = if core {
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
        controls = controls.child(divider()).child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .flex_wrap()
                .child(subtle(t().logs.record_level))
                .child(picker)
                .child(subtle(if s.phase != Phase::Running {
                    t().logs.not_running
                } else if chosen == crate::logs::Level::Off {
                    t().logs.off
                } else {
                    t().logs.live
                })),
        );
        session::core_logs()
            .into_iter()
            .map(|e| (e.time, e.level.badge(), e.text))
            .collect()
    } else {
        controls = controls.child(subtle(t().logs.session));
        session::events()
    };
    let matching: Vec<_> = entries
        .into_iter()
        .filter(|(_, level, msg)| {
            (tab == 0 || levels[tab] == *level) && (q.is_empty() || msg.to_lowercase().contains(&q))
        })
        .collect();
    let total = matching.len();
    let limit = LOG_PAGE * (f.page.get() + 1);
    let mut rows = view().px_4().py_2();
    let mut found = false;
    for (time, level, msg) in matching.into_iter().take(limit) {
        if found {
            rows = rows.child(divider());
        }
        found = true;
        let level_color = match level {
            "ERROR" => danger_color(),
            "WARN" => warn_color(),
            "DEBUG" => muted(),
            _ => accent(),
        };
        rows = rows.child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .py(px(7.))
                .child(
                    text(crate::traffic::clock(time))
                        .tabular_nums()
                        .w(px(64.))
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(muted())),
                )
                .child(
                    view().w(px(52.)).child(
                        text(level)
                            .text_size(px(TEXT_SMALL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(level_color)),
                    ),
                )
                .child(text(msg).flex_1().text_size(px(TEXT_SMALL))),
        );
    }
    let list = rows
        .when(!found, |v| {
            v.child(blank_state(Page::Logs, t().common.no_records))
        })
        .when(total > limit, |v| {
            v.child(divider()).child(
                view()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .pt_2()
                    .child(subtle(t().common.showing(limit, total)))
                    .child(compact(t().common.show_more, true, move || {
                        f.page.set(f.page.get_untracked() + 1)
                    })),
            )
        });
    view().flex_1().gap_4().child(toolbar(controls)).child(
        view()
            .flex_1()
            .rounded(px(CARD_RADIUS))
            .border_curve(BorderCurve::Continuous)
            .bg(rgb(surface()))
            .border_1()
            .border_color(card_edge())
            .shadow(card_shadow())
            .overflow_hidden()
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
