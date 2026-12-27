use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

type Pair<'a> = (i32, &'a str);
fn val<'a>(g: &'a [Pair], k: i32) -> Option<&'a str> {
    g.iter().find(|p| p.0 == k).map(|p| p.1)
}
fn number(s: &str) -> Result<f64> {
    s.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 1e8)
        .ok_or_else(invalid)
}
fn num(g: &[Pair], k: i32, default: f64) -> Result<f64> {
    val(g, k)
        .map(number)
        .transpose()
        .map(|n| n.unwrap_or(default))
}
fn point(g: &[Pair], k: i32) -> Result<P> {
    Ok(P(num(g, k, 0.)?, num(g, k + 10, 0.)?))
}
fn parse_item(g: &[Pair], tag: Value) -> Result<Item> {
    let kind = g[0].1.to_string();
    let mut pts = vec![];
    let mut bulges = vec![];
    let mut n = None;
    if kind == "LWPOLYLINE" {
        for &(code, text) in g {
            match code {
                10 => {
                    require(n.is_none())?;
                    n = Some(number(text)?);
                }
                20 => {
                    pts.push(P(n.take().ok_or_else(invalid)?, number(text)?));
                    bulges.push(0.);
                }
                42 => {
                    *bulges.last_mut().ok_or_else(invalid)? = number(text)?;
                }
                _ => {}
            }
        }
        require(n.is_none() && (2..=1024).contains(&pts.len()))?;
    }
    let sx = num(g, 41, 1.)?;
    let sy = num(g, 42, 1.)?;
    let dir = P::polar(num(g, 50, 0.)?);
    Ok(Item {
        start_angle: num(g, 50, 0.)?,
        end_angle: num(g, 51, 0.)?,
        dimension: (point(g, 14)? - point(g, 13)?).dot(dir).abs(),
        kind,
        tag,
        pts,
        bulges,
        handle: val(g, 5).unwrap_or("").into(),
        name: val(g, 2).unwrap_or("").into(),
        text: val(g, 1).unwrap_or("").into(),
        layer: val(g, 8).unwrap_or("0").into(),
        a: point(g, 10)?,
        b: point(g, 11)?,
        u: dir * sx,
        v: dir.left() * sy,
        radius: num(g, 40, 0.)?,
        z: num(g, 38, 0.)?,
        closed: num(g, 70, 0.)? as i32 & 1 != 0,
        centred: val(g, 72) == Some("1") && val(g, 73) == Some("2"),
    })
}
#[derive(Default)]
pub(super) struct Item {
    pub kind: String,
    pub tag: Value,
    pub handle: String,
    pub name: String,
    pub text: String,
    pub layer: String,
    pub a: P,
    pub b: P,
    pub u: P,
    pub v: P,
    pub pts: Vec<P>,
    pub bulges: Vec<f64>,
    pub radius: f64,
    pub start_angle: f64,
    pub end_angle: f64,
    pub dimension: f64,
    pub z: f64,
    pub closed: bool,
    pub centred: bool,
}
impl Item {
    pub fn field(&self, i: usize) -> &str {
        self.tag[i].as_str().unwrap_or("")
    }
    pub fn number(&self, i: usize) -> f64 {
        self.tag[i].as_f64().unwrap_or(-1.)
    }
    pub fn index(&self, i: usize) -> usize {
        self.tag[i].as_u64().unwrap_or(u64::MAX) as usize
    }
    pub fn tx(&self, q: P) -> P {
        self.a + self.u * q.0 + self.v * q.1
    }
    pub fn shape(&self, offset: P) -> Result<Region> {
        require(self.closed && self.bulges.iter().all(|v| v.abs() < 1e-8))?;
        budget::spend(self.pts.len() * self.pts.len())?;
        polygon(self.pts.iter().map(|&q| q - offset).collect())
    }
    pub fn insert(&self, name: &str) -> bool {
        self.kind == "INSERT"
            && self.name.eq_ignore_ascii_case(name)
            && near(self.u.len(), 1.)
            && near(self.v.len(), 1.)
    }
    pub fn connects(&self, a: P, b: P) -> bool {
        self.kind == "LINE"
            && ((same(self.a, a) && same(self.b, b)) || (same(self.a, b) && same(self.b, a)))
    }
    /// Cyclic order and orientation can change when round-tripping native blocks.
    pub fn outline(&self, ring: &[P]) -> bool {
        let n = ring.len();
        self.kind == "LWPOLYLINE"
            && self.closed
            && self.pts.len() == n
            && n > 2
            && self.bulges.iter().all(|b| b.abs() < 1e-8)
            && (0..n).any(|s| {
                (0..n).all(|i| same(self.pts[(s + i) % n], ring[i]))
                    || (0..n).all(|i| same(self.pts[(s + n - i) % n], ring[i]))
            })
    }
    pub fn rectangle(&self, lo: P, hi: P) -> bool {
        self.outline(&[lo, P(hi.0, lo.1), hi, P(lo.0, hi.1)])
    }
    pub fn coords(&self) -> (P, P) {
        if let (Some(a), Some(b)) = (self.pts.first(), self.pts.last()) {
            (*a, *b)
        } else {
            (self.a, self.b)
        }
    }
    pub fn length(&self) -> f64 {
        self.pts
            .windows(2)
            .zip(&self.bulges)
            .map(|(seg, &b)| {
                let chord = (seg[1] - seg[0]).len();
                if b.abs() < 1e-9 {
                    chord
                } else {
                    chord * (1. + b * b) * libm::atan(b) / b
                }
            })
            .sum()
    }
}
#[derive(Default)]
pub(super) struct Drawing {
    pub items: Vec<Item>,
    pub diagram: Vec<Item>,
    pub blocks: Map<String, Vec<Item>>,
    pub invalid_blocks: Set<String>,
    pub casing: Vec<(P, P)>,
    pub scales: Vec<f64>,
    pub site_lengths: Vec<f64>,
    pub equipment: Map<String, usize>,
    pub mm: bool,
    pub untagged: usize,
    pub invisible: usize,
}
impl Drawing {
    pub fn block(&self, e: &Item) -> Option<&[Item]> {
        self.blocks
            .get(&e.name)
            .filter(|_| !self.invalid_blocks.contains(&e.name))
            .map(Vec::as_slice)
    }
    pub fn by<'a>(&'a self, key: &'static str) -> impl Iterator<Item = &'a Item> {
        self.items.iter().filter(move |e| e.field(0) == key)
    }
    pub fn index(&self, key: &'static str) -> Result<Map<&str, &Item>> {
        let mut m = Map::new();
        for e in self.by(key) {
            let id = e.field(1);
            require(!id.is_empty() && m.insert(id, e).is_none())?;
        }
        Ok(m)
    }
}
fn decode(parts: Map<usize, String>, expected: usize) -> Result<Option<Schedule>> {
    if expected == 0 {
        return Ok(None);
    }
    require(parts.len() == expected)?;
    let data = STANDARD
        .decode(parts.into_values().collect::<String>())
        .map_err(|_| invalid())?;
    serde_json::from_slice(&data)
        .map(Some)
        .map_err(|_| invalid())
}

