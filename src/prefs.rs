use crate::assets::{BlockArt, BlockSetInfo, available_block_sets, texture_for};
use crate::window::Window;
use adw::prelude::*;
use std::rc::Rc;

fn switch_row(title: &str, subtitle: &str, active: bool) -> adw::SwitchRow {
    adw::SwitchRow::builder()
        .title(title)
        .subtitle(subtitle)
        .active(active)
        .build()
}

fn fill_preview(preview: &gtk::Box, set: BlockSetInfo) {
    while let Some(c) = preview.first_child() {
        preview.remove(&c);
    }
    let art = BlockArt::new(set);
    for v in 1..=8u8 {
        if let Some(pb) = art.pixbuf(v) {
            let pic = gtk::Picture::for_paintable(&texture_for(&pb, 64, art.is_pixel_art()));
            pic.set_size_request(32, 32);
            pic.set_can_shrink(true);
            preview.append(&pic);
        }
    }
}

pub fn show(win: &Rc<Window>) {
    let s = win.settings();
    let page = adw::PreferencesPage::new();

    let look = adw::PreferencesGroup::builder().title("Appearance").build();
    let sets = available_block_sets();
    let names: Vec<&str> = sets.iter().map(|b| b.name).collect();
    let selected = sets.iter().position(|b| b.id == s.block_set).unwrap_or(0);
    let blocks = adw::ComboRow::builder()
        .title("Block Set")
        .model(&gtk::StringList::new(&names))
        .selected(selected as u32)
        .build();
    look.add(&blocks);
    let preview = gtk::Box::builder()
        .spacing(4)
        .halign(gtk::Align::Center)
        .margin_top(12)
        .margin_bottom(12)
        .build();
    fill_preview(&preview, sets[selected]);
    let preview_row = adw::PreferencesRow::builder()
        .activatable(false)
        .child(&preview)
        .build();
    look.add(&preview_row);
    page.add(&look);

    let anim = adw::PreferencesGroup::builder()
        .title("Animation")
        .description("Turning animations off speeds up play, replays, and solutions")
        .build();
    let slide = switch_row(
        "Block Moves",
        "Animate blocks sliding sideways",
        s.piece_move_animation,
    );
    let gravity = switch_row("Gravity", "Animate falling blocks", s.gravity_animation);
    let erase = switch_row(
        "Block Erase",
        "Animate matching blocks disappearing",
        s.erase_animation,
    );
    let transitions = switch_row(
        "Transitions",
        "Animate the board when a level loads",
        s.transitions,
    );
    for r in [&slide, &gravity, &erase, &transitions] {
        anim.add(r);
    }
    page.add(&anim);

    let general = adw::PreferencesGroup::builder().title("General").build();
    let intro = switch_row(
        "Show Intro",
        "Play the intro animation when Vexed opens",
        s.show_intro,
    );
    general.add(&intro);
    page.add(&general);

    let dialog = adw::PreferencesDialog::new();
    dialog.add(&page);

    let apply = {
        let weak = Rc::downgrade(win);
        let (blocks, slide, gravity, erase, transitions, intro) = (
            blocks.clone(),
            slide.clone(),
            gravity.clone(),
            erase.clone(),
            transitions.clone(),
            intro.clone(),
        );
        let sets = sets.clone();
        Rc::new(move || {
            let Some(w) = weak.upgrade() else { return };
            let mut s = w.settings();
            s.block_set = sets[(blocks.selected() as usize).min(sets.len() - 1)]
                .id
                .to_string();
            s.piece_move_animation = slide.is_active();
            s.gravity_animation = gravity.is_active();
            s.erase_animation = erase.is_active();
            s.transitions = transitions.is_active();
            s.show_intro = intro.is_active();
            w.set_settings(s);
        })
    };
    {
        let apply = apply.clone();
        let preview = preview.clone();
        blocks.connect_selected_notify(move |c| {
            fill_preview(&preview, sets[(c.selected() as usize).min(sets.len() - 1)]);
            apply();
        });
    }
    for r in [&slide, &gravity, &erase, &transitions, &intro] {
        let apply = apply.clone();
        r.connect_active_notify(move |_| apply());
    }
    dialog.present(Some(&win.window));
}
