use super::*;

const NAME_WIDTH: f32 = 0.26;
const AGENT_WIDTH: f32 = 0.22;
const STATUS_WIDTH: f32 = 122.0;

impl Explorer {
    pub(super) fn design_inventory(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.entries.iter().chain(self.offline.values().flatten());
        let agent_entries = entries.clone().filter(|entry| {
            self.agent
                .as_ref()
                .is_none_or(|agent| entry.agents.contains(agent))
        });
        let count_scope = |scope: Scope| {
            agent_entries
                .clone()
                .filter(|entry| match scope {
                    Scope::All => true,
                    Scope::User => entry.project.is_none(),
                    Scope::Project => entry.project.is_some(),
                })
                .map(|entry| &entry.identity)
                .collect::<BTreeSet<_>>()
                .len()
        };
        let scopes = [
            ("scope-all", "All", Scope::All),
            ("scope-user", "User", Scope::User),
            ("scope-project", "Git Projects", Scope::Project),
        ];
        let scope_filters = div()
            .flex()
            .items_center()
            .gap_2()
            .child(table_label("Scope"))
            .children(scopes.into_iter().map(|(id, name, scope)| {
                filter_pill(
                    id,
                    format!("{name} ({})", count_scope(scope)),
                    self.scope == scope,
                    cx,
                    move |this, _, cx| {
                        this.scope = scope;
                        this.refilter_inventory(cx);
                    },
                )
            }));
        let drives = self.drives.iter().enumerate().map(|(index, drive)| {
            let count = agent_entries
                .clone()
                .filter(|entry| drive_name(&entry.path).as_ref() == Some(drive))
                .map(|entry| &entry.identity)
                .collect::<BTreeSet<_>>()
                .len();
            filter_pill(
                ("drive", index),
                format!("{drive} {count}"),
                self.drive.as_ref() == Some(drive),
                cx,
                move |this, _, cx| {
                    let drive = this.drives.iter().nth(index).cloned();
                    this.drive = if this.drive == drive { None } else { drive };
                    this.refilter_inventory(cx);
                },
            )
            .flex()
            .items_center()
            .gap_2()
            .flex_row_reverse()
            .child(glyph("Drive", MUTED))
        });
        let filter_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_6()
            .gap_y_2()
            .py_2()
            .border_b_1()
            .border_color(tone(BORDER))
            .child(scope_filters)
            .when(!self.drives.is_empty(), |element| {
                element.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(table_label("Drives"))
                        .children(drives),
                )
            });
        let header = table_cells(
            self.compact,
            table_label("Skill name"),
            table_label("Agents / topology"),
            table_label("Scope & path"),
            table_label("Status"),
        )
        .h(px(39.0))
        .border_b_1()
        .border_color(tone(BORDER))
        .bg(tone(PANEL));
        let content = if self.visible.is_empty() {
            let text = if self.scan.is_some() {
                "Discovered skills will appear here as the scan runs."
            } else if !self.query.is_empty() || self.scope != Scope::All || self.drive.is_some() {
                "No installations match these filters."
            } else {
                "No skill installations found."
            };
            div()
                .flex_1()
                .p_5()
                .text_color(tone(MUTED))
                .child(text)
                .into_any_element()
        } else {
            uniform_list(
                "phosphor-inventory-rows",
                self.visible.len(),
                cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                    range
                        .map(|index| this.design_inventory_row(index, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.scroll)
            .size_full()
            .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_3()
            .px(if self.compact { px(16.0) } else { px(24.0) })
            .pb_3()
            .child(filter_bar)
            .children(self.scan_banner(cx))
            .child(
                div()
                    .id("phosphor-inventory")
                    .role(Role::ListBox)
                    .aria_label("Skill installations")
                    .track_focus(&self.list_focus)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.modifiers.shift
                            && event.keystroke.key.eq_ignore_ascii_case("f10")
                        {
                            this.inventory_context_menu(false, window, cx);
                            cx.stop_propagation();
                        } else {
                            this.list_key(event, window, cx);
                        }
                    }))
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded_md()
                    .border_1()
                    .border_color(tone(BORDER))
                    .focus(|style| style.border_2().border_color(tone(ACCENT)))
                    .child(header)
                    .child(div().flex_1().min_h_0().overflow_hidden().child(content)),
            )
            .into_any_element()
    }

    fn refilter_inventory(&mut self, cx: &mut Context<Self>) {
        self.filter();
        if !self.visible.is_empty() {
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        cx.notify();
    }

    fn installation_entries(&self, identity: &Identity) -> impl Iterator<Item = &Skill> {
        self.groups
            .get(identity)
            .into_iter()
            .flatten()
            .map(|&index| &self.entries[index])
            .chain(self.offline.get(identity).into_iter().flatten())
    }

    fn representative_entry(&self, identity: &Identity) -> Option<&Skill> {
        let mut entries = self.installation_entries(identity);
        let first = entries.next()?;
        if first.linked {
            Some(
                entries
                    .find(|entry| !entry.linked && !entry.aliased_ancestor)
                    .unwrap_or(first),
            )
        } else {
            Some(first)
        }
    }

    fn design_inventory_row(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let target = self.visible[index].clone();
        let first = self
            .representative_entry(&target)
            .expect("visible installation has an entry");
        let selected = self.selected.as_ref() == Some(&target);
        let sibling = index
            .checked_sub(1)
            .and_then(|previous| self.representative_entry(&self.visible[previous]))
            .is_some_and(|previous| previous.name.eq_ignore_ascii_case(&first.name));
        let agents = self
            .installation_entries(&target)
            .flat_map(|entry| entry.agents.iter().map(String::as_str))
            .collect::<BTreeSet<_>>();
        let (topology_label, glyph_name, topology_color) = if agents.len() > 1 {
            (format!("Shared ({})", agents.len()), "Shared", SHARED)
        } else if first.project.is_some() {
            ("Git copy".into(), "Git", GIT)
        } else if let Some(agent) = agents.first() {
            let color = match *agent {
                "Claude Code" => AMBER,
                "Codex" => CYAN,
                _ => ACCENT,
            };
            ((*agent).to_owned(), *agent, color)
        } else {
            ("Unassigned".into(), "Skill", MUTED)
        };
        let (status, status_glyph, status_color) = if !self.groups.contains_key(&target) {
            if self.complete {
                ("Drive offline", "Offline", DANGER)
            } else {
                ("Awaiting scan", "Status", MUTED)
            }
        } else if self.offline.contains_key(&target) && self.complete {
            ("Entry offline", "Offline", DANGER)
        } else if first.managed {
            ("Managed", "Lock", WARNING)
        } else if let Some(status) = self.installation_status.get(&target) {
            let color = if *status == "Up to date" {
                GIT
            } else {
                WARNING
            };
            (*status, "Status", color)
        } else if first.git_tracked == Some(true) {
            ("Git tracked", "Git", GIT)
        } else {
            ("Available", "Status", GIT)
        };
        let path = display_path(&first.target);
        let name = if sibling {
            "↳ Independent copy".to_owned()
        } else {
            first.name.clone()
        };
        let name_cell = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(
                div()
                    .truncate()
                    .font_weight(if sibling {
                        FontWeight::NORMAL
                    } else {
                        FontWeight::SEMIBOLD
                    })
                    .text_color(tone(if sibling { MUTED } else { TEXT }))
                    .child(name),
            )
            .when(self.compact, |element| {
                element.child(
                    div()
                        .truncate()
                        .text_xs()
                        .font_family("Cascadia Mono")
                        .text_color(tone(MUTED))
                        .child(path.clone()),
                )
            });
        div()
            .id(("phosphor-skill", index))
            .role(Role::ListBoxOption)
            .aria_selected(selected)
            .aria_label(format!(
                "{}, {topology_label}, {status}, {path}",
                first.name
            ))
            .cursor_pointer()
            .bg(tone(if selected { ACTIVE } else { CANVAS }))
            .hover(|style| style.bg(tone(PANEL)))
            .border_b_1()
            .border_color(tone(BORDER))
            .h(if self.compact { px(57.0) } else { px(49.0) })
            .child(
                table_cells(
                    self.compact,
                    name_cell,
                    topology_badge(topology_label, glyph_name, topology_color),
                    div()
                        .text_xs()
                        .font_family("Cascadia Mono")
                        .text_color(tone(MUTED))
                        .truncate()
                        .child(path),
                    topology_badge(status, status_glyph, status_color),
                )
                .size_full(),
            )
            .on_click({
                let target = target.clone();
                cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.select_installation(target.clone(), cx);
                    if event.click_count() == 2 {
                        this.open_details(window, cx);
                    } else {
                        window.focus(&this.list_focus, cx);
                    }
                    cx.notify();
                })
            })
            .on_aux_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.is_secondary() {
                    this.select_installation(target.clone(), cx);
                    window.focus(&this.list_focus, cx);
                    this.inventory_context_menu(true, window, cx);
                    cx.stop_propagation();
                }
            }))
    }

    fn inventory_context_menu(&mut self, mouse: bool, window: &mut Window, cx: &mut Context<Self>) {
        let entries = self.selected_entries();
        let Some(first) = entries.first() else {
            return;
        };
        let connected = self.groups.contains_key(&first.identity);
        let removal = self.removal_preview_action(&entries, connected);
        let path = first.target.clone();
        let result = native_inventory_menu(window, mouse, connected, removal.is_some());
        match result {
            1 => self.open_directory(&path, false, cx),
            2 => cx.write_to_clipboard(ClipboardItem::new_string(display_path(&path))),
            3 => {
                if let Some(action) = removal {
                    self.prepare(action, cx);
                }
            }
            4 => self.open_directory(&path, true, cx),
            _ => {}
        }
    }

    fn removal_preview_action(&self, entries: &[Skill], connected: bool) -> Option<Action> {
        let first = entries.first()?;
        let eligible = connected
            && self.complete
            && !self.busy
            && self.roots.is_empty()
            && !self.offline.contains_key(&first.identity)
            && !entries.iter().any(|entry| entry.managed);
        if !eligible {
            return None;
        }
        if self
            .agent
            .as_deref()
            .and_then(|agent| workflow::removable_entry(entries, agent))
            .is_some()
        {
            Some(Action::Remove)
        } else if entries
            .iter()
            .any(|entry| !entry.linked && !entry.aliased_ancestor)
        {
            Some(Action::Delete)
        } else {
            None
        }
    }

    fn open_directory(&mut self, path: &std::path::Path, terminal: bool, cx: &mut Context<Self>) {
        let directory = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        if !directory.is_dir() {
            self.status = "The installation folder is unavailable.".into();
            cx.notify();
            return;
        }
        let windows = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let result = if terminal {
            let directory = display_path(directory);
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .ok_or_else(|| std::io::Error::other("Windows Terminal alias is unavailable"))
                .and_then(|local| {
                    std::process::Command::new(local.join("Microsoft/WindowsApps/wt.exe"))
                        .args(["-d", &directory])
                        .spawn()
                })
                .or_else(|_| {
                    let mut command = std::process::Command::new(windows.join("System32/cmd.exe"));
                    command.arg("/D").current_dir(directory);
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::CommandExt;
                        const CREATE_NEW_CONSOLE: u32 = 0x10;
                        command.creation_flags(CREATE_NEW_CONSOLE);
                    }
                    command.spawn()
                })
        } else {
            std::process::Command::new(windows.join("explorer.exe"))
                .arg(display_path(directory))
                .spawn()
        };
        if let Err(error) = result {
            self.status = format!("Could not open the installation folder. {error}");
            cx.notify();
        }
    }

    pub(super) fn design_details(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.selected_entries();
        let Some(first) = entries.first() else {
            return div()
                .flex_1()
                .p_6()
                .text_color(tone(MUTED))
                .child("Select an installation in Inventory to see its details.")
                .into_any_element();
        };
        let first = entries
            .iter()
            .find(|entry| !entry.linked && !entry.aliased_ancestor)
            .unwrap_or(first);
        let agent_count = entries
            .iter()
            .flat_map(|entry| entry.agents.iter())
            .collect::<BTreeSet<_>>()
            .len();
        let related = self
            .groups
            .keys()
            .chain(self.offline.keys())
            .find(|identity| {
                **identity != first.identity
                    && self
                        .representative_entry(identity)
                        .is_some_and(|entry| entry.name.eq_ignore_ascii_case(&first.name))
            })
            .cloned();
        let related_entries = related.as_ref().map(|identity| {
            self.installation_entries(identity)
                .cloned()
                .collect::<Vec<_>>()
        });
        let physical = self.groups.contains_key(&first.identity);
        let can_change = physical
            && self.complete
            && !self.busy
            && self.roots.is_empty()
            && !self.offline.contains_key(&first.identity)
            && !entries.iter().any(|entry| entry.managed);
        let has_direct = entries
            .iter()
            .any(|entry| !entry.linked && !entry.aliased_ancestor);
        let removal = self.removal_preview_action(&entries, physical);
        let removal_action = removal.unwrap_or(Action::Delete);
        let unavailable = !physical || self.offline.contains_key(&first.identity);
        let document = self
            .inspected_document
            .as_ref()
            .filter(|(name, _)| name == &first.name);
        let source_line = document.and_then(|(_, lines)| lines.get(1)).cloned();
        let path = first.target.clone();
        let copy_path = display_path(&path);
        let heading = match first.project {
            Some(_) => "Git project copy",
            None if agent_count > 1 => "Shared installation",
            _ => "User installation",
        };
        let cards = div()
            .flex()
            .when(self.compact, |element| element.flex_col())
            .gap_3()
            .child(installation_card(heading, first, &entries, source_line))
            .when_some(related_entries, |element, related_entries| {
                let related_first = related_entries
                    .iter()
                    .find(|entry| !entry.linked && !entry.aliased_ancestor)
                    .or_else(|| related_entries.first());
                if let Some(related_first) = related_first {
                    let heading = if related_first.project.is_some() {
                        "Independent Git copy"
                    } else {
                        "User installation"
                    };
                    element.child(installation_card(
                        heading,
                        related_first,
                        &related_entries,
                        None,
                    ))
                } else {
                    element
                }
            });
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                button(
                    "details-update",
                    "Update skill",
                    can_change && has_direct,
                    cx,
                    |this, _, cx| {
                        this.prepare(Action::Update, cx);
                    },
                )
                .when(can_change && has_direct, |element| {
                    element
                        .bg(tinted(ACCENT))
                        .text_color(tone(ACCENT))
                        .border_color(tone(ACCENT))
                }),
            )
            .child(
                button(
                    "details-removal",
                    "Remove / Delete",
                    removal.is_some(),
                    cx,
                    move |this, _, cx| {
                        this.prepare(removal_action, cx);
                    },
                )
                .when(removal.is_some(), |element| {
                    element
                        .bg(tinted(DANGER))
                        .text_color(tone(DANGER))
                        .border_color(tone(DANGER).opacity(0.5))
                }),
            );
        div()
            .id("phosphor-skill-details")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .px(if self.compact { px(16.0) } else { px(24.0) })
            .py_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .child(button(
                                "details-back",
                                "‹ Inventory",
                                true,
                                cx,
                                |this, window, cx| {
                                    this.page = Page::Inventory;
                                    window.focus(&this.list_focus, cx);
                                    cx.notify();
                                },
                            ))
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(first.name.clone()),
                            ),
                    )
                    .child(actions),
            )
            .when(!first.description.is_empty(), |element| {
                element.child(
                    div()
                        .text_color(tone(MUTED))
                        .child(first.description.clone()),
                )
            })
            .child(
                div()
                    .border_t_1()
                    .border_color(tone(BORDER))
                    .pt_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(table_label("Topology & ownership"))
                    .child(cards),
            )
            .when(unavailable, |element| {
                element.child(availability_alert(
                    "An installation entry is offline. Reconnect its drive to make changes.",
                    DANGER,
                ))
            })
            .child(
                div()
                    .rounded_md()
                    .overflow_hidden()
                    .border_1()
                    .border_color(tone(BORDER))
                    .child(
                        div()
                            .bg(tone(PANEL))
                            .border_b_1()
                            .border_color(tone(BORDER))
                            .p_3()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .font_family("Cascadia Mono")
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("SKILL.md"),
                                    )
                                    .child(div().text_xs().text_color(tone(MUTED)).child(heading)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .children(
                                        related
                                            .into_iter()
                                            .map(|identity| switch_copy_button(identity, cx)),
                                    )
                                    .child(copy_path_button(copy_path, cx))
                                    .child(open_directory_button(path, physical, cx)),
                            ),
                    )
                    .child(document_body(document, self.detail_error.as_deref())),
            )
            .into_any_element()
    }
}

