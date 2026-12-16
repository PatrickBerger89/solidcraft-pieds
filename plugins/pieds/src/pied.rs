//! L'entrée « Pied / Foot » : un pied de meuble ou d'appareil à imprimer.
//!
//! Le pied est posé sur le plan XY, son dessous à z = 0 et son dessus à la hauteur choisie : il
//! s'imprime ainsi. Rond ou carré aux coins arrondis, il est droit ou conique : son contour du bas
//! est extrudé avec une dépouille qui le mène à la largeur du haut.
//!
//! La fixation, dans l'axe :
//! - une vis à tête plate : un puits ouvert dessous pour la tête, une fraisure à 90° à son fond, et
//!   le trou de la vis à travers ce qui reste au-dessus ;
//! - un écrou : un logement hexagonal ouvert dessous où l'écrou se glisse, et le trou de la vis à
//!   travers ce qui reste au-dessus ;
//! - rien.
//!
//! En option, un creux rond peu profond sous le pied, pour un patin en TPU qui dépasse un peu.
//!
//! Creux, le pied est vidé par-dessous, ouvert en bas : ses parois suivent les flancs, de
//! l'épaisseur choisie (mesurée à l'horizontale), et le plafond du creux est un cône à 45° dont la
//! pointe reste sous le dessus, pour s'imprimer sans supports. Avec une fixation, un fût plein
//! descend du dessus jusqu'en bas autour du puits ou du logement.

use crate::formulaire::{round, round4, Spec};
use crate::forme::{extrude, tapered, Op};
use crate::langue::Lang;
use crate::{Failure, Host};
use omicore::model::Run;
use omicore::outline::{polygon, Outline, Piece, P};
use omicore::schema::{choice, flag, num, opt, Field, Opt, Params, When};
use omicore::sketch::{Plane, Sketch};
use serde_json::{json, Map, Value};

/// Les filetages : nom, diamètre, pas, écrou (sur plat, épaisseur), en mm (ISO 261 et 4032).
pub const THREADS: [(&str, f64, f64, f64, f64); 6] = [
    ("M3", 3.0, 0.5, 5.5, 2.4),
    ("M4", 4.0, 0.7, 7.0, 3.2),
    ("M5", 5.0, 0.8, 8.0, 4.7),
    ("M6", 6.0, 1.0, 10.0, 5.2),
    ("M8", 8.0, 1.25, 13.0, 6.8),
    ("M10", 10.0, 1.5, 16.0, 8.4),
];
/// Le jeu d'un trou de vis et d'un logement d'écrou, en mm.
pub const PLAY: f64 = 0.3;
/// La fraisure : deux fois le diamètre de la vis plus ce jeu ; le puits de la tête : la fraisure
/// plus ce jeu, en mm.
pub const HEAD_PLAY: f64 = 0.4;
pub const WELL_PLAY: f64 = 0.6;
/// Ce qui reste au-dessus de la fraisure, et au-dessus de l'écrou, en mm.
pub const OVER_HEAD: f64 = 2.0;
pub const OVER_NUT: f64 = 3.0;
/// La paroi la plus mince autour d'un puits ou d'un logement, en mm.
pub const WALL: f64 = 1.6;
/// Le creux du patin : sa profondeur, son bord jusqu'au tour du pied, l'épaisseur du patin, en mm.
pub const PAD_DEPTH: f64 = 1.5;
pub const PAD_RIM: f64 = 2.0;
pub const PAD_THICK: f64 = 2.0;
/// Les coins d'un pied carré : un dixième du côté, 3 mm au plus.
pub const CORNER: f64 = 3.0;
/// La plus forte pente des flancs, en degrés.
pub const MAX_TAPER: f64 = 40.0;
/// Creux : ce qui reste au moins au-dessus de la pointe du plafond, et la place laissée au moins
/// entre le fût et les parois ou sous le plafond, en mm.
pub const TOP: f64 = 2.0;
pub const ROOM: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    Screw,
    Nut,
    None,
}

const SHAPES_FR: [Opt; 2] = [opt("round", "Rond").image("pictures/forme-rond.png"), opt("square", "Carré").image("pictures/forme-carre.png")];
const SHAPES_EN: [Opt; 2] = [opt("round", "Round").image("pictures/forme-rond.png"), opt("square", "Square").image("pictures/forme-carre.png")];

