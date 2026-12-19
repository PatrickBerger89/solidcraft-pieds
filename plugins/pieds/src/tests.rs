//! Les commandes envoyées, vérifiées avec le faux hôte d'omicore, les refus dans chaque langue,
//! la réponse au dialogue et les contours.

use super::*;
use omicore::edit;
use omicore::fake::Plugin;
use omicore::outline::Piece;
use serde_json::{json, Value};
use std::collections::HashMap;

pub(crate) struct Pieds;

impl Plugin for Pieds {
    const COMMANDS: &'static [&'static str] = &OWN;
}

type Fake = omicore::fake::Fake<Pieds>;

#[derive(Default)]
struct Memory(HashMap<String, Value>);

impl Prefs for Memory {
    fn get(&mut self, key: &str) -> Option<Value> {
        self.0.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: Value) {
        self.0.insert(key.to_owned(), value);
    }
}

fn built(params: Value) -> (Fake, Value) {
    let mut h = Fake::default();
    let out = execute(&mut h, &mut Memory::default(), "pied", &params).unwrap_or_else(|e| panic!("{params}: {e:?}"));
    (h, out)
}

/// Le réglage qu'un refus nomme et sa raison, après avoir vérifié que rien n'a touché au dessin.
fn refused(params: Value) -> (&'static str, String) {
    let mut h = Fake::default();
    match execute(&mut h, &mut Memory::default(), "pied", &params) {
        Err(Failure::Input(field, why)) => {
            let changed: Vec<&str> = h.names().into_iter().filter(|c| !edit::READS.contains(c) && !c.starts_with("storage.get")).collect();
            assert!(changed.is_empty(), "{params} : refus après {changed:?}");
            (field, why)
        }
        other => panic!("{params}: {other:?}"),
    }
}

fn named(h: &Fake, command: &str) -> Vec<String> {
    h.calls.iter().filter(|(c, _)| c == command).map(|(_, a)| a["name"].as_str().unwrap_or("").to_owned()).collect()
}

