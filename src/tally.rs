use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

const COLUMN_SPACING: i32 = 4;
const ROW_SPACING: i32 = 2;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Tally;

    #[glib::object_subclass]
    impl ObjectSubclass for Tally {
        const NAME: &'static str = "VexedTally";
        type Type = super::Tally;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("tally");
            klass.set_accessible_role(gtk::AccessibleRole::Group);
        }
    }

    impl ObjectImpl for Tally {
        fn dispose(&self) {
            self.obj().clear();
        }
    }

    impl WidgetImpl for Tally {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let groups = self.obj().groups();
            if orientation == gtk::Orientation::Horizontal {
                let min = groups.iter().map(|g| g.measure(orientation, -1).0).max();
                return (min.unwrap_or(0), one_row_width(&groups), -1, -1);
            }
            let heights = groups.iter().map(|g| g.measure(orientation, -1).1);
            let h = if for_size < 0 || for_size >= one_row_width(&groups) {
                heights.max().unwrap_or(0)
            } else {
                heights.sum::<i32>() + ROW_SPACING * (groups.len() as i32 - 1).max(0)
            };
            (h, h, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let groups = self.obj().groups();
            let row = one_row_width(&groups);
            if width >= row {
                let mut x = (width - row) / 2;
                for g in &groups {
                    let w = g.measure(gtk::Orientation::Horizontal, -1).1;
                    g.size_allocate(&gtk::Allocation::new(x, 0, w, height), -1);
                    x += w + COLUMN_SPACING;
                }
            } else {
                let mut y = 0;
                for g in &groups {
                    let w = g.measure(gtk::Orientation::Horizontal, -1).1.min(width);
                    let h = g.measure(gtk::Orientation::Vertical, w).1;
                    g.size_allocate(&gtk::Allocation::new((width - w) / 2, y, w, h), -1);
                    y += h + ROW_SPACING;
                }
            }
        }
    }
}

fn one_row_width(groups: &[gtk::Widget]) -> i32 {
    let nat: i32 = groups
        .iter()
        .map(|g| g.measure(gtk::Orientation::Horizontal, -1).1)
        .sum();
    nat + COLUMN_SPACING * (groups.len() as i32 - 1).max(0)
}

glib::wrapper! {
    pub struct Tally(ObjectSubclass<imp::Tally>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Tally {
    pub fn new() -> Self {
        glib::Object::new()
    }

    pub fn clear(&self) {
        while let Some(c) = self.first_child() {
            c.unparent();
        }
    }

    pub fn add_group(&self, group: &impl IsA<gtk::Widget>) {
        group.set_parent(self);
    }

    fn groups(&self) -> Vec<gtk::Widget> {
        let mut v = Vec::new();
        let mut c = self.first_child();
        while let Some(w) = c {
            c = w.next_sibling();
            v.push(w);
        }
        v
    }
}
