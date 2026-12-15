use super::*;

const MONO: &str = "Cascadia Mono";

impl Explorer {
    pub(super) fn design_preview(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(preview) = &self.preview {
            self.change_preview(preview, cx)
        } else if let Some(resolution) = &self.restore_resolution {
            self.restore_confirmation(&resolution.paths, Some(resolution.mode), cx)
        } else if self.preview_action.is_some() {
            self.pending_change(cx)
        } else if self
            .restore_inspection
            .as_ref()
            .is_some_and(|inspection| !inspection.conflicts.is_empty())
        {
            self.design_history(cx)
        } else if let Some(inspection) = &self.restore_inspection {
            self.restore_confirmation(&inspection.paths, None, cx)
        } else {
            self.decision_frame()
                .child(self.decision_header(
                    "Recovery",
                    if self.restore_conflict.is_some() {
                        "Restore unavailable"
                    } else {
                        "Checking snapshot"
                    },
                    cx,
                ))
                .child(
                    div()
                        .p_5()
                        .when_some(self.restore_conflict.as_ref(), |body, error| {
                            body.child(warning_box("Could not check snapshot", error.clone()))
                        })
                        .when(self.restore_conflict.is_none(), |body| {
                            body.child(
                                div()
                                    .text_color(tone(MUTED))
                                    .child("Checking the files on disk…"),
                            )
                        }),
                )
                .into_any_element()
        }
    }

    fn pending_change(&self, cx: &Context<Self>) -> AnyElement {
        let selected = self.selected_entries();
        let name = selected
            .first()
            .map(|entry| entry.name.as_str())
            .unwrap_or("Selected skill");
        self.decision_frame()
            .child(self.decision_header("Inventory", format!("Change Preview · {name}"), cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p_5()
                    .when_some(self.change_error.as_ref(), |body, error| {
                        if self.offline_selection() {
                            body.child(
                                warning_box("Unavailable drive", error.clone())
                                    .border_color(tone(DANGER).opacity(0.55))
                                    .bg(tone(DANGER).opacity(0.12))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap_2()
                                            .child(button(
                                                "retry-drive",
                                                "Retry Drive Check",
                                                !self.busy,
                                                cx,
                                                |view, _, cx| view.retry_offline(cx),
                                            ))
                                            .child(button(
                                                "forget-offline",
                                                "Forget Stale Entry",
                                                !self.busy && self.can_forget_offline(),
                                                cx,
                                                |view, _, cx| view.forget_offline(cx),
                                            )),
                                    ),
                            )
                        } else {
                            body.child(warning_box("Change unavailable", error.clone()))
                        }
                    })
                    .when(self.change_error.is_none(), |body| {
                        body.child(
                            div()
                                .text_color(tone(MUTED))
                                .child("Preparing the change preview…"),
                        )
                    }),
            )
            .child(decision_footer().child(button(
                "close-pending-decision",
                "Cancel (Esc)",
                true,
                cx,
                |view, _, cx| view.cancel_decision(cx),
            )))
            .into_any_element()
    }

