use super::*;

impl Explorer {
    pub(super) fn render_app(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.compact = window.viewport_size().width <= px(900.0);
        self.appearance.activate(window.appearance());
        let pending_restore = self.restore.is_some()
            && (self.restore_resolution.is_some()
                || self
                    .restore_inspection
                    .as_ref()
                    .is_none_or(|item| item.conflicts.is_empty()));
        let decision = self.preview_action.is_some() || pending_restore;
        if decision
            && (self.list_focus.is_focused(window)
                || self.history_focus.is_focused(window)
                || self.search_focus.is_focused(window))
        {
            window.focus(&self.root_focus, cx);
        }
        let workspace = if decision {
            self.design_preview(cx)
        } else {
            match self.page {
                Page::Inventory => self.design_inventory(cx),
                Page::Details => self.design_details(cx),
                Page::History => self.design_history(cx),
                Page::Issues => self.render_issues(),
            }
        };
        div()
            .id("explorer-root")
            .track_focus(&self.root_focus)
            .size_full()
            .flex()
            .font_family("Segoe UI Variable Text")
            .text_color(tone(TEXT))
            .text_size(px(13.))
            .on_action(cx.listener(|_, _: &Tab, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &PreviousTab, window, cx| window.focus_prev(cx)))
            .on_action(cx.listener(|this, _: &ToggleRail, _, cx| {
                this.collapsed = Some(!this.collapsed.unwrap_or(this.compact));
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Search, window, cx| {
                this.cancel_decision(cx);
                this.page = Page::Inventory;
                window.focus(&this.search_focus, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Rescan, window, cx| {
                if !this.busy
                    && this.scan.is_none()
                    && this.preview_action.is_none()
                    && this.restore.is_none()
                {
                    this.page = Page::Inventory;
                    window.focus(&this.list_focus, cx);
                    this.start_scan(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &PreviewRemoval, window, cx| {
                if this.search_focus.is_focused(window) {
                    // Let the search field handle Delete as a text edit.
                    cx.propagate();
                    return;
                }
                if this.preview_action.is_none()
                    && this.restore.is_none()
                    && matches!(this.page, Page::Inventory | Page::Details)
                {
                    let entries = this.selected_entries();
                    let remove = this
                        .agent
                        .as_deref()
                        .and_then(|agent| workflow::removable_entry(&entries, agent))
                        .is_some();
                    this.prepare(
                        if remove {
                            Action::Remove
                        } else {
                            Action::Delete
                        },
                        cx,
                    );
                }
            }))
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.preview_action.is_some() || this.restore.is_some() {
                    this.cancel_decision(cx);
                    window.focus(
                        match this.page {
                            Page::Inventory => &this.list_focus,
                            Page::History => &this.history_focus,
                            _ => &this.root_focus,
                        },
                        cx,
                    );
                } else if this.page != Page::Inventory {
                    this.page = Page::Inventory;
                    window.focus(&this.list_focus, cx);
                    cx.notify();
                } else if this.scan.is_some() {
                    window.focus(&this.stop_focus, cx);
                }
            }))
            .child(self.rail(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .bg(tone(CANVAS))
                    .flex()
                    .flex_col()
                    .when(!decision && self.page == Page::Inventory, |pane| {
                        pane.child(self.search_bar(window, cx))
                    })
                    .child(workspace)
                    .child(self.status_bar(cx)),
            )
            .into_any_element()
    }

    fn rail(&self, cx: &Context<Self>) -> Stateful<Div> {
        let compact = self.collapsed.unwrap_or(self.compact);
        let counts = self.sidebar_agents();
        let physical = self
            .groups
            .keys()
            .chain(self.offline.keys())
            .collect::<BTreeSet<_>>()
            .len();
        div()
            .id("navigation-rail")
            .w(px(if compact { 56. } else { 220. }))
            .h_full()
            .flex_shrink_0()
            .bg(rail_surface())
            .border_r_1()
            .border_color(tone(BORDER))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(77.))
                    .border_b_1()
                    .border_color(tone(BORDER))
                    .flex()
                    .items_center()
                    .px(if compact { px(19.) } else { px(18.) })
                    .gap_3()
                    .child(glyph("Skill", SHARED))
                    .when(!compact, |row| {
                        row.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_start()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(18.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Skill Explorer"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .rounded_sm()
                                        .px_1()
                                        .bg(tone(ACTIVE))
                                        .text_color(tone(MUTED))
                                        .child(concat!("v", env!("CARGO_PKG_VERSION"), " · GPUI")),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .id("discovered-agents")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(!compact, |nav| {
                        nav.child(
                            div()
                                .px_2()
                                .pt_3()
                                .pb_2()
                                .text_size(px(11.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(tone(MUTED))
                                .child("DISCOVERED AGENTS"),
                        )
                    })
                    .child(rail_item(
                        "all-agents",
                        "All agents",
                        physical,
                        "All agents",
                        SHARED,
                        compact,
                        self.agent.is_none()
                            && self.page == Page::Inventory
                            && self.preview_action.is_none(),
                        cx,
                        |this, window, cx| {
                            this.navigate_agent(None, window, cx);
                        },
                    ))
                    .children(counts.into_iter().map(|(agent, count)| {
                        let selected = self.agent.as_ref() == Some(&agent)
                            && matches!(self.page, Page::Inventory | Page::Details);
                        let color = match agent.as_str() {
                            "Claude Code" => AMBER,
                            "Codex" => CYAN,
                            "Cursor" => ACCENT,
                            _ => SHARED,
                        };
                        let key = agent.clone();
                        rail_item(
                            SharedString::from(format!("rail-{agent}")),
                            &agent,
                            count,
                            &agent,
                            color,
                            compact,
                            selected,
                            cx,
                            move |this, window, cx| {
                                this.navigate_agent(Some(key.clone()), window, cx)
                            },
                        )
                    }))
                    .child(
                        div()
                            .mt_3()
                            .pt_2()
                            .border_t_1()
                            .border_color(tone(BORDER))
                            .child(rail_item(
                                "recovery-rail",
                                "Recovery",
                                self.history.len(),
                                "Recovery",
                                SHARED,
                                compact,
                                self.page == Page::History,
                                cx,
                                |this, window, cx| {
                                    this.cancel_decision(cx);
                                    this.page = Page::History;
                                    window.focus(&this.history_focus, cx);
                                    cx.notify();
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .p_2()
                    .border_t_1()
                    .border_color(tone(BORDER))
                    .when(!compact, |rail| {
                        rail.child(
                            div()
                                .px_2()
                                .py_1()
                                .text_xs()
                                .text_color(tone(MUTED))
                                .child(format!("Drives indexed · {}", self.drives.len())),
                        )
                    })
                    .child(self.theme_button("appearance", compact, cx)),
            )
    }

    fn theme_button(&self, id: &'static str, compact: bool, cx: &Context<Self>) -> Stateful<Div> {
        let label = if compact {
            format!(
                "Appearance settings · {}. Switch to {}",
                self.appearance.label(),
                self.appearance.cycle().label()
            )
        } else {
            self.appearance.label().to_owned()
        };
        rail_item(
            id,
            &label,
            0,
            "Settings",
            MUTED,
            compact,
            false,
            cx,
            |this, _, cx| {
                this.appearance = this.appearance.cycle();
                if let Some((_, store)) = &this.paths
                    && let Err(error) = this.appearance.save(store)
                {
                    this.status = format!("Could not save the theme preference. {error:#}");
                }
                cx.notify();
            },
        )
    }

    fn navigate_agent(
        &mut self,
        agent: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_decision(cx);
        self.agent = agent;
        self.page = Page::Inventory;
        self.filter();
        window.focus(&self.list_focus, cx);
        cx.notify();
    }

    fn search_bar(&self, window: &Window, cx: &Context<Self>) -> Div {
        let placeholder = self.query.is_empty();
        let selected = !placeholder && self.search_selected && self.search_focus.is_focused(window);
        div()
            .px_5()
            .py_4()
            .border_b_1()
            .border_color(tone(BORDER))
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .id("search")
                    .track_focus(&self.search_focus)
                    .role(Role::SearchInput)
                    .aria_label("Search skills, paths, or SKILL.md")
                    .aria_value(self.query.clone())
                    .flex_1()
                    .min_w_0()
                    .h(px(39.))
                    .bg(tone(CANVAS))
                    .border_1()
                    .border_color(tone(BORDER))
                    .rounded_md()
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_2()
                    .focus(|style| style.border_2().border_color(tone(ACCENT)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.search_selected = false;
                        window.focus(&this.search_focus, cx);
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(Self::search_key))
                    .child(glyph("Search", MUTED))
                    .child(
                        div().flex_1().min_w_0().flex().child(
                            div()
                                .truncate()
                                .text_color(tone(if placeholder { MUTED } else { TEXT }))
                                .when(selected, |text| {
                                    text.bg(tone(ACCENT)).text_color(tone(CANVAS))
                                })
                                .child(if placeholder {
                                    "Search skills, paths, or SKILL.md…".into()
                                } else {
                                    self.query.clone()
                                }),
                        ),
                    )
                    .child(
                        div()
                            .bg(tone(ACTIVE))
                            .text_color(tone(MUTED))
                            .text_xs()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .child("Ctrl+K"),
                    ),
            )
            .child(button(
                "rescan",
                "Rescan",
                self.scan.is_none() && !self.busy,
                cx,
                |this, _, cx| this.start_scan(cx),
            ))
            .child(self.theme_button("settings", true, cx))
    }

    pub(super) fn scan_banner(&self, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let cancel = self.scan.as_ref()?;
        let stopping = cancel.load(Ordering::Relaxed);
        let status = if stopping {
            "Stopping scan…"
        } else {
            "Scanning now"
        };
        let count = format_folders(self.visited);
        let path = self.scanning_path.as_ref().map(|path| display_path(path));
        Some(
            div()
                .id("scan-banner")
                .role(Role::Status)
                .aria_label(format!("{status}. {count} folders scanned"))
                .min_h(px(44.))
                .rounded_md()
                .border_1()
                .border_color(tone(ACCENT))
                .bg(tinted(ACCENT))
                .px_3()
                .py_2()
                .flex()
                .items_center()
                .gap_3()
                .child(div().size(px(7.)).rounded_full().bg(tone(ACCENT)))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .flex_shrink_0()
                        .child(status),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family("Cascadia Mono")
                        .text_color(tone(MUTED))
                        .child(format!("{count} folders scanned")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(tone(MUTED))
                        .child(path.unwrap_or_default()),
                )
                .child(
                    button("stop-scan", "Stop scan", !stopping, cx, |this, _, cx| {
                        if let Some(cancel) = &this.scan {
                            cancel.store(true, Ordering::Relaxed);
                            cx.notify();
                        }
                    })
                    .track_focus(&self.stop_focus),
                ),
        )
    }

    fn status_bar(&self, cx: &Context<Self>) -> Div {
        let summary = if self.scan.is_some() {
            "Scan active"
        } else if self.complete {
            "Scan complete"
        } else {
            "Scan incomplete"
        };
        div()
            .h(px(40.))
            .flex_shrink_0()
            .border_t_1()
            .border_color(tone(BORDER))
            .px_4()
            .flex()
            .items_center()
            .gap_3()
            .text_xs()
            .text_color(tone(MUTED))
            .child(inventory_summary(
                self.visible.len(),
                self.visible_agent_count(),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.status.clone()),
            )
            .child(summary)
            .child(button(
                "scan-issues-link",
                format!("Scan issues ({})", self.issue_count),
                self.page != Page::Issues,
                cx,
                |this, window, cx| {
                    this.cancel_decision(cx);
                    this.page = Page::Issues;
                    window.focus(&this.root_focus, cx);
                    cx.notify();
                },
            ))
    }
}

#[allow(clippy::too_many_arguments)]
fn rail_item(
    id: impl Into<ElementId>,
    label: &str,
    count: usize,
    icon: &str,
    color: u32,
    compact: bool,
    selected: bool,
    cx: &Context<Explorer>,
    action: impl Fn(&mut Explorer, &mut Window, &mut Context<Explorer>) + Clone + 'static,
) -> Stateful<Div> {
    let invoke = action.clone();
    let text: SharedString = if count == 0 {
        label.into()
    } else {
        format!("{label} ({count})").into()
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(text.clone())
        .tab_stop(true)
        .h(px(39.))
        .rounded_md()
        .px(if compact { px(11.) } else { px(9.) })
        .flex()
        .items_center()
        .gap_3()
        .text_color(tone(TEXT))
        .cursor_pointer()
        .border_1()
        .border_color(tone(if selected { ACCENT } else { PANEL }))
        .when(selected, |element| element.bg(tinted(ACCENT)))
        .focus(|style| style.border_2().border_color(tone(ACCENT)))
        .hover(|style| style.bg(tone(ACTIVE)))
        .child(glyph(icon, color))
        .when(!compact, |element| {
            element.child(div().truncate().child(text.clone()))
        })
        .when(compact, |element| {
            element.tooltip(move |_, cx| cx.new(|_| RailTooltip(text.clone())).into())
        })
        .on_click(cx.listener(move |this, _, window, cx| action(this, window, cx)))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                invoke(this, window, cx);
                cx.stop_propagation();
            }
        }))
}

struct RailTooltip(SharedString);

impl Render for RailTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded_md()
            .border_1()
            .border_color(tone(BORDER))
            .bg(tone(PANEL))
            .text_color(tone(TEXT))
            .px_2()
            .py_1()
            .child(self.0.clone())
    }
}

fn format_folders(count: usize) -> String {
    let digits = count.to_string();
    let mut formatted = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.bytes().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(char::from(digit));
    }
    formatted
}

fn inventory_summary(installations: usize, agents: usize) -> String {
    format!(
        "{installations} installation{} across {agents} agent{}",
        if installations == 1 { "" } else { "s" },
        if agents == 1 { "" } else { "s" }
    )
}

#[cfg(test)]
mod tests {
    use super::inventory_summary;
    #[test]
    fn footer_inflects_each_visible_count() {
        assert_eq!(inventory_summary(0, 0), "0 installations across 0 agents");
        assert_eq!(inventory_summary(1, 1), "1 installation across 1 agent");
        assert_eq!(inventory_summary(1, 2), "1 installation across 2 agents");
        assert_eq!(inventory_summary(3, 1), "3 installations across 1 agent");
    }
}
