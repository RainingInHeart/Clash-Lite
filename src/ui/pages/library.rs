use super::*;
mod backup;
mod editor;
use backup::backup;
pub(in crate::ui::pages) use backup::backup_controls;
use editor::document;
use nsh_base::editor::{
    Editor as CodeEditor, EditorApi, EditorCommand, EditorFoldRange, EditorPosition,
    EditorSelection,
};
#[derive(Clone, Copy)]
pub(in crate::ui) struct Editor {
    owner: Owner,
    generation: Signal<u64>,
    crlf: Signal<bool>,
    id: Signal<Option<u64>>,
    name: Signal<String>,
    auto: Signal<bool>,
    interval: Signal<String>,
    request: Signal<u64>,
    revealed: Signal<Option<String>>,
    link: Signal<String>,
    saving: Signal<bool>,
    loading: Signal<bool>,
    hash: Signal<Option<String>>,
    body: Signal<SharedString>,
    json: Signal<bool>,
    cursor: Signal<EditorPosition>,
    confirm: Signal<Option<u64>>,
    notice: Signal<String>,
    links: Signal<bool>,
    url_masked: Signal<bool>,
    backup_open: Signal<bool>,
    file_name: Signal<String>,
    restore: Signal<Option<std::path::PathBuf>>,
}
impl Editor {
    pub(in crate::ui) fn new() -> Self {
        Self {
            owner: Owner::current(),
            generation: signal(0),
            crlf: signal(false),
            id: signal(None),
            name: signal(String::new()),
            auto: signal(false),
            interval: signal(String::new()),
            request: signal(0),
            revealed: signal(None),
            link: signal(String::new()),
            saving: signal(false),
            loading: signal(false),
            hash: signal(None),
            body: signal(SharedString::from("")),
            json: signal(false),
            cursor: signal(EditorPosition::default()),
            confirm: signal(None),
            notice: signal(String::new()),
            links: signal(false),
            url_masked: signal(false),
            backup_open: signal(false),
            file_name: signal(String::new()),
            restore: signal(None),
        }
    }
    pub(in crate::ui) fn complete(self, status: &crate::service::Status) {
        if self.saving.get_untracked()
            && !status.library.busy
            && let Some(result) = &status.library.result
        {
            self.saving.set(false);
            match result {
                Ok(_) => self.close(),
                Err(err) => self.notice.set(err.clone()),
            }
        }
    }
    pub(in crate::ui) fn conceal(self) {
        self.request
            .set(self.request.get_untracked().wrapping_add(1));
        self.revealed.set(None);
    }
    fn reveal(self, id: u64, i: Inputs, copy: bool) {
        if !copy && self.revealed.get_untracked().is_some() {
            self.conceal();
            return;
        }
        let generation = self.request.get_untracked();
        let (tx, rx) = async_channel::bounded(1);
        session::send(Message::ReadLink(id, tx));
        run_task(self.owner, async move {
            let url = rx.recv().await.ok().flatten();
            if self.request.get_untracked() != generation
                || self.id.get_untracked() != Some(id)
                || !session::VISIBLE.load(std::sync::atomic::Ordering::Relaxed)
            {
                return;
            }
            let Some(url) = url else {
                i.notify(t().files.link_unreadable);
                return;
            };
            if copy {
                let result = nsh_core::element::set_clipboard_text(url).await;
                i.notify(
                    if matches!(result, nsh_core::element::ClipboardWrite::Failed) {
                        t().files.copy_failed
                    } else {
                        t().files.copied
                    },
                );
            } else {
                self.revealed.set(Some(url));
                set_timeout(std::time::Duration::from_secs(20), move || {
                    if self.request.get_untracked() == generation {
                        self.conceal();
                    }
                });
            }
        });
    }
    fn close(self) {
        self.conceal();
        self.generation
            .set(self.generation.get_untracked().wrapping_add(1));
        self.saving.set(false);
        self.id.set(None);
        self.link.set(String::new());
        self.hash.set(None);
        self.body.set(SharedString::from(""));
        self.cursor.set(EditorPosition::default());
        self.notice.set(String::new());
        self.confirm.set(None);
        self.loading.set(false);
        self.file_name.set(String::new());
    }
    fn load(self, id: u64, path: std::path::PathBuf) {
        self.close();
        self.id.set(Some(id));
        self.file_name.set(
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        self.json.set(
            path.extension()
                .is_some_and(|v| v.eq_ignore_ascii_case("json")),
        );
        self.loading.set(true);
        let token = self.generation.get_untracked();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = tx.send_blocking(crate::subscriptions::read_snapshot(&path).map(|s| {
                let crlf = s.contains("\r\n");
                let hash = crate::subscriptions::file_hash(&s);
                (hash, if crlf { s.replace("\r\n", "\n") } else { s }, crlf)
            }));
        });
        run_task(self.owner, async move {
            let deadline = rx.clone();
            let timeout = set_timeout(std::time::Duration::from_secs(12), move || {
                deadline.close();
            });
            let result = rx.recv().await.unwrap_or(Err(t().files.read_timeout));
            timeout.cancel();
            if self.generation.get_untracked() == token
                && self.id.get_untracked() == Some(id)
                && self.loading.get_untracked()
            {
                self.loading.set(false);
                match result {
                    Ok((hash, raw, crlf)) => {
                        self.crlf.set(crlf);
                        self.body.set(raw.into());
                        self.hash.set(Some(hash));
                    }
                    Err(e) => {
                        self.close();
                        self.notice.set(e.into());
                    }
                }
            }
        });
    }
}
fn submit(op: Operation) {
    session::send(Message::Subscription(op));
}
fn pick(owner: Owner, replace: Option<(u64, String)>) {
    run_task(owner, async move {
        if let Ok(Some(path)) = file_dialog().title(t().files.pick_title).open_file().await {
            let source = Source::Local(path);
            submit(match replace {
                Some((id, name)) => Operation::Edit {
                    id,
                    name,
                    source: Some(source),
                    interval: None,
                },
                None => Operation::Import(source),
            });
        }
    });
}
pub(in crate::ui) fn age(time: u64) -> String {
    let f = &t().files;
    if time == 0 {
        return f.never_updated.into();
    }
    match crate::subscriptions::now().saturating_sub(time) {
        0..60 => f.just_updated.into(),
        v @ 60..3600 => f.minutes_ago(v / 60),
        v @ 3600..86400 => f.hours_ago(v / 3600),
        v => f.days_ago(v / 86400),
    }
}
pub(in crate::ui) fn usage_line(u: &crate::subscriptions::Usage, now: u64) -> String {
    let f = &t().files;
    let mut parts = Vec::new();
    if u.total > 0 {
        parts.push(f.usage(super::bytes(u.used()), super::bytes(u.total)));
    } else if u.used() > 0 {
        parts.push(f.used(super::bytes(u.used())));
    }
    if let Some(expire) = u.expire {
        let (y, m, d) = crate::logs::civil((expire / 86400) as i64);
        let date = format!("{y}-{m:02}-{d:02}");
        parts.push(if expire <= now {
            f.expired(date)
        } else {
            f.expires(date)
        });
    }
    parts.join("  ·  ")
}
fn format_card_counts(
    static_nodes: Option<usize>,
    providers: usize,
    live_nodes: Option<usize>,
) -> Option<String> {
    let f = &t().files;
    if let Some(live) = live_nodes.filter(|&n| n > 0) {
        return Some(if providers > 0 {
            f.nodes_and_providers(live, providers)
        } else {
            f.nodes(live)
        });
    }
    match (static_nodes, providers) {
        (Some(n), p) if n > 0 && p > 0 => Some(f.nodes_and_providers(n, p)),
        (None | Some(0), p) if p > 0 => Some(f.providers(p)),
        (Some(n), _) => Some(f.nodes(n)),
        (None, _) => None,
    }
}
pub(in crate::ui) fn card_nodes_summary(
    c: &crate::subscriptions::Card,
    running: bool,
) -> Option<String> {
    let live_nodes = (c.active && running)
        .then(session::groups)
        .flatten()
        .map(|snap| {
            snap.nodes
                .iter()
                .filter(|(name, node)| regions::node_region(name, Some(&node.kind)).is_some())
                .count()
        })
        .filter(|&n| n > 0);
    format_card_counts(c.nodes, c.providers, live_nodes)
}
fn interval(s: &str) -> Result<Option<u32>, &'static str> {
    if s.trim().is_empty() {
        return Ok(None);
    }
    s.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=10080).contains(n))
        .map(Some)
        .ok_or(t().subscription.interval_range)
}
pub(in crate::ui::pages) fn danger_banner(msg: impl Into<String>) -> View {
    view()
        .px_3()
        .py(px(10.))
        .rounded(px(SUBCARD_RADIUS))
        .border_curve(BorderCurve::Continuous)
        .bg(rgb(danger_soft()))
        .border_1()
        .border_color(alpha(danger_color(), 0x45))
        .child(
            text(msg.into())
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(danger_color())),
        )
}
fn icon_tooltip(label: &str) -> View {
    view()
        .px_2()
        .py_1()
        .rounded(px(CHIP_RADIUS))
        .border_curve(BorderCurve::Continuous)
        .bg(rgb(surface_elevated()))
        .border_1()
        .border_color(card_edge())
        .shadow(thumb_shadow())
        .child(
            text(label.to_owned())
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(ink())),
        )
}
pub(super) fn feedback() -> impl IntoElement {
    let s = session::status();
    let mut v = view();
    if s.library.busy {
        return v.child(semantic_badge(crate::i18n::t().files.applying, accent()));
    }
    if let Some(r) = &s.library.result {
        v = match r {
            Ok(t) => v.child(semantic_badge(t, mint())),
            Err(e) => v.child(semantic_badge(e, danger_color())),
        };
    }
    v
}
pub(in crate::ui) fn files(i: Inputs) -> impl IntoElement {
    let s = session::status();
    let ready = !s.library.busy && s.phase != Phase::Starting;
    let e = i.files;
    let url = i.url;
    let f = &t().files;
    let open_document = e.loading.get() || e.hash.get().is_some();
    let active_modal_id = (!open_document)
        .then(|| e.confirm.get().or_else(|| e.id.get()))
        .flatten();
    let managing_card =
        active_modal_id.and_then(|target| s.library.cards.iter().find(|p| p.id == target).cloned());
    let masked = e.url_masked.get();
    let eye_label = if masked { f.show_link } else { f.hide_link };
    let eye_toggle = icon_action_btn(
        if masked {
            include_str!("../../../assets/ui/eye.svg")
        } else {
            include_str!("../../../assets/ui/eye-off.svg")
        },
        true,
        move || e.url_masked.set(!e.url_masked.get_untracked()),
    )
    .accessibility_label(eye_label)
    .tooltip(icon_tooltip(eye_label));
    let import_row = view()
        .flex_1()
        .w_full()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .items_center()
        .child(
            view()
                .flex_1()
                .min_w(px(240.))
                .flex_row()
                .gap(px(6.))
                .items_center()
                .child(if masked {
                    masked_field(url, f.paste_link).into_element()
                } else {
                    field(url, f.paste_link).into_element()
                })
                .child(eye_toggle),
        )
        .child(dynamic(move || {
            view().when(!url.get().is_empty(), |v| {
                v.child(ghost_button(t().common.clear, true, move || {
                    url.set(String::new())
                }))
            })
        }))
        .child(view().w(px(1.)).h(px(20.)).bg(hairline()).mx(px(2.)))
        .child(button_group(vec![
            primary_action(f.import, ready, move || {
                let value = url.get_untracked().trim().to_owned();
                if value.is_empty() {
                    e.notice.set(f.link_required.into());
                    return;
                }
                e.notice.set(String::new());
                url.set(String::new());
                let http = ["http://", "https://"].iter().any(|s| {
                    value
                        .get(..s.len())
                        .is_some_and(|p| p.eq_ignore_ascii_case(s))
                });
                submit(if http {
                    Operation::Import(Source::Remote(value))
                } else {
                    Operation::Paste(value)
                });
            })
            .into_element(),
            action(f.local_file, ready, move || pick(i.owner, None)).into_element(),
        ]));
    let out = view()
        .gap_4()
        .child(
            view()
                .gap_2()
                .child(toolbar_tray(import_row))
                .when(managing_card.is_none() && !e.notice.get().is_empty(), |v| {
                    v.child(danger_banner(e.notice.get()))
                }),
        )
        .child(
            view()
                .flex_row()
                .gap_3()
                .items_center()
                .child(title(f.mine))
                .child(semantic_badge(s.library.cards.len().to_string(), muted()))
                .child(view().flex_1())
                .child(feedback()),
        );
    if s.library.cards.is_empty() {
        return out
            .child(card(empty_state_panel(
                include_str!("../../../assets/ui/rss.svg"),
                f.first,
                f.first_hint,
            )))
            .child(view().pt_1().child(backup(i, ready)));
    }
    let columns = i.profile_cols.get();
    let running = s.phase == Phase::Running;
    let now = crate::subscriptions::now();
    let mut grid = view().gap_3();
    for chunk in s.library.cards.chunks(columns) {
        let mut line = view().flex_row().gap_3();
        for p in chunk {
            let id = p.id;
            let name = p.name.clone();
            let remote = p.remote;
            let minutes = p.interval;
            let mut left_actions = view().flex_row().flex_wrap().items_center().gap_1();
            if let Some(path) = p.local.clone() {
                left_actions = left_actions.child(ghost_button(f.edit_file, ready, move || {
                    e.load(id, path.clone())
                }));
            }
            left_actions = left_actions.child(ghost_button(t().common.manage, ready, move || {
                e.close();
                e.name.set(name.clone());
                e.auto.set(minutes.is_some());
                e.interval.set(minutes.unwrap_or(60).to_string());
                e.id.set(Some(id));
            }));
            let right_actions = button_group(
                [
                    Some(
                        compact(t().common.update, ready, move || {
                            submit(Operation::Update(id))
                        })
                        .into_element(),
                    ),
                    (!p.active).then(|| {
                        primary_action(t().common.switch, ready, move || {
                            submit(Operation::Select(id))
                        })
                        .into_element()
                    }),
                ]
                .into_iter()
                .flatten()
                .collect(),
            );
            let actions = view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(left_actions)
                .child(right_actions);
            let usage = p
                .usage
                .map(|u| (u, usage_line(&u, now)))
                .filter(|(_, line)| !line.is_empty());
            let nodes_text = card_nodes_summary(p, running).unwrap_or_else(|| "YAML".into());
            let has_usage = usage.is_some();
            let meta_well = metric_well(
                view()
                    .gap(px(10.))
                    .when_some(usage, |v, (u, line)| {
                        let ratio = if u.total == 0 {
                            None
                        } else {
                            Some((u.used() as f32 / u.total as f32).clamp(0., 1.))
                        };
                        let pct_color = match ratio {
                            Some(r) if r >= 0.9 => danger_color(),
                            Some(r) if r >= 0.75 => warn_color(),
                            _ => muted(),
                        };
                        v.child(
                            view()
                                .gap(px(6.))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(eyebrow_label(f.quota_title))
                                        .when_some(ratio, |v, r| {
                                            v.child(
                                                text(format!("{:.0}%", r * 100.))
                                                    .tabular_nums()
                                                    .text_size(px(11.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(pct_color)),
                                            )
                                        }),
                                )
                                .child(
                                    text(line)
                                        .tabular_nums()
                                        .number_of_lines(1)
                                        .text_size(px(TEXT_SMALL))
                                        .text_color(rgb(ink())),
                                )
                                .when(u.total > 0, |v| v.child(quota_progress(u.used(), u.total))),
                        )
                    })
                    .when(has_usage, |v| v.child(divider()))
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
                                    .child(
                                        text(nodes_text)
                                            .tabular_nums()
                                            .text_size(px(TEXT_CAPTION))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(muted())),
                                    )
                                    .when_some(minutes, |v, m| {
                                        v.child(semantic_badge(f.auto_every(m), accent()))
                                    }),
                            )
                            .child(
                                text(age(p.updated))
                                    .tabular_nums()
                                    .text_size(px(TEXT_CAPTION))
                                    .text_color(rgb(faint())),
                            ),
                    ),
            );
            let body = view()
                .flex_1()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(icon_badge(
                            if remote { Page::Links } else { Page::Files },
                            if p.active { mint() } else { accent() },
                            36.,
                        ))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(3.))
                                .child(
                                    text(p.name.clone())
                                        .text_size(px(TEXT_TITLE))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(ink()))
                                        .number_of_lines(1),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(semantic_badge(
                                            if remote { f.remote } else { f.local },
                                            if remote { accent() } else { muted() },
                                        ))
                                        .child(
                                            text(p.origin.clone())
                                                .flex_1()
                                                .number_of_lines(1)
                                                .text_size(px(TEXT_CAPTION))
                                                .text_color(rgb(faint())),
                                        ),
                                ),
                        )
                        .when(p.active, |v| {
                            v.child(status_badge(f.current.into(), mint(), true))
                        }),
                )
                .child(meta_well)
                .child(view().flex_1())
                .child(divider())
                .child(actions);
            let card_box = if p.active {
                hero_card(Some(accent()), body)
                    .border_color(selected_ring())
                    .border_t_color(tone_rgba(alpha(accent(), 0x5c), alpha(accent(), 0x45)))
            } else {
                card(body)
            };
            line = line.child(card_box.flex_1());
        }
        for _ in chunk.len()..columns {
            line = line.child(view().flex_1());
        }
        grid = grid.child(line);
    }
    out.child(grid)
        .child(view().pt_1().child(backup(i, ready)))
        .when_some(managing_card, |v, target| {
            v.child(manage_modal(i, e, target, ready))
        })
        .when(open_document, |v| v.child(document(e, ready)))
}