    fn change_preview(&self, preview: &Preview, cx: &Context<Self>) -> AnyElement {
        let action = preview.action;
        let removals = matches!(action, Action::Remove | Action::Delete);
        let selected = self.selected_entries();
        let remove_agent = self
            .agent
            .as_deref()
            .filter(|agent| workflow::removable_entry(&selected, agent).is_some());
        let remove_title = remove_agent
            .map(|agent| format!("Remove from this agent ({agent})"))
            .unwrap_or_else(|| "Remove from this agent".into());
        let count = preview
            .affected
            .iter()
            .filter(|path| !path.effect.starts_with("Unchanged"))
            .count();
        let already_exists =
            matches!(action, Action::Update) && preview.blocker.is_none() && preview.plan.is_none();
        let can_apply = preview.plan.is_some() && !self.busy && !preview.can_stash();
        let apply_label = match action {
            Action::Update if preview.title == "Stash local changes and update" => {
                "Stash and update".to_string()
            }
            Action::Update => "Apply verified update".to_string(),
            Action::Remove => remove_agent
                .map(|agent| format!("Remove from {agent}"))
                .unwrap_or_else(|| "Remove from this agent".into()),
            Action::Delete => "Delete for all agents".into(),
        };
        let name = selected
            .first()
            .map(|entry| entry.name.as_str())
            .unwrap_or(&preview.title);
        let show_local = self.decision_local_diff && preview.blocker.is_some();
        let affected_agents = selected
            .iter()
            .flat_map(|entry| entry.agents.iter().map(String::as_str))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ");
        let delete_description: String = if affected_agents.is_empty() {
            "Move the physical installation and its linked entries to Recovery.".into()
        } else {
            format!(
                "Move the physical installation and its linked entries to Recovery. Affected agents: {affected_agents}."
            )
        };
        let diff_label = if show_local {
            "Local diff"
        } else {
            "File diff"
        };
        let diff = if show_local {
            let upstream = preview
                .diff
                .iter()
                .position(|line| line.starts_with("Upstream changes since"));
            &preview.diff[..upstream.unwrap_or(preview.diff.len())]
        } else {
            &preview.diff
        };
        let columns = div().flex().gap_3().min_w_0().h(px(390.0)).flex_shrink_0();
        let columns = if self.compact {
            columns.child(if self.decision_diff {
                diff_panel(
                    "decision-patch",
                    diff_label,
                    diff,
                    "This action does not change file contents.",
                )
                .into_any_element()
            } else {
                self.affected_paths(&preview.affected).into_any_element()
            })
        } else {
            columns
                .child(
                    div()
                        .w(relative(0.42))
                        .min_w_0()
                        .h_full()
                        .child(self.affected_paths(&preview.affected)),
                )
                .child(div().flex_1().min_w_0().h_full().child(diff_panel(
                    "decision-patch",
                    diff_label,
                    diff,
                    "This action does not change file contents.",
                )))
        };
        self.decision_frame()
            .child(self.decision_header("Inventory", format!("Change Preview · {name}"), cx))
            .child(
                div().id("decision-body").flex_1().min_h_0().overflow_y_scroll().p_5()
                    .flex().flex_col().gap_4()
                    .when(removals, |body| {
                        body.child(section_title("Choose action scope"))
                            .child(
                                div().flex().gap_3()
                                    .when(self.compact, |cards| cards.flex_col())
                                    .child(scope_card(
                                        "scope-unlink", remove_title, "Reversible",
                                        "Remove the selected agent entry. The preview lists each path that stays available.",
                                        action == Action::Remove, remove_agent.is_some() && !self.busy,
                                        ACCENT, Action::Remove, cx,
                                    ))
                                    .child(scope_card(
                                        "scope-delete", "Delete for all agents".into(), "Recoverable",
                                        delete_description,
                                        action == Action::Delete, !self.busy, DANGER, Action::Delete, cx,
                                    )),
                            )
                    })
                    .when(!removals, |body| body.child(
                        div().flex().flex_col().gap_2()
                            .child(section_title("Verified update"))
                            .children(preview.lines.iter().take(if already_exists { 2 } else { 1 }).map(|line| mono(line.clone())))
                    ))
                    .when_some(preview.blocker.as_ref(), |body, blocker| {
                        body.child(
                            warning_box("Local edits block this update", blocker.clone())
                                .child(
                                    div().flex().flex_wrap().gap_2()
                                        .child(button("inspect-local-diff", if show_local { "Show all changes" } else { "Inspect Local Diff" }, !preview.diff.is_empty(), cx, |view, _, cx| {
                                            view.decision_local_diff = !view.decision_local_diff;
                                            view.decision_diff = true;
                                            cx.notify();
                                        }))
                                        .child(decision_button("accept-stash", "Stash to Recovery & Update", preview.can_stash() && !self.busy, WARNING, cx, |view, _, cx| {
                                            view.accept_stash(cx);
                                        })),
                                ),
                        )
                    })
                    .when(already_exists, |body| body.child(
                        div().text_color(tone(MUTED)).child("This installation matches the verified source."),
                    ))
                    .when(self.compact, |body| {
                        body.child(
                            div().flex().gap_2()
                                .child(button("change-paths-tab", "Affected Paths", self.decision_diff, cx, |view, _, cx| {
                                    view.decision_diff = false;
                                    cx.notify();
                                }))
                                .child(button("change-diff-tab", "File Diff", !self.decision_diff, cx, |view, _, cx| {
                                    view.decision_diff = true;
                                    view.decision_local_diff = false;
                                    cx.notify();
                                })),
                        )
                    })
                    .child(columns),
            )
            .child(
                decision_footer()
                    .child(button("cancel-change", "Cancel (Esc)", !self.busy, cx, |view, _, cx| view.cancel_decision(cx)))
                    .child(div().flex_1())
                    .child(
                        div().text_xs().text_color(tone(MUTED))
                            .child(format!("{count} affected · {} unchanged", preview.affected.len().saturating_sub(count)))
                            .when(can_apply, |summary| {
                                summary.child(div().child(if preview.title == "Stash local changes and update" {
                                    "Local edits will be saved in Recovery before the update."
                                } else { "A snapshot will be saved in Recovery." }))
                            }),
                    )
                    .child(decision_button(
                        "apply-change", apply_label, can_apply,
                        if action == Action::Delete { DANGER } else { ACCENT }, cx,
                        |view, _, cx| view.confirm(cx),
                    )),
            )
            .into_any_element()
    }

