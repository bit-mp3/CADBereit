//! File-based MCP queries. Pass only drawing bytes across the native bridge.
//! All output paths, including previous plot lookups, stay under Root.
use crate::{
    fs::{Root, extension},
    revision::{native, sha},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use cadbereit_engine::{Error, Result, err};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Cursor;
const MIB: usize = 1024 * 1024;
type Reply = (Value, Option<String>);

pub fn extend(list: &mut Value, plot: bool, en: bool) {
    let tools = list.as_array_mut().unwrap();
    let drawing = json!({"type":"string","maxLength":1024});
    let hash = json!({"type":"string","pattern":"^[a-fA-F0-9]{64}$"});
    tools.push(json!({"name":"understand_dwg","description":if en{
        "Read a DWG locally without AutoCAD. Summary, building, paginated rooms with areas, paged openings, networks, sheets or find by layer, text, block, layout and nested handle. Inferred roles need confirmation."
    }else{
        "Разобрать DWG без AutoCAD. Сводка, помещения с обмерами по 25 на страницу (rooms), проёмы и смежные помещения (openings), инженерные сети, листы. Поиск по слою, тексту, блоку, листу и вложенному идентификатору. Гипотезы требуют проверки."
    },"annotations":{"readOnlyHint":true,"openWorldHint":false},
    "inputSchema":{"type":"object","additionalProperties":false,"required":["drawing"],"properties":{
        "drawing":drawing,"source_sha256":hash,
        "section":{"type":"string","enum":["summary","building","rooms","openings","networks","sheets","find","all"]},
        "query":{"type":"string","maxLength":256},"layout":{"type":"string","maxLength":255},
        "layer":{"type":"string","maxLength":255},"handle":{"type":"string","maxLength":140},
        "offset":{"type":"integer","minimum":0,"maximum":80000}}}}));
    if plot {
        tools.push(json!({"name":"proof_dwg","description":if en{
            "Plot trusted DWG paper layouts via AutoCAD at 1:1, up to 6. Write PDF and PNG in a fresh directory. Optional baseline directory from a previous proof for pixel differences. Preview is a 1-based page number. Requires Poppler."
        }else{
            "Печать до 6 листов доверенного DWG через AutoCAD 1:1 в PDF и PNG. out задаёт новую папку. baseline указывает папку предыдущей печати для сравнения пикселей. preview задаёт номер листа от 1. Нужен Poppler."
        },"annotations":{"destructiveHint":false,"openWorldHint":false},
        "inputSchema":{"type":"object","additionalProperties":false,"required":["drawing","trusted","source_sha256","out"],"properties":{
            "drawing":drawing,"trusted":{"type":"boolean","const":true},"source_sha256":hash,
            "out":{"type":"string","minLength":1,"maxLength":800},
            "layouts":{"type":"array","maxItems":6,"minItems":1,"uniqueItems":true,"items":{"type":"string","minLength":1,"maxLength":255}},
            "baseline":{"type":"string","minLength":1,"maxLength":800},
            "preview":{"type":"integer","minimum":1,"maximum":6}}}}));
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    drawing: String,
    source_sha256: Option<String>,
    section: Option<String>,
    query: Option<String>,
    layout: Option<String>,
    layer: Option<String>,
    handle: Option<String>,
    offset: Option<usize>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plot {
    drawing: String,
    source_sha256: String,
    trusted: bool,
    out: String,
    layouts: Option<Vec<String>>,
    baseline: Option<String>,
    preview: Option<usize>,
}

fn invalid() -> Box<Error> {
    Error::new(
        "ARGUMENT",
        "Check DWG, parameters, layout names and output folder",
    )
}
fn bad() -> Box<Error> {
    Error::new("CORE_VERIFY", "Invalid plot or page receipt")
}
fn source(root: &Root, name: &str, hash: Option<&str>) -> Result<(Vec<u8>, String)> {
    if extension(name) != "dwg" {
        return Err(invalid());
    }
    let raw = root.read_bytes(name, 8 * MIB)?;
    if !raw.starts_with(b"AC10") {
        return err("FORMAT", "Expected a DWG");
    }
    let digest = sha(&raw);
    if hash.is_some_and(|s| !digest.eq_ignore_ascii_case(s)) {
        return err("SOURCE_CHANGED", "Scan this drawing again");
    }
    Ok((raw, digest))
}
pub fn run(
    root: &Root,
    adapter: Option<&crate::dwg::Adapter>,
    name: &str,
    args: Value,
) -> Result<Reply> {
    if name == "proof_dwg" {
        return plot(
            root,
            adapter,
            serde_json::from_value(args).map_err(|_| invalid())?,
        );
    }
    let q: Query = serde_json::from_value(args).map_err(|_| invalid())?;
    let filter = q.layer.is_some()
        || q.layout.is_some()
        || q.handle.is_some()
        || q.query.is_some()
        || q.offset.is_some();
    let section = q
        .section
        .as_deref()
        .unwrap_or(if filter { "find" } else { "summary" });
    if !matches!(
        section,
        "summary" | "building" | "rooms" | "openings" | "networks" | "sheets" | "find" | "all"
    ) || (section != "find"
        && filter
        && !(matches!(section, "rooms" | "openings")
            && q.query.is_none()
            && q.layer.is_none()
            && q.layout.is_none()
            && q.handle.is_none()))
        || q.offset.unwrap_or(0) > 80000
        || [&q.query, &q.layout, &q.layer, &q.handle]
            .iter()
            .any(|v| v.as_ref().is_some_and(|s| s.is_empty() || s.len() > 1024))
    {
        return Err(invalid());
    }
    let (raw, digest) = source(root, &q.drawing, q.source_sha256.as_deref())?;
    let (_, mut result) = native(
        &raw,
        &json!({"mode":"understand","source_sha256":digest,"section":section,
        "query":q.query,"layout":q.layout,"layer":q.layer,"handle":q.handle,"offset":q.offset.unwrap_or(0)}),
    )?;
    source(root, &q.drawing, Some(&digest))?;
    result["drawing"] = json!(q.drawing);
    result["source_sha256"] = json!(digest);
    Ok((result, None))
}

struct Raster {
    w: usize,
    h: usize,
    pixels: Vec<u8>,
}
impl Raster {
    fn read(data: &[u8]) -> Result<Self> {
        let decoder = png::Decoder::new(Cursor::new(data));
        let mut reader = decoder.read_info().map_err(|_| bad())?;
        let n = reader
            .output_buffer_size()
            .filter(|n| *n <= 16 * MIB)
            .ok_or_else(bad)?;
        let mut pixels = vec![0; n];
        let f = reader.next_frame(&mut pixels).map_err(|_| bad())?;
        if f.bit_depth != png::BitDepth::Eight
            || f.color_type != png::ColorType::Rgb
            || f.width.max(f.height) > 2100
            || f.width.min(f.height) < 100
        {
            return Err(bad());
        }
        Ok(Self {
            w: f.width as usize,
            h: f.height as usize,
            pixels,
        })
    }
    // Keep the exact diff, but separately identify isolated ink additions
    // and removals. Subpixel font rasterization varies across plot sessions.
    fn near_ink(&self, x: usize, y: usize) -> bool {
        (y.saturating_sub(1)..=(y + 1).min(self.h - 1)).any(|yy| {
            (x.saturating_sub(1)..=(x + 1).min(self.w - 1)).any(|xx| {
                let i = 3 * (yy * self.w + xx);
                self.pixels[i..i + 3].iter().any(|c| *c < 245)
            })
        })
    }
    fn check(&self, older: Option<&Self>) -> Result<Value> {
        if older.is_some_and(|r| (r.w, r.h) != (self.w, self.h)) {
            return err("BASELINE_CHANGED", "Page dimensions differ");
        }
        let (mut ink, mut edge, mut change) = (0usize, 0usize, 0usize);
        let mut bounds = [self.w, self.h, 0, 0];
        let mut isolated = [self.w, self.h, 0, 0];
        let (mut added, mut removed) = (0, 0);
        let mut tiles = [0usize; 64];
        for (i, p) in self.pixels.chunks_exact(3).enumerate() {
            let (x, y) = (i % self.w, i / self.w);
            if p.iter().any(|c| *c < 230) {
                ink += 1;
                if x < 2 || y < 2 || x + 2 >= self.w || y + 2 >= self.h {
                    edge += 1;
                }
            }
            if let Some(r) = older.filter(|r| p != &r.pixels[i * 3..i * 3 + 3]) {
                change += 1;
                let new_ink = p.iter().any(|c| *c < 200) && !r.near_ink(x, y);
                let lost_ink =
                    r.pixels[i * 3..i * 3 + 3].iter().any(|c| *c < 200) && !self.near_ink(x, y);
                if new_ink || lost_ink {
                    if new_ink {
                        added += 1;
                    } else {
                        removed += 1;
                    }
                    isolated = [
                        isolated[0].min(x),
                        isolated[1].min(y),
                        isolated[2].max(x),
                        isolated[3].max(y),
                    ];
                }
                tiles[(y * 8 / self.h) * 8 + x * 8 / self.w] += 1;
                bounds = [
                    bounds[0].min(x),
                    bounds[1].min(y),
                    bounds[2].max(x),
                    bounds[3].max(y),
                ];
            }
        }
        let mut report = json!({"size_px":[self.w,self.h],"ink_pixels":ink,"edge_pixels":edge,
            "blank_risk":ink<100,"clipping_risk":edge>0});
        if older.is_some() {
            let mut cells = tiles
                .iter()
                .enumerate()
                .filter(|(_, n)| **n > 0)
                .collect::<Vec<_>>();
            cells.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
            report["difference"] = json!({"pixels":change,"bounds_px":(change>0).then_some(bounds),
                "isolated_ink":{"added":added,"removed":removed,"tolerance_px":1,
                    "bounds_px":(added+removed>0).then_some(isolated)},
                "regions_px":cells.into_iter().take(6).map(|(i,n)| json!({"pixels":n,
                    "window":[(i%8)*self.w/8,(i/8)*self.h/8,(i%8+1)*self.w/8,(i/8+1)*self.h/8]})).collect::<Vec<_>>()});
        }
        Ok(report)
    }
}
fn plot(root: &Root, adapter: Option<&crate::dwg::Adapter>, q: Plot) -> Result<Reply> {
    if !q.trusted
        || q.out.is_empty()
        || q.out.len() > 800
        || q.baseline
            .as_ref()
            .is_some_and(|p| p.is_empty() || p.len() > 800)
        || q.preview.is_some_and(|i| !(1..=6).contains(&i))
        || q.layouts.as_ref().is_some_and(|l| {
            l.is_empty() || l.len() > 6 || l.iter().any(|s| s.is_empty() || s.len() > 1020)
        })
    {
        return Err(invalid());
    }
    let (raw, digest) = source(root, &q.drawing, Some(&q.source_sha256))?;
    if root.exists(&q.out)? {
        return err("SOURCE_PROTECTED", "Choose a new proof directory");
    }
    let mut output = root.fresh()?;
    let receipt = format!("{}/proof.json", q.out);
    output.preflight(std::slice::from_ref(&receipt), false)?;
    let previous: Option<Value> = q
        .baseline
        .as_ref()
        .map(|dir| {
            serde_json::from_slice(&root.read_bytes(&format!("{dir}/proof.json"), MIB)?)
                .map_err(|_| bad())
        })
        .transpose()?;
    let (body, mut report) = native(
        &raw,
        &json!({"mode":"proof","trusted":true,"source_sha256":digest,"layouts":q.layouts}),
    )?;
    let pages = report["pages"]
        .as_array_mut()
        .filter(|p| !p.is_empty() && p.len() <= 6)
        .ok_or_else(bad)?;
    if q.preview.is_some_and(|p| p > pages.len()) {
        return Err(invalid());
    }
    if let Some(prev) = &previous {
        let prior = prev["pages"].as_array().ok_or_else(bad)?;
        if q.layouts.is_none() && prior.len() != pages.len() {
            return err("BASELINE_CHANGED", "Sheet count changed");
        }
    }
    let mut names = vec![];
    let mut chunks = vec![];
    let mut pos = 0usize;
    let mut image = None;
    for (i, page) in pages.iter_mut().enumerate() {
        let id = page["id"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 16 && s.bytes().all(|c| c.is_ascii_hexdigit()))
            .ok_or_else(bad)?
            .to_owned();
        for ext in ["pdf", "png"] {
            let size = page[ext]["bytes"]
                .as_u64()
                .filter(|n| *n > 0 && *n <= 32 * MIB as u64)
                .ok_or_else(bad)? as usize;
            let data = body.get(pos..pos + size).ok_or_else(bad)?;
            if sha(data) != page[ext]["sha256"] || (ext == "pdf" && !data.starts_with(b"%PDF-")) {
                return Err(bad());
            }
            let file = format!("sheet-{id}.{ext}");
            let path = format!("{}/{file}", q.out);
            if ext == "png" {
                let raster = Raster::read(data)?;
                let prior = if let (Some(dir), Some(prev)) = (&q.baseline, &previous) {
                    let row = prev["pages"]
                        .as_array()
                        .and_then(|v| {
                            v.iter().find(|r| {
                                r["id"] == id && r["name"] == page["name"] && r["mm"] == page["mm"]
                            })
                        })
                        .ok_or_else(|| {
                            Error::new("BASELINE_CHANGED", "Missing or renamed sheet")
                        })?;
                    let bytes = root.read_bytes(&format!("{dir}/{file}"), 16 * MIB)?;
                    if row["png"]["sha256"] != sha(&bytes) {
                        return err("OUTPUT_CHANGED", "Baseline PNG was modified");
                    }
                    Some(Raster::read(&bytes)?)
                } else {
                    None
                };
                page["check"] = raster.check(prior.as_ref())?;
                if q.preview == Some(i + 1) {
                    image = Some(STANDARD.encode(data))
                }
            }
            page[ext]["path"] = json!(path);
            pos += size;
            names.push(path);
            chunks.push(data);
        }
    }
    if pos != body.len() {
        return Err(bad());
    }
    // Retain a diagnostic plot even if service geometry is incomplete or
    // unannotated. Never interpret a successful AUDIT as engineering approval.
    report["engineering"] = crate::tgv::run(
        root,
        adapter,
        json!({
            "drawing":q.drawing,"source_sha256":digest
        }),
    )
    .unwrap_or_else(|e| json!({"status":"unverified","releasable":false,"error":e.code}));
    names.push(receipt.clone());
    output.preflight(&names, false)?;
    source(root, &q.drawing, Some(&digest))?;
    if root.exists(&q.out)? {
        return err(
            "SOURCE_PROTECTED",
            "Proof directory appeared during plotting",
        );
    }
    for (file, data) in names.iter().zip(chunks) {
        output.publish(file, data)?;
    }
    report["drawing"] = json!(q.drawing);
    report["receipt"] = json!(receipt);
    report["requires_visual_review"] = json!(true);
    if let Some(previous) = previous {
        report["same_source"] = json!(previous["source_sha256"] == digest);
    }
    report["baseline"] = json!(q.baseline);
    output.publish(
        &receipt,
        &serde_json::to_vec_pretty(&report).map_err(|_| bad())?,
    )?;
    Ok((report, image))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_delta() {
        let a = Raster {
            w: 16,
            h: 16,
            pixels: vec![255; 16 * 16 * 3],
        };
        let mut b = Raster {
            w: 16,
            h: 16,
            pixels: a.pixels.clone(),
        };
        assert_eq!(a.check(None).unwrap()["blank_risk"], true);
        b.pixels[0] = 0;
        let r = b.check(Some(&a)).unwrap();
        assert_eq!(r["difference"]["pixels"], 1);
        assert_eq!(r["difference"]["isolated_ink"]["added"], 1);
        let mut c = a;
        c.pixels[3] = 0;
        let diff = c.check(Some(&b)).unwrap();
        assert_eq!(diff["difference"]["pixels"], 2);
        assert_eq!(diff["difference"]["isolated_ink"]["added"], 0);
        assert_eq!(diff["difference"]["isolated_ink"]["removed"], 0);
        assert_eq!(r["edge_pixels"], 1);
        assert_eq!(r["difference"]["bounds_px"], json!([0, 0, 0, 0]));
    }
}