fn table_cells(
    compact: bool,
    name: impl IntoElement,
    topology: impl IntoElement,
    path: impl IntoElement,
    status: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .child(
            div()
                .when(compact, |cell| cell.flex_1())
                .when(!compact, |cell| cell.w(relative(NAME_WIDTH)))
                .min_w_0()
                .child(name),
        )
        .child(
            div()
                .when(compact, |cell| cell.w(px(130.0)))
                .when(!compact, |cell| cell.w(relative(AGENT_WIDTH)))
                .min_w_0()
                .overflow_hidden()
                .child(topology),
        )
        .children((!compact).then(|| div().flex_1().min_w_0().child(path)))
        .child(
            div()
                .w(px(STATUS_WIDTH))
                .min_w_0()
                .flex_shrink_0()
                .child(status),
        )
}

fn table_label(label: &'static str) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tone(MUTED))
        .child(label)
}

fn topology_badge(label: impl Into<SharedString>, icon_kind: &str, color: u32) -> Div {
    div().flex().items_center().gap_1().child(
        div()
            .flex()
            .items_center()
            .gap_1()
            .max_w_full()
            .px_2()
            .py(px(3.0))
            .rounded_md()
            .border_1()
            .border_color(tone(color).opacity(0.45))
            .bg(tone(color).opacity(0.12))
            .text_color(tone(color))
            .text_xs()
            .child(glyph(icon_kind, color))
            .child(div().truncate().child(label.into())),
    )
}

