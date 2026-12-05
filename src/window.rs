use crate::assets::{self, BlockArt};
use crate::board_view::{AnimSettings, BoardView, Intent};
use crate::dialogs;
use crate::storage::{self, PackEntry, ProgressMap, Settings};
use adw::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use vexed::core::board::Direction;
use vexed::core::game::{
    LevelPlay, Move, PackProgress, SOLUTION_PENALTY, SavedLevel, parse_solution,
};

const STEP_PAUSE: Duration = Duration::from_millis(220);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Play,
    Replay,
    Solution,
}

struct SolutionState {
    moves: Vec<Move>,
    shown: usize,
    running: bool,
}

struct State {
    settings: Settings,
    library: Vec<PackEntry>,
    progress: ProgressMap,
    pack: usize,
    play: LevelPlay,
    memorized: Option<Vec<Move>>,
    mode: Mode,
    solution: Option<SolutionState>,
    cheat: Option<u32>,
}

impl State {
    fn entry(&self) -> &PackEntry {
        &self.library[self.pack]
    }

    fn progress(&self) -> PackProgress {
        self.progress
            .get(self.entry().name())
            .cloned()
            .unwrap_or_default()
    }

    fn progress_mut(&mut self) -> &mut PackProgress {
        let name = self.library[self.pack].name().to_string();
        self.progress.entry(name).or_default()
    }

    fn level(&self) -> usize {
        self.progress()
            .current_level
            .min(self.entry().pack.levels.len() - 1)
    }

    fn score(&self) -> i32 {
        self.progress()
            .score(&self.entry().pack.pars(), self.play.move_count())
    }

    fn save_level(&mut self) {
        let level = self.level();
        let moves = self.play.moves().to_vec();
        let memorized = self.memorized.clone();
        let redo = self.play.redo_moves().to_vec();
        self.progress_mut().in_progress = Some(SavedLevel {
            level,
            moves,
            memorized,
            redo,
        });
        storage::save_progress(&self.progress);
    }
}

pub struct Window {
    pub window: adw::ApplicationWindow,
    main_stack: gtk::Stack,
    view: Rc<BoardView>,
    toasts: adw::ToastOverlay,
    title: gtk::Label,
    subtitle: gtk::Label,
    moves_label: gtk::Label,
    score_label: gtk::Label,
    bottom_stack: gtk::Stack,
    solution_label: gtk::Label,
    solution_play: gtk::Button,
    replay_label: gtk::Label,
    remaining_box: crate::tally::Tally,
    state: RefCell<State>,
    art: RefCell<Rc<BlockArt>>,
    generation: Cell<u64>,
    intro: RefCell<Option<Rc<crate::intro::Intro>>>,
}

fn icon_button(icon: &str, tooltip: &str, action: &str) -> gtk::Button {
    let b = gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(tooltip)
        .action_name(action)
        .build();
    b.add_css_class("flat");
    b.update_property(&[gtk::accessible::Property::Label(tooltip)]);
    b
}

fn main_menu() -> gio::Menu {
    let menu = gio::Menu::new();
    let s4 = gio::Menu::new();
    s4.append(Some("_Preferences"), Some("win.preferences"));
    s4.append(Some("_How to Play"), Some("win.help"));
    s4.append(Some("_About Vexed"), Some("win.about"));
    menu.append_section(None, &s4);
    menu
}