const FIXES_FR: [Opt; 3] = [
    opt("screw", "Vis").image("pictures/fixation-vis.png").tip("Une vis à tête plate passe dans le pied, sa tête cachée dessous."),
    opt("nut", "Écrou").image("pictures/fixation-ecrou.png").tip("Un écrou se glisse dessous ; la vis vient du meuble."),
    opt("none", "Aucune").image("pictures/fixation-aucune.png"),
];
const FIXES_EN: [Opt; 3] = [
    opt("screw", "Screw").image("pictures/fixation-vis.png").tip("A flat-head screw goes through the foot, its head hidden underneath."),
    opt("nut", "Nut").image("pictures/fixation-ecrou.png").tip("A nut slides in from underneath; the screw comes from the furniture."),
    opt("none", "None").image("pictures/fixation-aucune.png"),
];

const INSIDES_FR: [Opt; 2] = [
    opt("full", "Plein").image("pictures/interieur-plein.png"),
    opt("hollow", "Creux").image("pictures/interieur-creux.png").tip("Vidé par-dessous, le plafond en pente à 45°."),
];
const INSIDES_EN: [Opt; 2] = [
    opt("full", "Solid").image("pictures/interieur-plein.png"),
    opt("hollow", "Hollow").image("pictures/interieur-creux.png").tip("Emptied from underneath, the ceiling sloping at 45°."),
];

const PROFILES_FR: [Opt; 2] = [
    opt("straight", "Droit").image("pictures/profil-droit.png"),
    opt("tapered", "Conique").image("pictures/profil-conique.png").tip("Une largeur différente en haut et en bas."),
];
const PROFILES_EN: [Opt; 2] = [
    opt("straight", "Straight").image("pictures/profil-droit.png"),
    opt("tapered", "Tapered").image("pictures/profil-conique.png").tip("A different width at the top and at the bottom."),
];

const SIZES: [Opt; 6] = [opt("M3", "M3"), opt("M4", "M4"), opt("M5", "M5"), opt("M6", "M6"), opt("M8", "M8"), opt("M10", "M10")];

pub fn fields(l: Lang) -> Vec<Field> {
    let k = |key: &'static str| l.k(key);
    let t = |fr: &'static str, en: &'static str| l.t(fr, en);
    let wide = t("Le diamètre d'un pied rond, le côté d'un pied carré, en mm.", "A round foot's diameter, a square foot's side, in mm.");
    vec![
        choice(k("shape"), t("Forme", "Shape"), "round", if l == Lang::Fr { &SHAPES_FR } else { &SHAPES_EN }).section(t("Pied", "Foot")),
        choice(k("profile"), t("Profil", "Profile"), "tapered", if l == Lang::Fr { &PROFILES_FR } else { &PROFILES_EN }),
        num(k("height"), t("Hauteur (mm)", "Height (mm)"), 20.0, 3.0, 150.0),
        num(k("width"), t("Largeur (mm)", "Width (mm)"), 30.0, 6.0, 200.0).help(wide).when(When::Is(k("profile"), "straight")),
        num(k("top"), t("Largeur en haut (mm)", "Width at the top (mm)"), 30.0, 6.0, 200.0).help(wide).when(When::Is(k("profile"), "tapered")),
        num(k("bottom"), t("Largeur en bas (mm)", "Width at the bottom (mm)"), 26.0, 6.0, 200.0).help(wide).when(When::Is(k("profile"), "tapered")),
        choice(k("inside"), t("Intérieur", "Inside"), "full", if l == Lang::Fr { &INSIDES_FR } else { &INSIDES_EN }),
        num(k("wall"), t("Épaisseur des parois (mm)", "Wall thickness (mm)"), 2.0, 1.2, 10.0).when(When::Is(k("inside"), "hollow")),
        choice(k("fix"), t("Fixation", "Mounting"), "screw", if l == Lang::Fr { &FIXES_FR } else { &FIXES_EN }).section(t("Fixation", "Mounting")),
        num(k("screw_d"), t("Diamètre de la vis (mm)", "Screw diameter (mm)"), 4.0, 2.0, 8.0).when(When::Is(k("fix"), "screw")),
        choice(k("thread"), t("Filetage", "Thread"), "M6", &SIZES).when(When::Is(k("fix"), "nut")),
        flag(k("pad"), t("Creux dessous pour un patin", "Recess underneath for a pad"), false).when(When::Is(k("inside"), "full")),
    ]
}

