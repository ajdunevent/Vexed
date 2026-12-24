use crate::storage;
use crate::window::{Window, fmt_score};
use adw::prelude::*;
use gtk::{gio, glib};
use std::rc::{Rc, Weak};
use vexed::packs::write_ini;

fn dialog_shell(
    title: &str,
    width: i32,
    height: i32,
    content: &impl IsA<gtk::Widget>,
) -> (adw::Dialog, adw::HeaderBar) {
    let header = adw::HeaderBar::new();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(content));
    let dialog = adw::Dialog::builder()
        .title(title)
        .content_width(width)
        .content_height(height)
        .child(&view)
        .build();
    (dialog, header)
}

fn scrolled_list() -> (gtk::ScrolledWindow, gtk::ListBox) {
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_valign(gtk::Align::Start);
    let clamp = adw::Clamp::builder()
        .maximum_size(600)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .child(&list)
        .build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&clamp)
        .build();
    (scroll, list)
}

struct Levels {
    win: Weak<Window>,
    dialog: adw::Dialog,
    nav: adw::NavigationView,
    packs_page: adw::NavigationPage,
    packs_list: gtk::ListBox,
}

/// Packs page with the current pack's levels on top when `at_levels`.
pub fn levels(win: &Rc<Window>, at_levels: bool) {
    let nav = adw::NavigationView::new();
    let dialog = adw::Dialog::builder()
        .title("Levels")
        .content_width(460)
        .content_height(640)
        .child(&nav)
        .build();
    let (scroll, packs_list) = scrolled_list();
    let header = adw::HeaderBar::new();
    let import = gtk::Button::builder()
        .icon_name("document-open-symbolic")
        .tooltip_text("Import Level Pack…")
        .build();
    header.pack_start(&import);
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&scroll));
    let packs_page = adw::NavigationPage::with_tag(&toolbar, "Level Packs", "packs");
    let ctx = Rc::new(Levels {
        win: Rc::downgrade(win),
        dialog: dialog.clone(),
        nav: nav.clone(),
        packs_page: packs_page.clone(),
        packs_list: packs_list.clone(),
    });
    fill_pack_list(&ctx);

    let weak = Rc::downgrade(&ctx);
    packs_list.connect_row_activated(move |_, row| {
        if let Some(ctx) = weak.upgrade() {
            let page = levels_page(&ctx, row.index() as usize);
            ctx.nav.push(&page);
        }
    });

    let weak = Rc::downgrade(&ctx);
    import.connect_clicked(move |_| {
        if let Some(ctx) = weak.upgrade() {
            import_pack(&ctx);
        }
    });

    // Callbacks hold weak references, so the dialog keeps the context alive.
    let keep = std::cell::RefCell::new(Some(ctx.clone()));
    dialog.connect_closed(move |_| {
        keep.borrow_mut().take();
    });

    if at_levels {
        nav.replace(&[packs_page, levels_page(&ctx, win.current_pack())]);
    } else {
        nav.add(&packs_page);
    }
    dialog.present(Some(&win.window));
}

fn score_badge(best: u32, par: u32) -> gtk::Label {
    let (text, class) = match best.cmp(&par) {
        std::cmp::Ordering::Less => (fmt_score(best as i32 - par as i32), "under"),
        std::cmp::Ordering::Equal => ("Par".to_string(), "par"),
        std::cmp::Ordering::Greater => (format!("+{}", best - par), "over"),
    };
    let badge = gtk::Label::new(Some(&text));
    badge.add_css_class("score-badge");
    badge.add_css_class(class);
    badge.add_css_class("numeric");
    badge.set_valign(gtk::Align::Center);
    badge
}