fn filter_pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &Context<Explorer>,
    select: impl Fn(&mut Explorer, &mut Window, &mut Context<Explorer>) + Copy + 'static,
) -> Stateful<Div> {
    button(id, label, true, cx, select).when(active, |pill| {
        pill.bg(tone(ACTIVE))
            .border_color(tone(ACCENT))
            .text_color(tone(ACCENT))
    })
}

fn installation_card(
    heading: &str,
    first: &Skill,
    entries: &[Skill],
    source: Option<String>,
) -> Div {
    let color = if first.project.is_some() { GIT } else { SHARED };
    let controller_label = first.controller.clone();
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_3()
        .rounded_md()
        .border_1()
        .border_color(tone(color).opacity(0.45))
        .bg(tinted(color))
        .p_3()
        .child(topology_badge(
            heading.to_owned(),
            if first.project.is_some() {
                "Git"
            } else {
                "Shared"
            },
            color,
        ))
        .child(
            div()
                .text_xs()
                .text_color(tone(MUTED))
                .child(controller_label),
        )
        .when_some(first.project.as_ref(), |card, project| {
            card.child(
                div()
                    .text_xs()
                    .text_color(tone(GIT))
                    .child(match &first.git_branch {
                        Some(branch) => format!("{} ({branch})", wrap_detail_path(project)),
                        None => wrap_detail_path(project),
                    }),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(table_label("Physical path"))
                .child(
                    div()
                        .text_xs()
                        .font_family("Cascadia Mono")
                        .child(wrap_detail_path(&first.target)),
                ),
        )
        .children(source.map(|source| div().text_xs().text_color(tone(MUTED)).child(source)))
        .children(entries.iter().map(|entry| {
            let agents = if entry.agents.is_empty() {
                "Unassigned entry".into()
            } else {
                entry.agents.join(", ")
            };
            div()
                .pt_2()
                .border_t_1()
                .border_color(tone(BORDER))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(agents),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(tone(MUTED))
                        .font_family("Cascadia Mono")
                        .child(wrap_detail_path(&entry.path)),
                )
        }))
}

fn wrap_detail_path(path: &std::path::Path) -> String {
    display_path(path).replace('\\', "\\\u{200b}")
}

fn availability_alert(text: &'static str, color: u32) -> Div {
    div()
        .p_3()
        .rounded_md()
        .bg(tone(color).opacity(0.12))
        .border_1()
        .border_color(tone(color).opacity(0.45))
        .text_color(tone(color))
        .child(text)
}

fn document_body(document: Option<&(String, Vec<String>)>, error: Option<&str>) -> AnyElement {
    let Some((_, lines)) = document else {
        return div()
            .p_4()
            .text_color(tone(MUTED))
            .child(error.unwrap_or("Loading SKILL.md…").to_owned())
            .into_any_element();
    };
    let body: Vec<_> = lines
        .iter()
        .skip_while(|line| !line.is_empty())
        .skip(1)
        .collect();
    let mut in_header = false;
    div()
        .p_3()
        .font_family("Cascadia Mono")
        .text_xs()
        .flex()
        .flex_col()
        .children(body.iter().take(1500).enumerate().map(|(index, &line)| {
            let color = if line == "---" {
                in_header = !in_header;
                SHARED
            } else if in_header {
                GIT
            } else if line.starts_with('#') {
                ACCENT
            } else {
                TEXT
            };
            div()
                .flex()
                .items_start()
                .gap_3()
                .py(px(2.0))
                .child(
                    div()
                        .min_w(px(27.0))
                        .text_right()
                        .text_color(tone(MUTED))
                        .child((index + 1).to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(tone(color))
                        .child(line.clone()),
                )
        }))
        .when(body.len() > 1500, |element| {
            element.child(div().pt_2().text_color(tone(MUTED)).child(
                "Preview shows the first 1,500 lines. Open directory to view the full file.",
            ))
        })
        .into_any_element()
}

fn switch_copy_button(identity: Identity, cx: &Context<Explorer>) -> Stateful<Div> {
    div()
        .id("details-switch-copy")
        .role(Role::Button)
        .tab_stop(true)
        .aria_label("Switch copy")
        .border_1()
        .border_color(tone(BORDER))
        .rounded_md()
        .px_2()
        .py_1()
        .cursor_pointer()
        .hover(|style| style.bg(tone(ACTIVE)))
        .focus(|style| style.border_2().border_color(tone(ACCENT)))
        .child("Switch copy")
        .on_click({
            let identity = identity.clone();
            cx.listener(move |this, _, _, cx| {
                this.select_installation(identity.clone(), cx);
            })
        })
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                this.select_installation(identity.clone(), cx);
                cx.stop_propagation();
            }
        }))
}