pub const SPEC: Spec<Plan> = Spec { name: "pied", title: "Pied / Foot", ribbon: "Pied / Foot", icon: "icons/pied.svg", fields, plan };

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub lang: Lang,
    pub shape: Shape,
    pub height: f64,
    pub top: f64,
    pub bottom: f64,
    pub fix: Fix,
    pub screw: f64,
    /// Le filetage : son rang dans [`THREADS`].
    pub thread: usize,
    pub pad: bool,
    /// Creux : l'épaisseur des parois ; plein : `None`.
    pub hollow: Option<f64>,
}

impl Plan {
    pub fn thread(&self) -> (&'static str, f64, f64, f64, f64) {
        THREADS[self.thread]
    }
    /// La pente des flancs, en degrés, positive si le pied s'élargit vers le haut.
    pub fn taper(&self) -> f64 {
        ((self.top - self.bottom) / 2.0 / self.height).atan().to_degrees()
    }
    /// Le rayon des coins d'un pied carré, en bas : il suit le flanc et vaut `corner()` en haut
    /// si le pied se rétrécit, en bas sinon.
    pub fn corner(&self) -> f64 {
        (self.top.min(self.bottom) / 10.0).min(CORNER)
    }
    pub fn corner_bottom(&self) -> f64 {
        self.corner() + ((self.bottom - self.top) / 2.0).max(0.0)
    }
    /// Le contour du bas.
    pub fn outline(&self) -> Outline {
        let h = self.bottom / 2.0;
        match self.shape {
            Shape::Round => vec![Piece::Circle { c: [0.0, 0.0], r: round4(h) }],
            Shape::Square => rounded_square(h, self.corner_bottom()),
        }
    }
    pub fn screw_hole(&self) -> f64 {
        match self.fix {
            Fix::Screw => self.screw + PLAY,
            _ => self.thread().1 + PLAY,
        }
    }
    pub fn head(&self) -> f64 {
        2.0 * self.screw + HEAD_PLAY
    }
    pub fn well(&self) -> f64 {
        self.head() + WELL_PLAY
    }
    /// Le logement de l'écrou : sur plat, et d'un coin à l'autre.
    pub fn nut_flats(&self) -> f64 {
        self.thread().3 + PLAY
    }
    pub fn nut_corners(&self) -> f64 {
        self.nut_flats() / (30f64.to_radians().cos())
    }
    /// Ce qui reste au-dessus du puits ou du logement.
    pub fn seat(&self) -> f64 {
        match self.fix {
            Fix::Screw => (self.head() - self.screw_hole()) / 2.0 + OVER_HEAD,
            _ => OVER_NUT,
        }
    }
    /// La largeur du puits ou du logement.
    pub fn inner(&self) -> f64 {
        match self.fix {
            Fix::Screw => self.well(),
            Fix::Nut => self.nut_corners(),
            Fix::None => 0.0,
        }
    }
    pub fn pad_d(&self) -> f64 {
        self.bottom - 2.0 * PAD_RIM
    }
    /// Le fond du puits ou du logement, au-dessus du dessous.
    pub fn floor(&self) -> f64 {
        self.height - self.seat()
    }
    /// Creux : le rayon du fût, 0 sans fixation.
    pub fn boss(&self) -> f64 {
        if self.fix == Fix::None {
            0.0
        } else {
            self.inner() / 2.0 + WALL
        }
    }
    /// Creux : la hauteur de la pointe du plafond.
    pub fn apex(&self) -> f64 {
        self.height - TOP.max(self.hollow.unwrap_or(0.0))
    }
    /// Creux : le contour du bas du creux, et son rayon de coin (carré) : il suit le flanc sans
    /// passer sous zéro jusqu'à la pointe.
    pub fn cavity(&self, wall: f64) -> Outline {
        let h = self.bottom / 2.0 - wall;
        match self.shape {
            Shape::Round => vec![Piece::Circle { c: [0.0, 0.0], r: round4(h) }],
            Shape::Square => rounded_square(h, self.cavity_corner(wall)),
        }
    }
    pub fn cavity_corner(&self, wall: f64) -> f64 {
        let shrink = ((self.bottom - self.top) / 2.0).max(0.0);
        (self.corner_bottom() - wall).max(shrink + 0.05)
    }
}

