//! Restricted expression grammar. No host expression evaluation or filesystem access.
use crate::{Error, Result, err};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

mod edit;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(f64),
    Str(String),
    Ref(String),
    List(Vec<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Call(Call),
    Pipe(Box<Expr>, Call),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub op: String,
    pub args: Vec<Expr>,
    pub kw: BTreeMap<String, Expr>,
}
impl Expr {
    pub fn refs(&self, names: &mut BTreeSet<String>) {
        match self {
            Self::Ref(r) => {
                names.insert(r.split('.').next().unwrap().into());
            }
            Self::List(v) => {
                for e in v {
                    e.refs(names)
                }
            }
            Self::Bin(_, a, b) => {
                a.refs(names);
                b.refs(names)
            }
            Self::Call(c) => c.refs(names),
            Self::Pipe(e, c) => {
                e.refs(names);
                c.refs(names)
            }
            _ => (),
        }
    }
    pub fn call(&self) -> Option<&Call> {
        match self {
            Self::Call(c) => Some(c),
            Self::Pipe(e, _) => e.call(),
            _ => None,
        }
    }
    pub fn reference(&self) -> Result<&str> {
        if let Self::Ref(r) = self {
            Ok(r)
        } else {
            err("TYPE", "Нужно имя объекта")
        }
    }
    pub fn string(&self) -> Result<&str> {
        if let Self::Str(s) = self {
            Ok(s)
        } else {
            err("TYPE", "Нужна строка в кавычках")
        }
    }
    pub fn list(&self) -> Result<&[Expr]> {
        if let Self::List(l) = self {
            Ok(l)
        } else {
            err("TYPE", "Нужен список или кортеж")
        }
    }
    pub fn number(&self, resolve: &impl Fn(&str) -> Result<f64>) -> Result<f64> {
        let v = match self {
            Self::Num(n) => *n,
            Self::Ref(r) => resolve(r)?,
            Self::Bin(op, a, b) => {
                let (a, b) = (a.number(resolve)?, b.number(resolve)?);
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' if b != 0. => a / b,
                    _ => return err("DIV_ZERO", "Деление на ноль"),
                }
            }
            _ => return err("TYPE", "Ожидалось число"),
        };
        if v.is_finite() && v.abs() <= 1e12 {
            Ok(v)
        } else {
            err("NUMBER_RANGE", "Число вне допустимого диапазона")
        }
    }
}
impl Call {
    fn refs(&self, names: &mut BTreeSet<String>) {
        for e in self.args.iter().chain(self.kw.values()) {
            e.refs(names)
        }
    }
    pub fn get(&self, key: &str) -> Result<&Expr> {
        self.kw
            .get(key)
            .ok_or_else(|| Error::new("ARGUMENT", format!("{} требует {key}", self.op)))
    }
    pub fn arg(&self, n: usize) -> Result<&Expr> {
        self.args.get(n).ok_or_else(|| {
            Error::new(
                "ARGUMENT",
                format!("{} требует аргумент {}", self.op, n + 1),
            )
        })
    }
    pub fn text(&self, key: &str, default: &str) -> Result<String> {
        Ok(self
            .kw
            .get(key)
            .map(Expr::string)
            .transpose()?
            .unwrap_or(default)
            .into())
    }
    pub fn check(&self, min: usize, max: usize, keys: &str) -> Result<()> {
        if self.args.len() < min || self.args.len() > max {
            return err(
                "ARGUMENT",
                format!(
                    "{} принимает от {min} до {max} позиционных аргументов",
                    self.op
                ),
            );
        }
        for k in self.kw.keys() {
            if !keys.split_whitespace().any(|key| key == k) {
                return err("ARGUMENT", format!("{} не принимает {k}", self.op));
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
struct Token {
    v: String,
    start: usize,
    end: usize,
    line: usize,
    col: usize,
}
fn lex(s: &str) -> Result<Vec<Token>> {
    if s.len() > 256 * 1024 {
        return err("LIMIT", "Текст больше 256 КиБ");
    }
    let (mut i, mut line, mut col, mut depth) = (0, 1, 1, 0usize);
    let mut tokens = Vec::<Token>::new();
    while i < s.len() {
        let c = s[i..].chars().next().unwrap();
        let start = i;
        let at = col;
        let ln = line;

        if c == '#' || s[i..].starts_with("//") {
            for x in s[i..].chars().take_while(|x| *x != '\n') {
                i += x.len_utf8();
                col += 1;
            }
            continue;
        }
        i += c.len_utf8();
        col += 1;
        if c == '\n' {
            line += 1;
            col = 1;
            if depth > 0 || tokens.last().is_none_or(|t| t.v == "\n") {
                continue;
            }
        } else if c.is_whitespace() || c == '\u{feff}' {
            continue;
        } else if c == '"' {
            let mut esc = false;
            let mut closed = false;
            for x in s[i..].chars() {
                if x == '\n' {
                    break;
                }
                i += x.len_utf8();
                col += 1;
                if x == '"' && !esc {
                    closed = true;
                    break;
                }
                esc = x == '\\' && !esc;
            }
            if !closed {
                return Err(Error::new("SYNTAX", "Не закрыта строка").at("", ln, at));
            }
        } else if c.is_ascii_digit() || c == '.' {
            for _ in s[i..]
                .chars()
                .take_while(|x| x.is_ascii_digit() || *x == '.')
            {
                i += 1;
                col += 1;
            }
        } else if c.is_alphabetic() || c == '_' {
            for x in s[i..]
                .chars()
                .take_while(|x| x.is_alphanumeric() || *x == '_' || *x == '.')
            {
                i += x.len_utf8();
                col += 1;
            }
        } else if c == '|' && tokens.last().is_some_and(|t| t.v == "\n") {
            tokens.pop();
        } else if "([".contains(c) {
            depth += 1;
            if depth > 40 {
                return err("LIMIT", "Вложенность скобок больше 40");
            }
        } else if ")]".contains(c) {
            depth = depth.saturating_sub(1)
        }
        if i - start > 1024 || tokens.len() >= 32768 {
            return err("LIMIT", "Превышено число или длина токенов");
        }
        tokens.push(Token {
            v: s[start..i].into(),
            start,
            end: i,
            line: ln,
            col: at,
        });
    }
    tokens.push(Token {
        v: String::new(),
        start: i,
        end: i,
        line,
        col,
    });
    Ok(tokens)
}

struct Parser {
    t: Vec<Token>,
    i: usize,
}
fn ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_alphabetic() || c == '_') && !s.contains('.') && s.len() <= 96
}
impl Parser {
    fn cur(&self) -> &Token {
        &self.t[self.i]
    }
    fn peek(&self) -> &str {
        &self.cur().v
    }
    fn eat(&mut self, v: &str) -> bool {
        if self.peek() == v {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn fail<T>(&self, msg: &str) -> Result<T> {
        Err(
            Error::new("SYNTAX", format!("{msg}, получено {:?}", self.peek())).at(
                "",
                self.cur().line,
                self.cur().col,
            ),
        )
    }
    fn want(&mut self, v: &str) -> Result<()> {
        if !self.eat(v) {
            return self.fail(&format!("Ожидалось {v}"));
        }
        Ok(())
    }
    fn call(&mut self, op: String, d: usize) -> Result<Call> {
        let mut c = Call {
            op,
            args: vec![],
            kw: BTreeMap::new(),
        };
        while !self.eat(")") {
            if self.t.get(self.i + 1).is_some_and(|t| t.v == "=") && ident(self.peek()) {
                let k = self.peek().to_string();
                self.i += 2;
                if c.kw.insert(k, self.expr(0, d + 1)?).is_some() {
                    return self.fail("Повтор аргумента");
                }
            } else {
                if !c.kw.is_empty() {
                    return self.fail("Позиционный аргумент после именованного");
                }
                c.args.push(self.expr(0, d + 1)?)
            }
            if self.eat(")") {
                break;
            }
            self.want(",")?;
        }
        Ok(c)
    }
    fn expr(&mut self, min: u8, d: usize) -> Result<Expr> {
        if d > 40 {
            return err("LIMIT", "Выражение слишком глубоко");
        }
        let s = self.peek().to_string();
        let mut e = if self.eat("-") {
            Expr::Bin('-', Box::new(Expr::Num(0.)), Box::new(self.expr(4, d + 1)?))
        } else if self.eat("+") {
            self.expr(4, d + 1)?
        } else if self.eat("(") || self.eat("[") {
            let end = if s == "(" { ")" } else { "]" };
            let mut v = vec![];
            let mut comma = false;
            while !self.eat(end) {
                v.push(self.expr(0, d + 1)?);
                if self.eat(end) {
                    break;
                }
                self.want(",")?;
                comma = true
            }
            if !comma && v.len() == 1 && s == "(" {
                v.pop().unwrap()
            } else {
                Expr::List(v)
            }
        } else if s.starts_with('"') {
            let Ok(x) = serde_json::from_str::<String>(&s) else {
                return self.fail("Некорректная строка");
            };
            if x.chars().any(|c| c.is_control()) {
                return self.fail("Управляющий символ в тексте");
            }
            self.i += 1;
            Expr::Str(x)
        } else if s.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
            let Ok(v) = s.parse::<f64>() else {
                return self.fail("Некорректное число");
            };
            self.i += 1;
            Expr::Num(v)
        } else if s.split('.').all(ident) {
            self.i += 1;
            if self.eat("(") {
                Expr::Call(self.call(s, d + 1)?)
            } else {
                Expr::Ref(s)
            }
        } else {
            return self.fail("Нужно выражение");
        };
        let mut n = 0;
        loop {
            let p = match self.peek() {
                "|" => 1,
                "+" | "-" => 2,
                "*" | "/" => 3,
                _ => break,
            };
            if p < min {
                break;
            }
            n += 1;
            if n + d > 48 {
                return err("LIMIT", "Слишком длинная цепочка операций");
            }
            let op = self.peek().chars().next().unwrap();
            self.i += 1;
            let rhs = self.expr(p + 1, d + 1)?;
            e = if op == '|' {
                if let Expr::Call(c) = rhs {
                    Expr::Pipe(Box::new(e), c)
                } else {
                    return self.fail("После | нужна функция");
                }
            } else {
                Expr::Bin(op, Box::new(e), Box::new(rhs))
            };
        }
        Ok(e)
    }
}
pub fn expression(s: &str) -> Result<Expr> {
    let mut p = Parser { t: lex(s)?, i: 0 };
    let e = p.expr(0, 0)?;
    p.eat("\n");
    p.want("")?;
    Ok(e)
}
#[derive(Clone, Debug, Serialize)]
pub struct Definition {
    pub id: String,
    pub param: bool,
    pub source: String,
    pub line: usize,
    pub column: usize,
    pub deps: BTreeSet<String>,
    #[serde(skip)]
    pub expr: Expr,
}
impl Definition {
    pub fn kind(&self) -> &str {
        if self.param {
            "param"
        } else {
            self.expr.call().map_or("number", |c| &c.op)
        }
    }
    pub fn error(&self, e: Box<Error>) -> Box<Error> {
        if e.object.is_empty() {
            e.at(&self.id, self.line, self.column)
        } else {
            e
        }
    }
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Program {
    pub units: String,
    pub defs: BTreeMap<String, Definition>,
    pub order: Vec<String>,
}
// Field edits are normalized into regular declarations so .ap and .aproj
// stay self-contained after reopening, without replaying the edit history.
fn serialized_call(c: &Call) -> String {
    let mut args: Vec<_> = c.args.iter().map(serialized_arg).collect();
    args.extend(
        c.kw.iter()
            .map(|(key, value)| format!("{key}={}", serialized_arg(value))),
    );
    format!("{}({})", c.op, args.join(","))
}
fn serialized_arg(expr: &Expr) -> String {
    match expr {
        Expr::Str(s) => serde_json::to_string(s).unwrap(),
        Expr::Num(n) => n.to_string(),
        Expr::Ref(name) => name.clone(),
        Expr::List(l) => format!(
            "[{}]",
            l.iter().map(serialized_arg).collect::<Vec<_>>().join(",")
        ),
        Expr::Bin(op, a, b) => format!("({}{op}{})", serialized_arg(a), serialized_arg(b)),
        Expr::Call(c) => serialized_call(c),
        Expr::Pipe(a, c) => format!("{} | {}", serialized_arg(a), serialized_call(c)),
    }
}
impl Program {
    pub fn equivalent(&self, b: &Self) -> bool {
        self.unit() == b.unit()
            && self.order == b.order
            && self
                .defs
                .iter()
                .all(|(id, d)| d.param == b.defs[id].param && d.expr == b.defs[id].expr)
    }
    pub fn source(&self) -> String {
        let mut s = format!("units(\"{}\")\n", self.unit());
        for id in &self.order {
            let d = &self.defs[id];
            if d.param {
                s.push_str("param ")
            }
            s.push_str(&format!("{id} = {}\n", d.source))
        }
        s
    }
    pub fn unit(&self) -> &str {
        if self.units.is_empty() {
            "mm"
        } else {
            &self.units
        }
    }
    pub fn factor(&self) -> f64 {
        match self.unit() {
            "m" => 1000.,
            "cm" => 10.,
            "in" => 25.4,
            _ => 1.,
        }
    }
    pub fn dependents(&self, id: &str) -> Vec<String> {
        self.defs
            .values()
            .filter(|d| d.deps.contains(id))
            .map(|d| d.id.clone())
            .collect()
    }
    pub fn apply(&self, code: &str) -> Result<Self> {
        let mut edits = BTreeSet::new();
        let mut out = self.clone();
        let mut p = Parser {
            t: lex(code)?,
            i: 0,
        };
        while p.peek() != "" {
            if p.eat("\n") {
                continue;
            }
            let start = p.cur().clone();
            if p.eat("units") {
                p.want("(")?;
                let u = p.expr(0, 0)?;
                let u = u.string()?;
                p.want(")")?;
                if !matches!(u, "mm" | "cm" | "m" | "in") {
                    return err("UNIT_UNKNOWN", "Используйте mm, cm, m или in");
                }
                if !out.defs.is_empty() && out.unit() != u {
                    return err("UNIT_CHANGE", "Единицы задаются до объектов");
                }
                out.units = u.into()
            } else if matches!(p.peek(), "fill" | "edit" | "replace_text")
                && p.t.get(p.i + 1).is_some_and(|t| t.v == "(")
            {
                p.i += 2;
                let update = p.call(start.v.clone(), 1)?;
                out.apply_edit(update, &mut edits, &start)
                    .map_err(|mut e| {
                        e.line = start.line;
                        e.column = start.col;
                        e
                    })?;
            } else if p.eat("del") {
                p.want("(")?;
                let name = p.expr(0, 0)?;
                p.want(")")?;
                let id = name.string()?;
                let deps = out.dependents(id);
                if !deps.is_empty() {
                    return Err(Error::new("HAS_DEPENDENTS", format!("Связи {id}"))
                        .at(id, start.line, start.col)
                        .detail(
                            serde_json::json!(deps),
                            serde_json::json!([]),
                            "Сначала измените зависимые объекты",
                        ));
                }
                if out.defs.remove(id).is_none() {
                    return err("UNKNOWN_REF", id);
                }
                out.order.retain(|n| n != id);
            } else {
                let set = p.eat("set");
                let param = set || p.eat("param");
                let id = p.peek().to_owned();
                if !ident(&id) {
                    return p.fail("Недопустимое имя");
                }
                p.i += 1;
                p.want("=")?;
                let begin = p.cur().start;
                let expr = p.expr(0, 0).map_err(|mut e| {
                    e.object = id.clone();
                    e
                })?;
                let mut deps = BTreeSet::new();
                expr.refs(&mut deps);
                let d = Definition {
                    id: id.clone(),
                    param,
                    expr,
                    deps,
                    line: start.line,
                    column: start.col,
                    source: code[begin..p.t[p.i - 1].end].into(),
                };
                if !edits.insert(id.clone()) {
                    return Err(d.error(Error::new(
                        "DUPLICATE_EDIT",
                        "Одно изменение имени за пакет",
                    )));
                }
                if set && !out.defs.get(&id).is_some_and(|p| p.param) {
                    return Err(d.error(Error::new(
                        "NOT_PARAMETER",
                        "set требует существующий параметр",
                    )));
                }
                if let Some(old) = out.defs.get(&id) {
                    if old.kind() != d.kind() {
                        return Err(d.error(Error::new(
                            "TYPE_CHANGE",
                            format!("{} нельзя заменить на {}", old.kind(), d.kind()),
                        )));
                    }
                } else {
                    out.order.push(id.clone())
                }
                out.defs.insert(id, d);
                if out.defs.len() > 512 {
                    return err("LIMIT", "Больше 512 определений");
                }
            }
            if p.peek() != "" {
                p.want("\n")?
            }
        }
        if out.source().len() > 256 * 1024 {
            return err("LIMIT", "Слишком большой проект");
        }
        // Dependency on the full set of uncut wall footprints is implicit.
        let hosts: Vec<_> = out
            .defs
            .values()
            .filter(|d| matches!(d.kind(), "wall" | "wall_ring" | "column"))
            .map(|d| d.id.clone())
            .collect();
        for d in out.defs.values_mut().filter(|d| d.kind() == "auto_room") {
            d.deps.extend(hosts.iter().cloned())
        }
        lex(&out.source())?;
        out.sorted()?;
        Ok(out)
    }
    pub fn sorted(&self) -> Result<Vec<&Definition>> {
        let mut seen = BTreeSet::new();
        let mut todo = self.order.clone();
        let mut v = vec![];
        while !todo.is_empty() {
            let n = todo.len();
            for id in std::mem::take(&mut todo) {
                let d = &self.defs[&id];
                for dep in &d.deps {
                    if !self.defs.contains_key(dep) {
                        return Err(
                            d.error(Error::new("UNKNOWN_REF", format!("Нет объекта {dep}")))
                        );
                    }
                }
                if d.deps.is_subset(&seen) {
                    seen.insert(id);
                    v.push(d)
                } else {
                    todo.push(id)
                }
            }
            if todo.len() == n {
                return Err(self.defs[&todo[0]].error(Error::new(
                    "CYCLE",
                    format!("Цикл зависимостей {}", todo.join(", ")),
                )));
            }
        }
        Ok(v)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic() {
        assert_eq!(
            expression("-(2+3) * .5 + 6 / 3")
                .unwrap()
                .number(&|_| unreachable!())
                .unwrap(),
            -0.5
        );
        assert!(
            expression("3/0")
                .unwrap()
                .number(&|_| unreachable!())
                .is_err()
        )
    }
    #[test]
    fn dependency() {
        let p = Program::default()
            .apply("units(\"m\")\nx = k*2 # x\nparam k=3")
            .unwrap();
        assert_eq!(p.sorted().unwrap()[0].id, "k");
        assert_eq!(p.factor(), 1000.);
        for (s, c) in [
            ("set k=x", "CYCLE"),
            ("set k=b", "UNKNOWN_REF"),
            ("del(\"k\")", "HAS_DEPENDENTS"),
            ("x=room()", "TYPE_CHANGE"),
        ] {
            assert_eq!(p.apply(s).unwrap_err().code, c)
        }
    }
    #[test]
    fn room() {
        let p = Program::default()
            .apply(include_str!("../../../examples/room.ap"))
            .unwrap();
        assert_eq!(p.defs["p1"].kind(), "plan");
        assert_eq!(p.defs["sheet1"].deps.len(), 3);
        assert_eq!(
            p.source(),
            Program::default().apply(&p.source()).unwrap().source()
        );
    }
}