fn copy_path_button(path: String, cx: &Context<Explorer>) -> Stateful<Div> {
    div()
        .id("details-copy-path")
        .role(Role::Button)
        .tab_stop(true)
        .aria_label("Copy physical path")
        .border_1()
        .border_color(tone(BORDER))
        .rounded_md()
        .px_2()
        .py_1()
        .cursor_pointer()
        .hover(|style| style.bg(tone(ACTIVE)))
        .focus(|style| style.border_2().border_color(tone(ACCENT)))
        .child("Copy path")
        .on_click({
            let path = path.clone();
            cx.listener(move |_, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(path.clone()))
            })
        })
        .on_key_down(cx.listener(move |_, event: &KeyDownEvent, _, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
                cx.stop_propagation();
            }
        }))
}

fn open_directory_button(path: PathBuf, enabled: bool, cx: &Context<Explorer>) -> Stateful<Div> {
    let action = move |this: &mut Explorer, cx: &mut Context<Explorer>| {
        this.open_directory(&path, false, cx);
    };
    div()
        .id("details-open-dir")
        .role(Role::Button)
        .tab_stop(enabled)
        .aria_label("Open directory")
        .border_1()
        .border_color(tone(BORDER))
        .rounded_md()
        .px_2()
        .py_1()
        .child("Open directory")
        .when(enabled, |element| {
            let keyboard = action.clone();
            element
                .cursor_pointer()
                .hover(|style| style.bg(tone(ACTIVE)))
                .focus(|style| style.border_2().border_color(tone(ACCENT)))
                .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        keyboard(this, cx);
                        cx.stop_propagation();
                    }
                }))
        })
}

