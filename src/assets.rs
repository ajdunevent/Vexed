use gtk::gdk_pixbuf::{InterpType, Pixbuf};
use gtk::{cairo, gio, glib};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub const RESOURCE_BASE: &str = "/net/dunevent/Vexed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtKind {
    Svg,
    /// Scaled with nearest-neighbour filtering.
    Pixel,
    Raster,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockSetInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ArtKind,
    /// Installed as separate files under `<data dir>/vexed/blocksets/<id>`
    /// so its licence stays separate from the program's.
    pub external: bool,
    pub wall: &'static str,
}

pub const BLOCK_SETS: &[BlockSetInfo] = &[
    BlockSetInfo {
        id: "vexed",
        name: "Vexed",
        kind: ArtKind::Svg,
        external: false,
        wall: "",
    },
    BlockSetInfo {
        id: "supertuxkart",
        name: "SuperTuxKart",
        kind: ArtKind::Raster,
        external: true,
        wall: "",
    },
    BlockSetInfo {
        id: "original",
        name: "Original",
        kind: ArtKind::Pixel,
        external: false,
        wall: "wall-classic.png",
    },
    BlockSetInfo {
        id: "pills",
        name: "Pills",
        kind: ArtKind::Pixel,
        external: false,
        wall: "wall-classic.png",
    },
    BlockSetInfo {
        id: "greek",
        name: "Greek",
        kind: ArtKind::Pixel,
        external: false,
        wall: "wall-classic.png",
    },
    BlockSetInfo {
        id: "flags",
        name: "Flags",
        kind: ArtKind::Pixel,
        external: false,
        wall: "wall-classic.png",
    },
    BlockSetInfo {
        id: "jewels",
        name: "Jewels",
        kind: ArtKind::Pixel,
        external: false,
        wall: "wall-classic.png",
    },
    BlockSetInfo {
        id: "symbols",
        name: "Symbols",
        kind: ArtKind::Pixel,
        external: false,
        wall: "wall-classic.png",
    },
];

pub fn block_set(id: &str) -> BlockSetInfo {
    available_block_sets()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or(BLOCK_SETS[0])
}

pub fn available_block_sets() -> Vec<BlockSetInfo> {
    BLOCK_SETS
        .iter()
        .copied()
        .filter(|s| !s.external || external_dir(s.id).is_some())
        .collect()
}

fn external_dir(id: &str) -> Option<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = glib::system_data_dirs()
        .into_iter()
        .map(|d| d.join("vexed/blocksets").join(id))
        .collect();
    if cfg!(debug_assertions) {
        dirs.push(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("data/blocksets")
                .join(id),
        );
    }
    dirs.into_iter().find(|d| d.join("block1.png").is_file())
}

fn resource_path(file: &str) -> String {
    format!("{RESOURCE_BASE}/blocksets/{file}")
}

pub struct BlockArt {
    pub info: BlockSetInfo,
    pixel: Vec<Option<Pixbuf>>,
    scaled: RefCell<HashMap<(String, i32), Pixbuf>>,
}

