//! Data-only paper formats, reusable album settings and editable title blocks.
//! Profile coordinates in mm, measured rightward and down from the top left.
use crate::{
    Error, Result,
    drawing::{self, Drawing, Entity, Language, Layer, Style},
    err,
    geom::*,
    lang::{Call, Expr, Program},
    model::{Model, Sheet},
    underlay::Assets,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap as Map, BTreeSet};
pub const BUILTIN: &str = include_str!("../../../assets/frames-share.json");
pub const KEY: &str = ":cadbereit-templates";
type Words = Map<String, String>;
#[derive(Clone, Debug, Deserialize, PartialEq)]
struct Cell {
    rect: [f64; 4],
    #[serde(default)]
    field: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    prefix: String,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
struct Form {
    name: String,
    #[serde(default)]
    spds: bool,
    size: [f64; 2],
    rows: usize,
    changes: usize,
    header_y: [f64; 2],
    cells: Vec<Cell>,
}
#[derive(Clone, Debug, Deserialize)]
struct Profile {
    schema: u32,
    name: String,
    forms: Map<u8, Form>,
    paper: Map<String, [f64; 2]>,
    teams: Map<String, Vec<String>>,
    roles: Vec<String>,
    terms: Map<String, Words>,
    limits: Map<String, usize>,
    defaults: Value,
}
fn valid_text(s: &str, n: usize) -> bool {
    s.chars().count() <= n && !s.chars().any(char::is_control) && !s.contains("%<")
}
fn allowed_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn profile_error() -> Box<Error> {
    Error::new(
        "TEMPLATE_FORMAT",
        "Некорректная сетка, размер бумаги или словарь шаблона",
    )
}
fn profile(raw: &str) -> Result<Profile> {
    if raw.len() > 512 * 1024 {
        return err("LIMIT", "Профиль листов больше 512 КиБ");
    }
    let data: Profile =
        serde_json::from_str(raw).map_err(|e| Error::new("TEMPLATE_FORMAT", e.to_string()))?;
    if data.schema != 1
        || !valid_text(&data.name, 60)
        || data.forms.is_empty()
        || data.forms.len() > 32
        || data.paper.is_empty()
        || data.paper.len() > 250
        || data.teams.len() > 80
        || data.terms.len() > 40
        || data.roles.len() > 12
        || data.roles.iter().any(|r| !valid_text(r, 60))
        || data.limits.iter().any(|(k, n)| !allowed_id(k) || *n > 512)
        || data.teams.iter().any(|(k, v)| {
            !valid_text(k, 60) || v.len() > 12 || v.iter().any(|x| !valid_text(x, 60))
        })
        || data.terms.iter().any(|(k, m)| {
            !allowed_id(k)
                || m.iter()
                    .any(|(label, text)| !valid_text(label, 100) || !valid_text(text, 100))
        })
        || data
            .paper
            .iter()
            .any(|(k, d)| !valid_text(k, 32) || d.iter().any(|v| !(26.0..=5000.0).contains(v)))
    {
        return Err(profile_error());
    }
    for (number, form) in &data.forms {
        let [w, h] = form.size;
        if *number == 0
            || form.spds && (*number != 3 || form.size != [185., 55.])
            || !valid_text(&form.name, 100)
            || !(10.0..=1200.).contains(&w)
            || !(4.0..=500.).contains(&h)
            || form.rows > 12
            || form.changes > 12
            || form.cells.is_empty()
            || form.cells.len() > 256
        {
            return Err(profile_error());
        }
        let mut keys = BTreeSet::new();
        let mut area = 0.;
        for (i, c) in form.cells.iter().enumerate() {
            let [x, y, dx, dy] = c.rect;
            if x < 0.
                || y < 0.
                || dx < 1.
                || dy < 1.
                || x + dx > w + EPS
                || y + dy > h + EPS
                || (c.field.is_empty() == c.label.is_empty())
                || !valid_text(&c.label, 100)
                || !valid_text(&c.prefix, 40)
                || (!c.field.is_empty()
                    && (!allowed_id(&c.field) || !keys.insert(c.field.to_uppercase())))
                || form.cells[..i].iter().any(|other| {
                    let [a, b, u, v] = other.rect;
                    x + dx > a + EPS && a + u > x + EPS && y + dy > b + EPS && b + v > y + EPS
                })
            {
                return Err(profile_error());
            }
            area += dx * dy;
        }
        if (area - w * h).abs() > 1e-4 {
            return Err(profile_error());
        }
    }
    Ok(data)
}
fn catalog(data: &Profile) -> Value {
    let form_info:Map<_,_>=data.forms.iter().map(|(k,f)|(k,json!({
        "name":f.name,"size_mm":f.size,"cells":f.cells.len(),"people":f.rows,"revision_rows":f.changes,
        "fields":f.cells.iter().filter(|c|!c.field.is_empty()&& !c.field.contains('_')||c.field=="document_type").map(|c|&c.field).collect::<Vec<_>>()
    }))).collect();
    json!({"library":data.name,"schema":data.schema,"forms":form_info,"paper_mm":data.paper,
        "teams":data.teams,"locales":data.terms.keys().collect::<Vec<_>>(),"defaults":data.defaults,
        "profiles":["gost","ru","iso","br","cn","us"],"frame_only":0})
}
pub fn form(raw: &str, n: u8) -> Result<Value> {
    let data = profile(raw)?;
    let f = data
        .forms
        .get(&n)
        .ok_or_else(|| Error::new("STAMP_FORM", "Нет такой формы"))?;
    Ok(
        json!({"number":n,"name":f.name,"size_mm":f.size,"cells":f.cells.iter().map(|c|json!({"rect_mm":c.rect,"field":c.field,"label":c.label,"prefix":c.prefix})).collect::<Vec<_>>()}),
    )
}
pub fn list(raw: &str) -> Result<Value> {
    Ok(catalog(&profile(raw)?))
}
pub fn built_in() -> Value {
    list(BUILTIN).expect("tested built-in sheet data")
}
pub fn install_layers(style: &mut Style, stamp: &Stamp) {
    let frame = stamp.weight;
    let mono = style.monochrome();
    for (key, name, w, ink) in [
        ("ap_stamp", "AP-STAMP", 50, "182F3D"),
        ("ap_rules", "AP-STAMP-LINES", 25, "182F3D"),
        ("ap_titles", "AP-STAMP-LABEL", 18, "263F4B"),
        ("ap_fields", "AP-STAMP-DATA", 22, "142C3B"),
        ("ap_frame", "AP-FRAME", frame, "182F3D"),
    ] {
        let (key, name) = if key == "ap_frame" {
            (format!("{key}{w}"), format!("{name}-{w}"))
        } else {
            (key.into(), name.into())
        };
        style.layers.entry(key).or_insert(Layer {
            name,
            width: w as f64 / 100.,
            ink: if mono { "000000" } else { ink }.into(),
            line: "Continuous".into(),
        });
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Stamp {
    pub library: String,
    pub form: u8,
    pub name: String,
    pub paper: String,
    pub format_caption: String,
    pub standard: String,
    pub profile: String,
    pub locale: String,
    pub margins_mm: [f64; 4],
    pub weight: u16,
    pub number: String,
    pub total: String,
    pub volume: String,
    pub size_mm: [f64; 2],
    pub fields: Words,
    pub team: String,
    #[serde(skip)]
    grid: Option<Form>,
}
impl Profile {
    fn word(&self, lang: &str, word: &str) -> String {
        self.terms
            .get(lang)
            .and_then(|terms| terms.get(word))
            .map(|s| s.as_str())
            .unwrap_or(word)
            .to_owned()
    }
}
fn number(s: &str) -> Result<u32> {
    if s.is_empty()
        || s.len() > 8
        || !s.bytes().all(|b| b.is_ascii_digit())
        || s.parse::<u32>().unwrap_or(0) == 0
    {
        return err("SHEET_NUMBER", "Нужен положительный номер от 1 до 8 цифр");
    }
    Ok(s.parse().unwrap())
}
fn sequence(start: &str, offset: usize) -> Result<String> {
    let value = number(start)? + offset as u32;
    if value > 99_999_999 {
        return err("SHEET_NUMBER", "Номер листа длиннее 8 цифр");
    }
    Ok(format!("{:0width$}", value, width = start.len()))
}
fn integer(m: &Model, c: &Call, key: &str, default: usize, max: usize) -> Result<usize> {
    let Some(e) = c.kw.get(key) else {
        return Ok(default);
    };
    let x = m.num(e)?;
    if x.fract() != 0. || x < 0. || x > max as f64 {
        return err("ARGUMENT", format!("{key} должен быть целым от 0 до {max}"));
    }
    Ok(x as usize)
}
fn field(c: &Call, key: &str, default: &str) -> Result<String> {
    let value = match c.kw.get(key) {
        None => default.to_owned(),
        Some(Expr::Num(n)) if *n >= 0. && n.fract() == 0. => format!("{n}"),
        Some(v) => v.string()?.to_owned(),
    };
    if !valid_text(&value, 512) {
        return err("STAMP_TEXT", format!("Проверьте поле {key}"));
    }
    Ok(value)
}
fn rows(c: &Call, key: &str) -> Result<Vec<Vec<String>>> {
    let Some(expr) = c.kw.get(key) else {
        return Ok(vec![]);
    };
    expr.list()?
        .iter()
        .map(|row| {
            row.list()?
                .iter()
                .map(|e| {
                    let s = e.string()?;
                    if !valid_text(s, 80) {
                        return err("STAMP_TEXT", key);
                    }
                    Ok(s.to_owned())
                })
                .collect()
        })
        .collect()
}
const FIELDS: &str = "code object section stage organization issued document_type mass material team people locale profile standard bottom caption";
pub fn check_sheet(c: &Call) -> Result<()> {
    c.check(
        1,
        1,
        &format!("views title orientation scale form size revisions {FIELDS}"),
    )
}
pub fn resolve(program: &Program, m: &mut Model, assets: &Assets) -> Result<()> {
    resolve_localized(program, m, assets, Language::Ru)
}

pub(crate) fn resolve_localized(
    program: &Program,
    m: &mut Model,
    assets: &Assets,
    language: Language,
) -> Result<()> {
    let defs: Vec<_> = program
        .defs
        .values()
        .filter(|d| d.kind() == "album")
        .collect();
    if defs.len() > 1 {
        return err("ALBUM", "Укажите одну общую настройку album на проект");
    }
    if defs.is_empty() && m.sheet_order.is_empty() {
        return Ok(());
    }
    let blank = Call {
        op: "album".into(),
        args: vec![],
        kw: Default::default(),
    };
    let album = defs.first().map_or(&blank, |d| d.expr.call().unwrap());
    album.check(
        0,
        1,
        &format!("first next start total volume total_first {FIELDS}"),
    )?;
    let path = album
        .args
        .first()
        .map(Expr::string)
        .transpose()?
        .unwrap_or("builtin");
    let source = if path == "builtin" {
        assets.get(KEY).map(String::as_str).unwrap_or(BUILTIN)
    } else {
        assets
            .get(path)
            .ok_or_else(|| Error::new("TEMPLATE_MISSING", format!("Нет файла форм {path}")))?
    };
    let data = profile(source)?;
    let first = integer(
        m,
        album,
        "first",
        data.defaults["form"].as_u64().unwrap_or(0) as usize,
        255,
    )?;
    let next = integer(
        m,
        album,
        "next",
        if first == 5 && data.forms.contains_key(&6) {
            6
        } else {
            first
        },
        255,
    )?;
    for n in [first, next] {
        if n > 0 && !data.forms.contains_key(&(n as u8)) {
            return err("STAMP_FORM", format!("Нет формы {n}"));
        }
    }
    let start = field(album, "start", "1")?;
    let volume_start = field(album, "volume", "")?;
    let end = sequence(&start, m.sheet_order.len().saturating_sub(1))?;
    let total = field(album, "total", &number(&end)?.to_string())?;
    if number(&total)? < number(&end)? {
        return err("SHEET_TOTAL", "Число листов меньше номера последнего листа");
    }
    let first_only = integer(m, album, "total_first", 0, 1)? == 1;
    for (index, id) in m.sheet_order.iter().enumerate() {
        let def = &program.defs[id];
        let c = def.expr.call().unwrap();
        let current = &m.sheets[id];
        let paper = c.arg(0)?.string()?;
        let which = integer(m, c, "form", if index == 0 { first } else { next }, 255)? as u8;
        let spds = data.forms.get(&which).is_some_and(|form| form.spds);
        let auto = defs.is_empty()
            && paper == "A3"
            && c.text("orientation", "landscape")? == "landscape"
            && c.kw
                .keys()
                .all(|key| matches!(key.as_str(), "views" | "title" | "scale" | "orientation"));
        if auto {
            if current.views.is_empty() {
                return Err(def.error(Error::new(
                    "VIEW_REQUIRED",
                    "Нет видов. Для бланка укажите form",
                )));
            }
            // Existing profiles keep the original A3 title strip. The public
            // SPDS profile opts into a full frame even without an album.
            if !spds {
                continue;
            }
        }
        let mut spec = album.clone();
        spec.kw.extend(c.kw.clone());
        if spds && language == Language::En && data.terms.contains_key("en") {
            spec.kw
                .entry("locale".into())
                .or_insert_with(|| Expr::Str("en".into()));
        }
        let index_number = sequence(&start, index)?;
        let volume = if volume_start.is_empty() {
            String::new()
        } else {
            sequence(&volume_start, index)?
        };
        let hide_total = if spds {
            number(&index_number)? != 1
        } else {
            first_only && index != 0
        };
        let (size, stamp) = resolve_one(
            &data,
            m,
            current,
            &spec,
            paper,
            which,
            index_number,
            if hide_total {
                String::new()
            } else {
                total.clone()
            },
            volume,
        )
        .map_err(|e| def.error(e))?;
        let sheet = m.sheets.get_mut(id).unwrap();
        sheet.size = size;
        sheet.stamp = Some(stamp);
    }
    Ok(())
}

fn resolve_one(
    data: &Profile,
    m: &Model,
    s: &Sheet,
    c: &Call,
    raw: &str,
    which: u8,
    index: String,
    total: String,
    volume: String,
) -> Result<(P, Stamp)> {
    let current = raw == "current";
    let mut format = if current {
        data.defaults["format"].as_str().unwrap_or("A3").to_string()
    } else {
        raw.to_owned()
    };
    let multiple = data.defaults["multiple"].as_u64().unwrap_or(1);
    if current && multiple > 1 {
        format.push_str(&format!("x{multiple}"));
    }
    format = format.replace('×', "x").replace('А', "A").replace('х', "x");
    let orientation = c.text(
        "orientation",
        if current {
            data.defaults["orientation"].as_str().unwrap_or("auto")
        } else {
            "auto"
        },
    )?;
    // The existing title strips and frame-only sheets keep their margins
    // even if a newer profile makes SPDS the default for new drawings.
    let spds = data.forms.get(&which).is_some_and(|form| form.spds);
    let defaults = data
        .defaults
        .get("other_forms")
        .filter(|_| !spds)
        .unwrap_or(&data.defaults);
    let profile = c.text(
        "profile",
        defaults["drawing_profile"].as_str().unwrap_or("ru"),
    )?;
    let locale = c.text(
        "locale",
        data.defaults["drawing_locale"].as_str().unwrap_or("ru"),
    )?;
    let default = if format == "custom" {
        "manual"
    } else if format.starts_with("ANSI ") {
        "ansi"
    } else if format.contains('x') || profile == "gost" {
        "gost"
    } else if format.starts_with('B')
        || matches!(format.as_str(), "A6" | "A7" | "A8" | "A9" | "A10")
    {
        "iso"
    } else {
        defaults["standard"].as_str().unwrap_or("gost")
    };
    let standard = c.text("standard", default)?;
    if !matches!(profile.as_str(), "gost" | "ru" | "iso" | "br" | "us" | "cn")
        || !data.terms.contains_key(&locale)
        || !matches!(standard.as_str(), "gost" | "iso" | "ansi" | "manual")
        || !matches!(orientation.as_str(), "auto" | "landscape" | "portrait")
    {
        return err(
            "SHEET_SETTINGS",
            "Проверьте профиль, тип бумаги, ориентацию и язык",
        );
    }
    let size = if format == "custom" {
        let dims = c.get("size")?.list()?;
        if dims.len() != 2 || standard != "manual" {
            return err("SHEET_SIZE", "Для custom укажите size=(ширина,высота) в мм");
        }
        let (w, h) = (m.num(&dims[0])?, m.num(&dims[1])?);
        if !(26.0..=5000.).contains(&w) || !(26.0..=5000.).contains(&h) {
            return err("SHEET_SIZE", "Размер листа от 26 до 5000 мм");
        }
        format = format!("{} × {}", drawing::dim_text(w), drawing::dim_text(h));
        P(w, h)
    } else {
        if c.kw.contains_key("size")
            || standard == "manual"
            || (standard == "ansi") != format.starts_with("ANSI ")
            || format.contains('x') && standard != "gost"
            || standard == "gost"
                && (format.starts_with('B')
                    || matches!(format.as_str(), "A6" | "A7" | "A8" | "A9" | "A10"))
        {
            return err("SHEET_SIZE", "Формат и семейство бумаги несовместимы");
        }
        let &[a, b] = data.paper.get(&format).ok_or_else(|| {
            Error::new(
                "SHEET_SIZE",
                format!("Нет формата {format}. Проверьте inspect(query=\"templates\")"),
            )
        })?;
        if orientation == "landscape"
            || (orientation == "auto" && !matches!(format.as_str(), "A4" | "A5" | "ANSI A"))
        {
            P(a.max(b), a.min(b))
        } else {
            P(a.min(b), a.max(b))
        }
    };
    let default_bottom = if current {
        data.defaults["bottom_margin"].as_u64().unwrap_or(5) as usize
    } else if standard == "gost"
        || profile == "ru"
        || profile == "cn" && size.0.min(size.1) < 419.95
    {
        5
    } else {
        10
    };
    let bottom = integer(m, c, "bottom", default_bottom, 20)?;
    if !matches!(bottom, 5 | 10 | 15 | 20) || standard == "gost" && bottom > 10 {
        return err("SHEET_MARGIN", "Неизвестное нижнее поле");
    }
    let (left, right, top, weight) = if standard == "gost" {
        if size == P(297., 210.) {
            (5., 5., 20., 50)
        } else {
            (20., 5., 5., 50)
        }
    } else {
        match profile.as_str() {
            "us" => (12.7, 12.7, 12.7, 70),
            "cn" => {
                let k = if size.0.min(size.1) >= 419.95 {
                    10.
                } else {
                    5.
                };
                (25., k, k, 70)
            }
            "iso" | "br" => (
                20.,
                10.,
                10.,
                if profile == "br" && size.0.min(size.1) >= 593.95 {
                    100
                } else {
                    70
                },
            ),
            _ => (20., 5., 5., 35),
        }
    };
    let bottom = bottom as f64;
    let team = field(c, "team", "")?;
    let mut roles = if team.is_empty() {
        data.roles.clone()
    } else {
        data.teams
            .get(&team)
            .ok_or_else(|| Error::new("STAMP_TEAM", format!("Нет набора {team}")))?
            .clone()
    };
    let mut grid = if which == 0 {
        None
    } else {
        Some(
            data.forms
                .get(&which)
                .ok_or_else(|| Error::new("STAMP_FORM", format!("Нет формы {which}")))?
                .clone(),
        )
    };
    let [width, height] = grid.as_ref().map_or([0., 0.], |g| g.size);
    let frame_width = size.0 - left - right;
    let frame_height = size.1 - top - bottom;
    if width > frame_width + EPS
        || height + if volume.is_empty() { 0. } else { 6. } > frame_height + EPS
        || spds
            && standard == "gost"
            && size != P(297., 210.)
            && frame_height < if number(&index)? == 1 { 150. } else { 85. }
        || frame_width < 8.
        || frame_height < 8.
        || (!volume.is_empty() && frame_width < 14.)
    {
        return err(
            "STAMP_OVERFLOW",
            format!(
                "Форма {which} размером {width}×{height} мм не помещается на лист {format}. Выберите другую бумагу или form=0"
            ),
        );
    }
    let mut resolved = Words::new();
    if let Some(g) = grid.as_mut() {
        if g.rows == 5 && roles.len() == 6 {
            roles.remove(roles.iter().position(|v| v.is_empty()).unwrap_or(2));
        }
        let mut values = Words::new();
        for key in [
            "code",
            "object",
            "section",
            "stage",
            "organization",
            "issued",
            "document_type",
            "mass",
            "material",
        ] {
            values.insert(key.into(), field(c, key, "")?);
        }
        let single = spds && !total.is_empty() && number(&total)? == 1;
        values.insert(
            "number".into(),
            if single { String::new() } else { index.clone() },
        );
        values.insert("total".into(), total.clone());
        values.insert("title".into(), s.title.clone());
        values.insert("scale".into(), format!("1:{}", s.scale));
        values.insert("language".into(), locale.to_uppercase());
        for i in 0..g.rows {
            if let Some(label) = roles.get(i) {
                values.insert(format!("role_{}", i + 1), data.word(&locale, label));
            }
        }
        let people = rows(c, "people")?;
        if people.len() > g.rows && g.rows > 0 {
            return err("STAMP_PEOPLE", "Слишком много строк исполнителей");
        }
        for (i, person) in people.iter().enumerate().take(g.rows) {
            if !(1..=3).contains(&person.len()) {
                return err("STAMP_PEOPLE", "Строка содержит должность, фамилию и дату");
            }
            for (key, s) in ["role", "name", "date"].iter().zip(person) {
                if *key != "role" || !s.is_empty() {
                    values.insert(format!("{key}_{}", i + 1), s.clone());
                }
            }
        }
        let changes = rows(c, "revisions")?;
        if changes.len() > g.changes {
            return err("STAMP_CHANGE", "Недостаточно строк для изменений");
        }
        for (i, line) in changes.iter().enumerate() {
            if line.len() != 5 {
                return err(
                    "STAMP_CHANGE",
                    "Укажите изменение, число участков, лист, номер документа и дату",
                );
            }
            for (col, text) in [1, 2, 3, 4, 6].iter().zip(line) {
                values.insert(format!("rev_{}_{col}", i + 1), text.clone());
            }
        }
        for cell in &mut g.cells {
            if !cell.label.is_empty() {
                cell.label = data.word(&locale, &cell.label);
                continue;
            }
            if !cell.prefix.is_empty() {
                cell.prefix = data.word(&locale, &cell.prefix)
            }
            let key = &cell.field;
            let v = values.get(key).cloned().unwrap_or_default();
            if !valid_text(&v, data.limits.get(key).copied().unwrap_or(80)) {
                return err(
                    "STAMP_TEXT",
                    format!("Слишком длинное или недопустимое значение {key}"),
                );
            }
            resolved.insert(key.clone(), v);
        }
    } else if c.kw.contains_key("revisions") {
        return err("STAMP_CHANGE", "На рамке без штампа нет таблицы изменений");
    }
    let caption = if format.starts_with('A')
        && !format.starts_with("ANSI")
        && standard == "gost"
        && locale == "ru"
    {
        format.replacen('A', "А", 1).replace('x', "×")
    } else {
        format.replace('x', "×")
    };
    let format_caption = if integer(m, c, "caption", 1, 1)? == 1 {
        format!("{} {}", data.word(&locale, "Формат"), caption)
    } else {
        String::new()
    };
    if !valid_text(&format_caption, 128) {
        return Err(profile_error());
    }
    Ok((
        size,
        Stamp {
            library: data.name.clone(),
            form: which,
            name: grid
                .as_ref()
                .map_or_else(|| "Рамка".into(), |q| q.name.clone()),
            paper: format,
            format_caption,
            standard,
            profile,
            locale,
            margins_mm: [left, bottom, right, top],
            weight,
            number: index,
            total,
            volume,
            size_mm: [width, height],
            fields: resolved,
            team,
            grid,
        },
    ))
}

// Try requested height first, then wrap at word boundaries. Never clip a value.
fn text_fit(value: &str, rect: [f64; 4], target: f64, spds: bool) -> Result<(f64, Vec<String>)> {
    let [_, _, w, h] = rect;
    // Narrow revision columns reserve 0.25 mm on each side for the border.
    let available = w - if spds && w <= 10. && h <= 5. { 0.5 } else { 1. };
    if value.is_empty() {
        return Ok((
            if spds { target } else { target.min(h * 0.49) },
            vec![String::new()],
        ));
    }
    for step in (14..=(target * 10.).round() as i32).rev() {
        if spds && !matches!(step, 18 | 25 | 35 | 50) {
            continue;
        }
        let size = step as f64 / 10.;
        let mut lines = vec![String::new()];
        for word in value.split_whitespace() {
            let line = lines.last_mut().unwrap();
            let next = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && drawing::width(&next, size) > available {
                lines.push(word.to_owned());
            } else {
                *line = next
            }
        }
        let count = lines.len();
        if count <= if spds { 2 } else { 5 }
            && (count as f64 * 1.72 - 0.18) * size <= h - 0.55
            && lines.iter().all(|l| drawing::width(l, size) <= available)
        {
            return Ok((size, lines));
        }
    }
    err(
        "STAMP_TEXT_OVERFLOW",
        "Текст не помещается в графу. Сократите значение или смените форму",
    )
}
impl Stamp {
    pub fn is_spds(&self) -> bool {
        self.grid.as_ref().is_some_and(|g| g.spds)
    }

    // The local binding edge runs upwards on portrait A4 and larger sheets.
    // On landscape A4 it runs to the right along the top of the sheet.
    fn archive(&self, d: &mut Drawing, sheet: &Sheet, layer: &str) -> Result<()> {
        let id = &sheet.id;
        let horizontal = sheet.size == P(297., 210.);
        let at = |x: f64, y: f64| {
            if horizontal {
                P(y, sheet.size.1 - x)
            } else {
                P(x, self.margins_mm[1] + y - 5.)
            }
        };
        let angle = if horizontal { 0. } else { 90. };
        let english = self.locale == "en";
        for x in [8., 13.] {
            d.line(id, layer, "frame_grid", at(x, 5.), at(x, 90.));
        }
        for y in [5., 30., 65., 90.] {
            d.line(id, layer, "frame_grid", at(8., y), at(20., y));
        }
        for (y, tag, ru, en) in [
            (17.5, "INVENTORY", "Инв. № подл.", "Orig. no."),
            (47.5, "ARCHIVE_DATE", "Подп. и дата", "Sign. & date"),
            (77.5, "REPLACES", "Взам. инв. №", "Replaces no."),
        ] {
            let label = if english { en } else { ru };
            d.put(
                id,
                "ap_titles",
                "frame_caption",
                Entity::Text(at(10.5, y), label.into(), 2.5, angle),
            );
            d.put(
                id,
                "ap_fields",
                "frame_field",
                Entity::Mark(at(16.5, y), String::new(), 2.5, tag.into()),
            );
        }
        if number(&self.number)? == 1 {
            // Share the edge at 90 mm with the archive fields.
            d.line(id, layer, "frame_grid", at(5., 90.), at(8., 90.));
            for x in [5., 10., 15.] {
                d.line(id, layer, "frame_grid", at(x, 90.), at(x, 155.));
            }
            for y in [110., 130., 145., 155.] {
                let x = if y == 155. { 5. } else { 10. };
                d.line(id, layer, "frame_grid", at(x, y), at(20., y));
            }
            let caption = if english {
                "Approval"
            } else {
                "Согласовано"
            };
            d.put(
                id,
                "ap_titles",
                "frame_caption",
                Entity::Text(at(7.5, 122.5), caption.into(), 2.5, angle),
            );
            for (i, x) in [12.5, 17.5].into_iter().enumerate() {
                for (j, y) in [100., 120., 137.5, 150.].into_iter().enumerate() {
                    let tag = format!("AGREE_{}_{}", i + 1, j + 1);
                    d.put(
                        id,
                        "ap_fields",
                        "frame_field",
                        Entity::Mark(at(x, y), String::new(), 2.5, tag),
                    );
                }
            }
        }
        Ok(())
    }

    pub fn draw(&self, d: &mut Drawing, s: &Sheet) -> Result<(f64, f64, f64, f64)> {
        let [left, bottom, r, t] = self.margins_mm;
        let right = s.size.0 - r;
        let top = s.size.1 - t;
        let [w, h] = self.size_mm;
        let id = &s.id;
        let layer = format!("ap_frame{}", self.weight);
        d.put(
            id,
            &layer,
            "frame_grid",
            Entity::Poly(
                Bounds {
                    lo: P(left, bottom),
                    hi: P(right, top),
                }
                .ring(),
                true,
            ),
        );
        let spds = self.is_spds();
        if spds && self.standard == "gost" {
            self.archive(d, s, &layer)?;
        }
        if !self.format_caption.is_empty() {
            let (height, lines) = text_fit(
                &self.format_caption,
                [0., 0., right - left, bottom],
                2.5,
                spds,
            )?;
            if lines.len() > 1 {
                return err("SHEET_SIZE", "Для подписи формата недостаточно места");
            }
            d.put(
                id,
                "ap_titles",
                "frame_caption",
                Entity::Text(
                    if spds {
                        P(right - 15., bottom * 0.5)
                    } else {
                        P(
                            right - 1. - drawing::width(&self.format_caption, height) * 0.5,
                            bottom - 0.6 - 0.62 * height,
                        )
                    },
                    self.format_caption.clone(),
                    height,
                    0.,
                ),
            );
        }
        if !self.volume.is_empty() {
            d.line(
                id,
                &layer,
                "frame_grid",
                P(right - 14., top),
                P(right - 14., top - 6.),
            );
            d.line(
                id,
                &layer,
                "frame_grid",
                P(right - 14., top - 6.),
                P(right, top - 6.),
            );
            let (height, _) = text_fit(&self.volume, [0., 0., 14., 6.], 2.5, spds)?;
            d.put(
                id,
                "ap_fields",
                "frame_field",
                Entity::Mark(
                    P(right - 7., top - 3.),
                    self.volume.clone(),
                    height,
                    "VOLUME_NUMBER".into(),
                ),
            );
        }
        if let Some(g) = &self.grid {
            let origin = P(right - w, bottom + h);
            for c in &g.cells {
                let [x, y, dx, dy] = c.rect;
                let corner = origin + P(x, -y);
                // Each internal edge is owned by the cell below or to its right.
                let thick = x >= g.size[0] - 120. - EPS
                    || y < EPS
                    || g.header_y.iter().any(|a| (*a - y).abs() < EPS);
                d.line(
                    id,
                    if thick { "ap_stamp" } else { "ap_rules" },
                    "stamp_grid",
                    corner,
                    corner + P(dx, 0.),
                );
                if !spds || (corner.0 - left).abs() > EPS {
                    d.line(id, "ap_stamp", "stamp_grid", corner, corner - P(0., dy));
                }
                let fixed = c.field.is_empty();
                let mut value = if fixed {
                    c.label.clone()
                } else {
                    self.fields[&c.field].clone()
                };
                if !c.prefix.is_empty() {
                    value = format!("{} {value}", c.prefix).trim_end().to_owned()
                }
                let target = if spds {
                    match c.field.as_str() {
                        "code" | "object" => 5.,
                        _ if fixed || dy <= 6. => 2.5,
                        _ => 3.5,
                    }
                } else if fixed {
                    2.0
                } else if dy <= 6. {
                    2.0
                } else if matches!(c.field.as_str(), "code" | "number" | "title") {
                    3.5
                } else {
                    2.8
                };
                let (height, mut lines) = text_fit(&value, c.rect, target, spds).map_err(|e| {
                    e.at(id, 1, 1).detail(
                        json!(if fixed { &c.label } else { &c.field }),
                        json!([dx, dy]),
                        "Уменьшите длину поля или измените форму штампа",
                    )
                })?;
                let center = corner + P(dx * 0.5, -dy * 0.5);
                let leading = if spds && c.field == "title" {
                    // Both rows are editable, including an unused second line.
                    lines.resize(2, String::new());
                    6.
                } else {
                    height * 1.72
                };
                let n = lines.len() as f64;
                for (line, word) in lines.into_iter().enumerate() {
                    let at = center + P(0., ((n - 1.) * 0.5 - line as f64) * leading);
                    if fixed {
                        d.put(
                            id,
                            "ap_titles",
                            "stamp_caption",
                            Entity::Text(at, word, height, 0.),
                        );
                    } else {
                        let key = c.field.to_ascii_uppercase();
                        let tag = if line == 0 {
                            key
                        } else {
                            format!("{key}_LINE{}", line + 1)
                        };
                        d.put(
                            id,
                            "ap_fields",
                            "stamp_field",
                            Entity::Mark(at, word, height, tag),
                        );
                    }
                }
            }
            // The right and bottom edges of form 3 belong to the paper border.
            if !spds {
                d.line(
                    id,
                    "ap_stamp",
                    "stamp_grid",
                    P(right - w, bottom),
                    P(right, bottom),
                );
                d.line(
                    id,
                    "ap_stamp",
                    "stamp_grid",
                    P(right, bottom),
                    P(right, bottom + h),
                );
            }
        }
        Ok((
            left,
            top - if self.volume.is_empty() { 0. } else { 7. },
            right,
            bottom + h,
        ))
    }
}
