mod assets;
mod board_view;
mod dialogs;
mod intro;
mod prefs;
mod storage;
mod tally;
mod window;

use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;

const APP_ID: &str = "net.dunevent.Vexed";

fn main() -> glib::ExitCode {
    gio::resources_register_include!("vexed.gresource").expect("failed to register resources");
    glib::set_application_name("Vexed");
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .resource_base_path(assets::RESOURCE_BASE)
        .build();
    let main_window: Rc<RefCell<Option<Rc<window::Window>>>> = Rc::default();
    let holder = main_window.clone();
    app.connect_activate(move |app| {
        if let Some(w) = holder.borrow().as_ref() {
            w.window.present();
            return;
        }
        let w = window::Window::new(app);
        w.present();
        *holder.borrow_mut() = Some(w);
    });
    let quit = gio::SimpleAction::new("quit", None);
    let weak_app = app.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(app) = weak_app.upgrade() {
            for w in app.windows() {
                w.close();
            }
        }
    });
    app.add_action(&quit);
    for (action, accels) in [
        ("app.quit", &["<Control>q"][..]),
        ("win.undo", &["<Control>z"]),
        ("win.redo", &["<Control><Shift>z", "<Control>y"]),
        ("win.memorize", &["<Control>s"]),
        ("win.recall", &["<Control>l"]),
        ("win.restart", &["<Control>r"]),
        ("win.first", &["<Alt>Home"]),
        ("win.previous", &["<Alt>Left", "Page_Up"]),
        ("win.next", &["<Alt>Right", "Page_Down"]),
        ("win.last", &["<Alt>End"]),
        ("win.select-level", &["<Control>g"]),
        ("win.level-packs", &["<Control>p"]),
        ("win.solution", &["<Control>h"]),
        ("win.preferences", &["<Control>comma"]),
        ("win.help", &["F1"]),
        ("window.close", &["<Control>w"]),
    ] {
        app.set_accels_for_action(action, accels);
    }
    app.run()
}