/// Un carré de demi-côté `h` aux coins arrondis de rayon `r`, centré.
pub fn rounded_square(h: f64, r: f64) -> Outline {
    let p = |x: f64, y: f64| -> P { [round4(x), round4(y)] };
    if r <= 1e-9 {
        return vec![polygon(&[p(-h, -h), p(h, -h), p(h, h), p(-h, h)])];
    }
    let k = h - r;
    vec![
        Piece::Line(vec![p(-k, -h), p(k, -h)]),
        Piece::Arc { c: p(k, -k), a: p(k, -h), b: p(h, -k) },
        Piece::Line(vec![p(h, -k), p(h, k)]),
        Piece::Arc { c: p(k, k), a: p(h, k), b: p(k, h) },
        Piece::Line(vec![p(k, h), p(-k, h)]),
        Piece::Arc { c: p(-k, k), a: p(-k, h), b: p(-h, k) },
        Piece::Line(vec![p(-h, k), p(-h, -k)]),
        Piece::Arc { c: p(-k, -k), a: p(-h, -k), b: p(-k, -h) },
    ]
}

/// Un hexagone de `flats` sur plat, centré, deux côtés parallèles à X.
pub fn hexagon(flats: f64) -> Outline {
    let r = flats / 3f64.sqrt();
    let pts: Vec<P> = (0..6).map(|i| (i as f64 * 60f64).to_radians()).map(|a| [round4(r * a.cos()), round4(r * a.sin())]).collect();
    vec![polygon(&pts)]
}

pub fn plan(p: &Params, l: Lang) -> Result<Plan, Failure> {
    let thread = THREADS.iter().position(|t| t.0 == p.choice("thread")).unwrap_or(3);
    let straight = p.choice("profile") == "straight";
    let plan = Plan {
        lang: l,
        shape: if p.choice("shape") == "square" { Shape::Square } else { Shape::Round },
        height: p.num("height"),
        top: if straight { p.num("width") } else { p.num("top") },
        bottom: if straight { p.num("width") } else { p.num("bottom") },
        fix: match p.choice("fix") {
            "nut" => Fix::Nut,
            "none" => Fix::None,
            _ => Fix::Screw,
        },
        screw: p.num("screw_d"),
        thread,
        pad: p.flag("pad") && p.choice("inside") != "hollow",
        hollow: if p.choice("inside") == "hollow" { Some(p.num("wall")) } else { None },
    };
    let n = |x: f64| l.n(x);
    // Droit, les deux largeurs n'en font qu'une.
    let no = |key: &'static str, fr: String, en: String| {
        let key = if straight && (key == "top" || key == "bottom") { "width" } else { key };
        Err(Failure::Input(key, if l == Lang::Fr { fr } else { en }))
    };
    let (h, t, b) = (plan.height, plan.top, plan.bottom);
    // Les flancs : 40° au plus, pour s'imprimer sans support et rester stables.
    let reach = h * MAX_TAPER.to_radians().tan() * 2.0;
    if t > b + reach + 1e-9 {
        let most = ((b + reach) * 10.0).floor() / 10.0;
        return no("top", format!("{} mm au plus pour cette hauteur", n(most)), format!("{} mm at most for this height", n(most)));
    }
    if b > t + reach + 1e-9 {
        let most = ((t + reach) * 10.0).floor() / 10.0;
        return no("bottom", format!("{} mm au plus pour cette hauteur", n(most)), format!("{} mm at most for this height", n(most)));
    }
    // La place du puits ou du logement, dans le plus étroit des deux bouts.
    if plan.fix != Fix::None {
        let least = ((plan.inner() + 2.0 * WALL) * 10.0).ceil() / 10.0;
        let key = if t <= b { "top" } else { "bottom" };
        let (fr, en) = match plan.fix {
            Fix::Screw => ("pour cette vis", "for this screw"),
            _ => ("pour cet écrou", "for this nut"),
        };
        if t.min(b) < least - 1e-9 {
            return no(key, format!("au moins {} mm {fr}", n(least)), format!("at least {} mm {en}", n(least)));
        }
    }
    if plan.pad && plan.pad_d() < plan.inner().max(6.0) - 1e-9 {
        let least = plan.inner().max(6.0) + 2.0 * PAD_RIM;
        return no("bottom", format!("au moins {} mm pour un patin", n(least)), format!("at least {} mm for a pad", n(least)));
    }
    // Creux : de la place entre le fût et les parois, et sous le plafond.
    if let Some(w) = plan.hollow {
        let least = ((2.0 * (w + plan.boss() + ROOM)) * 10.0).ceil() / 10.0;
        if b < least - 1e-9 {
            return no("bottom", format!("au moins {} mm pour un pied creux", n(least)), format!("at least {} mm for a hollow foot", n(least)));
        }
        let least = ((TOP.max(w) + plan.boss() + ROOM) * 10.0).ceil() / 10.0;
        if h < least - 1e-9 {
            return no("height", format!("au moins {} mm pour un pied creux", n(least)), format!("at least {} mm for a hollow foot", n(least)));
        }
        if w > (t.min(b) / 2.0 - plan.boss() - ROOM) + 1e-9 {
            let most = ((t.min(b) / 2.0 - plan.boss() - ROOM) * 10.0).floor() / 10.0;
            return no("wall", format!("{} mm au plus pour ce pied", n(most)), format!("{} mm at most for this foot", n(most)));
        }
    }
    // La hauteur : de quoi loger le puits (1 mm au moins) ou l'écrou, et le patin.
    let under = if plan.pad { PAD_DEPTH } else { 0.0 };
    let least = match plan.fix {
        Fix::Screw => plan.seat() + 1.0 + under,
        Fix::Nut => plan.seat() + plan.thread().4 + under,
        _ => under + 1.0,
    };
    let least = (least * 10.0).ceil() / 10.0;
    if h < least - 1e-9 {
        let why = match plan.fix {
            Fix::Screw => l.t("pour cette vis", "for this screw"),
            Fix::Nut => l.t("pour cet écrou", "for this nut"),
            _ => l.t("pour le patin", "for the pad"),
        };
        return no("height", format!("au moins {} mm {why}", n(least)), format!("at least {} mm {why}", n(least)));
    }
    Ok(plan)
}

