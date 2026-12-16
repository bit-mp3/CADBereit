//! Match the baseline origin to the exact TrueType style written to the DXF.
use std::sync::OnceLock;
use ttf_parser::{Face, OutlineBuilder};

pub(super) struct Font {
    pub id: &'static str,
    pub name: &'static str,
    pub file: &'static str,
    pub family: &'static str,
    pub italic: bool,
    data: OnceLock<Vec<u8>>,
    face: OnceLock<Option<(Face<'static>, f64)>>,
}

pub(super) static DRAWING: Font = Font {
    id: "12",
    name: "AP_GOST_B",
    file: "GOST_B_Italic.ttf",
    family: "GOST B",
    italic: true,
    data: OnceLock::new(),
    face: OnceLock::new(),
};

pub(super) static STAMP: Font = Font {
    id: "13",
    name: "AP_GOST_A",
    file: "GOST2304A.ttf",
    family: "GOST 2.304 type A",
    italic: false,
    data: OnceLock::new(),
    face: OnceLock::new(),
};

impl Font {
    fn load(&'static self) -> Option<(Face<'static>, f64)> {
        // Request identical text and tables on desktop and WebAssembly.
        if !cfg!(all(feature = "share", target_os = "windows"))
            || std::env::var("CADBEREIT_PORTABLE_FONTS").as_deref() == Ok("1")
        {
            return None;
        }
        let root = std::path::PathBuf::from(std::env::var_os("SystemRoot")?);
        let path = root.join("Fonts").join(self.file);
        if !path.is_absolute() || std::fs::metadata(&path).ok()?.len() > 16 * 1024 * 1024 {
            return None;
        }
        let face = Face::parse(
            self.data
                .get_or_init(|| std::fs::read(path).unwrap_or_default()),
            0,
        )
        .ok()?;
        if face.tables().glyf.is_none()
            || (face.italic_angle() != 0.) != self.italic
            || !face.names().into_iter().any(|n| {
                matches!(n.name_id, 1 | 4 | 6 | 16) && n.to_string().as_deref() == Some(self.family)
            })
        {
            return None;
        }
        let cap = face
            .capital_height()
            .filter(|h| *h > 0)
            .or_else(|| Some(face.glyph_bounding_box(face.glyph_index('H')?)?.y_max))?;
        (cap > 0).then_some((face, f64::from(cap)))
    }