    fn affected_paths(&self, paths: &[workflow::AffectedPath]) -> Stateful<Div> {
        pane("affected-paths")
            .child(pane_heading(format!("Affected Paths ({})", paths.len())))
            .child(
                div()
                    .id("affected-path-rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .when(paths.is_empty(), |body| {
                        body.child(
                            div()
                                .p_3()
                                .text_sm()
                                .text_color(tone(MUTED))
                                .child("No paths are scheduled to change."),
                        )
                    })
                    .children(paths.iter().map(|path| {
                        let effect = path.effect.to_ascii_uppercase();
                        let accent = match effect.as_str() {
                            "UNLINK" => WARNING,
                            "UNCHANGED" | "UNCHANGED COPY" => MUTED,
                            "TARGET REMOVED" | "MOVE TO RECOVERY" => DANGER,
                            _ => ACCENT,
                        };
                        div()
                            .p_3()
                            .border_b_1()
                            .border_color(tone(BORDER))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(if effect == "UNCHANGED COPY" {
                                        glyph("Git", GIT)
                                    } else if let Some(agent) = path.agents.first() {
                                        let color = match agent.as_str() {
                                            "Claude Code" => AMBER,
                                            "Codex" => CYAN,
                                            _ => ACCENT,
                                        };
                                        glyph(agent, color)
                                    } else {
                                        glyph("Shared", MUTED)
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(if path.agents.is_empty() {
                                                "Installation files".into()
                                            } else {
                                                path.agents.join(", ")
                                            }),
                                    )
                                    .child(pill(effect, accent)),
                            )
                            .child(mono(display_path(&path.path)))
                    })),
            )
    }

    pub(super) fn design_history(&self, cx: &Context<Self>) -> AnyElement {
        let conflict_count = self
            .restore_inspection
            .as_ref()
            .map_or(0, |item| item.conflicts.len());
        let total = self
            .history
            .iter()
            .fold(0u64, |total, entry| total.saturating_add(entry.bytes));
        let label = match total {
            0..=1023 => format!("{total} B"),
            1024..=1_048_575 => format!("{:.1} KB", total as f64 / 1024.0),
            _ => format!("{:.1} MB", total as f64 / 1_048_576.0),
        };
        self.decision_frame()
            .child(
                self.decision_header("Inventory", "Recovery", cx)
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_color(tone(MUTED))
                            .text_sm()
                            .child(format!("Snapshot storage · {label}")),
                    )
                    .child(button(
                        "manage-snapshots",
                        "Manage",
                        !self.history.is_empty(),
                        cx,
                        |view, _, cx| {
                            if let Some((_, store)) = &view.paths {
                                if let Err(error) = std::process::Command::new("explorer.exe")
                                    .arg(store)
                                    .spawn()
                                {
                                    view.status =
                                        format!("Unable to open snapshot storage. {error}");
                                    cx.notify();
                                }
                            }
                        },
                    )),
            )
            .child(
                div()
                    .id("recovery-timeline")
                    .track_focus(&self.history_focus)
                    .on_key_down(cx.listener(Self::history_key))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(section_title(format!(
                                "Past Changes ({} snapshots)",
                                self.history.len()
                            )))
                            .child(div().flex_1().h(px(1.0)).bg(tone(BORDER))),
                    )
                    .when(self.history.is_empty(), |body| {
                        body.child(
                            div()
                                .p_4()
                                .text_color(tone(MUTED))
                                .child("Your updates and removals will appear here."),
                        )
                    })
                    .children(
                        self.history
                            .iter()
                            .enumerate()
                            .map(|(index, item)| self.history_card(index, item, cx)),
                    ),
            )
            .child(
                decision_footer()
                    .child(div().text_color(tone(MUTED)).child(format!(
                        "{} recovery snapshots available",
                        self.history.len()
                    )))
                    .when(conflict_count > 0, |footer| {
                        footer.child(pill(format!("{conflict_count} restore conflicts"), WARNING))
                    })
                    .child(div().flex_1())
                    .child(button(
                        "check-interruptions",
                        "Check interrupted changes",
                        !self.busy,
                        cx,
                        |view, _, cx| view.recover(cx),
                    )),
            )
            .into_any_element()
    }

    fn history_card(&self, index: usize, item: &HistoryEntry, cx: &Context<Self>) -> Stateful<Div> {
        let path = item.paths.first();
        let name = path
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or(&item.id);
        let opened_conflict = self
            .restore
            .filter(|chosen| *chosen == index)
            .and_then(|_| self.restore_inspection.as_ref())
            .filter(|inspection| !inspection.conflicts.is_empty());
        let date = item
            .created
            .map(|timestamp| {
                let stamp = time::OffsetDateTime::from(timestamp);
                format!(
                    "{} {:02}:{:02} UTC",
                    stamp.date(),
                    stamp.hour(),
                    stamp.minute()
                )
            })
            .unwrap_or_else(|| "Undated".into());
        let (operation, accent) = snapshot_operation(item);
        pane(("snapshot", index))
            .px_4()
            .py_3()
            .h_auto()
            .flex_shrink_0()
            .gap_2()
            .border_color(tone(if self.history_selection == index {
                ACCENT
            } else {
                BORDER
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().text_xs().text_color(tone(MUTED)).child(date))
                    .child(pill(operation, accent))
                    .when(item.status != operations::Status::Applied, |header| {
                        header.child(pill(item.status.to_string(), MUTED))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name.to_string()),
                            )
                            .children(item.paths.iter().map(|path| mono(display_path(path)))),
                    )
                    .when(opened_conflict.is_none(), |row| {
                        row.child(decision_button(
                            ("snapshot-restore", index),
                            snapshot_restore_label(item),
                            !self.busy && item.status == operations::Status::Applied,
                            ACCENT,
                            cx,
                            move |view, _, cx| view.preview_restore(index, cx),
                        ))
                    }),
            )
            .when_some(opened_conflict, |card, inspection| {
                card.child(
                    warning_box(
                        "Restore conflict",
                        "Files at the original paths have changed since this snapshot.",
                    )
                    .children(inspection.conflicts.iter().map(|conflict| {
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(mono(display_path(&conflict.path)))
                            .child(mono(format!(
                                "Snapshot SHA {}    On disk SHA {}",
                                digest_label(conflict.saved_digest.as_deref()),
                                digest_label(conflict.current_digest.as_deref()),
                            )))
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(button(
                                ("compare-snapshot", index),
                                "Compare Diff",
                                !self.busy,
                                cx,
                                |view, _, cx| {
                                    view.restore_diff = !view.restore_diff;
                                    cx.notify();
                                },
                            ))
                            .child(button(
                                ("copy-snapshot", index),
                                "Restore as Side-by-Side Copy",
                                !self.busy && inspection.can_copy,
                                cx,
                                |view, _, cx| {
                                    view.prepare_restore_action(
                                        operations::RestoreMode::SideBySide,
                                        cx,
                                    );
                                },
                            ))
                            .child(decision_button(
                                ("overwrite-snapshot", index),
                                "Overwrite Disk",
                                !self.busy && inspection.can_overwrite,
                                WARNING,
                                cx,
                                |view, _, cx| {
                                    view.prepare_restore_action(
                                        operations::RestoreMode::Overwrite,
                                        cx,
                                    );
                                },
                            )),
                    )
                    .when(self.restore_diff, |conflict| {
                        let diffs = inspection
                            .conflicts
                            .iter()
                            .flat_map(|item| item.diff.iter().cloned())
                            .collect::<Vec<_>>();
                        conflict.child(div().h(px(250.0)).child(diff_panel(
                            "restore-patch",
                            "Snapshot diff",
                            &diffs,
                            "Only hashes are available for this change.",
                        )))
                    }),
                )
            })
            .when_some(
                self.restore
                    .filter(|selected| *selected == index)
                    .and(self.restore_conflict.as_ref()),
                |card, error| card.child(warning_box("Could not prepare recovery", error.clone())),
            )
    }

    fn restore_confirmation(
        &self,
        paths: &[PathBuf],
        resolution: Option<operations::RestoreMode>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (title, label, color) = match resolution {
            Some(operations::RestoreMode::SideBySide) => (
                "Review side-by-side copy",
                "Restore Side-by-Side Copy",
                ACCENT,
            ),
            Some(operations::RestoreMode::Overwrite) => {
                ("Review overwrite", "Overwrite Disk", WARNING)
            }
            None => ("Review restore", "Confirm restore", ACCENT),
        };
        let recovery_locations = self
            .restore
            .and_then(|index| self.history.get(index))
            .map(|item| item.recovery_locations.as_slice())
            .unwrap_or_default();
        self.decision_frame()
            .child(self.decision_header("Recovery", title, cx))
            .child(
                div().id("restore-paths").flex_1().min_h_0().overflow_y_scroll().p_5().flex().flex_col().gap_3()
                    .child(section_title("Affected paths"))
                    .child(
                        pane("restore-plan").h_auto().flex_shrink_0()
                            .children(paths.iter().map(|path| div().px_4().py_3().border_b_1().border_color(tone(BORDER)).child(mono(display_path(path))))),
                    )
                    .when(!recovery_locations.is_empty(), |body| {
                        body.child(section_title("Snapshot files"))
                            .child(pane("restore-snapshot-files").h_auto().flex_shrink_0()
                                .children(recovery_locations.iter().map(|path| {
                                    div().px_4().py_2().child(mono(display_path(path)))
                                })))
                    })
                    .when(resolution == Some(operations::RestoreMode::Overwrite), |body| body.child(warning_box(
                        "Existing files will be saved", "The app will create a new snapshot before replacing the files shown above.",
                    ))),
            )
            .child(
                decision_footer()
                    .child(button("cancel-restore", "Cancel (Esc)", !self.busy, cx, |view, _, cx| view.cancel_decision(cx)))
                    .child(div().flex_1())
                    .child(decision_button("confirm-restore", label, !self.busy, color, cx, |view, _, cx| view.confirm(cx))),
            )
            .into_any_element()
    }

    fn decision_header(
        &self,
        parent: &str,
        name: impl Into<SharedString>,
        cx: &Context<Self>,
    ) -> Div {
        let recovery = self.page == Page::History && self.restore.is_none();
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .py_4()
            .border_b_1()
            .border_color(tone(BORDER))
            .child(button(
                "back-from-decision",
                "←",
                !self.busy,
                cx,
                move |view, _, cx| {
                    if recovery {
                        view.page = Page::Inventory;
                    }
                    view.cancel_decision(cx);
                },
            ))
            .child(div().text_color(tone(MUTED)).child(parent.to_string()))
            .child(div().text_color(tone(MUTED)).child("/"))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_lg()
                    .child(name.into()),
            )
    }

    fn decision_frame(&self) -> Div {
        div().size_full().min_w_0().min_h_0().flex().flex_col()
    }
}

