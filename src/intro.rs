use crate::assets::BlockArt;
use crate::board_view::BoardView;
use adw::prelude::*;
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use vexed::core::intro;

type Animation = Box<dyn Fn(&Rc<Intro>, f64)>;

pub struct Intro {
    pub widget: gtk::Box,
    pub view: Rc<BoardView>,
    always_show: gtk::CheckButton,
    finished: RefCell<Option<Box<dyn Fn()>>>,
    done: Cell<bool>,
}

impl Intro {
    pub fn new(art: Rc<BlockArt>) -> Rc<Self> {
        let view = BoardView::new(intro::board(), art);
        view.set_letters(1.0);
        view.set_interactive(false);
        view.area.set_margin_top(24);
        view.area.set_margin_start(24);
        view.area.set_margin_end(24);

        let skip_button = gtk::Button::with_label("Skip");
        skip_button.add_css_class("pill");
        skip_button.add_css_class("suggested-action");
        skip_button.set_halign(gtk::Align::Center);
        skip_button.set_margin_top(18);
        let always_show = gtk::CheckButton::builder()
            .label("Always show intro")
            .active(true)
            .halign(gtk::Align::Center)
            .margin_top(12)
            .margin_bottom(24)
            .build();

        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(&view.area);
        content.append(&skip_button);
        content.append(&always_show);
        let header = adw::HeaderBar::builder().show_title(false).build();
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&content));
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.append(&toolbar);
        toolbar.set_vexpand(true);
        widget.set_focusable(true);

        let this = Rc::new(Self {
            widget,
            view,
            always_show,
            finished: RefCell::new(None),
            done: Cell::new(false),
        });

        let weak = Rc::downgrade(&this);
        skip_button.connect_clicked(move |_| {
            if let Some(i) = weak.upgrade() {
                i.finish();
            }
        });
        let click = gtk::GestureClick::new();
        let weak = Rc::downgrade(&this);
        click.connect_released(move |_, _, _, _| {
            if let Some(i) = weak.upgrade() {
                i.finish();
            }
        });
        this.view.area.add_controller(click);
        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(&this);
        keys.connect_key_pressed(move |_, key, _, _| {
            let Some(i) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if matches!(key, gdk::Key::Tab | gdk::Key::ISO_Left_Tab) || i.always_show.has_focus() {
                return glib::Propagation::Proceed;
            }
            i.finish();
            glib::Propagation::Stop
        });
        this.widget.add_controller(keys);
        this
    }

    pub fn connect_show_toggled(&self, f: impl Fn(bool) + 'static) {
        self.always_show.connect_toggled(move |c| f(c.is_active()));
    }

    pub fn connect_finished(&self, f: impl Fn() + 'static) {
        *self.finished.borrow_mut() = Some(Box::new(f));
    }

    pub fn start(self: &Rc<Self>) {
        self.view.set_board(intro::board(), false);
        self.widget.grab_focus();
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(600), move || {
            if let Some(i) = weak.upgrade() {
                i.step(0);
            }
        });
    }

    fn step(self: &Rc<Self>, index: usize) {
        if self.done.get() {
            return;
        }
        let Some(&(x, y, dir, n)) = intro::MOVES.get(index) else {
            self.fade_walls();
            return;
        };
        let mut board = self.view.board();
        let out = board.make_move(x, y, dir, n);
        let weak = Rc::downgrade(self);
        self.view.play(out.events, move || {
            let weak = weak.clone();
            glib::timeout_add_local_once(Duration::from_millis(200), move || {
                if let Some(i) = weak.upgrade() {
                    i.step(index + 1);
                }
            });
        });
    }

    fn fade_walls(self: &Rc<Self>) {
        self.animate(0.5, Box::new(|i, t| i.view.set_wall_alpha(1.0 - t)), |i| {
            i.animate(0.75, Box::new(|i, t| i.view.set_zoom(t)), |i| {
                let weak = Rc::downgrade(i);
                glib::timeout_add_local_once(Duration::from_millis(2500), move || {
                    if let Some(i) = weak.upgrade() {
                        i.finish();
                    }
                });
            })
        });
    }

    /// Driven by the frame clock so dropped frames do not slow the animation.
    fn animate(self: &Rc<Self>, secs: f64, f: Animation, then: impl FnOnce(&Rc<Self>) + 'static) {
        let weak = Rc::downgrade(self);
        let start = Cell::new(None);
        let then = RefCell::new(Some(then));
        self.view.area.add_tick_callback(move |_, clock| {
            let Some(i) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if i.done.get() {
                return glib::ControlFlow::Break;
            }
            let now = clock.frame_time();
            let begun = start.get().unwrap_or(now);
            start.set(Some(begun));
            let t = ((now - begun) as f64 / 1e6 / secs).min(1.0);
            f(&i, t);
            if t < 1.0 {
                return glib::ControlFlow::Continue;
            }
            if let Some(then) = then.borrow_mut().take() {
                then(&i);
            }
            glib::ControlFlow::Break
        });
    }

    fn finish(&self) {
        if self.done.replace(true) {
            return;
        }
        self.view.cancel();
        if let Some(f) = self.finished.borrow().as_ref() {
            f();
        }
    }
}