fn levels_page(ctx: &Rc<Levels>, pack: usize) -> adw::NavigationPage {
    let Some(win) = ctx.win.upgrade() else {
        return adw::NavigationPage::new(&gtk::Box::new(gtk::Orientation::Vertical, 0), "");
    };
    let (scroll, list) = scrolled_list();
    let (current_pack, current_level) = (win.current_pack(), win.current_level());
    let mut current_row = None;
    let name = win.with_state(|st| {
        let entry = &st.library[pack];
        let prog = st.pack_progress(pack);
        let here = if pack == current_pack {
            current_level
        } else {
            prog.current_level
        };
        for (i, level) in entry.pack.levels.iter().enumerate() {
            let title = match &level.title {
                Some(t) => format!("{}: {t}", i + 1),
                None => format!("Level {}", i + 1),
            };
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(&title))
                .build();
            let unlocked = prog.is_unlocked(i);
            let par = level.par();
            let par_text = par.map_or("?".to_string(), |p| p.to_string());
            let best = prog.best(i).filter(|_| prog.is_solved(i));
            if unlocked {
                let moves = match best {
                    Some(b) => format!("{b} / {par_text}"),
                    None => format!("– / {par_text}"),
                };
                let l = gtk::Label::new(Some(&moves));
                l.add_css_class("dim-label");
                l.add_css_class("numeric");
                row.add_suffix(&l);
            }
            match (best, par) {
                (Some(b), Some(p)) => row.add_suffix(&score_badge(b, p)),
                _ if unlocked => row.add_suffix(&gtk::Box::builder().width_request(36).build()),
                _ => {}
            }
            if i == here {
                row.add_prefix(&gtk::Image::from_icon_name("object-select-symbolic"));
                current_row = Some(row.clone());
            } else if !unlocked {
                row.add_prefix(&gtk::Image::from_icon_name("vexed-locked-symbolic"));
            } else {
                row.add_prefix(&gtk::Box::builder().width_request(16).build());
            }
            row.set_sensitive(unlocked);
            row.set_activatable(unlocked);
            list.append(&row);
        }
        entry.name().to_string()
    });

    let export = gtk::Button::builder().label("Export Pack").build();
    export.add_css_class("pill");
    let weak = Rc::downgrade(&win);
    export.connect_clicked(move |_| {
        if let Some(w) = weak.upgrade() {
            export_pack(&w, pack);
        }
    });
    let clear = gtk::Button::builder().label("Clear Solved Levels").build();
    clear.add_css_class("destructive-action");
    clear.set_sensitive(win.with_state(|st| {
        let p = st.pack_progress(pack);
        p.solved_levels >= 0 || p.penalty != 0
    }));
    clear.add_css_class("pill");
    if let Some(clamp) = scroll
        .child()
        .and_then(|v| v.first_child())
        .and_then(|c| c.downcast::<adw::Clamp>().ok())
        && let Some(inner) = clamp.child()
    {
        let column = gtk::Box::new(gtk::Orientation::Vertical, 18);
        clamp.set_child(Some(&column));
        column.append(&inner);
        let buttons = gtk::Box::builder()
            .spacing(12)
            .halign(gtk::Align::Center)
            .margin_bottom(18)
            .build();
        buttons.append(&export);
        buttons.append(&clear);
        column.append(&buttons);
    }

    let header = adw::HeaderBar::new();
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&scroll));
    let page = adw::NavigationPage::new(&toolbar, &name);

    let weak = Rc::downgrade(ctx);
    list.connect_row_activated(move |_, row| {
        let level = row.index() as usize;
        let Some(ctx) = weak.upgrade() else { return };
        let Some(w) = ctx.win.upgrade() else { return };
        ctx.dialog.close();
        if pack == w.current_pack() && level == w.current_level() {
            return;
        }
        w.confirm_leave_level(move |w| w.play_level(pack, level));
    });

    let weak = Rc::downgrade(ctx);
    clear.connect_clicked(move |_| {
        let Some(ctx) = weak.upgrade() else { return };
        let Some(w) = ctx.win.upgrade() else { return };
        let weak = Rc::downgrade(&ctx);
        w.confirm_clear(pack, move || {
            if let Some(ctx) = weak.upgrade() {
                fill_pack_list(&ctx);
                let page = levels_page(&ctx, pack);
                ctx.nav.replace(&[ctx.packs_page.clone(), page]);
            }
        });
    });

    if let Some(row) = current_row {
        page.connect_shown(move |_| {
            row.grab_focus();
        });
    }
    page
}

