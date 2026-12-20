use super::*;

const ICON_ARCHIVE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 5v14c0 1.66 4.03 3 9 3s9-1.34 9-3V5"/><path d="M3 12c0 1.66 4.03 3 9 3s9-1.34 9-3"/></svg>"#;

pub(in crate::ui::pages) fn backup_controls(i: Inputs, ready: bool) -> View {
    let links = i.files.links;
    let restore = i.files.restore;
    let b = &t().files.backup;
    view()
        .gap_3()
        .child(setting_switch(b.links, links.get(), ready, move || {
            links.set(!links.get_untracked())
        }))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(action(b.export, ready, move || {
                    let links = links.get_untracked();
                    run_task(i.owner, async move {
                        if let Ok(Some(mut path)) = file_dialog()
                            .title(b.export_title)
                            .file_name("clash-lite-backup.json")
                            .filter(FileFilter::new("JSON", ["json"]))
                            .save_file()
                            .await
                        {
                            if path.extension().is_none() {
                                path.set_extension("json");
                            }
                            session::send(Message::Backup { path, links });
                        }
                    });
                }))
                .child(action(b.restore, ready, move || {
                    run_task(i.owner, async move {
                        if let Ok(Some(path)) = file_dialog()
                            .title(b.restore_title)
                            .filter(FileFilter::new("JSON", ["json"]))
                            .open_file()
                            .await
                        {
                            restore.set(Some(path));
                        }
                    });
                })),
        )
        .when_some(restore.get(), |v, path| {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            v.child(
                view()
                    .p_3()
                    .gap_2()
                    .rounded(px(SUBCARD_RADIUS))
                    .border_curve(BorderCurve::Continuous)
                    .bg(rgb(warn_soft()))
                    .border_1()
                    .border_color(rgb(warn_edge()))
                    .child(
                        text(b.restore_confirm(name))
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(warn_color())),
                    )
                    .child(
                        view()
                            .flex_row()
                            .justify_end()
                            .gap_2()
                            .child(ghost_button(t().common.cancel, true, move || {
                                restore.set(None)
                            }))
                            .child(danger_action(b.restore_apply, ready, move || {
                                restore.set(None);
                                session::send(Message::Restore(path.clone()));
                            })),
                    ),
            )
        })
}

pub(super) fn backup(i: Inputs, ready: bool) -> impl IntoElement {
    let b = &t().files.backup;
    let open = i.files.backup_open;
    let expanded = open.get();
    let hover = hover_fill();
    let header = button()
        .on_press(move || {
            animate_next(false);
            open.set(!open.get_untracked());
        })
        .accessibility_label(b.title)
        .cursor_pointer()
        .flex_row()
        .items_center()
        .gap_3()
        .px_4()
        .py(px(12.))
        .text_color(rgb(ink()))
        .transition()
        .duration(MOTION_FAST)
        .hover(move |s| s.bg(rgb(hover)))
        .active(|s| s.opacity(PRESSED_OPACITY))
        .child(
            view()
                .flex_shrink_0()
                .w(px(28.))
                .h(px(28.))
                .rounded(px(8.))
                .border_curve(BorderCurve::Continuous)
                .bg(if expanded {
                    alpha(accent(), 0x1a)
                } else {
                    inset_bg()
                })
                .border_1()
                .border_color(if expanded {
                    tone_rgba(alpha(accent(), 0x30), alpha(accent(), 0x24))
                } else {
                    well_edge()
                })
                .items_center()
                .justify_center()
                .text_color(rgb(if expanded { accent() } else { muted() }))
                .child(
                    svg(nsh_core::element::ImageSrc::svg_markup(ICON_ARCHIVE))
                        .w(px(15.))
                        .h(px(15.)),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_x(px(10.))
                .gap_y(px(2.))
                .child(
                    text(b.title)
                        .number_of_lines(1)
                        .text_size(px(TEXT_SMALL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(ink())),
                )
                .child(
                    text(t().settings.folders.backup_hint)
                        .flex_1()
                        .min_w(px(180.))
                        .number_of_lines(1)
                        .truncate()
                        .text_size(px(TEXT_CAPTION))
                        .text_color(rgb(muted())),
                ),
        )
        .child(chevron(expanded));
    view()
        .rounded(px(CARD_RADIUS))
        .border_curve(BorderCurve::Continuous)
        .bg(rgb(surface()))
        .border_1()
        .border_color(card_edge())
        .border_t_color(card_top_edge())
        .shadow(card_shadow())
        .overflow_hidden()
        .child(header)
        .when(expanded, |v| {
            v.child(divider()).child(
                view()
                    .px_4()
                    .py_3()
                    .gap_3()
                    .child(metric_well(
                        text(b.hint)
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(muted())),
                    ))
                    .child(backup_controls(i, ready)),
            )
        })
}