fn section_title(label: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(tone(MUTED))
        .child(label.into())
}

fn pane(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .size_full()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(tone(PANEL))
        .border_1()
        .border_color(tone(BORDER))
        .rounded_lg()
}

fn pane_heading(label: impl Into<SharedString>) -> Div {
    div()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(tone(BORDER))
        .flex_shrink_0()
        .bg(tone(ACTIVE))
        .child(section_title(label))
}

fn mono(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(MONO)
        .text_xs()
        .text_color(tone(MUTED))
        .child(text.into())
}

fn pill(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .px_2()
        .py(px(2.0))
        .rounded_md()
        .text_xs()
        .flex_shrink_0()
        .text_color(tone(color))
        .bg(tone(color).opacity(0.12))
        .child(text.into())
}

fn warning_box(title: impl Into<SharedString>, message: impl Into<SharedString>) -> Div {
    div()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(tone(WARNING).opacity(0.5))
        .bg(tone(WARNING).opacity(0.11))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_color(tone(WARNING))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(div().text_sm().child(message.into()))
}

fn decision_footer() -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_5()
        .py_3()
        .border_t_1()
        .border_color(tone(BORDER))
}

fn decision_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    enabled: bool,
    color: u32,
    cx: &Context<Explorer>,
    action: impl Fn(&mut Explorer, &mut Window, &mut Context<Explorer>) + Copy + 'static,
) -> Stateful<Div> {
    let background = tone(color);
    button_with_colors(
        id,
        label,
        enabled,
        cx,
        action,
        Some((background, button_ink(background))),
    )
    .font_weight(FontWeight::SEMIBOLD)
}

