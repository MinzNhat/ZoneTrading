//! Tokens to a tree. Every declaration, call and `[]` gets a site number, so the interpreter can
//! keep a history and a state for each of them.
use super::lexer::{Lexed, Token};
use crate::Problem;

#[derive(Clone, Debug)]
pub enum Expr {
    Number(f64),
    Text(String),
    Bool(bool),
    Na,
    Colour(u32),
    /// A name, perhaps dotted like `color.red` or `ta.sma`.
    Name(String),
    Call {
        name: String,
        args: Vec<(Option<String>, Expr)>,
        site: u32,
    },
    /// `value[back]`; `site` keeps the history of a value that is not a plain name.
    Back {
        value: Box<Expr>,
        back: Box<Expr>,
        site: u32,
    },
    /// `value.field` on a computed expression (e.g. `arr.get(0).price`).
    Field(Box<Expr>, String),
    Unary(&'static str, Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    Choose(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `[a, b]`.
    List(Vec<Expr>),
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        otherwise: Option<Vec<Stmt>>,
    },
    Switch {
        subject: Option<Box<Expr>>,
        cases: Vec<(Option<Expr>, Vec<Stmt>)>,
    },
    For {
        name: String,
        from: Box<Expr>,
        to: Box<Expr>,
        step: Option<Box<Expr>>,
        body: Vec<Stmt>,
    },
    ForIn {
        names: Vec<String>,
        list: Box<Expr>,
        body: Vec<Stmt>,
    },
    While {
        test: Box<Expr>,
        body: Vec<Stmt>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// Made again on every bar.
    Bar,
    /// `var`: made once, kept.
    Var,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Expr(Expr, usize),
    Declare {
        names: Vec<String>,
        keep: Keep,
        value: Expr,
        site: u32,
        line: usize,
    },
    Assign {
        name: String,
        op: &'static str,
        value: Expr,
        line: usize,
    },
    /// `obj.field := val`, `a.b.c += 1`.
    AssignField {
        path: Vec<String>,
        op: &'static str,
        value: Expr,
        line: usize,
    },
    Function {
        name: String,
        params: Vec<(String, Option<Expr>)>,
        body: Vec<Stmt>,
    },
    TypeDef {
        name: String,
        fields: Vec<(String, Option<Expr>)>,
    },
    EnumDef {
        name: String,
        members: Vec<(String, Option<String>)>,
    },
    Break,
    Continue,
    /// `import`, `type` and the like that are kept out.
    Nothing,
}

pub struct Parser {
    tokens: Vec<Lexed>,
    at: usize,
    sites: u32,
}

const TYPES: [&str; 10] = [
    "float", "int", "bool", "string", "color", "label", "line", "box", "table", "array",
];

pub fn parse(tokens: Vec<Lexed>) -> Result<(Vec<Stmt>, u32), Problem> {
    let mut parser = Parser {
        tokens,
        at: 0,
        sites: 0,
    };
    let mut all = Vec::new();
    loop {
        parser.skip_newlines();
        if parser.peek() == &Token::End {
            break;
        }
        all.push(parser.statement()?);
    }
    Ok((all, parser.sites))
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.at.min(self.tokens.len() - 1)].token
    }

    fn peek_at(&self, ahead: usize) -> &Token {
        &self.tokens[(self.at + ahead).min(self.tokens.len() - 1)].token
    }

    fn line(&self) -> usize {
        self.tokens[self.at.min(self.tokens.len() - 1)].line
    }

    fn next(&mut self) -> Token {
        let token = self.peek().clone();
        self.at += 1;
        token
    }

    fn site(&mut self) -> u32 {
        self.sites += 1;
        self.sites
    }

    fn fail<T>(&self, message: impl Into<String>) -> Result<T, Problem> {
        Err(Problem {
            line: self.line(),
            message: message.into(),
        })
    }

    fn is_mark(&self, mark: &str) -> bool {
        matches!(self.peek(), Token::Mark(found) if *found == mark)
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(self.peek(), Token::Name(found) if found == word)
    }

    fn eat(&mut self, mark: &str) -> bool {
        let found = self.is_mark(mark);
        if found {
            self.at += 1;
        }
        found
    }

    fn expect(&mut self, mark: &str) -> Result<(), Problem> {
        if self.eat(mark) {
            Ok(())
        } else {
            self.fail(format!("Expected '{mark}'"))
        }
    }

    fn skip_newlines(&mut self) {
        while self.peek() == &Token::Newline {
            self.at += 1;
        }
    }

    fn name(&mut self) -> Result<String, Problem> {
        match self.next() {
            Token::Name(name) => Ok(name),
            _ => {
                self.at -= 1;
                self.fail("Expected a name")
            }
        }
    }

    /// A block: an indented run of statements, or one statement on the same line.
    fn block(&mut self) -> Result<Vec<Stmt>, Problem> {
        if self.peek() != &Token::Newline {
            return Ok(vec![self.statement()?]);
        }
        self.skip_newlines();
        if self.next() != Token::Indent {
            self.at -= 1;
            return self.fail("Expected an indented block");
        }
        let mut all = Vec::new();
        loop {
            self.skip_newlines();
            match self.peek() {
                Token::Dedent => {
                    self.at += 1;
                    break;
                }
                Token::End => break,
                _ => all.push(self.statement()?),
            }
        }
        Ok(all)
    }

    fn statement(&mut self) -> Result<Stmt, Problem> {
        let line = self.line();
        if let Token::Name(word) = self.peek().clone() {
            match word.as_str() {
                "break" => {
                    self.at += 1;
                    return Ok(Stmt::Break);
                }
                "continue" => {
                    self.at += 1;
                    return Ok(Stmt::Continue);
                }
                "import" | "type" | "export" | "method" | "enum" => {
                    if word == "export" || word == "method" {
                        self.at += 1;
                        return self.statement();
                    }
                    if word == "type" {
                        self.at += 1;
                        return self.type_def();
                    }
                    if word == "enum" {
                        self.at += 1;
                        return self.enum_def();
                    }
                    while !matches!(self.peek(), Token::Newline | Token::End) {
                        self.at += 1;
                    }
                    return Ok(Stmt::Nothing);
                }
                _ => {}
            }
            if let Some(found) = self.function()? {
                return Ok(found);
            }
        }
        // [a, b] = value
        if self.is_mark("[") {
            let start = self.at;
            if let Some(names) = self.tuple_names() {
                if self.eat("=") || self.eat(":=") {
                    let value = self.expression()?;
                    let site = self.site();
                    return Ok(Stmt::Declare {
                        names,
                        keep: Keep::Bar,
                        value,
                        site,
                        line,
                    });
                }
            }
            self.at = start;
        }
        let mut keep = Keep::Bar;
        let mut declared = false;
        if self.is_word("var") || self.is_word("varip") {
            self.at += 1;
            keep = Keep::Var;
            declared = true;
        }
        // A type qualifier before the type: `const string G = "x"`, `simple int n = 3`.
        while let Token::Name(word) = self.peek().clone() {
            let qualifier = matches!(word.as_str(), "const" | "simple" | "series");
            if !qualifier || !matches!(self.peek_at(1), Token::Name(_)) {
                break;
            }
            self.at += 1;
            declared = true;
        }
        // An optional type, perhaps `array<float>`, `map<string, float>`, `MyType`, or `float[]`.
        if let Token::Name(first) = self.peek().clone() {
            if (TYPES.contains(&first.as_str())
                || matches!(first.as_str(), "matrix" | "map" | "polyline" | "chart"))
                && self.peek_at(1) == &Token::Mark("<")
            {
                self.at += 2;
                let mut angle = 1;
                while angle > 0 && self.peek() != &Token::End {
                    if self.eat("<") {
                        angle += 1;
                    } else if self.eat(">") {
                        angle -= 1;
                    } else {
                        self.at += 1;
                    }
                }
                declared = true;
            } else if TYPES.contains(&first.as_str())
                && self.peek_at(1) == &Token::Mark("[")
                && self.peek_at(2) == &Token::Mark("]")
            {
                self.at += 3;
                declared = true;
            } else if matches!(first.as_str(), "zt" | "chart")
                && self.peek_at(1) == &Token::Mark(".")
                && matches!(self.peek_at(2), Token::Name(_))
                && matches!(self.peek_at(3), Token::Name(_))
                && matches!(
                    self.peek_at(4),
                    Token::Mark("=" | ":=" | "+=" | "-=" | "*=" | "/=" | "%=")
                )
            {
                // Dotted type annotation before variable name: `zt.position p = ...` or `chart.point p = ...`.
                self.at += 3;
                declared = true;
            } else if !matches!(
                first.as_str(),
                "for" | "if" | "else" | "while" | "switch" | "not" | "and" | "or"
            ) && matches!(self.peek_at(1), Token::Name(_))
                && matches!(
                    self.peek_at(2),
                    Token::Mark("=" | ":=" | "+=" | "-=" | "*=" | "/=" | "%=")
                )
            {
                // Builtin or user-defined type annotation before variable name: `MyType x = ...`.
                self.at += 1;
                declared = true;
            }
        }
        // Dotted field assignment: `obj.field := val` or `a.b.c += 1`.
        if !declared
            && matches!(self.peek(), Token::Name(_))
            && self.peek_at(1) == &Token::Mark(".")
        {
            let start = self.at;
            let mut path = Vec::new();
            if let Token::Name(first) = self.next() {
                path.push(first);
                while self.eat(".") {
                    if let Token::Name(seg) = self.next() {
                        path.push(seg);
                    } else {
                        path.clear();
                        break;
                    }
                }
            }
            let op = match self.peek() {
                Token::Mark(":=") => Some(":="),
                Token::Mark("+=") => Some("+"),
                Token::Mark("-=") => Some("-"),
                Token::Mark("*=") => Some("*"),
                Token::Mark("/=") => Some("/"),
                Token::Mark("%=") => Some("%"),
                _ => None,
            };
            if path.len() >= 2 {
                if let Some(op) = op {
                    self.at += 1;
                    let value = self.expression()?;
                    return Ok(Stmt::AssignField {
                        path,
                        op,
                        value,
                        line,
                    });
                }
            }
            self.at = start;
        }
        if let (Token::Name(name), Token::Mark(mark)) =
            (self.peek().clone(), self.peek_at(1).clone())
        {
            let op = match mark {
                "=" => Some("="),
                ":=" => Some(":="),
                "+=" => Some("+"),
                "-=" => Some("-"),
                "*=" => Some("*"),
                "/=" => Some("/"),
                "%=" => Some("%"),
                _ => None,
            };
            if let Some(op) = op {
                self.at += 2;
                let value = self.expression()?;
                if op == "=" {
                    let site = self.site();
                    return Ok(Stmt::Declare {
                        names: vec![name],
                        keep,
                        value,
                        site,
                        line,
                    });
                }
                return Ok(Stmt::Assign {
                    name,
                    op,
                    value,
                    line,
                });
            }
        }
        if declared {
            return self.fail("Expected a declaration");
        }
        Ok(Stmt::Expr(self.expression()?, line))
    }

    fn tuple_names(&mut self) -> Option<Vec<String>> {
        self.at += 1;
        let mut names = Vec::new();
        loop {
            match self.next() {
                Token::Name(name) => names.push(name),
                _ => return None,
            }
            if self.eat("]") {
                return Some(names);
            }
            if !self.eat(",") {
                return None;
            }
        }
    }

    /// `name(params) =>` and its body.
    fn function(&mut self) -> Result<Option<Stmt>, Problem> {
        let start = self.at;
        let Token::Name(name) = self.next() else {
            self.at = start;
            return Ok(None);
        };
        if !self.eat("(") {
            self.at = start;
            return Ok(None);
        }
        let mut params = Vec::new();
        let mut depth = 1;
        let mut scan = self.at;
        // Only a parenthesis followed by => makes a function.
        while scan < self.tokens.len() && depth > 0 {
            match &self.tokens[scan].token {
                Token::Mark("(") => depth += 1,
                Token::Mark(")") => depth -= 1,
                Token::Newline | Token::End => break,
                _ => {}
            }
            scan += 1;
        }
        if depth != 0 || self.tokens.get(scan).map(|one| &one.token) != Some(&Token::Mark("=>")) {
            self.at = start;
            return Ok(None);
        }
        while !self.eat(")") {
            // Skip optional qualifier (`simple`/`series`/`const`) and type (`float`, `array<float>`, `MyType`).
            while let Token::Name(first) = self.peek().clone() {
                if matches!(first.as_str(), "simple" | "series" | "const") {
                    self.at += 1;
                    continue;
                }
                if self.peek_at(1) == &Token::Mark("<") {
                    self.at += 2;
                    let mut angle = 1;
                    while angle > 0 && self.peek() != &Token::End {
                        if self.eat("<") {
                            angle += 1;
                        } else if self.eat(">") {
                            angle -= 1;
                        } else {
                            self.at += 1;
                        }
                    }
                    continue;
                }
                if self.peek_at(1) == &Token::Mark("[") && self.peek_at(2) == &Token::Mark("]") {
                    self.at += 3;
                    continue;
                }
                if matches!(self.peek_at(1), Token::Name(_)) {
                    self.at += 1;
                    continue;
                }
                break;
            }
            let param = self.name()?;
            let usual = if self.eat("=") {
                Some(self.ternary()?)
            } else {
                None
            };
            params.push((param, usual));
            self.eat(",");
        }
        self.expect("=>")?;
        let body = self.block()?;
        Ok(Some(Stmt::Function { name, params, body }))
    }

    fn type_def(&mut self) -> Result<Stmt, Problem> {
        let name = self.name()?;
        let mut fields = Vec::new();
        self.skip_newlines();
        if self.peek() == &Token::Indent {
            self.at += 1;
            loop {
                self.skip_newlines();
                match self.peek() {
                    Token::Dedent => {
                        self.at += 1;
                        break;
                    }
                    Token::End => break,
                    _ => {
                        // Skip optional field type annotation (`float`, `array<float>`, `MyType`, `chart.point`).
                        while let Token::Name(_) = self.peek() {
                            if self.peek_at(1) == &Token::Mark("<") {
                                self.at += 2;
                                let mut angle = 1;
                                while angle > 0 && self.peek() != &Token::End {
                                    if self.eat("<") {
                                        angle += 1;
                                    } else if self.eat(">") {
                                        angle -= 1;
                                    } else {
                                        self.at += 1;
                                    }
                                }
                                continue;
                            }
                            if self.peek_at(1) == &Token::Mark(".")
                                && matches!(self.peek_at(2), Token::Name(_))
                                && matches!(self.peek_at(3), Token::Name(_))
                            {
                                self.at += 3;
                                continue;
                            }
                            if matches!(self.peek_at(1), Token::Name(_)) {
                                self.at += 1;
                                continue;
                            }
                            break;
                        }
                        let field = self.name()?;
                        let default = if self.eat("=") {
                            Some(self.expression()?)
                        } else {
                            None
                        };
                        fields.push((field, default));
                    }
                }
            }
        }
        Ok(Stmt::TypeDef { name, fields })
    }

    fn enum_def(&mut self) -> Result<Stmt, Problem> {
        let name = self.name()?;
        let mut members = Vec::new();
        self.skip_newlines();
        if self.peek() == &Token::Indent {
            self.at += 1;
            loop {
                self.skip_newlines();
                match self.peek() {
                    Token::Dedent => {
                        self.at += 1;
                        break;
                    }
                    Token::End => break,
                    _ => {
                        let member = self.name()?;
                        let title = if self.eat("=") {
                            match self.next() {
                                Token::Text(s) => Some(s),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        members.push((member, title));
                    }
                }
            }
        }
        Ok(Stmt::EnumDef { name, members })
    }

    pub fn expression(&mut self) -> Result<Expr, Problem> {
        if self.is_word("if") {
            return self.if_expr();
        }
        if self.is_word("switch") {
            return self.switch_expr();
        }
        if self.is_word("for") {
            return self.for_expr();
        }
        if self.is_word("while") {
            self.at += 1;
            let test = Box::new(self.expression()?);
            let body = self.block()?;
            return Ok(Expr::While { test, body });
        }
        self.ternary()
    }

    fn if_expr(&mut self) -> Result<Expr, Problem> {
        self.at += 1;
        let mut branches = vec![(self.ternary()?, self.block()?)];
        let mut otherwise = None;
        loop {
            let save = self.at;
            self.skip_newlines();
            if !self.is_word("else") {
                self.at = save;
                break;
            }
            self.at += 1;
            if self.is_word("if") {
                self.at += 1;
                branches.push((self.ternary()?, self.block()?));
            } else {
                otherwise = Some(self.block()?);
                break;
            }
        }
        Ok(Expr::If {
            branches,
            otherwise,
        })
    }

    fn switch_expr(&mut self) -> Result<Expr, Problem> {
        self.at += 1;
        let subject = match self.peek() {
            Token::Newline => None,
            _ => Some(Box::new(self.ternary()?)),
        };
        self.skip_newlines();
        if self.next() != Token::Indent {
            return self.fail("Expected the cases of switch");
        }
        let mut cases = Vec::new();
        loop {
            self.skip_newlines();
            if matches!(self.peek(), Token::Dedent | Token::End) {
                self.at += 1;
                break;
            }
            let test = if self.is_mark("=>") {
                None
            } else {
                Some(self.ternary()?)
            };
            self.expect("=>")?;
            cases.push((test, self.block()?));
        }
        Ok(Expr::Switch { subject, cases })
    }

    fn for_expr(&mut self) -> Result<Expr, Problem> {
        self.at += 1;
        if self.is_mark("[") {
            let names = self.tuple_names().ok_or_else(|| Problem {
                line: self.line(),
                message: "Expected names".into(),
            })?;
            if !self.is_word("in") {
                return self.fail("Expected 'in'");
            }
            self.at += 1;
            let list = Box::new(self.ternary()?);
            let body = self.block()?;
            return Ok(Expr::ForIn { names, list, body });
        }
        let name = self.name()?;
        if self.is_word("in") {
            self.at += 1;
            let list = Box::new(self.ternary()?);
            let body = self.block()?;
            return Ok(Expr::ForIn {
                names: vec![name],
                list,
                body,
            });
        }
        self.expect("=")?;
        let from = Box::new(self.ternary()?);
        if !self.is_word("to") {
            return self.fail("Expected 'to'");
        }
        self.at += 1;
        let to = Box::new(self.ternary()?);
        let step = if self.is_word("by") {
            self.at += 1;
            Some(Box::new(self.ternary()?))
        } else {
            None
        };
        let body = self.block()?;
        Ok(Expr::For {
            name,
            from,
            to,
            step,
            body,
        })
    }

    fn ternary(&mut self) -> Result<Expr, Problem> {
        let test = self.binary(0)?;
        if self.eat("?") {
            let yes = self.ternary()?;
            self.expect(":")?;
            let no = self.ternary()?;
            return Ok(Expr::Choose(Box::new(test), Box::new(yes), Box::new(no)));
        }
        Ok(test)
    }

    fn operator(&self) -> Option<(&'static str, u8)> {
        let found = match self.peek() {
            Token::Name(word) if word == "or" => ("or", 1),
            Token::Name(word) if word == "and" => ("and", 2),
            Token::Mark(mark) => match *mark {
                "==" | "!=" => (*mark, 3),
                "<" | ">" | "<=" | ">=" => (*mark, 4),
                "+" | "-" => (*mark, 5),
                "*" | "/" | "%" => (*mark, 6),
                _ => return None,
            },
            _ => return None,
        };
        Some(found)
    }

    fn binary(&mut self, least: u8) -> Result<Expr, Problem> {
        let mut left = self.unary()?;
        while let Some((op, level)) = self.operator() {
            if level <= least {
                break;
            }
            self.at += 1;
            let right = self.binary(level)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, Problem> {
        if self.eat("-") {
            return Ok(Expr::Unary("-", Box::new(self.unary()?)));
        }
        if self.eat("+") {
            return self.unary();
        }
        if self.is_word("not") {
            self.at += 1;
            return Ok(Expr::Unary("not", Box::new(self.unary()?)));
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Expr, Problem> {
        let mut value = self.primary()?;
        loop {
            if self.is_mark("(") {
                let name = match &value {
                    Expr::Name(name) => name.clone(),
                    _ => return self.fail("Only names can be called"),
                };
                self.at += 1;
                let args = self.arguments()?;
                let site = self.site();
                value = Expr::Call { name, args, site };
            } else if self.is_mark("[") {
                self.at += 1;
                let back = self.expression()?;
                self.expect("]")?;
                let site = self.site();
                value = Expr::Back {
                    value: Box::new(value),
                    back: Box::new(back),
                    site,
                };
            } else if self.is_mark(".") {
                self.at += 1;
                let member = self.name()?;
                value = match value {
                    Expr::Name(base) => Expr::Name(format!("{base}.{member}")),
                    // A method on a value: `x.f(a)` is `f(x, a)`, or field access `x.field`.
                    other => {
                        if self.eat("(") {
                            let mut args = vec![(None, other)];
                            args.extend(self.arguments()?);
                            let site = self.site();
                            Expr::Call {
                                name: format!(".{member}"),
                                args,
                                site,
                            }
                        } else {
                            Expr::Field(Box::new(other), member)
                        }
                    }
                };
            } else if self.is_mark("<")
                && matches!(&value, Expr::Name(name) if name.starts_with("array.new") || name.starts_with("map.new") || name.starts_with("matrix.new"))
            {
                // array.new<float>(...), map.new<string, float>(...), matrix.new<float>(...)
                self.at += 1;
                let mut angle = 1;
                while angle > 0 && self.peek() != &Token::End {
                    if self.eat("<") {
                        angle += 1;
                    } else if self.eat(">") {
                        angle -= 1;
                    } else {
                        self.at += 1;
                    }
                }
            } else {
                return Ok(value);
            }
        }
    }

    fn arguments(&mut self) -> Result<Vec<(Option<String>, Expr)>, Problem> {
        let mut args = Vec::new();
        while !self.eat(")") {
            let named = match (self.peek().clone(), self.peek_at(1).clone()) {
                (Token::Name(name), Token::Mark("=")) => {
                    self.at += 2;
                    Some(name)
                }
                _ => None,
            };
            args.push((named, self.expression()?));
            if !self.eat(",") {
                self.expect(")")?;
                break;
            }
        }
        Ok(args)
    }

    fn primary(&mut self) -> Result<Expr, Problem> {
        match self.next() {
            Token::Number(value) => Ok(Expr::Number(value)),
            Token::Text(text) => Ok(Expr::Text(text)),
            Token::Colour(value) => Ok(Expr::Colour(value)),
            Token::Name(word) => Ok(match word.as_str() {
                "true" => Expr::Bool(true),
                "false" => Expr::Bool(false),
                "na" if !self.is_mark("(") => Expr::Na,
                _ => Expr::Name(word),
            }),
            Token::Mark("(") => {
                let value = self.expression()?;
                self.expect(")")?;
                Ok(value)
            }
            Token::Mark("[") => {
                let mut all = Vec::new();
                while !self.eat("]") {
                    all.push(self.expression()?);
                    if !self.eat(",") {
                        self.expect("]")?;
                        break;
                    }
                }
                Ok(Expr::List(all))
            }
            other => {
                self.at -= 1;
                self.fail(format!("Unexpected {}", describe(&other)))
            }
        }
    }
}

fn describe(token: &Token) -> String {
    match token {
        Token::Mark(mark) => format!("'{mark}'"),
        Token::Newline => "end of line".into(),
        Token::Indent => "indentation".into(),
        Token::Dedent => "end of block".into(),
        Token::End => "end of script".into(),
        Token::Name(name) => format!("'{name}'"),
        _ => "value".into(),
    }
}