impl BlockArt {
    pub fn new(info: BlockSetInfo) -> Rc<Self> {
        let pixel = if info.kind != ArtKind::Svg {
            (1..=9u8)
                .map(|v| {
                    let file = Self::file(info, v);
                    match external_dir(info.id) {
                        Some(dir) if info.external => {
                            Pixbuf::from_file(dir.join(file.rsplit('/').next().unwrap_or(&file)))
                                .ok()
                        }
                        _ => Pixbuf::from_resource(&resource_path(&file)).ok(),
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        Rc::new(Self {
            info,
            pixel,
            scaled: RefCell::new(HashMap::new()),
        })
    }

    fn file(info: BlockSetInfo, value: u8) -> String {
        if value == 9 {
            return info.wall.to_string();
        }
        let ext = if info.kind == ArtKind::Svg {
            "svg"
        } else {
            "png"
        };
        format!("{}/block{value}.{ext}", info.id)
    }

    fn svg_at(&self, value: u8, px: i32) -> Option<Pixbuf> {
        self.svg_file_at(&Self::file(self.info, value), px)
    }

    fn svg_file_at(&self, file: &str, px: i32) -> Option<Pixbuf> {
        let key = (file.to_string(), px);
        if let Some(p) = self.scaled.borrow().get(&key) {
            return Some(p.clone());
        }
        let pb = Pixbuf::from_resource_at_scale(&resource_path(file), px, px, false).ok()?;
        let mut cache = self.scaled.borrow_mut();
        // Zoom animations render a new size every frame.
        if cache.len() > 64 {
            cache.clear();
        }
        cache.insert(key, pb.clone());
        Some(pb)
    }

    /// The Vexed set's block `value` without its glyph.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_tile(
        &self,
        cr: &cairo::Context,
        value: u8,
        x: f64,
        y: f64,
        size: f64,
        alpha: f64,
        scale: f64,
    ) {
        let px = (size * scale).round().max(1.0) as i32;
        let Some(pb) = self.svg_file_at(&format!("vexed/tile{value}.svg"), px) else {
            return;
        };
        Self::paint(cr, &pb, x, y, size, size, alpha, false);
    }

    /// Wall art can be a different format from the blocks.
    fn wall_is_pixel(&self) -> bool {
        self.info.wall.ends_with(".png")
    }

    /// Without wall art, BoardView draws flat walls.
    pub fn has_wall_art(&self) -> bool {
        !self.info.wall.is_empty()
    }

    fn pixel_pixbuf(&self, value: u8) -> Option<Pixbuf> {
        if let Some(pb) = self.pixel.get(value as usize - 1) {
            return pb.clone();
        }
        // SVG sets with a pixel wall.
        Pixbuf::from_resource(&resource_path(self.info.wall)).ok()
    }

    pub fn pixbuf(&self, value: u8) -> Option<Pixbuf> {
        if self.info.kind != ArtKind::Svg {
            self.pixel_pixbuf(value)
        } else {
            self.svg_at(value, 64)
        }
    }

    pub fn is_pixel_art(&self) -> bool {
        self.info.kind == ArtKind::Pixel
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        cr: &cairo::Context,
        value: u8,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        alpha: f64,
        scale: f64,
    ) {
        if w <= 0.5 || h <= 0.5 || alpha <= 0.0 {
            return;
        }
        let bitmap = if value == 9 {
            self.wall_is_pixel()
        } else {
            self.info.kind != ArtKind::Svg
        };
        let pixel = bitmap && (value == 9 || self.info.kind == ArtKind::Pixel);
        let pb = if bitmap {
            self.pixel_pixbuf(value)
        } else {
            self.svg_at(value, (w.max(h) * scale).round().max(1.0) as i32)
        };
        let Some(pb) = pb else { return };
        Self::paint(cr, &pb, x, y, w, h, alpha, pixel);
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(
        cr: &cairo::Context,
        pb: &Pixbuf,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        alpha: f64,
        pixel: bool,
    ) {
        let _ = cr.save();
        cr.translate(x, y);
        cr.scale(w / pb.width() as f64, h / pb.height() as f64);
        gtk::gdk::prelude::GdkCairoContextExt::set_source_pixbuf(cr, pb, 0.0, 0.0);
        cr.source().set_filter(if pixel {
            cairo::Filter::Nearest
        } else {
            cairo::Filter::Good
        });
        let _ = cr.paint_with_alpha(alpha);
        let _ = cr.restore();
    }
}

pub fn texture_for(pixbuf: &Pixbuf, size: i32, nearest: bool) -> gtk::gdk::Texture {
    let interp = if nearest {
        InterpType::Nearest
    } else {
        InterpType::Bilinear
    };
    let scaled = pixbuf
        .scale_simple(size, size, interp)
        .unwrap_or_else(|| pixbuf.clone());
    #[allow(deprecated)]
    gtk::gdk::Texture::for_pixbuf(&scaled)
}

pub fn read_resource(path: &str) -> Option<glib::Bytes> {
    gio::resources_lookup_data(path, gio::ResourceLookupFlags::NONE).ok()
}

pub fn list_resource(dir: &str) -> Vec<String> {
    gio::resources_enumerate_children(dir, gio::ResourceLookupFlags::NONE)
        .map(|v| v.into_iter().map(|s| s.to_string()).collect())
        .unwrap_or_default()
}