/// Rien à corriger de soi-même dans la fenêtre.
pub fn adjust(_: &mut Map<String, Value>) -> Vec<&'static str> {
    Vec::new()
}

pub fn pad_text(plan: &Plan, l: Lang) -> String {
    let n = |x: f64| l.n(x);
    match l {
        Lang::Fr => format!("Patin de {} mm, {} mm d'épaisseur", n(plan.pad_d() - 0.4), n(PAD_THICK)),
        Lang::En => format!("Pad {} mm across, {} mm thick", n(plan.pad_d() - 0.4), n(PAD_THICK)),
    }
}

pub fn thread_text(plan: &Plan, l: Lang) -> String {
    let n = |x: f64| l.n(x);
    let (_, _, _, s, m) = plan.thread();
    match l {
        Lang::Fr => format!("Écrou de {} mm sur plat, {} mm d'épaisseur", n(s), n(m)),
        Lang::En => format!("Nut {} mm across flats, {} mm thick", n(s), n(m)),
    }
}

pub fn note(plan: &Plan, l: Lang) -> Vec<(&'static str, Value)> {
    let mut out = Vec::new();
    if plan.fix == Fix::Nut {
        out.push(("thread", json!({"hint": thread_text(plan, l)})));
    }
    if plan.pad {
        out.push(("pad", json!({"hint": pad_text(plan, l)})));
    }
    out
}

pub fn name(plan: &Plan) -> String {
    let h = Lang::En.n(plan.height);
    match (plan.shape, plan.lang) {
        (Shape::Round, Lang::Fr) => format!("Pied rond {h} mm"),
        (Shape::Round, Lang::En) => format!("Round foot {h} mm"),
        (Shape::Square, Lang::Fr) => format!("Pied carré {h} mm"),
        (Shape::Square, Lang::En) => format!("Square foot {h} mm"),
    }
}