fn import_pack(ctx: &Rc<Levels>) {
    let Some(w) = ctx.win.upgrade() else { return };
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Vexed Level Packs"));
    for pattern in ["*.ini", "*.INI", "*.pdb", "*.PDB"] {
        filter.add_pattern(pattern);
    }
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let chooser = gtk::FileDialog::builder()
        .title("Import Level Pack")
        .filters(&filters)
        .modal(true)
        .build();
    let weak = Rc::downgrade(ctx);
    chooser.open(Some(&w.window), gio::Cancellable::NONE, move |res| {
        let (Some(ctx), Ok(file)) = (weak.upgrade(), res) else {
            return;
        };
        let name = file
            .basename()
            .and_then(|b| b.file_stem().map(|s| s.to_string_lossy().to_string()))
            .unwrap_or_else(|| "Imported Pack".into());
        let weak = Rc::downgrade(&ctx);
        file.load_contents_async(gio::Cancellable::NONE, move |res| {
            let Some(ctx) = weak.upgrade() else { return };
            let Some(w) = ctx.win.upgrade() else { return };
            let bytes = match res {
                Ok((b, _)) => b,
                Err(e) => {
                    w.toast(&format!("Could not read the file: {e}"));
                    return;
                }
            };
            match w.with_state(|st| storage::import_pack(&name, &bytes, st.library)) {
                Ok(entry) => {
                    let levels = entry.pack.levels.len();
                    w.add_pack(entry);
                    w.toast(&format!("Imported “{name}” with {levels} levels"));
                    fill_pack_list(&ctx);
                }
                Err(e) => w.toast(&format!("Could not import “{name}”: {e}")),
            }
        });
    });
}

fn fill_pack_list(ctx: &Rc<Levels>) {
    let Some(win) = ctx.win.upgrade() else { return };
    let list = &ctx.packs_list;
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    win.with_state(|st| {
        for (i, entry) in st.library.iter().enumerate() {
            let prog = st.pack_progress(i);
            let pack = &entry.pack;
            let mut subtitle = pack.description.clone().unwrap_or_default();
            if let Some(a) = &pack.author {
                if !subtitle.is_empty() {
                    subtitle.push('\n');
                }
                subtitle.push_str(&format!("by {a}"));
            }
            let row = adw::ActionRow::builder()
                .title(glib::markup_escape_text(entry.name()))
                .subtitle(glib::markup_escape_text(&subtitle))
                .subtitle_lines(3)
                .activatable(true)
                .build();
            if i == st.pack {
                row.add_prefix(&gtk::Image::from_icon_name("object-select-symbolic"));
            } else {
                row.add_prefix(&gtk::Box::builder().width_request(16).build());
            }
            let solved = (prog.solved_levels + 1).max(0);
            let score = prog.score(&pack.pars(), if i == st.pack { st.play_moves } else { 0 });
            let stats = gtk::Label::new(Some(&format!(
                "{solved}/{}\nScore {}",
                pack.levels.len(),
                fmt_score(score)
            )));
            stats.set_justify(gtk::Justification::Right);
            stats.add_css_class("dim-label");
            stats.add_css_class("numeric");
            stats.add_css_class("caption");
            row.add_suffix(&stats);

            if !entry.bundled {
                let delete = gtk::Button::builder()
                    .icon_name("user-trash-symbolic")
                    .tooltip_text("Remove…")
                    .valign(gtk::Align::Center)
                    .sensitive(i != st.pack)
                    .build();
                delete.add_css_class("flat");
                let weak = Rc::downgrade(ctx);
                delete.connect_clicked(move |_| {
                    if let Some(ctx) = weak.upgrade() {
                        confirm_delete(&ctx, i);
                    }
                });
                row.add_suffix(&delete);
            }
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            list.append(&row);
        }
    });
}

fn export_pack(win: &Rc<Window>, index: usize) {
    let (name, text) = win.with_state(|st| {
        let e = &st.library[index];
        (e.name().to_string(), write_ini(&e.pack))
    });
    let chooser = gtk::FileDialog::builder()
        .title("Export Level Pack")
        .initial_name(format!("{name}.ini"))
        .modal(true)
        .build();
    let weak = Rc::downgrade(win);
    chooser.save(Some(&win.window), gio::Cancellable::NONE, move |res| {
        let (Some(w), Ok(file)) = (weak.upgrade(), res) else {
            return;
        };
        let weak = Rc::downgrade(&w);
        file.replace_contents_async(
            text.into_bytes(),
            None,
            false,
            gio::FileCreateFlags::REPLACE_DESTINATION,
            gio::Cancellable::NONE,
            move |res| {
                if let Some(w) = weak.upgrade() {
                    match res {
                        Ok(_) => w.toast("Level pack exported"),
                        Err((_, e)) => w.toast(&format!("Could not export: {e}")),
                    }
                }
            },
        );
    });
}