fn quota_progress(used: u64, total: u64) -> View {
    let ratio = if total == 0 {
        0.
    } else {
        (used as f32 / total as f32).clamp(0., 1.)
    };
    let fill = if ratio >= 0.9 {
        danger_color()
    } else if ratio >= 0.75 {
        warn_color()
    } else {
        accent()
    };
    view()
        .h(px(5.))
        .w_full()
        .rounded(px(PILL_RADIUS))
        .bg(tone_rgba(alpha(0x000000, 0x4a), alpha(0x0f172a, 0x10)))
        .overflow_hidden()
        .child(
            view()
                .h_full()
                .w(relative(ratio))
                .rounded(px(PILL_RADIUS))
                .bg(rgb(fill)),
        )
}

fn manage_modal(
    i: Inputs,
    e: Editor,
    p: crate::subscriptions::Card,
    ready: bool,
) -> impl IntoElement {
    let f = &t().files;
    let id = p.id;
    let name = p.name.clone();
    let remote = p.remote;
    let saving = e.saving.get();
    let close = move || {
        if !e.saving.get_untracked() {
            e.close();
        }
    };
    let header = view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(icon_badge(
            if remote { Page::Links } else { Page::Files },
            if p.active { mint() } else { accent() },
            38.,
        ))
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .gap(px(3.))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(eyebrow_label(f.manage_title))
                        .child(semantic_badge(
                            if remote { f.remote } else { f.local },
                            if remote { accent() } else { muted() },
                        )),
                )
                .child(title(p.name.clone())),
        );
    if e.confirm.get() == Some(id) {
        let body = view()
            .gap_3()
            .child(header)
            .child(metric_well(
                view()
                    .gap(px(2.))
                    .child(
                        text(p.origin.clone())
                            .number_of_lines(1)
                            .text_size(px(TEXT_SMALL))
                            .text_color(rgb(muted())),
                    )
                    .when_some(p.interval, |v, m| {
                        v.child(semantic_badge(f.auto_every(m), accent()))
                    }),
            ))
            .child(danger_banner(f.remove_hint))
            .child(dialog_footer(vec![
                action(t().common.cancel, true, move || e.confirm.set(None)).into_element(),
                danger_action(f.confirm_remove, ready, move || {
                    e.close();
                    submit(Operation::Remove(id));
                })
                .into_element(),
            ]));
        return modal_shell(440., None, !saving, close, body);
    }

    let mut form = view().gap_3().child(header).child(divider()).child(
        view()
            .gap(px(6.))
            .child(eyebrow_label(f.name))
            .child(view().flex_row().child(field(e.name, f.name))),
    );
    if remote {
        let visible = e.revealed.get();
        let make_icon = |shape: &'static str, label: &'static str, copy: bool| {
            icon_action_btn(shape, true, move || e.reveal(id, i, copy))
                .accessibility_label(label)
                .tooltip(icon_tooltip(label))
        };
        form = form
            .child(metric_well(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(visible.clone().unwrap_or_else(|| f.hidden_link.into()))
                            .flex_1()
                            .number_of_lines(1)
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(muted())),
                    )
                    .child(make_icon(
                        if visible.is_some() {
                            include_str!("../../../assets/ui/eye-off.svg")
                        } else {
                            include_str!("../../../assets/ui/eye.svg")
                        },
                        if visible.is_some() {
                            f.hide_link
                        } else {
                            f.show_link
                        },
                        false,
                    ))
                    .child(make_icon(
                        include_str!("../../../assets/ui/copy.svg"),
                        f.copied,
                        true,
                    )),
            ))
            .child(view().flex_row().child(field(e.link, f.new_link)))
            .child(
                view()
                    .flex_row()
                    .child(switch(f.auto_update, e.auto.get(), ready, move || {
                        e.auto.set(!e.auto.get_untracked())
                    })),
            )
            .when(e.auto.get(), |v| {
                v.child(metric_well(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(subtle(f.every))
                        .child(view().w(px(96.)).flex_row().child(field(e.interval, "60")))
                        .child(subtle(f.minutes_update)),
                ))
            });
    } else {
        form = form.child(metric_well(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    text(p.origin.clone())
                        .flex_1()
                        .number_of_lines(1)
                        .text_size(px(TEXT_CAPTION))
                        .text_color(rgb(muted())),
                )
                .child(action(f.replace_file, ready, move || {
                    pick(i.owner, Some((id, name.clone())))
                })),
        ));
    }
    let remove_hover = danger_soft();
    let remove_fg = danger_color();
    let remove_btn = button()
        .disabled(!ready)
        .on_press(move || e.confirm.set(Some(id)))
        .px(px(10.))
        .h(px(BTN_H - 2.))
        .items_center()
        .justify_center()
        .rounded(px(CONTROL_RADIUS - 1.))
        .border_curve(BorderCurve::Continuous)
        .text_color(rgb(remove_fg))
        .text_size(px(TEXT_SMALL))
        .transition()
        .duration(MOTION_FAST)
        .when(ready, |b| {
            b.cursor_pointer()
                .hover(move |s| s.bg(rgb(remove_hover)).text_color(rgb(remove_fg)))
                .active(|s| s.opacity(PRESSED_OPACITY))
        })
        .when(!ready, |b| b.opacity(DISABLED_OPACITY))
        .child(
            text(t().common.remove)
                .number_of_lines(1)
                .font_weight(FontWeight::MEDIUM),
        );
    form = form
        .when(!e.notice.get().is_empty(), |v| {
            v.child(danger_banner(e.notice.get()))
        })
        .child(divider())
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(remove_btn)
                .child(view().flex_1())
                .child(ghost_button(t().common.cancel, !saving, close))
                .child(primary_action(
                    t().common.save,
                    ready && !e.loading.get() && !saving,
                    move || {
                        let value = if remote && e.auto.get_untracked() {
                            e.interval.get_untracked()
                        } else {
                            String::new()
                        };
                        let Some(minutes) = interval(&value)
                            .ok()
                            .filter(|v| !(remote && e.auto.get_untracked() && v.is_none()))
                        else {
                            e.notice.set(t().subscription.interval_range.into());
                            return;
                        };
                        let link = e.link.get_untracked().trim().to_string();
                        e.saving.set(true);
                        submit(Operation::Edit {
                            id,
                            name: e.name.get_untracked().trim().to_string(),
                            interval: minutes,
                            source: (!link.is_empty()).then_some(Source::Remote(link)),
                        });
                        e.notice.set(String::new());
                    },
                )),
        );
    modal_shell(460., None, !saving, close, form)
}
pub(in crate::ui) fn profile_columns(width: usize) -> usize {
    ((width + 12) / 326).max(1)
}
#[test]
fn profile_grid_tracks_content_width() {
    assert_eq!(
        [300, 639, 640, 965, 966].map(profile_columns),
        [1, 1, 2, 2, 3]
    );
}
#[test]
fn usage_and_expiry_text() {
    use crate::subscriptions::Usage;
    let u = Usage {
        upload: 512 * 1048576,
        download: 512 * 1048576,
        total: 10 * 1073741824,
        expire: Some(1798761600),
    };
    let f = &t().files;
    assert_eq!(
        usage_line(&u, 1798761599),
        format!(
            "{}  ·  {}",
            f.usage("1.00 GiB", "10.00 GiB"),
            f.expires("2027-01-01")
        )
    );
    assert!(usage_line(&u, 1798761600).ends_with(&f.expired("2027-01-01")));
    assert_eq!(usage_line(&Usage::default(), 0), "");
}
#[test]
fn interval_bounds() {
    assert_eq!(interval(" "), Ok(None));
    assert_eq!(interval("60"), Ok(Some(60)));
    assert!(interval("0").is_err());
    assert!(interval("10081").is_err());
}
#[test]
fn provider_only_and_hybrid_node_summaries_never_report_zero_nodes() {
    let f = &t().files;
    assert_eq!(format_card_counts(None, 0, None), None);
    assert_eq!(format_card_counts(Some(12), 0, None), Some(f.nodes(12)));
    assert_eq!(format_card_counts(Some(0), 3, None), Some(f.providers(3)));
    assert_eq!(format_card_counts(None, 3, None), Some(f.providers(3)));
    assert_eq!(
        format_card_counts(Some(2), 3, None),
        Some(f.nodes_and_providers(2, 3))
    );
    assert_eq!(
        format_card_counts(Some(0), 3, Some(48)),
        Some(f.nodes_and_providers(48, 3))
    );
    assert_eq!(format_card_counts(Some(2), 0, Some(48)), Some(f.nodes(48)));
}