fn button_ink(background: Rgba) -> Rgba {
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(background.r)
        + 0.7152 * linear(background.g)
        + 0.0722 * linear(background.b);
    rgb(if luminance > 0.179 {
        0x080b12
    } else {
        0xffffff
    })
}

#[allow(clippy::too_many_arguments)]
fn scope_card(
    id: &'static str,
    title: String,
    badge: &'static str,
    description: impl Into<SharedString>,
    selected: bool,
    enabled: bool,
    color: u32,
    action: Action,
    cx: &Context<Explorer>,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(title.clone())
        .aria_toggled(if selected {
            Toggled::True
        } else {
            Toggled::False
        })
        .tab_stop(enabled && !selected)
        .flex_1()
        .min_w_0()
        .p_4()
        .min_h(px(105.0))
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .border_2()
        .bg(tone(color).opacity(if selected { 0.12 } else { 0.06 }))
        .border_color(tone(color).opacity(if selected { 1.0 } else { 0.35 }))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .size(px(12.0))
                        .rounded_full()
                        .flex_shrink_0()
                        .border_2()
                        .border_color(tone(color))
                        .when(selected, |mark| mark.bg(tone(color))),
                )
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(pill(badge, color)),
        )
        .child(
            div()
                .text_sm()
                .text_color(tone(MUTED))
                .child(description.into()),
        )
        .when(enabled && !selected, |card| {
            card.cursor_pointer()
                .hover(move |style| style.bg(tone(color).opacity(0.17)))
                .focus(|style| style.border_2().border_color(tone(TEXT)))
                .on_click(cx.listener(move |view, _, _, cx| view.prepare(action, cx)))
                .on_key_down(cx.listener(move |view, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        view.prepare(action, cx);
                        cx.stop_propagation();
                    }
                }))
        })
}

