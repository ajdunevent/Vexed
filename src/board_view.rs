use crate::assets::BlockArt;
use gtk::prelude::*;
use gtk::{cairo, gdk, glib};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use vexed::core::board::{AIR, Board, Direction, Event, Fall, Pos, WALL};

const MAX_CELL: f64 = 96.0;
const MAX_LETTER: f64 = 128.0;
const FINAL_LETTER: f64 = 120.0;
const TRANSITION_SECS: f64 = 0.6;
const TRANSITION_KINDS: usize = 8;

#[derive(Clone, Copy, Debug, Default)]
pub struct AnimSettings {
    pub slide: bool,
    pub gravity: bool,
    pub erase: bool,
    pub transitions: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Intent {
    Move {
        x: usize,
        y: usize,
        dir: Direction,
        distance: u32,
    },
    Cheat,
}

enum Phase {
    Slide { from: Pos, to: Pos, block: u8 },
    Fall { falls: Vec<Fall>, max: f64 },
    Erase(Vec<(Pos, u8)>),
}

struct Running {
    phase: Phase,
    start: i64,
    duration: f64,
}

struct Inner {
    board: Board,
    art: Rc<BlockArt>,
    letters: bool,
    aspect: f64,
    queue: VecDeque<Event>,
    running: Option<Running>,
    done: Vec<Box<dyn FnOnce()>>,
    transition: Option<(usize, Option<i64>)>,
    next_transition: usize,
    anim: AnimSettings,
    interactive: bool,
    filter: Option<u8>,
    pending: Option<Pos>,
    follow: Option<Pos>,
    drag_start: Option<Pos>,
    drag_cell: Option<Pos>,
    cursor: Pos,
    show_cursor: bool,
    wall_alpha: f64,
    zoom: f64,
    ticking: bool,
}

type Callback<T> = RefCell<Option<Rc<dyn Fn(T)>>>;

pub struct BoardView {
    pub area: gtk::DrawingArea,
    inner: RefCell<Inner>,
    intent: Callback<Intent>,
}

fn ease_in_out(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

fn ease_out(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}

fn transition_delay(kind: usize, x: usize, y: usize, w: usize, h: usize) -> f64 {
    let fx = x as f64 / (w.max(2) - 1) as f64;
    let fy = y as f64 / (h.max(2) - 1) as f64;
    let hash = |a: usize, b: usize| {
        let mut v =
            (a as u32).wrapping_mul(73_856_093) ^ (b as u32).wrapping_mul(19_349_663) ^ 0x9e37_79b9;
        v ^= v >> 13;
        v = v.wrapping_mul(0x5bd1_e995);
        v ^= v >> 15;
        (v % 1000) as f64 / 1000.0
    };
    match kind {
        0 => fy,
        1 => (((fx - 0.5).powi(2) + (1.0 - fy).powi(2)).sqrt() / 1.12).min(1.0),
        2 => 1.0 - fy,
        3 => {
            if x.is_multiple_of(2) {
                fy
            } else {
                1.0 - fy
            }
        }
        4 => {
            if y.is_multiple_of(2) {
                fx
            } else {
                1.0 - fx
            }
        }
        5 => (hash(x, 0) * 0.6 + fy * 0.4).min(1.0),
        6 => ((fx - 0.5).abs() + (1.0 - fy) * 0.5).min(1.0),
        _ => hash(x, y),
    }
}

impl BoardView {
    pub fn new(board: Board, art: Rc<BlockArt>) -> Rc<Self> {
        let area = gtk::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .focusable(true)
            .can_focus(true)
            .build();
        area.add_css_class("board");
        area.update_property(&[gtk::accessible::Property::Label("Game board")]);
        let view = Rc::new(Self {
            area,
            inner: RefCell::new(Inner {
                board,
                art,
                letters: false,
                aspect: 1.0,
                queue: VecDeque::new(),
                running: None,
                done: Vec::new(),
                transition: None,
                next_transition: 0,
                anim: AnimSettings::default(),
                interactive: true,
                filter: None,
                pending: None,
                follow: None,
                drag_start: None,
                drag_cell: None,
                cursor: (1, 1),
                show_cursor: false,
                wall_alpha: 1.0,
                zoom: 0.0,
                ticking: false,
            }),
            intent: RefCell::new(None),
        });
        view.setup_drawing();
        view.setup_input();
        view
    }

    pub fn connect_intent(&self, f: impl Fn(Intent) + 'static) {
        *self.intent.borrow_mut() = Some(Rc::new(f));
    }

    fn emit(&self, intent: Intent) {
        let f = self.intent.borrow().clone();
        if let Some(f) = f {
            f(intent);
        }
    }

    pub fn board(&self) -> Board {
        self.inner.borrow().board.clone()
    }

    pub fn set_art(&self, art: Rc<BlockArt>) {
        self.inner.borrow_mut().art = art;
        self.area.queue_draw();
    }

    pub fn set_letters(&self, aspect: f64) {
        let mut i = self.inner.borrow_mut();
        i.letters = true;
        i.aspect = aspect;
    }

    /// Moves the blocks towards the centre, enlarged to fill the width, as
    /// `t` goes from 0 to 1.
    pub fn set_zoom(&self, t: f64) {
        self.inner.borrow_mut().zoom = t.clamp(0.0, 1.0);
        self.area.queue_draw();
    }

    pub fn set_wall_alpha(&self, alpha: f64) {
        self.inner.borrow_mut().wall_alpha = alpha;
        self.area.queue_draw();
    }

    pub fn set_anim_settings(&self, anim: AnimSettings) {
        self.inner.borrow_mut().anim = anim;
    }

    pub fn set_interactive(&self, interactive: bool) {
        let mut i = self.inner.borrow_mut();
        i.interactive = interactive;
        if !interactive {
            i.pending = None;
            i.drag_start = None;
            i.drag_cell = None;
            i.filter = None;
        }
        drop(i);
        self.area.queue_draw();
    }

    pub fn is_busy(&self) -> bool {
        let i = self.inner.borrow();
        i.running.is_some() || !i.queue.is_empty()
    }

    pub fn clear_pending(&self) {
        self.inner.borrow_mut().pending = None;
        self.area.queue_draw();
    }

    pub fn has_pending(&self) -> bool {
        self.inner.borrow().pending.is_some()
    }

    /// Queued completion callbacks are dropped, not called.
    pub fn cancel(&self) {
        let mut i = self.inner.borrow_mut();
        i.queue.clear();
        i.running = None;
        i.done.clear();
        i.follow = None;
    }

    pub fn set_board(self: &Rc<Self>, board: Board, transition: bool) {
        self.cancel();
        let mut i = self.inner.borrow_mut();
        i.board = board;
        i.pending = None;
        i.filter = None;
        i.cursor.0 = i.cursor.0.min(i.board.width().saturating_sub(1));
        i.cursor.1 = i.cursor.1.min(i.board.height().saturating_sub(1));
        i.transition = if transition && i.anim.transitions {
            let kind = i.next_transition;
            i.next_transition = (kind + 1) % TRANSITION_KINDS;
            Some((kind, None))
        } else {
            None
        };
        let animate = i.transition.is_some();
        drop(i);
        if animate {
            self.ensure_ticking();
        }
        self.area.queue_draw();
    }

    pub fn play(self: &Rc<Self>, events: Vec<Event>, done: impl FnOnce() + 'static) {
        {
            let mut i = self.inner.borrow_mut();
            i.queue.extend(events);
            i.done.push(Box::new(done));
            i.transition = None;
        }
        self.ensure_ticking();
        self.advance(None);
    }

    fn ensure_ticking(self: &Rc<Self>) {
        if std::mem::replace(&mut self.inner.borrow_mut().ticking, true) {
            return;
        }
        let weak = Rc::downgrade(self);
        self.area.add_tick_callback(move |_, clock| {
            let Some(view) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let now = clock.frame_time();
            view.advance(Some(now));
            view.area.queue_draw();
            let mut i = view.inner.borrow_mut();
            let active = i.running.is_some() || !i.queue.is_empty() || i.transition.is_some();
            if !active {
                i.ticking = false;
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    }

    fn phase_duration(anim: &AnimSettings, phase: &Phase) -> f64 {
        match phase {
            Phase::Slide { .. } if anim.slide => 0.08,
            Phase::Fall { max, .. } if anim.gravity => 0.045 * max + 0.03,
            Phase::Erase(_) if anim.erase => 0.24,
            _ => 0.0,
        }
    }

    fn apply_phase(board: &mut Board, phase: &Phase) {
        match phase {
            Phase::Slide { from, to, block } => {
                board.set(from.0, from.1, AIR);
                board.set(to.0, to.1, *block);
            }
            Phase::Fall { falls, .. } => {
                for f in falls {
                    board.set(f.from.0, f.from.1, AIR);
                }
                for f in falls {
                    board.set(f.to.0, f.to.1, f.block);
                }
            }
            Phase::Erase(cells) => {
                for ((x, y), _) in cells {
                    board.set(*x, *y, AIR);
                }
            }
        }
    }

    fn advance(&self, now: Option<i64>) {
        let now = now.unwrap_or_else(|| {
            self.area
                .frame_clock()
                .map(|c| c.frame_time())
                .unwrap_or_else(glib::monotonic_time)
        });
        let mut finished = Vec::new();
        {
            let mut guard = self.inner.borrow_mut();
            let i = &mut *guard;
            if let Some((_, start)) = &mut i.transition {
                let s = *start.get_or_insert(now);
                if (now - s) as f64 / 1e6 >= TRANSITION_SECS {
                    i.transition = None;
                }
            }
            loop {
                if let Some(r) = &i.running {
                    if (now - r.start) as f64 / 1e6 < r.duration {
                        break;
                    }
                    let r = i.running.take().unwrap();
                    Self::apply_phase(&mut i.board, &r.phase);
                    continue;
                }
                let Some(event) = i.queue.pop_front() else {
                    break;
                };
                let phase = match event {
                    Event::Slide { from, to, block } => Phase::Slide { from, to, block },
                    Event::Fall(falls) => {
                        let max = falls
                            .iter()
                            .map(|f| (f.to.1 - f.from.1) as f64)
                            .fold(1.0, f64::max);
                        Phase::Fall { falls, max }
                    }
                    Event::Erase(cells) => Phase::Erase(cells),
                };
                let duration = Self::phase_duration(&i.anim, &phase);
                i.running = Some(Running {
                    phase,
                    start: now,
                    duration,
                });
            }
            if i.running.is_none() && i.queue.is_empty() && !i.done.is_empty() {
                finished = std::mem::take(&mut i.done);
                if let Some(f) = i.follow.take()
                    && i.board.is_block(f.0, f.1)
                {
                    i.pending = Some(f);
                }
            }
        }
        for f in finished {
            f();
        }
    }

    fn geometry(&self, w: f64, h: f64) -> (f64, f64, f64, f64) {
        let i = self.inner.borrow();
        let cols = i.board.width() as f64;
        let rows = i.board.height() as f64;
        let cap = if i.letters { MAX_LETTER } else { MAX_CELL };
        let cw = (w / cols).min(h / (rows * i.aspect)).min(cap);
        let cw = cw.floor().max(1.0);
        let ch = (cw * i.aspect).floor();
        let ox = ((w - cw * cols) / 2.0).floor();
        let oy = ((h - ch * rows) / 2.0).floor();
        (cw, ch, ox, oy)
    }

    fn cell_at(&self, x: f64, y: f64) -> Option<Pos> {
        let w = self.area.width() as f64;
        let h = self.area.height() as f64;
        let (cw, ch, ox, oy) = self.geometry(w, h);
        let cx = ((x - ox) / cw).floor();
        let cy = ((y - oy) / ch).floor();
        let i = self.inner.borrow();
        if cx < 0.0 || cy < 0.0 || cx >= i.board.width() as f64 || cy >= i.board.height() as f64 {
            return None;
        }
        Some((cx as usize, cy as usize))
    }

    fn setup_drawing(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.area.set_draw_func(move |area, cr, w, h| {
            if let Some(view) = weak.upgrade() {
                view.draw(area, cr, w as f64, h as f64);
            }
        });
    }

    fn letter(v: u8) -> (char, u8) {
        match v {
            1 => ('V', 2),
            2 => ('E', 4),
            3 => ('X', 1),
            5 => ('D', 6),
            6 => ('T', 8),
            _ => ('O', 5),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_letter(
        i: &Inner,
        cr: &cairo::Context,
        v: u8,
        x: f64,
        y: f64,
        size: f64,
        alpha: f64,
        scale: f64,
    ) {
        let (ch, block) = Self::letter(v);
        i.art.draw_tile(cr, block, x, y, size, alpha, scale);
        let layout = pangocairo::functions::create_layout(cr);
        let mut font = gtk::pango::FontDescription::from_string("Sans Heavy");
        font.set_absolute_size(size * 0.5 * gtk::pango::SCALE as f64);
        layout.set_font_description(Some(&font));
        layout.set_text(&ch.to_string());
        let (_, logical) = layout.pixel_extents();
        let tx = x + (size - logical.width() as f64) / 2.0;
        let ty = y + (size * 0.94 - logical.height() as f64) / 2.0;
        cr.move_to(tx, ty + size * 0.025);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.25 * alpha);
        pangocairo::functions::show_layout(cr, &layout);
        cr.move_to(tx, ty);
        cr.set_source_rgba(1.0, 1.0, 1.0, alpha);
        pangocairo::functions::show_layout(cr, &layout);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_cell(
        i: &Inner,
        cr: &cairo::Context,
        v: u8,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        alpha: f64,
        scale: f64,
        fg: &gdk::RGBA,
    ) {
        if v == WALL && !i.art.has_wall_art() {
            let inset = (w * 0.04).max(1.0);
            rounded_rect(
                cr,
                x + inset,
                y + inset,
                w - 2.0 * inset,
                h - 2.0 * inset,
                w * 0.12,
            );
            let a = 0.16 * alpha * if i.letters { i.wall_alpha } else { 1.0 };
            cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, a);
            let _ = cr.fill();
            return;
        }
        if i.letters {
            if v == WALL {
                let inset = w * 0.04;
                i.art.draw(
                    cr,
                    WALL,
                    x + inset,
                    y + inset,
                    w - 2.0 * inset,
                    h - 2.0 * inset,
                    alpha * i.wall_alpha,
                    scale,
                );
                return;
            }
            Self::draw_letter(i, cr, v, x, y, w.min(h), alpha, scale);
            return;
        }
        i.art.draw(cr, v, x, y, w, h, alpha, scale);
    }

    /// Scale and the block bounding box's centre before and after.
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn zoom_transform(
        i: &Inner,
        w: f64,
        h: f64,
        cw: f64,
        ch: f64,
        ox: f64,
        oy: f64,
    ) -> Option<(f64, (f64, f64), (f64, f64))> {
        let cells: Vec<Pos> = (0..i.board.height())
            .flat_map(|y| (0..i.board.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| i.board.is_block(x, y))
            .collect();
        let (x0, x1) = (
            cells.iter().map(|c| c.0).min()?,
            cells.iter().map(|c| c.0).max()?,
        );
        let (y0, y1) = (
            cells.iter().map(|c| c.1).min()?,
            cells.iter().map(|c| c.1).max()?,
        );
        let bw = (x1 - x0 + 1) as f64 * cw;
        let bh = (y1 - y0 + 1) as f64 * ch;
        let from = (
            ox + x0 as f64 * cw + bw / 2.0,
            oy + y0 as f64 * ch + bh / 2.0,
        );
        let per_cell = (w * 0.9 / (x1 - x0 + 1) as f64).min(FINAL_LETTER);
        let s = (per_cell / cw).min(h * 0.9 / bh).max(0.1);
        Some((s, from, (w / 2.0, h / 2.0)))
    }

    fn draw(&self, area: &gtk::DrawingArea, cr: &cairo::Context, w: f64, h: f64) {
        let (cw, ch, ox, oy) = self.geometry(w, h);
        let i = self.inner.borrow();
        let mut scale = area.scale_factor() as f64;
        let fg = area.color();
        if i.letters && i.zoom > 0.0 {
            let zoom = Self::zoom_transform(&i, w, h, cw, ch, ox, oy);
            if let Some((s, (fx, fy), (tx, ty))) = zoom {
                let e = ease_in_out(i.zoom);
                let st = 1.0 + (s - 1.0) * e;
                cr.translate(fx + (tx - fx) * e, fy + (ty - fy) * e);
                cr.scale(st, st);
                cr.translate(-fx, -fy);
                // Rendering at the final size keeps tile pixbufs cached for the whole zoom.
                scale *= s;
            }
        }
        let now = area
            .frame_clock()
            .map(|c| c.frame_time())
            .unwrap_or_else(glib::monotonic_time);
        let cols = i.board.width();
        let rows = i.board.height();

        if !i.letters {
            rounded_rect(
                cr,
                ox - 4.0,
                oy - 4.0,
                cw * cols as f64 + 8.0,
                ch * rows as f64 + 8.0,
                10.0,
            );
            cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.05);
            let _ = cr.fill();
        }

        let mut hidden: Vec<Pos> = Vec::new();
        let mut erasing: Vec<Pos> = Vec::new();
        let mut progress = 1.0;
        if let Some(r) = &i.running {
            progress = if r.duration > 0.0 {
                ((now - r.start) as f64 / 1e6 / r.duration).clamp(0.0, 1.0)
            } else {
                1.0
            };
            match &r.phase {
                Phase::Slide { from, .. } => hidden.push(*from),
                Phase::Fall { falls, .. } => hidden.extend(falls.iter().map(|f| f.from)),
                Phase::Erase(cells) => erasing.extend(cells.iter().map(|c| c.0)),
            }
        }
        let transition = i.transition.map(|(kind, start)| {
            let t = start.map_or(0.0, |s| (now - s) as f64 / 1e6 / TRANSITION_SECS);
            (kind, t)
        });

        let visible = |v: u8| match i.filter {
            Some(f) => v == WALL || v == f,
            None => true,
        };

        for y in 0..rows {
            for x in 0..cols {
                let v = i.board.get(x, y);
                if v == AIR || hidden.contains(&(x, y)) || !visible(v) {
                    continue;
                }
                let (px, py) = (ox + x as f64 * cw, oy + y as f64 * ch);
                let mut s = 1.0;
                let mut a = 1.0;
                if erasing.contains(&(x, y)) {
                    let t = ease_out(progress);
                    s = 1.0 - t;
                    a = 1.0 - t;
                }
                if let Some((kind, t)) = transition {
                    let d = transition_delay(kind, x, y, cols, rows) * 0.6;
                    let p = ((t - d) / 0.4).clamp(0.0, 1.0);
                    let p = ease_out(p);
                    s *= 0.4 + 0.6 * p;
                    a *= p;
                }
                let (dw, dh) = (cw * s, ch * s);
                Self::draw_cell(
                    &i,
                    cr,
                    v,
                    px + (cw - dw) / 2.0,
                    py + (ch - dh) / 2.0,
                    dw,
                    dh,
                    a,
                    scale,
                    &fg,
                );
            }
        }

        if let Some(r) = &i.running {
            match &r.phase {
                Phase::Slide { from, to, block } if visible(*block) => {
                    let t = progress;
                    let fx = from.0 as f64 + (to.0 as f64 - from.0 as f64) * t;
                    Self::draw_cell(
                        &i,
                        cr,
                        *block,
                        ox + fx * cw,
                        oy + from.1 as f64 * ch,
                        cw,
                        ch,
                        1.0,
                        scale,
                        &fg,
                    );
                }
                Phase::Fall { falls, max } => {
                    let cells = progress * max;
                    for f in falls.iter().filter(|f| visible(f.block)) {
                        let dist = (f.to.1 - f.from.1) as f64;
                        let fy = f.from.1 as f64 + cells.min(dist);
                        Self::draw_cell(
                            &i,
                            cr,
                            f.block,
                            ox + f.from.0 as f64 * cw,
                            oy + fy * ch,
                            cw,
                            ch,
                            1.0,
                            scale,
                            &fg,
                        );
                    }
                }
                _ => {}
            }
        }

        if i.letters {
            return;
        }
        let accent = gdk::RGBA::new(0.21, 0.52, 0.89, 1.0);
        let outline = |pos: Pos, color: &gdk::RGBA, width: f64, fill: f64| {
            let (px, py) = (ox + pos.0 as f64 * cw, oy + pos.1 as f64 * ch);
            rounded_rect(cr, px + 1.5, py + 1.5, cw - 3.0, ch - 3.0, cw * 0.2);
            cr.set_source_rgba(
                color.red() as f64,
                color.green() as f64,
                color.blue() as f64,
                fill,
            );
            let _ = cr.fill_preserve();
            cr.set_source_rgba(
                color.red() as f64,
                color.green() as f64,
                color.blue() as f64,
                1.0,
            );
            cr.set_line_width(width);
            let _ = cr.stroke();
        };
        if let Some(p) = i.pending {
            outline(p, &accent, 3.0, 0.15);
            for x in 0..cols {
                if x != p.0 && i.board.is_air(x, p.1) {
                    let (cx, cy) = (ox + (x as f64 + 0.5) * cw, oy + (p.1 as f64 + 0.5) * ch);
                    cr.arc(cx, cy, cw * 0.08, 0.0, std::f64::consts::TAU);
                    cr.set_source_rgba(
                        accent.red() as f64,
                        accent.green() as f64,
                        accent.blue() as f64,
                        0.5,
                    );
                    let _ = cr.fill();
                }
            }
        }
        if let (Some(start), Some(cur)) = (i.drag_start, i.drag_cell)
            && start != cur
            && start.1 == cur.1
            && i.board.is_block(start.0, start.1)
            && i.board.is_air(cur.0, cur.1)
        {
            outline(cur, &accent, 2.0, 0.25);
        }
        if i.show_cursor && area.has_focus() {
            outline(i.cursor, &fg, 2.0, 0.0);
        }
    }

    fn setup_input(self: &Rc<Self>) {
        let drag = gtk::GestureDrag::new();
        drag.set_button(gdk::BUTTON_PRIMARY);
        let weak = Rc::downgrade(self);
        drag.connect_drag_begin(move |_, x, y| {
            let Some(v) = weak.upgrade() else { return };
            v.area.grab_focus();
            let cell = v.cell_at(x, y);
            let mut i = v.inner.borrow_mut();
            i.show_cursor = false;
            if !i.interactive || v.is_busy_inner(&i) {
                i.drag_start = None;
                return;
            }
            i.drag_start = cell;
            i.drag_cell = cell;
        });
        let weak = Rc::downgrade(self);
        drag.connect_drag_update(move |g, dx, dy| {
            let Some(v) = weak.upgrade() else { return };
            let Some((sx, sy)) = g.start_point() else {
                return;
            };
            let cell = v.cell_at(sx + dx, sy + dy);
            v.inner.borrow_mut().drag_cell = cell;
            v.area.queue_draw();
        });
        let weak = Rc::downgrade(self);
        drag.connect_drag_end(move |g, dx, dy| {
            let Some(v) = weak.upgrade() else { return };
            let Some((sx, sy)) = g.start_point() else {
                return;
            };
            let end = v.cell_at(sx + dx, sy + dy);
            let (start, was_checking) = {
                let mut i = v.inner.borrow_mut();
                let start = i.drag_start.take();
                i.drag_cell = None;
                (start, i.filter.take().is_some())
            };
            v.area.queue_draw();
            if was_checking {
                return;
            }
            if let (Some(start), Some(end)) = (start, end) {
                v.release(start, end);
            }
        });
        self.area.add_controller(drag);

        let long = gtk::GestureLongPress::new();
        long.set_touch_only(false);
        let weak = Rc::downgrade(self);
        long.connect_pressed(move |_, x, y| {
            let Some(v) = weak.upgrade() else { return };
            v.begin_block_check(v.cell_at(x, y));
        });
        self.area.add_controller(long);

        let secondary = gtk::GestureClick::new();
        secondary.set_button(gdk::BUTTON_SECONDARY);
        let weak = Rc::downgrade(self);
        secondary.connect_pressed(move |_, _, x, y| {
            let Some(v) = weak.upgrade() else { return };
            v.begin_block_check(v.cell_at(x, y));
        });
        let weak = Rc::downgrade(self);
        secondary.connect_released(move |_, _, _, _| {
            if let Some(v) = weak.upgrade() {
                v.end_block_check();
            }
        });
        let weak = Rc::downgrade(self);
        secondary.connect_cancel(move |_, _| {
            if let Some(v) = weak.upgrade() {
                v.end_block_check();
            }
        });
        self.area.add_controller(secondary);

        let keys = gtk::EventControllerKey::new();
        let weak = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, mods| {
            let Some(v) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            v.key_pressed(key, mods)
        });
        let weak = Rc::downgrade(self);
        keys.connect_key_released(move |_, key, _, _| {
            if let Some(v) = weak.upgrade()
                && matches!(key, gdk::Key::b | gdk::Key::B)
            {
                v.end_block_check();
            }
        });
        self.area.add_controller(keys);

        let focus = gtk::EventControllerFocus::new();
        let weak = Rc::downgrade(self);
        focus.connect_leave(move |_| {
            if let Some(v) = weak.upgrade() {
                v.end_block_check();
                v.area.queue_draw();
            }
        });
        self.area.add_controller(focus);
    }

    fn is_busy_inner(&self, i: &Inner) -> bool {
        i.running.is_some() || !i.queue.is_empty()
    }

    fn begin_block_check(&self, cell: Option<Pos>) {
        let mut i = self.inner.borrow_mut();
        if !i.interactive {
            return;
        }
        if let Some((x, y)) = cell
            && i.board.is_block(x, y)
        {
            i.filter = Some(i.board.get(x, y));
            drop(i);
            self.area.queue_draw();
        }
    }

    pub fn check_block(&self, block: Option<u8>) {
        let mut i = self.inner.borrow_mut();
        if block.is_some() && !i.interactive {
            return;
        }
        i.filter = block;
        drop(i);
        self.area.queue_draw();
    }

    fn end_block_check(&self) {
        if self.inner.borrow_mut().filter.take().is_some() {
            self.area.queue_draw();
        }
    }

    fn request_move(&self, from: Pos, to_x: usize, follow: bool) {
        if from.0 == to_x {
            return;
        }
        let dir = if to_x > from.0 {
            Direction::Right
        } else {
            Direction::Left
        };
        let distance = from.0.abs_diff(to_x) as u32;
        {
            let mut i = self.inner.borrow_mut();
            i.pending = None;
            i.follow = follow.then_some((to_x, from.1));
        }
        self.area.queue_draw();
        self.emit(Intent::Move {
            x: from.0,
            y: from.1,
            dir,
            distance,
        });
    }

    fn release(&self, start: Pos, end: Pos) {
        if start == end {
            self.tap(end);
            return;
        }
        let ok = {
            let i = self.inner.borrow();
            start.1 == end.1 && i.board.is_block(start.0, start.1) && i.board.is_air(end.0, end.1)
        };
        if ok {
            self.request_move(start, end.0, false);
        } else {
            self.clear_pending();
        }
    }

    fn tap(&self, cell: Pos) {
        let (pending, is_air, is_blk) = {
            let i = self.inner.borrow();
            (
                i.pending,
                i.board.is_air(cell.0, cell.1),
                i.board.is_block(cell.0, cell.1),
            )
        };
        match pending {
            Some(p) if is_air && cell.0 != p.0 => self.request_move(p, cell.0, false),
            Some(p) if p == cell => self.clear_pending(),
            _ if is_blk => {
                self.inner.borrow_mut().pending = Some(cell);
                self.area.queue_draw();
            }
            _ => self.clear_pending(),
        }
    }

    fn key_pressed(&self, key: gdk::Key, mods: gdk::ModifierType) -> glib::Propagation {
        if mods.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) {
            return glib::Propagation::Proceed;
        }
        let (interactive, busy) = {
            let i = self.inner.borrow();
            (i.interactive, self.is_busy_inner(&i))
        };
        if key == gdk::Key::c {
            self.emit(Intent::Cheat);
            return glib::Propagation::Stop;
        }
        let (dx, dy): (isize, isize) = match key {
            gdk::Key::Left | gdk::Key::KP_Left => (-1, 0),
            gdk::Key::Right | gdk::Key::KP_Right => (1, 0),
            gdk::Key::Up | gdk::Key::KP_Up => (0, -1),
            gdk::Key::Down | gdk::Key::KP_Down => (0, 1),
            gdk::Key::space | gdk::Key::Return | gdk::Key::KP_Enter => {
                if interactive && !busy {
                    let cursor = {
                        let mut i = self.inner.borrow_mut();
                        i.show_cursor = true;
                        i.cursor
                    };
                    self.tap(cursor);
                }
                return glib::Propagation::Stop;
            }
            gdk::Key::Escape => {
                if self.has_pending() {
                    self.clear_pending();
                    return glib::Propagation::Stop;
                }
                return glib::Propagation::Proceed;
            }
            gdk::Key::b | gdk::Key::B => {
                let cursor = self.inner.borrow().cursor;
                self.begin_block_check(Some(cursor));
                return glib::Propagation::Stop;
            }
            _ => return glib::Propagation::Proceed,
        };
        let pending = self.inner.borrow().pending;
        if let Some(p) = pending
            && dy == 0
        {
            if interactive && !busy {
                let target = p.0 as isize + dx;
                let ok = target >= 0 && self.inner.borrow().board.is_air(target as usize, p.1);
                if ok {
                    self.inner.borrow_mut().cursor = (target as usize, p.1);
                    self.request_move(p, target as usize, true);
                }
            }
            return glib::Propagation::Stop;
        }
        let mut i = self.inner.borrow_mut();
        i.pending = None;
        if i.show_cursor {
            let w = i.board.width() as isize;
            let h = i.board.height() as isize;
            i.cursor.0 = (i.cursor.0 as isize + dx).clamp(0, w - 1) as usize;
            i.cursor.1 = (i.cursor.1 as isize + dy).clamp(0, h - 1) as usize;
        }
        i.show_cursor = true;
        drop(i);
        self.area.queue_draw();
        glib::Propagation::Stop
    }
}

pub fn rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(
        x + r,
        y + h - r,
        r,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
    );
    cr.arc(
        x + r,
        y + r,
        r,
        std::f64::consts::PI,
        1.5 * std::f64::consts::PI,
    );
    cr.close_path();
}