pub fn build(host: &mut dyn Host, values: &Value) -> Result<Value, Failure> {
    let plan = SPEC.check(values)?;
    let l = plan.lang;
    let name = name(&plan);
    let mut run = Run::start_in_design(host, std::slice::from_ref(&name), "XY")?;
    let (_, part) = run.part(&name)?;
    let h = plan.height;
    tapered(&mut run, &part, l.t("pied", "foot"), 0.0, &plan.outline(), h, plan.taper(), Op::New)?;
    if plan.pad {
        let recess = vec![Piece::Circle { c: [0.0, 0.0], r: round4(plan.pad_d() / 2.0) }];
        extrude(&mut run, &part, l.t("creux du patin", "pad recess"), 0.0, &recess, PAD_DEPTH, Op::Cut)?;
    }
    let body = run.body();
    let floor = plan.floor();
    match plan.fix {
        Fix::Screw => {
            let well = vec![Piece::Circle { c: [0.0, 0.0], r: round4(plan.well() / 2.0) }];
            extrude(&mut run, &part, l.t("puits de la tête", "head well"), 0.0, &well, floor, Op::Cut)?;
            let at = run.world([0.0, 0.0, round4(floor)]);
            run.feature(
                "solid.hole",
                json!({"position": at, "direction": run.world_direction([0.0, 0.0, 1.0]), "diameter": round4(plan.screw_hole()), "type": "countersink",
                       "cs_diameter": round4(plan.head()), "cs_angle": 90, "depth": round4(plan.seat()), "targets": [body],
                       "name": format!("{part} {}", l.t("trou de vis", "screw hole"))}),
            )?;
        }
        Fix::Nut => {
            extrude(&mut run, &part, l.t("logement de l'écrou", "nut pocket"), 0.0, &hexagon(plan.nut_flats()), floor, Op::Cut)?;
            let hole = vec![Piece::Circle { c: [0.0, 0.0], r: round4(plan.screw_hole() / 2.0) }];
            extrude(&mut run, &part, l.t("trou de vis", "screw hole"), floor, &hole, plan.seat(), Op::Cut)?;
        }
        Fix::None => {}
    }

    if let Some(w) = plan.hollow {
        // Le creux, en dernier : un corps à part, le contour intérieur extrudé avec la pente des flancs jusqu'à
        // la pointe, coupé par le cône à 45° du plafond et percé du fût, puis ôté du pied.
        let apex = plan.apex();
        let tool = format!("{part} {}", l.t("creux", "hollow"));
        let sketch = run.sketch(&Sketch::of(format!("{tool} 0"), Plane::Across(0.0), &plan.cavity(w)))?;
        let mut args = json!({"sketch": sketch, "distance": round4(apex), "operation": "new", "body_name": tool, "name": tool});
        if plan.taper() != 0.0 {
            args["taper"] = json!(round4(plan.taper()));
        }
        run.feature("solid.extrude", args)?;
        let big = h + plan.top.max(plan.bottom);
        let base = run.world([0.0, 0.0, round4(apex - big)]);
        run.feature(
            "solid.cone",
            json!({"radius": round4(big), "height": round4(big), "base": base, "axis": run.world_direction([0.0, 0.0, 1.0]),
                   "operation": "intersect", "targets": [tool], "name": format!("{tool} {}", l.t("plafond", "ceiling"))}),
        )?;
        if plan.boss() > 0.0 {
            let base = run.world([0.0, 0.0, -1.0]);
            run.feature(
                "solid.cylinder",
                json!({"radius": round4(plan.boss()), "height": round4(h + 2.0), "base": base, "axis": run.world_direction([0.0, 0.0, 1.0]),
                       "operation": "cut", "targets": [tool], "name": format!("{tool} {}", l.t("fût", "boss"))}),
            )?;
        }
        run.feature("solid.combine", json!({"target": body, "tools": [tool], "operation": "cut", "name": format!("{part} {}", l.t("vidage", "hollowing"))}))?;
    }

    let mut out = json!({"foot": name, "height_mm": round(h), "top_mm": round(plan.top), "bottom_mm": round(plan.bottom), "taper_deg": round(plan.taper())});
    match plan.fix {
        Fix::Screw => out["screw"] = json!({"hole_mm": round(plan.screw_hole()), "countersink_mm": round(plan.head()), "head_well_mm": round(plan.well()), "under_mm": round(plan.seat())}),
        Fix::Nut => out["nut"] = json!({"thread": plan.thread().0, "pocket_flats_mm": round(plan.nut_flats()), "hole_mm": round(plan.screw_hole()), "hint": thread_text(&plan, l)}),
        Fix::None => {}
    }
    if let Some(w) = plan.hollow {
        out["hollow"] = json!({"wall_mm": round(w), "boss_mm": round(2.0 * plan.boss()), "ceiling_apex_mm": round(plan.apex())});
    }
    if plan.pad {
        out["pad"] = json!({"recess_mm": round(plan.pad_d()), "depth_mm": PAD_DEPTH, "hint": pad_text(&plan, l)});
    }
    run.finish(&mut out)?;
    Ok(out)
}