fn diff_panel(
    id: &'static str,
    label: impl Into<SharedString>,
    chunks: &[String],
    empty: &'static str,
) -> Stateful<Div> {
    let rows = patch_rows(chunks);
    let change_counts = rows
        .iter()
        .fold((0, 0), |(added, removed), row| match row.color {
            GIT => (added + 1, removed),
            DANGER => (added, removed + 1),
            _ => (added, removed),
        });
    pane(id)
        .child(
            pane_heading(label)
                .flex()
                .items_center()
                .gap_3()
                .child(div().flex_1())
                .when(change_counts.0 > 0, |header| {
                    header.child(pill(format!("+{}", change_counts.0), GIT))
                })
                .when(change_counts.1 > 0, |header| {
                    header.child(pill(format!("-{}", change_counts.1), DANGER))
                }),
        )
        .when(rows.is_empty(), |panel| {
            panel.child(div().p_4().text_color(tone(MUTED)).text_sm().child(empty))
        })
        .when(!rows.is_empty(), |panel| {
            panel.child(
                uniform_list((id, 0usize), rows.len(), move |range, _, _| {
                    range
                        .map(|index| {
                            let row = &rows[index];
                            let color = row.color;
                            let background = if matches!(color, GIT | DANGER) {
                                diff_fill(color)
                            } else {
                                tone(PANEL)
                            };
                            div()
                                .h(px(22.0))
                                .px_2()
                                .flex()
                                .items_center()
                                .gap_2()
                                .bg(background)
                                .child(
                                    div().w(px(32.0)).flex_shrink_0().text_right().child(mono(
                                        row.number
                                            .map(|number| number.to_string())
                                            .unwrap_or_default(),
                                    )),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_family(MONO)
                                        .text_xs()
                                        .text_color(tone(color))
                                        .child(row.text.clone()),
                                )
                        })
                        .collect::<Vec<_>>()
                })
                .size_full(),
            )
        })
}

