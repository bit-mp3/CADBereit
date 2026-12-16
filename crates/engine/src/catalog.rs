//! The share build has a separate, authored example library. It cannot embed personal symbols.
#[cfg(feature = "share")]
pub const LABEL: &str = "CADBereit";
use crate::{
    Result,
    drawing::Entity,
    err,
    geom::*,
    services::{BlockDef, Point3},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};
type Library = BTreeMap<String, Vec<(i16, Entity)>>;
pub fn all() -> &'static Library {
    static DATA: OnceLock<Library> = OnceLock::new();
    DATA.get_or_init(|| {
        #[cfg(feature = "share")]
        let bytes = include_bytes!("../../../assets/shared.json");
        serde_json::from_slice(bytes).unwrap()
    })
}
pub fn search(fragment: &str) -> Value {
    let low = fragment.to_lowercase();
    let names: Vec<_> = all()
        .keys()
        .filter(|n| n.to_lowercase().contains(&low))
        .collect();
    json!({"library":LABEL,"units":"mm","count":names.len(),"names":names})
}
pub fn definition(id: &str, key: &str) -> Result<BlockDef> {
    let Some(data) = all().get(key) else {
        return err(
            "UNKNOWN_BLOCK",
            format!("Нет блока {key}. Запросите inspect с query=blocks"),
        );
    };
    let mut bb = Bounds::default();
    for (_, part) in data {
        let b = part.bounds();
        bb.add(b.lo);
        bb.add(b.hi)
    }
    let P(w, h) = bb.size();
    Ok(BlockDef {
        id: id.into(),
        symbol: key.into(),
        size: Point3(w, h, 0.),
        port: Point3(0., 0., 0.),
        parts: vec![],
        colors: vec![],
        imported: None,
    })
}