#[cfg(windows)]
fn native_inventory_menu(window: &Window, mouse: bool, directory: bool, removal: bool) -> u32 {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;

    type Handle = *mut c_void;
    #[repr(C)]
    struct ScreenPoint {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreatePopupMenu() -> Handle;
        fn DestroyMenu(menu: Handle) -> i32;
        fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
        fn TrackPopupMenu(
            menu: Handle,
            flags: u32,
            x: i32,
            y: i32,
            reserved: i32,
            owner: Handle,
            area: *const c_void,
        ) -> u32;
        fn GetCursorPos(point: *mut ScreenPoint) -> i32;
        fn ClientToScreen(owner: Handle, point: *mut ScreenPoint) -> i32;
    }
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return 0;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return 0;
    };
    let owner = handle.hwnd.get() as Handle;
    let scale = window.scale_factor();
    let mut point = ScreenPoint {
        x: (280.0 * scale) as i32,
        y: (200.0 * scale) as i32,
    };
    let positioned = unsafe {
        if mouse {
            GetCursorPos(&mut point)
        } else {
            ClientToScreen(owner, &mut point)
        }
    };
    if positioned == 0 {
        return 0;
    }
    let menu = unsafe { CreatePopupMenu() };
    if menu.is_null() {
        return 0;
    }
    // AppendMenuW copies each NUL-terminated label. The popup is owned by this
    // stack frame and returns the chosen command without sending WM_COMMAND.
    const MF_GRAYED: u32 = 0x0001;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_NONOTIFY: u32 = 0x0080;
    const TPM_RETURNCMD: u32 = 0x0100;
    let actions = [
        (1, "Open in File Explorer", directory),
        (2, "Copy Physical Path", true),
        (3, "Preview Removal", removal),
        (4, "Reveal in Terminal", directory),
    ];
    let populated = actions.into_iter().all(|(id, label, enabled)| {
        let label: Vec<_> = label.encode_utf16().chain([0]).collect();
        unsafe {
            AppendMenuW(
                menu,
                if enabled { 0 } else { MF_GRAYED },
                id,
                label.as_ptr(),
            ) != 0
        }
    });
    let command = if populated {
        unsafe {
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
                point.x,
                point.y,
                0,
                owner,
                std::ptr::null(),
            )
        }
    } else {
        0
    };
    unsafe { DestroyMenu(menu) };
    command
}

#[cfg(not(windows))]
fn native_inventory_menu(_: &Window, _: bool, _: bool, _: bool) -> u32 {
    0
}