#[test]
fn manifeste() {
    let mut sorted = OWN.to_vec();
    sorted.sort_unstable();
    assert_eq!(sorted, OWN.to_vec());
    let json: Value = serde_json::from_str(&plugin_json()).unwrap();
    assert_eq!(json["updates"], serde_json::json!({"github": "PatrickBerger89/solidcraft-pieds"}));
    assert!(json["runtime"].get("ribbon_groups").is_none(), "un bouton simple, sans menu");
    assert!(json["runtime"]["entries"][0]["input_schema"]["x-solidcraft-icon"].as_str().unwrap().starts_with("icons/"));
    assert!(json["capabilities"].as_array().unwrap().contains(&json!("user-storage@0.1")));
    let names: Vec<&str> = json["runtime"]["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["pied"]);
    assert!(!plugin_json().contains("icons/edit.svg"), "pas de bouton Modifier");
}

#[test]
fn pied_par_defaut() {
    let (h, out) = built(json!({}));
    assert_eq!(h.bodies().len(), 1, "{:?}", h.bodies());
    assert_eq!(out["foot"], "Pied rond 20 mm");
    assert_eq!(out["taper_deg"], 5.71);
    assert_eq!(out["screw"], json!({"hole_mm": 4.3, "countersink_mm": 8.4, "head_well_mm": 9.0, "under_mm": 4.05}));
    // Le pied conique, le puits de la tête, puis le trou fraisé vers le haut depuis son fond.
    let ex: Vec<_> = h.calls.iter().filter(|(c, _)| c == "solid.extrude").collect();
    assert_eq!(ex.len(), 2);
    assert_eq!(ex[0].1["taper"], 5.7106);
    assert_eq!(ex[1].1["distance"], 15.95);
    let hole = h.calls.iter().find(|(c, _)| c == "solid.hole").expect("trou");
    assert_eq!(hole.1["position"], json!([0.0, 0.0, 15.95]));
    assert_eq!(hole.1["direction"], json!([0.0, 0.0, 1.0]));
    assert_eq!(hole.1["depth"], 4.05);
}

#[test]
fn ecrou_et_patin() {
    let (h, out) = built(json!({"shape": "square", "fix": "nut", "thread": "M8", "pad": true}));
    assert_eq!(out["foot"], "Pied carré 20 mm");
    assert_eq!(out["nut"]["pocket_flats_mm"], 13.3);
    assert_eq!(out["nut"]["hint"], "Écrou de 13 mm sur plat, 6,8 mm d'épaisseur");
    assert_eq!(out["pad"]["hint"], "Patin de 21,6 mm, 2 mm d'épaisseur");
    // Le pied, le creux du patin, le logement de l'écrou et le trou au-dessus.
    let ex = named(&h, "solid.extrude");
    assert_eq!(ex.len(), 4, "{ex:?}");
    assert!(ex[1].ends_with("creux du patin") && ex[2].ends_with("logement de l'écrou"), "{ex:?}");
    assert!(named(&h, "solid.hole").is_empty());
}

#[test]
fn ecrou_en_anglais() {
    let (_, out) = built(json!({"lang": "en", "fix_en": "nut", "thread_en": "M8"}));
    assert_eq!(out["foot"], "Round foot 20 mm");
    assert_eq!(out["nut"]["hint"], "Nut 13 mm across flats, 6.8 mm thick");
}

#[test]
fn droit() {
    let (h, out) = built(json!({"profile": "straight", "width": 40, "top": 20, "bottom": 50}));
    assert_eq!((out["top_mm"].as_f64(), out["bottom_mm"].as_f64(), out["taper_deg"].as_f64()), (Some(40.0), Some(40.0), Some(0.0)));
    let body = h.calls.iter().find(|(c, _)| c == "solid.extrude").unwrap();
    assert!(body.1.get("taper").is_none(), "pas de pente pour un pied droit");
    let (_, out) = built(json!({"profile": "straight", "width": 40, "inside": "hollow"}));
    assert!(out.get("hollow").is_some());
}

#[test]
fn creux() {
    let (h, out) = built(json!({"inside": "hollow", "pad": true}));
    assert_eq!(out["hollow"], json!({"wall_mm": 2.0, "boss_mm": 12.2, "ceiling_apex_mm": 18.0}));
    assert!(out.get("pad").is_none(), "pas de patin sous un pied creux");
    // Le creux : extrudé, coupé par le cône du plafond, percé du fût, puis ôté du pied.
    let cone = h.calls.iter().find(|(c, _)| c == "solid.cone").expect("plafond");
    assert_eq!(cone.1["operation"], "intersect");
    let boss = h.calls.iter().find(|(c, a)| c == "solid.cylinder" && a["name"].as_str().unwrap().ends_with("fût")).expect("fût");
    assert_eq!(boss.1["radius"], 6.1);
    let cut = h.calls.iter().find(|(c, _)| c == "solid.combine").expect("combine");
    assert_eq!(cut.1["operation"], "cut");
    assert_eq!(cut.1["target"], "Pied rond 20 mm");
}

#[test]
fn refus() {
    for (params, key, why) in [
        (json!({"top": 60}), "top", "59,5 mm au plus pour cette hauteur"),
        (json!({"bottom": 10}), "bottom", "au moins 12,2 mm pour cette vis"),
        (json!({"fix": "nut", "thread": "M10", "bottom": 20}), "bottom", "au moins 22,1 mm pour cet écrou"),
        (json!({"height": 5}), "height", "au moins 5,1 mm pour cette vis"),
        (json!({"fix": "none", "pad": true, "bottom": 9}), "bottom", "au moins 10 mm pour un patin"),
        (json!({"lang": "en", "height_en": 5}), "height_en", "at least 5.1 mm for this screw"),
        (json!({"inside": "hollow", "bottom": 20}), "bottom", "au moins 20,2 mm pour un pied creux"),
        (json!({"profile": "straight", "width": 10}), "width", "au moins 12,2 mm pour cette vis"),
        (json!({"inside": "hollow", "height": 10}), "height", "au moins 10,1 mm pour un pied creux"),
        (json!({"inside": "hollow", "top": 20, "bottom": 30, "wall": 3}), "wall", "1,9 mm au plus pour ce pied"),
    ] {
        let (k, w) = refused(params.clone());
        assert_eq!((k, w.as_str()), (key, why), "{params}");
    }
    built(json!({"fix": "none", "bottom": 9}));
}

#[test]
fn dialogue() {
    let mut h = Fake::default();
    let mut m = Memory::default();
    let out = update_fields(&mut h, &mut m, "pied", &json!({"lang": "fr", "fix": "nut", "thread": "M5", "pad": true})).unwrap();
    assert_eq!(out["thread"]["hint"], "Écrou de 8 mm sur plat, 4,7 mm d'épaisseur", "{out}");
    assert_eq!(out["pad"]["hint"], "Patin de 21,6 mm, 2 mm d'épaisseur", "{out}");
    let out = update_fields(&mut h, &mut m, "pied", &json!({"lang": "fr", "height": 5})).unwrap();
    assert_eq!(out["height"]["hint"], "au moins 5,1 mm pour cette vis", "{out}");
    execute(&mut h, &mut m, "pied", &json!({"lang": "en"})).unwrap();
    let out = update_fields(&mut h, &mut m, "pied", &json!({})).unwrap();
    assert_eq!(out["lang"]["default"], "en");
}

#[test]
fn contours() {
    use pied::{hexagon, rounded_square};
    let sq = rounded_square(10.0, 2.0);
    assert_eq!(sq.len(), 8);
    let Piece::Arc { c, a, b } = &sq[1] else { panic!() };
    assert_eq!((c, a, b), (&[8.0, -8.0], &[8.0, -10.0], &[10.0, -8.0]));
    let Piece::Line(hex) = &hexagon(10.0)[0] else { panic!() };
    assert_eq!(hex.len(), 7);
    // Deux côtés parallèles à X, à 5 mm du centre.
    assert!((hex[1][1] - 5.0).abs() < 1e-3 && (hex[2][1] - 5.0).abs() < 1e-3, "{hex:?}");
}