struct PatchRow {
    number: Option<usize>,
    text: SharedString,
    color: u32,
}

struct PatchCursor {
    line: usize,
    left: usize,
}

impl PatchCursor {
    fn parse(range: &str) -> Option<Self> {
        let value = range.get(1..)?;
        let (line, left) = match value.split_once(',') {
            Some((line, count)) => (line.parse().ok()?, count.parse().ok()?),
            None => (value.parse().ok()?, 1),
        };
        Some(Self { line, left })
    }

    fn next(&mut self) -> usize {
        let current = self.line;
        self.line += 1;
        self.left = self.left.saturating_sub(1);
        current
    }
}

fn patch_rows(chunks: &[String]) -> Vec<PatchRow> {
    let mut positions: Option<(PatchCursor, PatchCursor)> = None;
    chunks
        .iter()
        .flat_map(|chunk| chunk.lines())
        .map(|line| {
            let (number, color) = if line.starts_with("@@ ") {
                let mut hunk = line.split_whitespace().skip(1);
                positions = hunk
                    .next()
                    .and_then(PatchCursor::parse)
                    .zip(hunk.next().and_then(PatchCursor::parse));
                (None, MUTED)
            } else if let Some((old, new)) = positions
                .as_mut()
                .filter(|(old, new)| old.left > 0 || new.left > 0)
            {
                match line.as_bytes().first().copied() {
                    Some(b'+') => (Some(new.next()), GIT),
                    Some(b'-') => (Some(old.next()), DANGER),
                    Some(b' ') => {
                        old.next();
                        (Some(new.next()), TEXT)
                    }
                    Some(b'\\') => (None, MUTED),
                    _ => {
                        positions = None;
                        (None, TEXT)
                    }
                }
            } else if line.starts_with("+++ ") || line.starts_with("--- ") || line.starts_with('\\')
            {
                (None, MUTED)
            } else {
                (None, TEXT)
            };
            PatchRow {
                number,
                text: line.to_owned().into(),
                color,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{DANGER, GIT, MUTED, TEXT, patch_rows};

    #[test]
    fn patch_uses_hunk_positions_and_distinguishes_headers_from_markdown() {
        let rows = patch_rows(&["--- Installed\n+++ Proposed\n@@ -12,2 +12,2 @@\n context\n--- old horizontal rule\n+++ new horizontal rule\n".into()]);
        assert_eq!((rows[0].number, rows[0].color), (None, MUTED));
        assert_eq!((rows[3].number, rows[3].color), (Some(12), TEXT));
        assert_eq!((rows[4].number, rows[4].color), (Some(13), DANGER));
        assert_eq!((rows[5].number, rows[5].color), (Some(13), GIT));
    }
}

fn digest_label(digest: Option<&str>) -> String {
    digest
        .map(|value| value.chars().take(8).collect())
        .unwrap_or_else(|| "Missing".into())
}

fn snapshot_operation(item: &HistoryEntry) -> (&str, u32) {
    let label = item.label.as_deref().unwrap_or("Saved snapshot");
    let accent = if label.to_ascii_lowercase().starts_with("delet") {
        DANGER
    } else if label.to_ascii_lowercase().starts_with("updat") {
        WARNING
    } else {
        ACCENT
    };
    (label, accent)
}

fn snapshot_restore_label(item: &HistoryEntry) -> &'static str {
    if item.link_only {
        "Restore Link"
    } else {
        "Restore"
    }
}