fn confirm_delete(ctx: &Rc<Levels>, index: usize) {
    let Some(win) = ctx.win.upgrade() else { return };
    let name = win.with_state(|st| st.library[index].name().to_string());
    let alert = adw::AlertDialog::new(
        Some("Remove Level Pack?"),
        Some(&format!(
            "“{name}” and your progress in it will be removed."
        )),
    );
    alert.add_responses(&[("cancel", "_Cancel"), ("remove", "_Remove")]);
    alert.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
    alert.set_close_response("cancel");
    let weak = Rc::downgrade(ctx);
    alert.connect_response(None, move |_, r| {
        if r != "remove" {
            return;
        }
        let Some(ctx) = weak.upgrade() else { return };
        let Some(w) = ctx.win.upgrade() else { return };
        if let Err(e) = w.with_state(|st| storage::delete_pack(&st.library[index])) {
            w.toast(&format!("Could not remove “{name}”: {e}"));
            return;
        }
        w.remove_pack(index);
        fill_pack_list(&ctx);
    });
    alert.present(Some(&ctx.dialog));
}

const HELP: &[(&str, &str)] = &[
    (
        "Goal",
        "Clear every block from the level. When two or more blocks of the same kind touch, they all disappear. Try to finish in par or fewer moves.",
    ),
    (
        "Moving Blocks",
        "Drag a block left or right and let go over an empty space. It slides until it reaches that space or until something happens, such as falling or matching.\n\nOr tap a block to select it, then tap an empty space. The space can be on any row; the block moves along its own row to that column.\n\nBlocks fall when there is nothing under them. Walls never move.",
    ),
    (
        "Scoring",
        "Par is the number of moves in the stored solution. Each solved level scores the moves you took above or below par, so lower is better and beating par gives a negative score. Your pack score is the total. Showing a solution adds 5 unless you have already solved that level at or under par.",
    ),
    (
        "Tools",
        "Undo takes back your last move and Redo puts it back. Memorize saves the current position and Recall returns to it. Restart starts the level over; Redo can still step through the moves you made.\n\nPress and hold a block, or hold the secondary mouse button on it, to show only blocks of that kind. The row below the board counts the blocks left of each kind; hold one to check that kind.\n\nReplay plays back your best solve of the level, or your moves so far if you have not solved it. Show Solution steps through the stored solution.",
    ),
    (
        "Levels and Packs",
        "Use the arrows beside the title to move between levels. You can play any level up to one past the highest you have solved. Click the title to see the pack's levels with your scores; go back from there to switch packs, import .ini and Palm .pdb packs, or clear a pack's solved levels.",
    ),
    (
        "Keyboard",
        "Arrow keys move the cursor and Space or Enter selects a block; with a block selected, Left and Right move it one space. Hold B to check the block under the cursor. Escape clears the selection.\n\nCtrl+Z Undo · Ctrl+Shift+Z Redo · Ctrl+S Memorize · Ctrl+L Recall · Ctrl+R Restart · Alt+Left and Alt+Right change level · Ctrl+G Levels · Ctrl+P Level Packs · Ctrl+H Show Solution",
    ),
];

pub fn how_to_play(win: &Rc<Window>) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
    content.set_margin_top(12);
    content.set_margin_bottom(24);
    content.set_margin_start(18);
    content.set_margin_end(18);
    for (heading, body) in HELP {
        let h = gtk::Label::new(Some(heading));
        h.add_css_class("heading");
        h.set_xalign(0.0);
        let b = gtk::Label::new(Some(body));
        b.set_wrap(true);
        b.set_xalign(0.0);
        let section = gtk::Box::new(gtk::Orientation::Vertical, 6);
        section.append(&h);
        section.append(&b);
        content.append(&section);
    }
    let clamp = adw::Clamp::builder()
        .maximum_size(560)
        .child(&content)
        .build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&clamp)
        .build();
    let (dialog, _) = dialog_shell("How to Play", 480, 620, &scroll);
    dialog.present(Some(&win.window));
}