    fn metrics(&'static self) -> Option<&'static (Face<'static>, f64)> {
        self.face.get_or_init(|| self.load()).as_ref()
    }

    pub fn available(&'static self) -> bool {
        self.metrics().is_some()
    }

    fn center(&'static self, s: &str, h: f64) -> Option<f64> {
        let (face, cap) = self.metrics()?;
        let mut spans = Ink::default();
        for ch in s.chars() {
            let id = face.glyph_index(ch)?;
            if self.italic {
                face.outline_glyph(id, &mut spans);
            }
            spans.advance += f64::from(face.glyph_hor_advance(id)?);
        }
        let mid = spans
            .bounds
            .map_or(spans.advance * 0.5, |(left, right)| (left + right) * 0.5);
        Some(mid * h / cap)
    }

    pub fn label(&'static self, s: &str, h: f64) -> (&'static str, f64) {
        match self.center(s, h) {
            Some(x) => (self.name, x),
            None => ("AP", cad_width(s, h) * 0.5),
        }
    }
}

// For slanted letters the ink may protrude past the advance. The control
// points of a quadratic are also outside its visible outline. Use actual
// extrema, particularly for single characters inside axis bubbles.
#[derive(Default)]
struct Ink {
    advance: f64,
    bounds: Option<(f64, f64)>,
    last: f64,
}

impl Ink {
    fn include(&mut self, x: f64) {
        let x = self.advance + x;
        let (lo, hi) = self.bounds.get_or_insert((x, x));
        *lo = lo.min(x);
        *hi = hi.max(x);
    }
}

impl OutlineBuilder for Ink {
    fn move_to(&mut self, x: f32, _: f32) {
        self.last = f64::from(x);
        self.include(self.last);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.move_to(x, y)
    }
    fn quad_to(&mut self, x1: f32, _: f32, x: f32, y: f32) {
        let (a, b, c) = (self.last, f64::from(x1), f64::from(x));
        let t = (a - b) / (a - 2. * b + c);
        if t > 0. && t < 1. {
            self.include((1. - t).powi(2) * a + 2. * t * (1. - t) * b + t * t * c);
        }
        self.move_to(x, y);
    }
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, x: f32, y: f32) {
        // Only quadratic TrueType outlines are used by the two supported fonts.
        self.move_to(x, y)
    }
    fn close(&mut self) {}
}

// Arial fallback, in units of the capital height (1466).
const LATIN: [u16; 95] = [
    569, 569, 727, 1139, 1139, 1821, 1366, 391, 682, 682, 797, 1196, 569, 682, 569, 569, 1139,
    1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 1139, 569, 569, 1196, 1196, 1196, 1139, 2079,
    1366, 1366, 1479, 1479, 1366, 1251, 1593, 1479, 569, 1024, 1366, 1139, 1706, 1479, 1593, 1366,
    1593, 1479, 1366, 1251, 1479, 1366, 1933, 1366, 1366, 1251, 569, 569, 569, 961, 1139, 682,
    1139, 1139, 1024, 1139, 1139, 569, 1139, 1139, 455, 455, 1024, 455, 1706, 1139, 1139, 1139,
    1139, 682, 1024, 569, 1139, 1024, 1479, 1024, 1024, 1024, 684, 532, 684, 1196,
];
const RU: [u16; 64] = [
    1366, 1344, 1366, 1109, 1387, 1366, 1891, 1237, 1472, 1472, 1193, 1344, 1706, 1479, 1593, 1472,
    1366, 1479, 1251, 1301, 1557, 1366, 1515, 1365, 1877, 1920, 1621, 1813, 1344, 1472, 2069, 1479,
    1139, 1173, 1088, 747, 1195, 1139, 1370, 939, 1144, 1144, 896, 1195, 1408, 1131, 1139, 1109,
    1139, 1024, 938, 1024, 1685, 1024, 1173, 1067, 1643, 1685, 1280, 1472, 1067, 1045, 1536, 1109,
];

pub(super) fn cad_width(text: &str, height: f64) -> f64 {
    text.chars()
        .map(|ch| {
            let units = match ch {
                ' '..='~' => LATIN[ch as usize - 32],
                'А'..='я' => RU[ch as usize - 1040],
                'Ё' => 1367,
                'ё' => 1139,
                '²' => 682,
                '³' => 682,
                '±' => 1124,
                '×' => 1196,
                '°' => 819,
                '−' => 1196,
                '№' => 2197,
                'Ø' => 1593,
                'ø' => 1251,
                '«' => 1139,
                '»' => 1139,
                'І' => 569,
                'і' => 455,
                'Ї' => 569,
                'ї' => 569,
                'Є' => 1472,
                'є' => 1045,
                'Ґ' => 1001,
                'ґ' => 842,
                'Ў' => 1301,
                'ў' => 1024,
                _ => return crate::drawing::width(ch.encode_utf8(&mut [0; 4]), height),
            };
            f64::from(units) * height / 1466.
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_bounds_exclude_quadratic_control_points() {
        let mut ink = Ink::default();
        ink.move_to(0., 0.);
        ink.quad_to(-10., 5., 0., 10.);
        ink.advance = 8.;
        ink.move_to(0., 0.);
        ink.quad_to(10., 5., 0., 10.);
        assert_eq!(ink.bounds, Some((-5., 13.)));
    }

    #[test]
    fn missing_glyph_uses_matching_fallback_style_and_origin() {
        let s = "A\u{10ffff}";
        for font in [&STAMP, &DRAWING] {
            assert_eq!(font.label(s, 2.5), ("AP", cad_width(s, 2.5) * 0.5));
        }
    }
}
