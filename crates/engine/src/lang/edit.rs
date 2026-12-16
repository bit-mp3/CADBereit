//! Edit declarations before the ordinary dependency and model checks.
use super::*;
use serde_json::json;

// Only direct, user-visible fields are eligible for a bulk operation.
// In particular a cadblock name selects a resource, not a room label.
fn text_field(field: &str, kind: Option<&str>) -> bool {
    let allowed: &[&str] = match field {
        "name" | "number" => &["room", "auto_room"],
        "mark" => &[
            "window", "door", "section", "facade", "insert", "duct", "pipe",
        ],
        "title" => &[
            "plan",
            "section",
            "facade",
            "detail",
            "axonometry",
            "schedule",
            "sheet",
        ],
        "label" => &["axis", "level"],
        _ => return false,
    };
    kind.is_none_or(|k| allowed.contains(&k))
}

impl Program {
    pub(super) fn apply_edit(
        &mut self,
        update: Call,
        edits: &mut BTreeSet<String>,
        at: &Token,
    ) -> Result<()> {
        if update.op == "replace_text" {
            return self.replace_text(&update, edits, at);
        }
        if update.args.len() != 1 || update.kw.is_empty() {
            return err(
                "ARGUMENT",
                format!("{} требует ID в кавычках и значения полей", update.op),
            );
        }
        let target = update.arg(0)?.string()?;
        let def = self
            .defs
            .get_mut(target)
            .ok_or_else(|| Error::new("UNKNOWN_REF", target))?;
        if update.op == "fill" {
            if !matches!(&def.expr, Expr::Call(c) if matches!(c.op.as_str(), "album" | "sheet")) {
                return err("STAMP_TARGET", "Укажите album или sheet");
            }
            if update
                .kw
                .keys()
                .any(|key| matches!(key.as_str(), "views" | "scale" | "orientation" | "size"))
            {
                return err("STAMP_TARGET", "Состав видов и формат меняются через sheet");
            }
        } else if !matches!(
            def.kind(),
            "room"
                | "auto_room"
                | "level"
                | "wall"
                | "wall_ring"
                | "column"
                | "slab"
                | "stair"
                | "axis"
                | "door"
                | "window"
                | "block"
                | "insert"
                | "pipe"
                | "duct"
                | "plan"
                | "section"
                | "facade"
                | "axonometry"
                | "schedule"
                | "detail"
                | "sheet"
        ) {
            return Err(
                Error::new("EDIT_TARGET", "Укажите объект модели, вид или лист")
                    .at(target, at.line, at.col),
            );
        }
        def.patch(&update.kw, edits, at)
    }

    fn replace_text(
        &mut self,
        update: &Call,
        edits: &mut BTreeSet<String>,
        at: &Token,
    ) -> Result<()> {
        update.check(2, 2, "field type expect")?;
        let from = update.arg(0)?.string()?;
        let to = update.arg(1)?.string()?;
        let field = update.get("field")?.string()?;
        let kind = update.kw.get("type").map(Expr::string).transpose()?;
        if !text_field(field, kind) {
            return err(
                "REPLACE_FIELD",
                "Проверьте тип объекта и поле name, number, mark, title или label",
            );
        }
        if from.is_empty() || from == to {
            return err(
                "ARGUMENT",
                "Нужны непустая исходная строка и отличающееся новое значение",
            );
        }
        let expected = match update.get("expect")? {
            Expr::Num(n) if (1.0..=512.0).contains(n) && n.fract() == 0. => *n as usize,
            _ => return err("ARGUMENT", "expect должен быть целым числом от 1 до 512"),
        };
        let matches: Vec<_> = self
            .defs
            .values_mut()
            .filter(|d| {
                kind.is_none_or(|k| d.kind() == k)
                    && text_field(field, Some(d.kind()))
                    && d.expr.call().and_then(|c| c.kw.get(field)) == update.args.first()
            })
            .collect();
        if matches.len() != expected {
            return Err(
                Error::new("REPLACE_COUNT", "Число совпадений не равно expect").detail(
                    json!(matches.len()),
                    json!(expected),
                    "Проверьте полное значение поля, регистр и тип объекта",
                ),
            );
        }
        let changes = BTreeMap::from([(field.to_owned(), Expr::Str(to.to_owned()))]);
        for d in matches {
            d.patch(&changes, edits, at)?;
        }
        Ok(())
    }
}

impl Definition {
    fn patch(
        &mut self,
        fields: &BTreeMap<String, Expr>,
        edits: &mut BTreeSet<String>,
        at: &Token,
    ) -> Result<()> {
        if !edits.insert(self.id.clone()) {
            return Err(
                Error::new("DUPLICATE_EDIT", "Одно изменение имени за пакет")
                    .at(&self.id, at.line, at.col),
            );
        }
        // A plan may carry dimensions and labels. Keep those pipeline calls intact.
        let mut base = &mut self.expr;
        while let Expr::Pipe(nested, _) = base {
            base = nested;
        }
        let Expr::Call(call) = base else {
            return err("EDIT_TARGET", "Нужно определение объекта");
        };
        call.kw.extend(fields.clone());
        self.source = serialized_arg(&self.expr);
        if expression(&self.source)? != self.expr {
            return err("EDIT_SOURCE", "Не удалось сохранить изменённое определение");
        }
        self.deps.clear();
        self.expr.refs(&mut self.deps);
        self.line = at.line;
        self.column = at.col;
        Ok(())
    }
}