pub(super) fn read(raw: &str) -> Result<(Drawing, Option<Schedule>)> {
    require(raw.len() <= 16 * 1024 * 1024)?;
    let pairs = crate::underlay::inspection_pairs(raw, 850000)?;
    let mut d = Drawing::default();
    let mut parts = Map::<usize, String>::new();
    let mut expected = 0;
    let mut flags = Set::new();
    let mut nonplot = Set::new();
    let mut layers = Set::new();
    let mut section = "";
    let mut block = "";
    let mut start = 0;
    while start < pairs.len() {
        let end = pairs[start + 1..]
            .iter()
            .position(|p| p.0 == 0)
            .map(|n| start + n + 1)
            .unwrap_or(pairs.len());
        let g = &pairs[start..end];
        start = end;
        let kind = g[0].1;
        if kind == "SECTION" {
            section = val(g, 2).unwrap_or("");
            if section == "HEADER" {
                d.mm = g
                    .windows(2)
                    .any(|p| p[0] == (9, "$INSUNITS") && p[1] == (70, "4"));
            }
            continue;
        }
        if kind == "ENDSEC" {
            section = "";
            block = "";
            continue;
        }
        if section == "TABLES" && kind == "LAYER" {
            let layer = val(g, 2).unwrap_or("");
            layers.insert(layer);
            if val(g, 290) == Some("0") {
                nonplot.insert(layer);
            }
        }
        let layer = val(g, 8).unwrap_or("0");
        let invisible = flags.contains(layer) || val(g, 60) == Some("1") || !layers.contains(layer);
        if section == "TABLES"
            && kind == "LAYER"
            && (num(g, 62, 7.)? < 0. || num(g, 70, 0.)? as i32 & 1 != 0 || val(g, 290) == Some("0"))
        {
            flags.insert(val(g, 2).unwrap_or(""));
        }
        if section == "BLOCKS" {
            if kind == "BLOCK" {
                let b = val(g, 2).unwrap_or("");
                block = if b.starts_with("RAD-")
                    || b.starts_with("DOOR_")
                    || b.strip_prefix('W')
                        .is_some_and(|s| s.parse::<u32>().is_ok())
                    || matches!(b, "shaft" | "shaft135" | "EX_GRILLE" | "KIV125")
                {
                    if !same(point(g, 10)?, P(0., 0.)) || d.blocks.contains_key(b) {
                        d.invalid_blocks.insert(b.to_string());
                    }
                    b
                } else {
                    ""
                };
                continue;
            }
            if kind == "ENDBLK" {
                block = "";
                continue;
            }
            if !block.is_empty() {
                if invisible {
                    d.invalid_blocks.insert(block.to_string());
                }
                let list = d.blocks.entry(block.into()).or_default();
                require(list.len() < 256)?;
                list.push(parse_item(g, Value::Null)?)
            }
        }
        if section != "ENTITIES" && section != "BLOCKS" {
            continue;
        }
        if kind == "VIEWPORT" && layer == "S-VP" {
            let h = num(g, 41, 0.)?;
            require(h > 1e-5)?;
            d.scales.push(num(g, 45, 0.)? / h);
        }
        if section != "ENTITIES" || val(g, 67) == Some("1") {
            continue;
        }
        if (layer == "TS-HEAT"
            || (matches!(layer, "TS-CHAMBER" | "TS-EQ") && kind == "INSERT")
            || (layer == "A-SHAFT" && kind == "LWPOLYLINE"))
            && invisible
        {
            d.invisible += 1;
        }
        if layer.starts_with("VE")
            && ((layer.ends_with("-MAIN") && kind == "LINE")
                || (layer.ends_with("-DUCT") && (kind == "LINE" || kind == "CIRCLE"))
                || (layer.ends_with("-FIT")
                    && kind == "INSERT"
                    && val(g, 2).is_some_and(|s| s.ends_with("-GRILLE")))
                || (layer.ends_with("-DIM") && kind == "DIMENSION"))
        {
            if invisible {
                d.invisible += 1;
            }
            require(d.diagram.len() < 8192)?;
            d.diagram.push(parse_item(g, Value::Null)?);
        }
        if kind == "LWPOLYLINE" && layer == "A-SHAFT" {
            let item = parse_item(g, Value::Null)?;
            if !item.closed && item.bulges.iter().all(|b| b.abs() < 1e-8) {
                d.casing.extend(item.pts.windows(2).map(|p| (p[0], p[1])));
                require(d.casing.len() <= 8192)?;
            }
        }
        if layer == "TS-HEAT" {
            let item = parse_item(g, Value::Null)?;
            if item.closed || item.kind != "LWPOLYLINE" {
                d.untagged += 1;
            }
            d.site_lengths.push(item.length());
        }
        if matches!(layer, "TS-CHAMBER" | "TS-EQ") && kind == "INSERT" {
            *d.equipment
                .entry(val(g, 2).unwrap_or("").into())
                .or_default() += 1;
        }
        let mut tag = None;
        let mut app = "";
        for &(code, v) in g {
            match code {
                1001 => app = v,
                1000 if app == "CADBEREIT" => {
                    require(tag.is_none() && v.len() <= 255)?;
                    tag = Some(serde_json::from_str::<Value>(v).map_err(|_| invalid())?);
                }
                1000 if app == "CADBEREIT_PLAN" => {
                    let mut fields = v.split(':');
                    require(fields.next() == Some("CB1"))?;
                    let mut next = || {
                        fields
                            .next()
                            .and_then(|s| s.parse::<usize>().ok())
                            .ok_or_else(invalid)
                    };
                    let i = next()?;
                    let count = next()?;
                    let body = fields.next().ok_or_else(invalid)?;
                    require(
                        count <= 2048
                            && i < count
                            && body.len() <= 200
                            && fields.next().is_none()
                            && (expected == 0 || expected == count)
                            && parts.insert(i, body.to_string()).is_none(),
                    )?;
                    expected = count;
                }
                _ => {}
            }
        }
        if let Some(t) = tag {
            require(d.items.len() < 20000 && t[0].is_string())?;
            let hidden = match t[0].as_str().unwrap_or("") {
                "room" | "lift" => Some("CB-ROOM"),
                "gross" => Some("CB-AREA"),
                "void" => Some("CB-VOID"),
                "opening" => Some("CB-OPEN"),
                "niche" => Some("CB-CHECK"),
                "envelope" => Some("CB-WALL"),
                _ => None,
            };
            if hidden.map_or(invisible, |required| {
                layer != required || !nonplot.contains(layer)
            }) {
                d.invisible += 1;
            }
            d.items.push(parse_item(g, t)?);
        } else if matches!(
            layer,
            "CB-ROOM"
                | "CB-CHECK"
                | "CB-VOID"
                | "CB-WALL"
                | "OV-AX"
                | "CB-AREA"
                | "CB-OPEN"
                | "A-WALL"
                | "OV-T1"
                | "OV-T2"
                | "OV-EX"
                | "OV-RAD"
                | "OV-IN"
                | "OV-Q"
                | "A-MARK"
        ) || (kind == "INSERT" && matches!(layer, "A-DOOR" | "A-GLASS" | "A-SHAFT"))
        {
            d.untagged += 1;
        }
    }
    Ok((d, decode(parts, expected)?))
}