impl Window {
    pub fn new(app: &adw::Application) -> Rc<Self> {
        let settings = Settings::load();
        let library = storage::load_library();
        let mut progress = storage::load_progress();
        progress.values_mut().for_each(PackProgress::migrate);
        let pack = library
            .iter()
            .position(|e| e.name() == settings.current_pack)
            .unwrap_or(0);
        let art = BlockArt::new(assets::block_set(&settings.block_set));
        let first_board = library[pack].pack.levels[0].board.clone();

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Vexed")
            .default_width(settings.window_width)
            .default_height(settings.window_height)
            .width_request(360)
            .height_request(400)
            .build();
        if settings.maximized {
            window.maximize();
        }

        let view = BoardView::new(first_board, art.clone());
        let title = gtk::Label::builder()
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .single_line_mode(true)
            .build();
        title.add_css_class("title");
        let subtitle = gtk::Label::builder()
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .single_line_mode(true)
            .build();
        subtitle.add_css_class("caption");
        subtitle.add_css_class("dim-label");
        let chevron = gtk::Image::from_icon_name("vexed-pan-down-symbolic");
        chevron.set_pixel_size(9);
        chevron.add_css_class("dim-label");
        let subtitle_row = gtk::Box::builder()
            .spacing(3)
            .halign(gtk::Align::Center)
            .build();
        subtitle_row.append(&chevron);
        subtitle_row.append(&subtitle);
        let title_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .build();
        title_box.append(&title);
        title_box.append(&subtitle_row);
        let header = adw::HeaderBar::new();
        let title_button = gtk::Button::builder()
            .child(&title_box)
            .tooltip_text("Levels")
            .build();
        title_button.connect_clicked(|b| {
            let _ = b.activate_action("win.select-level", None);
        });
        title_button.add_css_class("flat");
        let title_group = gtk::Box::builder().spacing(2).build();
        title_group.append(&icon_button(
            "go-first-symbolic",
            "First Level",
            "win.first",
        ));
        title_group.append(&icon_button(
            "go-previous-symbolic",
            "Previous Level",
            "win.previous",
        ));
        title_group.append(&title_button);
        title_group.append(&icon_button("go-next-symbolic", "Next Level", "win.next"));
        title_group.append(&icon_button(
            "go-last-symbolic",
            "Last Unsolved Level",
            "win.last",
        ));
        header.set_title_widget(Some(&title_group));
        let menu_button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(&main_menu())
            .tooltip_text("Main Menu")
            .primary(true)
            .build();
        header.pack_end(&menu_button);

        let moves_label = gtk::Label::new(None);
        moves_label.add_css_class("numeric");
        let score_label = gtk::Label::new(None);
        score_label.add_css_class("numeric");
        let labels = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(24)
            .build();
        labels.add_css_class("dim-label");
        labels.append(&moves_label);
        labels.append(&score_label);
        labels.set_halign(gtk::Align::Center);
        labels.set_margin_top(10);

        let remaining_box = crate::tally::Tally::new();
        remaining_box.set_height_request(36);
        remaining_box.set_margin_bottom(6);
        remaining_box.update_property(&[gtk::accessible::Property::Label("Blocks Remaining")]);

        let board_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        board_box.append(&labels);
        view.area.set_margin_start(8);
        view.area.set_margin_end(8);
        board_box.append(&view.area);
        board_box.append(&remaining_box);

        let play_bar = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .halign(gtk::Align::Center)
            .spacing(2)
            .build();
        for (icon, tip, action) in [
            ("edit-undo-symbolic", "Undo", "win.undo"),
            ("edit-redo-symbolic", "Redo", "win.redo"),
            (
                "vexed-memorize-symbolic",
                "Memorize Position",
                "win.memorize",
            ),
            ("vexed-recall-symbolic", "Recall Position", "win.recall"),
            ("view-refresh-symbolic", "Restart Level", "win.restart"),
        ] {
            play_bar.append(&icon_button(icon, tip, action));
        }
        let sep = gtk::Separator::new(gtk::Orientation::Vertical);
        sep.set_margin_start(6);
        sep.set_margin_end(6);
        play_bar.append(&sep);
        for (icon, tip, action) in [
            ("media-playback-start-symbolic", "Replay", "win.replay"),
            ("vexed-solution-symbolic", "Show Solution", "win.solution"),
        ] {
            play_bar.append(&icon_button(icon, tip, action));
        }

        let solution_label = gtk::Label::new(None);
        solution_label.add_css_class("numeric");
        let solution_play = icon_button(
            "media-playback-pause-symbolic",
            "Pause",
            "win.solution-toggle",
        );
        let solution_bar = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .halign(gtk::Align::Center)
            .spacing(2)
            .build();
        solution_bar.append(&icon_button(
            "media-skip-backward-symbolic",
            "Restart Solution",
            "win.solution-restart",
        ));
        solution_bar.append(&icon_button(
            "go-previous-symbolic",
            "Step Back",
            "win.solution-back",
        ));
        solution_bar.append(&solution_play);
        solution_bar.append(&icon_button(
            "go-next-symbolic",
            "Step Forward",
            "win.solution-step",
        ));
        let done = gtk::Button::with_label("Done");
        done.set_action_name(Some("win.solution-done"));
        done.add_css_class("suggested-action");
        done.set_margin_start(12);
        solution_bar.append(&done);

        let replay_label = gtk::Label::new(Some("Replaying…"));
        let replay_bar = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .halign(gtk::Align::Center)
            .spacing(12)
            .build();
        replay_bar.append(&replay_label);
        let stop = gtk::Button::with_label("Stop");
        stop.set_action_name(Some("win.replay-stop"));
        replay_bar.append(&stop);

        let bottom_stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .hhomogeneous(false)
            .margin_top(6)
            .margin_bottom(6)
            .build();
        bottom_stack.add_named(&play_bar, Some("play"));
        let solution_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        solution_box.append(&solution_label);
        solution_box.append(&solution_bar);
        bottom_stack.add_named(&solution_box, Some("solution"));
        bottom_stack.add_named(&replay_bar, Some("replay"));
        let bottom = gtk::Box::new(gtk::Orientation::Vertical, 0);
        bottom.add_css_class("toolbar");
        bottom.append(&bottom_stack);
        // The bar sits in a GtkWindowHandle, which maximizes on double click.
        let no_maximize = gtk::GestureClick::new();
        no_maximize.connect_pressed(|g, n, _, _| {
            if n > 1 {
                g.set_state(gtk::EventSequenceState::Claimed);
            }
        });
        bottom.add_controller(no_maximize);

        let toolbar_view = adw::ToolbarView::new();
        toolbar_view.add_top_bar(&header);
        toolbar_view.set_content(Some(&board_box));
        toolbar_view.add_bottom_bar(&bottom);
        toolbar_view.set_bottom_bar_style(adw::ToolbarStyle::Raised);

        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&toolbar_view));

        let main_stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(400)
            .build();
        main_stack.add_named(&toasts, Some("game"));
        window.set_content(Some(&main_stack));

        let play = LevelPlay::new(library[pack].pack.levels[0].board.clone());
        let win = Rc::new(Self {
            window,
            main_stack,
            view,
            toasts,
            title,
            subtitle,
            moves_label,
            score_label,
            bottom_stack,
            solution_label,
            solution_play,
            replay_label,
            remaining_box,
            state: RefCell::new(State {
                settings,
                library,
                progress,
                pack,
                play,
                memorized: None,
                mode: Mode::Play,
                solution: None,
                cheat: None,
            }),
            art: RefCell::new(art),
            generation: Cell::new(0),
            intro: RefCell::new(None),
        });
        win.apply_settings();
        win.setup_actions();
        win.setup_view();
        win.restore_level(false);
        win.setup_window_state();
        win
    }

    pub fn present(self: &Rc<Self>) {
        let show = self.state.borrow().settings.show_intro;
        if show {
            let intro = crate::intro::Intro::new(BlockArt::new(assets::block_set("vexed")));
            let weak = Rc::downgrade(self);
            intro.connect_show_toggled(move |show| {
                if let Some(w) = weak.upgrade() {
                    let mut s = w.settings();
                    s.show_intro = show;
                    w.set_settings(s);
                }
            });
            self.main_stack.add_named(&intro.widget, Some("intro"));
            self.main_stack.set_visible_child_name("intro");
            let weak = Rc::downgrade(self);
            intro.connect_finished(move || {
                if let Some(w) = weak.upgrade() {
                    w.main_stack.set_visible_child_name("game");
                    w.view.area.grab_focus();
                    let w2 = w.clone();
                    glib::timeout_add_local_once(Duration::from_millis(600), move || {
                        if let Some(intro) = w2.intro.take() {
                            w2.main_stack.remove(&intro.widget);
                        }
                    });
                }
            });
            intro.view.set_anim_settings(self.anim_settings());
            intro.start();
            *self.intro.borrow_mut() = Some(intro);
        }
        self.window.present();
        self.view.area.grab_focus();
    }

    fn anim_settings(&self) -> AnimSettings {
        let s = &self.state.borrow().settings;
        AnimSettings {
            slide: s.piece_move_animation,
            gravity: s.gravity_animation,
            erase: s.erase_animation,
            transitions: s.transitions,
        }
    }

    pub fn apply_settings(&self) {
        self.view.set_anim_settings(self.anim_settings());
        let id = self.state.borrow().settings.block_set.clone();
        if self.art.borrow().info.id != id {
            let art = BlockArt::new(assets::block_set(&id));
            *self.art.borrow_mut() = art.clone();
            self.view.set_art(art);
            self.refresh_remaining();
        }
        self.state.borrow().settings.save();
    }

    pub fn settings(&self) -> Settings {
        self.state.borrow().settings.clone()
    }

    pub fn set_settings(&self, settings: Settings) {
        self.state.borrow_mut().settings = settings;
        self.apply_settings();
    }

    pub fn art(&self) -> Rc<BlockArt> {
        self.art.borrow().clone()
    }

    pub fn toast(&self, text: &str) {
        let t = adw::Toast::new(text);
        t.set_timeout(3);
        self.toasts.add_toast(t);
    }

    fn setup_window_state(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |w| {
            if let Some(win) = weak.upgrade() {
                let mut st = win.state.borrow_mut();
                let (width, height) = w.default_size();
                st.settings.window_width = width;
                st.settings.window_height = height;
                st.settings.maximized = w.is_maximized();
                st.settings.save();
                drop(st);
                if win.state.borrow().mode == Mode::Play {
                    win.state.borrow_mut().save_level();
                }
            }
            glib::Propagation::Proceed
        });
    }

    fn setup_view(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.view.connect_intent(move |intent| {
            if let Some(w) = weak.upgrade() {
                w.on_intent(intent);
            }
        });
    }

    fn bump_generation(&self) -> u64 {
        let g = self.generation.get() + 1;
        self.generation.set(g);
        g
    }

    fn setup_actions(self: &Rc<Self>) {
        let add = |name: &str, f: fn(&Rc<Self>)| {
            let action = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(w) = weak.upgrade() {
                    f(&w);
                }
            });
            self.window.add_action(&action);
        };
        add("undo", |w| w.undo());
        add("redo", |w| w.redo());
        add("memorize", |w| w.memorize());
        add("recall", |w| w.recall());
        add("restart", |w| w.confirm_restart());
        add("first", |w| w.navigate(Nav::First));
        add("previous", |w| w.navigate(Nav::Previous));
        add("next", |w| w.navigate(Nav::Next));
        add("last", |w| w.navigate(Nav::Last));
        add("select-level", |w| dialogs::levels(w, true));
        add("level-packs", |w| dialogs::levels(w, false));
        add("replay", |w| w.replay());
        add("replay-stop", |w| w.stop_replay());
        add("solution", |w| w.confirm_solution());
        add("solution-toggle", |w| w.solution_toggle());
        add("solution-step", |w| w.solution_step());
        add("solution-back", |w| w.solution_back());
        add("solution-restart", |w| w.solution_restart());
        add("solution-done", |w| w.end_solution());
        add("preferences", crate::prefs::show);
        add("help", dialogs::how_to_play);
        add("about", dialogs::about);
    }

    pub fn refresh_remaining(&self) {
        let counts = self.view.board().block_counts();
        self.view.check_block(None);
        self.remaining_box.clear();
        let mut buttons = Vec::new();
        let art = self.art();
        for (i, &n) in counts.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let item = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            if let Some(pb) = art.pixbuf(i as u8 + 1) {
                let pic = gtk::Image::from_paintable(Some(&assets::texture_for(
                    &pb,
                    48,
                    art.is_pixel_art(),
                )));
                pic.set_pixel_size(22);
                item.append(&pic);
            }
            let l = gtk::Label::new(Some(&n.to_string()));
            l.add_css_class("numeric");
            l.add_css_class("caption-heading");
            item.append(&l);
            let button = gtk::Button::builder()
                .child(&item)
                .tooltip_text("Hold to show only these blocks")
                .focus_on_click(false)
                .build();
            button.add_css_class("flat");
            button.update_property(&[gtk::accessible::Property::Label(&format!(
                "{n} of block type {}",
                i + 1
            ))]);
            let block = i as u8 + 1;
            // Claimed so the button's own gesture doesn't cancel the hold.
            let hold = gtk::GestureClick::builder()
                .button(0)
                .propagation_phase(gtk::PropagationPhase::Capture)
                .build();
            let view = self.view.clone();
            hold.connect_pressed(move |g, _, _, _| {
                g.set_state(gtk::EventSequenceState::Claimed);
                if let Some(w) = g.widget() {
                    w.set_state_flags(gtk::StateFlags::ACTIVE, false);
                }
                view.check_block(Some(block));
            });
            let view = self.view.clone();
            let release = move |g: &gtk::Gesture| {
                if let Some(w) = g.widget() {
                    w.unset_state_flags(gtk::StateFlags::ACTIVE);
                }
                view.check_block(None);
            };
            let r = release.clone();
            hold.connect_released(move |g, _, _, _| r(g.upcast_ref()));
            hold.connect_cancel(move |g, _| release(g.upcast_ref()));
            button.add_controller(hold);
            let keys = gtk::EventControllerKey::new();
            let view = self.view.clone();
            keys.connect_key_pressed(move |_, key, _, _| {
                if matches!(key, gdk::Key::space | gdk::Key::Return | gdk::Key::KP_Enter) {
                    view.check_block(Some(block));
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            let view = self.view.clone();
            keys.connect_key_released(move |_, _, _, _| view.check_block(None));
            button.add_controller(keys);
            buttons.push(button);
        }
        let split = buttons.len().div_ceil(2);
        for group in [&buttons[..split], &buttons[split..]] {
            if group.is_empty() {
                continue;
            }
            let row = gtk::Box::builder()
                .spacing(4)
                .halign(gtk::Align::Center)
                .build();
            for b in group {
                row.append(b);
            }
            self.remaining_box.add_group(&row);
        }
    }

    fn set_enabled(&self, name: &str, enabled: bool) {
        if let Some(a) = self.window.lookup_action(name)
            && let Ok(a) = a.downcast::<gio::SimpleAction>()
        {
            a.set_enabled(enabled);
        }
    }

    pub fn update_ui(&self) {
        let st = self.state.borrow();
        let entry = st.entry();
        let level = st.level();
        let prog = st.progress();
        let lvl = &entry.pack.levels[level];
        let mut title = match &lvl.title {
            Some(t) => format!("{}: {t}", level + 1),
            None => format!("Level {}", level + 1),
        };
        if st.mode == Mode::Solution {
            title = format!("Solution: {title}");
        }
        self.title.set_label(&title);
        self.subtitle.set_label(entry.name());
        self.window.set_title(Some(&format!("{title} – Vexed")));
        let made = st.play.move_count();
        self.moves_label.set_label(&match lvl.par() {
            Some(par) => format!("Moves {made} / {par}"),
            None => format!("Moves {made}"),
        });
        self.score_label
            .set_label(&format!("Score {}", fmt_score(st.score())));
        let playing = st.mode == Mode::Play;
        let has_moves = !st.play.moves().is_empty();
        let n = entry.pack.levels.len();
        self.set_enabled("undo", playing && has_moves);
        self.set_enabled("memorize", playing);
        self.set_enabled("recall", playing && st.memorized.is_some());
        self.set_enabled("restart", playing && has_moves);
        self.set_enabled("first", playing && level > 0);
        self.set_enabled("previous", playing && level > 0);
        self.set_enabled(
            "next",
            playing && level + 1 < n && (prog.can_advance() || st.cheat.is_some()),
        );
        self.set_enabled("last", playing && level < prog.last_playable(n));
        for a in ["select-level", "level-packs"] {
            self.set_enabled(a, playing);
        }
        self.set_enabled("redo", playing && !st.play.redo_moves().is_empty());
        self.set_enabled(
            "replay",
            playing && (has_moves || prog.best_moves(level).is_some()),
        );
        self.set_enabled("solution", playing && lvl.has_valid_solution());
        if let Some(sol) = &st.solution {
            self.solution_label
                .set_label(&format!("Move {} of {}", sol.shown, sol.moves.len()));
            let (icon, tip) = if sol.running {
                ("media-playback-pause-symbolic", "Pause")
            } else {
                ("media-playback-start-symbolic", "Play")
            };
            self.solution_play.set_icon_name(icon);
            self.solution_play.set_tooltip_text(Some(tip));
            self.set_enabled("solution-back", sol.shown > 0);
            self.set_enabled("solution-step", sol.shown < sol.moves.len());
        }
        let page = match st.mode {
            Mode::Play => "play",
            Mode::Replay => "replay",
            Mode::Solution => "solution",
        };
        self.bottom_stack.set_visible_child_name(page);
        drop(st);
        self.refresh_remaining();
    }

    fn restore_level(&self, transition: bool) {
        {
            let mut st = self.state.borrow_mut();
            let level = st.level();
            let board = st.entry().pack.levels[level].board.clone();
            let saved = st.progress().in_progress.filter(|s| s.level == level);
            st.play = LevelPlay::with_moves(
                board,
                saved.as_ref().map(|s| s.moves.clone()).unwrap_or_default(),
            );
            if let Some(s) = &saved {
                st.play.set_redo(s.redo.clone());
            }
            st.memorized = saved.and_then(|s| s.memorized);
            st.cheat = st.cheat.map(|_| 0);
        }
        let board = self.state.borrow().play.board().clone();
        self.view.set_board(board, transition);
        self.update_ui();
    }

    pub fn go_to_level(&self, level: usize) {
        self.bump_generation();
        {
            let mut st = self.state.borrow_mut();
            let p = st.progress_mut();
            p.current_level = level;
            p.in_progress = None;
            st.memorized = None;
            storage::save_progress(&st.progress);
        }
        self.restore_level(true);
    }

    /// Resumes saved moves when `level` is the pack's current level.
    pub fn play_level(&self, pack: usize, level: usize) {
        if pack != self.current_pack() {
            self.switch_pack(pack);
        }
        if level != self.current_level() {
            self.go_to_level(level);
        }
    }

    pub fn switch_pack(&self, index: usize) {
        if self.state.borrow().mode != Mode::Play {
            return;
        }
        self.bump_generation();
        {
            let mut st = self.state.borrow_mut();
            st.save_level();
            st.pack = index;
            st.settings.current_pack = st.entry().name().to_string();
            st.settings.save();
        }
        self.restore_level(true);
    }

    pub fn confirm_leave_level(self: &Rc<Self>, then: impl Fn(&Rc<Self>) + 'static) {
        if self.state.borrow().play.moves().is_empty() {
            then(self);
            return;
        }
        let dialog = adw::AlertDialog::new(
            Some("Leave This Level?"),
            Some("Your moves on this level will be lost."),
        );
        dialog.add_responses(&[("cancel", "_Cancel"), ("leave", "_Leave")]);
        dialog.set_response_appearance("leave", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |_, r| {
            if r == "leave"
                && let Some(w) = weak.upgrade()
            {
                then(&w);
            }
        });
        dialog.present(Some(&self.window));
    }

    fn navigate(self: &Rc<Self>, nav: Nav) {
        if self.view.is_busy() {
            return;
        }
        let (level, n, prog, cheat) = {
            let st = self.state.borrow();
            (
                st.level(),
                st.entry().pack.levels.len(),
                st.progress(),
                st.cheat,
            )
        };
        let target = match nav {
            Nav::First => 0,
            Nav::Previous => level.saturating_sub(1),
            Nav::Next => {
                if !prog.can_advance() {
                    match cheat {
                        Some(c) if c >= 1 => {}
                        Some(c) => {
                            self.state.borrow_mut().cheat = Some(c + 1);
                            return;
                        }
                        None => {
                            self.toast("Solve this level to unlock the next one");
                            return;
                        }
                    }
                }
                (level + 1).min(n - 1)
            }
            Nav::Last => prog.last_playable(n),
        };
        if target == level {
            return;
        }
        self.confirm_leave_level(move |w| w.go_to_level(target));
    }

    fn on_intent(self: &Rc<Self>, intent: Intent) {
        match intent {
            Intent::Cheat => {
                self.state.borrow_mut().cheat = Some(0);
            }
            Intent::Move {
                x,
                y,
                dir,
                distance,
            } => self.player_move(x, y, dir, distance),
        }
    }

    fn player_move(self: &Rc<Self>, x: usize, y: usize, dir: Direction, distance: u32) {
        if self.state.borrow().mode != Mode::Play || self.view.is_busy() {
            return;
        }
        let outcome = {
            let mut st = self.state.borrow_mut();
            let out = st.play.apply(x, y, dir, distance);
            if out.steps > 0 {
                st.save_level();
            }
            out
        };
        self.animate_player_outcome(outcome);
    }

    fn animate_player_outcome(self: &Rc<Self>, outcome: vexed::core::board::MoveOutcome) {
        self.update_ui();
        self.view.set_interactive(false);
        let weak = Rc::downgrade(self);
        let generation = self.generation.get();
        self.view.play(outcome.events, move || {
            let Some(w) = weak.upgrade() else { return };
            if w.generation.get() != generation {
                return;
            }
            w.view.set_interactive(true);
            w.refresh_remaining();
            if w.state.borrow().play.is_solved() {
                w.level_solved();
            }
        });
    }

    fn level_solved(self: &Rc<Self>) {
        let (level, n, moves, par) = {
            let st = self.state.borrow();
            let level = st.level();
            (
                level,
                st.entry().pack.levels.len(),
                st.play.move_count(),
                st.entry().pack.levels[level].par(),
            )
        };
        {
            let mut st = self.state.borrow_mut();
            let solve = st.play.moves().to_vec();
            let p = st.progress_mut();
            p.record_solve(level, &solve);
            p.in_progress = None;
            st.cheat = st.cheat.map(|_| 0);
            storage::save_progress(&st.progress);
        }
        let msg = match par {
            Some(par) if moves < par => {
                format!("Solved in {moves} moves, {} under par!", par - moves)
            }
            Some(par) if moves == par => format!("Solved in {moves} moves, right on par"),
            Some(par) => format!("Solved in {moves} moves, {} over par", moves - par),
            None => format!("Solved in {moves} moves"),
        };
        if level + 1 >= n {
            let score = self
                .state
                .borrow()
                .progress()
                .score(&self.state.borrow().entry().pack.pars(), 0);
            {
                let mut st = self.state.borrow_mut();
                st.progress_mut().current_level = 0;
                storage::save_progress(&st.progress);
            }
            dialogs::congratulations(self, score);
            self.restore_level(true);
            return;
        }
        self.toast(&msg);
        {
            let mut st = self.state.borrow_mut();
            st.progress_mut().current_level = level + 1;
            st.memorized = None;
            storage::save_progress(&st.progress);
        }
        self.restore_level(true);
    }

    fn undo(self: &Rc<Self>) {
        if self.view.is_busy() {
            return;
        }
        let board = {
            let mut st = self.state.borrow_mut();
            if !st.play.undo() {
                return;
            }
            st.save_level();
            st.play.board().clone()
        };
        self.view.set_board(board, false);
        self.update_ui();
    }

    fn redo(self: &Rc<Self>) {
        if self.view.is_busy() || self.state.borrow().mode != Mode::Play {
            return;
        }
        let outcome = {
            let mut st = self.state.borrow_mut();
            let Some(out) = st.play.redo() else { return };
            st.save_level();
            out
        };
        self.animate_player_outcome(outcome);
    }

    fn memorize(self: &Rc<Self>) {
        if self.view.is_busy() {
            return;
        }
        {
            let mut st = self.state.borrow_mut();
            st.memorized = Some(st.play.moves().to_vec());
            st.save_level();
        }
        self.toast("Position memorized");
        self.update_ui();
    }

    fn recall(self: &Rc<Self>) {
        if self.view.is_busy() {
            return;
        }
        let board = {
            let mut st = self.state.borrow_mut();
            let Some(moves) = st.memorized.clone() else {
                return;
            };
            st.play.set_moves(moves);
            st.save_level();
            st.play.board().clone()
        };
        self.view.set_board(board, true);
        self.update_ui();
    }

    fn confirm_restart(self: &Rc<Self>) {
        if self.view.is_busy() || self.state.borrow().play.moves().is_empty() {
            return;
        }
        let dialog = adw::AlertDialog::new(
            Some("Restart Level?"),
            Some("All moves on this level will be undone."),
        );
        dialog.add_responses(&[("cancel", "_Cancel"), ("restart", "_Restart")]);
        dialog.set_response_appearance("restart", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("restart"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |_, r| {
            if r != "restart" {
                return;
            }
            let Some(w) = weak.upgrade() else { return };
            let board = {
                let mut st = w.state.borrow_mut();
                st.play.restart();
                st.save_level();
                st.play.board().clone()
            };
            w.view.set_board(board, true);
            w.update_ui();
        });
        dialog.present(Some(&self.window));
    }

    pub fn confirm_clear(self: &Rc<Self>, pack: usize, then: impl Fn() + 'static) {
        let name = self.state.borrow().library[pack].name().to_string();
        let dialog = adw::AlertDialog::new(
            Some("Clear Solved Levels?"),
            Some(&format!(
                "Solved levels, best scores, and saved replays in “{name}” will be erased."
            )),
        );
        dialog.add_responses(&[("cancel", "_Cancel"), ("clear", "C_lear")]);
        dialog.set_response_appearance("clear", adw::ResponseAppearance::Destructive);
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |_, r| {
            if r != "clear" {
                return;
            }
            let Some(w) = weak.upgrade() else { return };
            let current = {
                let mut st = w.state.borrow_mut();
                let name = st.library[pack].name().to_string();
                st.progress.entry(name).or_default().clear();
                storage::save_progress(&st.progress);
                st.pack == pack
            };
            if current {
                w.bump_generation();
                w.state.borrow_mut().memorized = None;
                w.restore_level(true);
            }
            then();
        });
        dialog.present(Some(&self.window));
    }

    fn enter_mode(&self, mode: Mode) {
        self.state.borrow_mut().mode = mode;
        self.view.set_interactive(mode == Mode::Play);
        self.update_ui();
    }

    /// Replays the level's best solve, or the moves so far if it is unsolved.
    fn replay(self: &Rc<Self>) {
        if self.view.is_busy() || self.state.borrow().mode != Mode::Play {
            return;
        }
        let (start, moves, label) = {
            let st = self.state.borrow();
            let prog = st.progress();
            match prog.best_moves(st.level()) {
                Some(best) => (
                    st.play.start().clone(),
                    best.to_vec(),
                    "Replaying your best solve…",
                ),
                None => (
                    st.play.start().clone(),
                    st.play.moves().to_vec(),
                    "Replaying…",
                ),
            }
        };
        if moves.is_empty() {
            self.toast("Nothing to replay yet");
            return;
        }
        self.replay_label.set_label(label);
        self.enter_mode(Mode::Replay);
        let generation = self.bump_generation();
        self.view.set_board(start.clone(), true);
        self.run_replay(LevelPlay::new(start), moves, 0, generation);
    }

    fn run_replay(
        self: &Rc<Self>,
        mut play: LevelPlay,
        moves: Vec<Move>,
        index: usize,
        generation: u64,
    ) {
        if self.generation.get() != generation {
            return;
        }
        if index >= moves.len() {
            let weak = Rc::downgrade(self);
            glib::timeout_add_local_once(Duration::from_millis(700), move || {
                if let Some(w) = weak.upgrade()
                    && w.generation.get() == generation
                {
                    w.stop_replay();
                }
            });
            return;
        }
        let m = moves[index];
        let out = play.apply(m.x as usize, m.y as usize, m.dir, m.distance as u32);
        let weak = Rc::downgrade(self);
        self.view.play(out.events, move || {
            let Some(w) = weak.upgrade() else { return };
            w.refresh_remaining();
            let weak = Rc::downgrade(&w);
            glib::timeout_add_local_once(STEP_PAUSE, move || {
                if let Some(w) = weak.upgrade() {
                    w.run_replay(play, moves, index + 1, generation);
                }
            });
        });
    }

    fn stop_replay(&self) {
        if self.state.borrow().mode != Mode::Replay {
            return;
        }
        self.bump_generation();
        let board = self.state.borrow().play.board().clone();
        self.view.set_board(board, false);
        self.enter_mode(Mode::Play);
    }

    fn confirm_solution(self: &Rc<Self>) {
        if self.view.is_busy() || self.state.borrow().mode != Mode::Play {
            return;
        }
        let penalized = {
            let st = self.state.borrow();
            let level = st.level();
            st.progress()
                .solution_is_penalized(level, st.entry().pack.levels[level].par())
        };
        if !penalized {
            self.start_solution();
            return;
        }
        let dialog = adw::AlertDialog::new(
            Some("Show Solution?"),
            Some(&format!(
                "Viewing the solution adds {SOLUTION_PENALTY} to your score."
            )),
        );
        dialog.add_responses(&[("cancel", "_Cancel"), ("show", "_Show Solution")]);
        dialog.set_response_appearance("show", adw::ResponseAppearance::Suggested);
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |_, r| {
            if r != "show" {
                return;
            }
            let Some(w) = weak.upgrade() else { return };
            {
                let mut st = w.state.borrow_mut();
                st.progress_mut().penalty += SOLUTION_PENALTY;
                storage::save_progress(&st.progress);
            }
            w.start_solution();
        });
        dialog.present(Some(&self.window));
    }

    fn solution_start_board(&self) -> vexed::core::board::Board {
        self.state.borrow().play.start().clone()
    }

    fn start_solution(self: &Rc<Self>) {
        let moves = {
            let st = self.state.borrow();
            let level = st.level();
            st.entry().pack.levels[level]
                .solution
                .as_deref()
                .and_then(parse_solution)
        };
        let Some(moves) = moves else { return };
        self.state.borrow_mut().solution = Some(SolutionState {
            moves,
            shown: 0,
            running: true,
        });
        self.enter_mode(Mode::Solution);
        let generation = self.bump_generation();
        self.view.set_board(self.solution_start_board(), true);
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(700), move || {
            if let Some(w) = weak.upgrade() {
                w.solution_advance(generation);
            }
        });
    }

    fn solution_board_at(&self, n: usize) -> vexed::core::board::Board {
        let st = self.state.borrow();
        let sol = st.solution.as_ref().unwrap();
        let mut play = LevelPlay::new(st.play.start().clone());
        for m in &sol.moves[..n] {
            play.apply(m.x as usize, m.y as usize, m.dir, 1);
        }
        play.board().clone()
    }

    fn solution_advance(self: &Rc<Self>, generation: u64) {
        if self.generation.get() != generation || self.view.is_busy() {
            return;
        }
        let next = {
            let st = self.state.borrow();
            let Some(sol) = st.solution.as_ref() else {
                return;
            };
            (sol.shown < sol.moves.len()).then(|| sol.moves[sol.shown])
        };
        let Some(m) = next else {
            self.solution_finished(generation);
            return;
        };
        let mut board = self.view.board();
        let out = board.make_move(m.x as usize, m.y as usize, m.dir, 1);
        if let Some(sol) = self.state.borrow_mut().solution.as_mut() {
            sol.shown += 1;
        }
        self.update_ui();
        let weak = Rc::downgrade(self);
        self.view.play(out.events, move || {
            let Some(w) = weak.upgrade() else { return };
            if w.generation.get() != generation {
                return;
            }
            w.refresh_remaining();
            let running = w
                .state
                .borrow()
                .solution
                .as_ref()
                .is_some_and(|s| s.running);
            let done = w
                .state
                .borrow()
                .solution
                .as_ref()
                .is_some_and(|s| s.shown >= s.moves.len());
            if done {
                w.solution_finished(generation);
            } else if running {
                let weak = Rc::downgrade(&w);
                glib::timeout_add_local_once(STEP_PAUSE, move || {
                    if let Some(w) = weak.upgrade() {
                        w.solution_advance(generation);
                    }
                });
            }
        });
    }

    fn solution_finished(self: &Rc<Self>, generation: u64) {
        if let Some(sol) = self.state.borrow_mut().solution.as_mut() {
            sol.running = false;
        }
        self.update_ui();
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(1200), move || {
            let Some(w) = weak.upgrade() else { return };
            if w.generation.get() != generation {
                return;
            }
            if let Some(sol) = w.state.borrow_mut().solution.as_mut() {
                sol.shown = 0;
            }
            w.view.set_board(w.solution_start_board(), true);
            w.update_ui();
        });
    }

    fn solution_toggle(self: &Rc<Self>) {
        let (running, at_end) = {
            let mut st = self.state.borrow_mut();
            let Some(sol) = st.solution.as_mut() else {
                return;
            };
            sol.running = !sol.running;
            (sol.running, sol.shown >= sol.moves.len())
        };
        let generation = self.bump_generation();
        if running {
            if at_end {
                if let Some(sol) = self.state.borrow_mut().solution.as_mut() {
                    sol.shown = 0;
                }
                self.view.set_board(self.solution_start_board(), true);
            }
            if !self.view.is_busy() {
                self.solution_advance(generation);
            } else {
                self.resume_when_idle(generation);
            }
        }
        self.update_ui();
    }

    fn resume_when_idle(self: &Rc<Self>, generation: u64) {
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(50), move || {
            let Some(w) = weak.upgrade() else { return };
            if w.view.is_busy() {
                w.resume_when_idle(generation);
            } else {
                w.solution_advance(generation);
            }
        });
    }

    fn pause_solution(&self) -> u64 {
        if let Some(sol) = self.state.borrow_mut().solution.as_mut() {
            sol.running = false;
        }
        self.bump_generation()
    }

    fn solution_step(self: &Rc<Self>) {
        let generation = self.pause_solution();
        if self.view.is_busy() {
            let shown = self.state.borrow().solution.as_ref().map_or(0, |s| s.shown);
            self.view.set_board(self.solution_board_at(shown), false);
        }
        self.solution_advance(generation);
        self.update_ui();
    }

    fn solution_back(self: &Rc<Self>) {
        self.pause_solution();
        let shown = {
            let mut st = self.state.borrow_mut();
            let Some(sol) = st.solution.as_mut() else {
                return;
            };
            sol.shown = sol.shown.saturating_sub(1);
            sol.shown
        };
        self.view.set_board(self.solution_board_at(shown), false);
        self.update_ui();
    }

    fn solution_restart(self: &Rc<Self>) {
        let generation = self.bump_generation();
        if let Some(sol) = self.state.borrow_mut().solution.as_mut() {
            sol.shown = 0;
            sol.running = true;
        }
        self.view.set_board(self.solution_start_board(), true);
        self.update_ui();
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(700), move || {
            if let Some(w) = weak.upgrade() {
                w.solution_advance(generation);
            }
        });
    }

    fn end_solution(&self) {
        self.bump_generation();
        self.state.borrow_mut().solution = None;
        let board = self.state.borrow().play.board().clone();
        self.view.set_board(board, true);
        self.enter_mode(Mode::Play);
    }

    pub fn with_state<R>(&self, f: impl FnOnce(&WindowState) -> R) -> R {
        let st = self.state.borrow();
        let view = WindowState {
            library: &st.library,
            pack: st.pack,
            progress: &st.progress,
            play_moves: st.play.move_count(),
        };
        f(&view)
    }

    pub fn add_pack(&self, entry: PackEntry) -> usize {
        let mut st = self.state.borrow_mut();
        st.library.push(entry);
        st.library.len() - 1
    }

    pub fn remove_pack(&self, index: usize) {
        let mut st = self.state.borrow_mut();
        if index == st.pack || index >= st.library.len() {
            return;
        }
        let entry = st.library.remove(index);
        let name = entry.name().to_string();
        st.progress.remove(&name);
        storage::save_progress(&st.progress);
        if index < st.pack {
            st.pack -= 1;
        }
    }

    pub fn current_level(&self) -> usize {
        self.state.borrow().level()
    }

    pub fn current_pack(&self) -> usize {
        self.state.borrow().pack
    }
}

pub struct WindowState<'a> {
    pub library: &'a [PackEntry],
    pub pack: usize,
    pub progress: &'a ProgressMap,
    pub play_moves: u32,
}

impl WindowState<'_> {
    pub fn pack_progress(&self, index: usize) -> PackProgress {
        self.progress
            .get(self.library[index].name())
            .cloned()
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy)]
enum Nav {
    First,
    Previous,
    Next,
    Last,
}

pub fn fmt_score(score: i32) -> String {
    if score < 0 {
        format!("−{}", -score)
    } else {
        score.to_string()
    }
}