pub fn about(win: &Rc<Window>) {
    let about = adw::AboutDialog::builder()
        .application_name("Vexed")
        .application_icon("net.dunevent.Vexed")
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name("Vexed contributors")
        .license_type(gtk::License::Gpl30)
        .comments("Clear the board by bringing matching blocks together. A port of the classic Palm OS puzzle game.")
        .website("https://dev.dunevent.net/aj/Vexed")
        .issue_url("https://dev.dunevent.net/aj/Vexed/issues")
        .copyright("© 2026 Vexed contributors")
        .build();
    about.add_link("Donate", "https://dunevent.net/donate");
    about.add_credit_section(Some("Original Vexed"), &["James McCombe"]);
    about.add_credit_section(
        Some("Vexed SourceForge Project"),
        &[
            "Mark Ingebretson",
            "Wolfgang Gaertner",
            "Scott Ludwig",
            "Daniel Holth",
            "Marcin Orlowski",
        ],
    );
    about.add_credit_section(
        Some("Original Graphics"),
        &["Matt McClintock", "David Croy", "Lukasz Grupa"],
    );
    about.add_credit_section(
        Some("Level Packs"),
        &["Vexed Development Team", "James McCombe", "Steve Haynal"],
    );
    about.add_credit_section(
        Some("SuperTuxKart Characters"),
        &[
            "Anthony “yeKcim” Carré",
            "betharatux1 (Indro)",
            "Néd J. “jymis” Édoire",
        ],
    );
    about.add_legal_section(
        "SuperTuxKart Characters",
        Some("Character icons from SuperTuxKart. Tux, Gnu, Nolok, Pidgin, Puffy, and Adiumy © 2010 Anthony “yeKcim” Carré; Amanda © 2012 betharatux1 (Indro); Kiki © 2017 Néd J. “jymis” Édoire.\nAmanda is licensed under the GPL, Kiki under CC0 and the others under GPL 2.0."),
        gtk::License::Unknown,
        None,
    );
    about.add_legal_section(
        "Original Vexed",
        Some("Copyright © 1999 James McCombe\nCopyright © 2001–2006 The Vexed SourceForge Project\nLevel packs and original graphics are licensed under the GPL 2.0 or later."),
        gtk::License::Unknown,
        None,
    );
    about.present(Some(&win.window));
}

pub fn congratulations(win: &Rc<Window>, score: i32) {
    let art = win.art();
    let area = gtk::DrawingArea::builder()
        .height_request(180)
        .hexpand(true)
        .build();
    let start = glib::monotonic_time();
    area.set_draw_func(move |a, cr, w, h| {
        let t = (glib::monotonic_time() - start) as f64 / 1e6;
        let scale = a.scale_factor() as f64;
        for k in 0..24u32 {
            let seed = (k.wrapping_mul(2_654_435_761) >> 8) as f64 / 16_777_216.0;
            let speed = 60.0 + seed * 90.0;
            let size = 22.0 + seed * 18.0;
            let x = (seed * 7.3).fract() * (w as f64 - size);
            let y = ((t * speed + seed * h as f64 * 3.0) % (h as f64 + size * 2.0)) - size;
            let block = (k % 8) as u8 + 1;
            art.draw(cr, block, x, y, size, size, 0.9, scale);
        }
    });
    area.add_tick_callback(|a, _| {
        a.queue_draw();
        glib::ControlFlow::Continue
    });
    let verdict = match score {
        0 => "Par!",
        s if s < 0 => "Under Par",
        _ => "Over Par",
    };
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_bottom(24);
    let heading = gtk::Label::new(Some("Level Pack Completed!"));
    heading.add_css_class("title-2");
    let score_label = gtk::Label::new(Some(&format!("Final Score {}", fmt_score(score))));
    score_label.add_css_class("title-4");
    score_label.add_css_class("numeric");
    let verdict_label = gtk::Label::new(Some(verdict));
    verdict_label.add_css_class("dim-label");
    let ok = gtk::Button::with_label("Play Again");
    ok.add_css_class("pill");
    ok.add_css_class("suggested-action");
    ok.set_halign(gtk::Align::Center);
    ok.set_margin_top(12);
    content.append(&area);
    content.append(&heading);
    content.append(&score_label);
    content.append(&verdict_label);
    content.append(&ok);
    let (dialog, _) = dialog_shell("Congratulations", 380, -1, &content);
    let d = dialog.clone();
    ok.connect_clicked(move |_| {
        d.close();
    });
    dialog.present(Some(&win.window));
}
