//! Pine v1–v4 (and scripts without a version) brought to v5 words, following TradingView's
//! v4→v5 conversion rules, plus the removed `transp` argument and `when =`. Edits never add
//! or remove line breaks, so problems keep the author's line numbers.
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Id,
    Num,
    Str,
    Colour,
    Op,
    Line,
    Comment,
}

#[derive(Clone)]
struct Token {
    kind: Kind,
    text: String,
    start: usize,
    end: usize,
}

struct Edit {
    start: usize,
    end: usize,
    text: String,
}

#[derive(Clone)]
struct Arg {
    name: Option<String>,
    /// The value's span, trimmed.
    start: usize,
    end: usize,
    /// The tokens of the whole argument.
    first: usize,
    last: usize,
}

struct Call {
    /// The token of the callee's last name.
    name: usize,
    open: usize,
    close: usize,
    args: Vec<Arg>,
    commas: Vec<usize>,
}

const TWO_CHAR_OPS: [&str; 11] = [
    "==", "!=", "<=", ">=", ":=", "=>", "+=", "-=", "*=", "/=", "%=",
];

fn tokenize(source: &[char]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut at = 0;
    let text = |from: usize, to: usize| source[from..to].iter().collect::<String>();
    while at < source.len() {
        let c = source[at];
        let start = at;
        let kind = if c == '\n' {
            at += 1;
            Kind::Line
        } else if c == ' ' || c == '\t' || c == '\r' || c == '\u{feff}' {
            at += 1;
            continue;
        } else if c == '/' && source.get(at + 1) == Some(&'/') {
            while at < source.len() && source[at] != '\n' {
                at += 1;
            }
            Kind::Comment
        } else if c.is_ascii_alphabetic() || c == '_' {
            while at < source.len() && (source[at].is_ascii_alphanumeric() || source[at] == '_') {
                at += 1;
            }
            Kind::Id
        } else if c.is_ascii_digit()
            || (c == '.' && source.get(at + 1).is_some_and(char::is_ascii_digit))
        {
            while at < source.len() && (source[at].is_ascii_digit() || source[at] == '.') {
                at += 1;
            }
            let exponent = source.get(at).is_some_and(|c| *c == 'e' || *c == 'E');
            if exponent
                && source
                    .get(at + 1)
                    .is_some_and(|c| c.is_ascii_digit() || *c == '+' || *c == '-')
            {
                at += 2;
                while at < source.len() && source[at].is_ascii_digit() {
                    at += 1;
                }
            }
            Kind::Num
        } else if c == '"' || c == '\'' {
            at += 1;
            while at < source.len() && source[at] != c && source[at] != '\n' {
                at += if source[at] == '\\' { 2 } else { 1 };
            }
            at = (at + 1).min(source.len());
            Kind::Str
        } else if c == '#' {
            at += 1;
            while at < source.len() && source[at].is_ascii_hexdigit() {
                at += 1;
            }
            Kind::Colour
        } else {
            let two = text(at, (at + 2).min(source.len()));
            at += if TWO_CHAR_OPS.contains(&two.as_str()) {
                2
            } else {
                1
            };
            Kind::Op
        };
        tokens.push(Token {
            kind,
            text: text(start, at),
            start,
            end: at,
        });
    }
    tokens
}

const TA: &str = "alma atr barssince bb bbw cci change cmo cog correlation cross crossover crossunder \
cum dev dmi ema falling highest highestbars hma kc kcw linreg lowest lowestbars macd median mfi mode \
mom percentile_linear_interpolation percentile_nearest_rank percentrank pivothigh pivotlow range \
rising rma roc rsi sar sma stdev stoch supertrend swma tr tsi valuewhen variance vwap vwma wma wpr";
const MATH: &str = "abs acos asin atan avg ceil cos exp floor log log10 max min pow random round \
sign sin sqrt sum tan todegrees toradians";

fn function_rename(name: &str) -> Option<&'static str> {
    Some(match name {
        "study" => "indicator",
        "security" => "request.security",
        "financial" => "request.financial",
        "splits" => "request.splits",
        "dividends" => "request.dividends",
        "earnings" => "request.earnings",
        "quandl" => "request.quandl",
        "tostring" => "str.tostring",
        "tonumber" => "str.tonumber",
        "heikinashi" => "ticker.heikinashi",
        "renko" => "ticker.renko",
        "linebreak" => "ticker.linebreak",
        "kagi" => "ticker.kagi",
        "pointfigure" => "ticker.pointfigure",
        "color" => "color.new",
        _ => return None,
    })
}

fn variable_rename(name: &str) -> Option<&'static str> {
    Some(match name {
        "tr" => "ta.tr",
        "obv" => "ta.obv",
        "accdist" => "ta.accdist",
        "iii" => "ta.iii",
        "nvi" => "ta.nvi",
        "pvi" => "ta.pvi",
        "pvt" => "ta.pvt",
        "wad" => "ta.wad",
        "wvad" => "ta.wvad",
        "vwap" => "ta.vwap",
        "period" => "timeframe.period",
        "interval" => "timeframe.multiplier",
        "isintraday" => "timeframe.isintraday",
        "isdaily" => "timeframe.isdaily",
        "isweekly" => "timeframe.isweekly",
        "ismonthly" => "timeframe.ismonthly",
        "isdwm" => "timeframe.isdwm",
        "isminutes" => "timeframe.isminutes",
        "isseconds" => "timeframe.isseconds",
        "tickerid" => "syminfo.tickerid",
        "ticker" => "syminfo.ticker",
        _ => return None,
    })
}

fn member_rename(member: &str) -> Option<&'static str> {
    Some(match member {
        "label.style_labeldown" => "label.style_label_down",
        "label.style_labelup" => "label.style_label_up",
        "input.integer" => "input.int",
        "input.resolution" => "input.timeframe",
        _ => return None,
    })
}

/// Bare v1/v2 constants, used only as values.
fn v2_value(name: &str) -> Option<String> {
    const COLOURS: &str = "aqua black blue fuchsia gray green lime maroon navy olive orange \
purple red silver teal white yellow";
    if COLOURS.split(' ').any(|one| one == name) {
        return Some(format!("color.{name}"));
    }
    Some(
        match name {
            "n" => "bar_index",
            "line" => "plot.style_line",
            "stepline" => "plot.style_stepline",
            "histogram" => "plot.style_histogram",
            "cross" => "plot.style_cross",
            "area" => "plot.style_area",
            "columns" => "plot.style_columns",
            "circles" => "plot.style_circles",
            "solid" => "hline.style_solid",
            "dotted" => "hline.style_dotted",
            "dashed" => "hline.style_dashed",
            _ => return None,
        }
        .to_string(),
    )
}

fn input_type(word: &str) -> Option<&'static str> {
    Some(match word {
        "integer" | "int" => "int",
        "float" => "float",
        "bool" => "bool",
        "string" => "string",
        "source" => "source",
        "resolution" => "timeframe",
        "symbol" => "symbol",
        "session" => "session",
        "color" => "color",
        "time" => "time",
        "price" => "price",
        _ => return None,
    })
}

/// Where the colour argument of a function that took `transp` sits: its place among the
/// unnamed arguments, and its name.
fn transp_colours(name: &str) -> &'static [(usize, &'static str)] {
    match name {
        "plot" => &[(2, "color")],
        "plotshape" | "plotchar" => &[(4, "color")],
        "plotcandle" | "plotbar" => &[(5, "color")],
        "bgcolor" | "barcolor" => &[(0, "color")],
        "fill" => &[(2, "color")],
        "plotarrow" => &[(2, "colorup"), (3, "colordown")],
        _ => &[],
    }
}

/// v4's transparency of colours given without one.
fn legacy_default_transp(name: &str) -> Option<u32> {
    matches!(name, "bgcolor" | "fill").then_some(90)
}

const VALUE_BEFORE: [&str; 11] = ["=", ",", "(", "?", ":", "[", "and", "or", "not", "==", "!="];
const VALUE_AFTER: [&str; 10] = [",", ")", ":", "?", "]", "\n", "and", "or", "==", "!="];

/// The `//@version=N` the script declares.
pub fn declared_version(source: &str) -> Option<u32> {
    source.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix("//")?.trim_start();
        let rest = rest
            .strip_prefix("@version")?
            .trim_start()
            .strip_prefix('=')?;
        let digits: String = rest
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    })
}

/// The v1–v4 version a script is written in: declared, or 1 for a versionless `study` or
/// `strategy` that uses no v5 namespace.
pub fn legacy_version(source: &str) -> Option<u32> {
    if let Some(declared) = declared_version(source) {
        return (declared < 5).then_some(declared);
    }
    let code: String = source
        .lines()
        .map(|line| line.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let tokens = tokenize(&code.chars().collect::<Vec<_>>());
    let called = |name: &str| {
        tokens
            .windows(2)
            .any(|pair| pair[0].text == name && pair[1].text == "(")
    };
    let spaced = tokens.windows(2).any(|pair| {
        matches!(pair[0].text.as_str(), "ta" | "math" | "request" | "str") && pair[1].text == "."
    });
    if called("indicator") || called("library") || spaced {
        return None;
    }
    (called("study") || called("strategy")).then_some(1)
}

fn parse_calls(tokens: &[Token]) -> Vec<Call> {
    let mut calls = Vec::new();
    let mut stack: Vec<Option<Call>> = Vec::new();
    let push_arg = |call: &mut Call, from: usize, to: isize| {
        if (from as isize) > to {
            return;
        }
        let to = to as usize;
        let mut value_from = from;
        while value_from <= to && tokens[value_from].kind == Kind::Line {
            value_from += 1;
        }
        let mut name = None;
        if tokens.get(value_from).is_some_and(|t| t.kind == Kind::Id)
            && tokens
                .get(value_from + 1)
                .is_some_and(|t| t.kind == Kind::Op && t.text == "=")
            && value_from + 1 < to
        {
            name = Some(tokens[value_from].text.clone());
            value_from += 2;
        }
        let mut value_to = to;
        while value_to > value_from && tokens[value_to].kind == Kind::Line {
            value_to -= 1;
        }
        while value_from < value_to && tokens[value_from].kind == Kind::Line {
            value_from += 1;
        }
        if value_from > value_to || value_from >= tokens.len() {
            return;
        }
        call.args.push(Arg {
            name,
            start: tokens[value_from].start,
            end: tokens[value_to].end,
            first: from,
            last: to,
        });
    };
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != Kind::Op {
            continue;
        }
        match token.text.as_str() {
            "(" | "[" => {
                let previous = index.checked_sub(1).map(|at| &tokens[at]);
                let keyword = ["if", "for", "while", "and", "or", "not", "switch"];
                let is_call = token.text == "("
                    && previous
                        .is_some_and(|p| p.kind == Kind::Id && !keyword.contains(&p.text.as_str()));
                stack.push(is_call.then(|| Call {
                    name: index - 1,
                    open: index,
                    close: 0,
                    args: Vec::new(),
                    commas: Vec::new(),
                }));
            }
            ")" | "]" => {
                if let Some(Some(mut call)) = stack.pop() {
                    call.close = index;
                    let from = call.commas.last().map_or(call.open + 1, |c| c + 1);
                    push_arg(&mut call, from, index as isize - 1);
                    calls.push(call);
                }
            }
            "," => {
                if let Some(Some(call)) = stack.last_mut() {
                    let from = call.commas.last().map_or(call.open + 1, |c| c + 1);
                    push_arg(call, from, index as isize - 1);
                    call.commas.push(index);
                }
            }
            _ => {}
        }
    }
    calls
}

/// Names the script declares: variables, functions, their parameters, tuple items.
fn declared_names(tokens: &[Token]) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index + 1);
        let previous = index.checked_sub(1).map(|at| &tokens[at]);
        if token.kind == Kind::Op {
            match token.text.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                _ => {}
            }
            if token.text == "=>" && previous.is_some_and(|p| p.text == ")") {
                let mut open = index - 1;
                let mut level = 0i32;
                loop {
                    match tokens[open].text.as_str() {
                        ")" => level += 1,
                        "(" => level -= 1,
                        _ => {}
                    }
                    if level == 0 || open == 0 {
                        break;
                    }
                    open -= 1;
                }
                if open > 0 && tokens[open - 1].kind == Kind::Id {
                    names.insert(tokens[open - 1].text.clone());
                }
                for param in open + 1..index.saturating_sub(1) {
                    let after = &tokens[param + 1].text;
                    if tokens[param].kind == Kind::Id && (after == "," || after == ")") {
                        names.insert(tokens[param].text.clone());
                    }
                }
            }
            if (token.text == "=" || token.text == ":=") && previous.is_some_and(|p| p.text == "]")
            {
                let mut item = index.saturating_sub(2);
                while item > 0 && tokens[item].text != "[" {
                    if tokens[item].kind == Kind::Id {
                        names.insert(tokens[item].text.clone());
                    }
                    item -= 1;
                }
            }
            continue;
        }
        let assigned =
            next.is_some_and(|n| n.kind == Kind::Op && (n.text == "=" || n.text == ":="));
        if token.kind == Kind::Id
            && depth == 0
            && assigned
            && previous.is_none_or(|p| p.text != ".")
        {
            names.insert(token.text.clone());
        }
    }
    names
}

fn colour_aware(text: &str) -> bool {
    text.contains("color.new") || text.contains("color.rgb") || {
        let hex = text.trim_start_matches('#');
        text.starts_with('#') && hex.len() == 8 && hex.chars().all(|c| c.is_ascii_hexdigit())
    }
}

fn infer_input_type(defval: &str) -> Option<&'static str> {
    let value = defval.trim();
    let number = |text: &str| text.parse::<f64>().is_ok();
    if value.starts_with('"') || value.starts_with('\'') {
        Some("string")
    } else if value == "true" || value == "false" {
        Some("bool")
    } else if value.starts_with('#') || value.starts_with("color.") {
        Some("color")
    } else if [
        "open", "high", "low", "close", "volume", "hl2", "hlc3", "ohlc4", "hlcc4",
    ]
    .contains(&value)
    {
        Some("source")
    } else if value
        .trim_start_matches('-')
        .chars()
        .all(|c| c.is_ascii_digit())
        && !value.is_empty()
    {
        Some("int")
    } else if number(value) {
        Some("float")
    } else {
        None
    }
}

/// Whether the name at `index` sits directly inside a call's parentheses.
fn inside_call(tokens: &[Token], index: usize) -> bool {
    let mut level = 0;
    for cursor in (0..index).rev() {
        match tokens[cursor].text.as_str() {
            ")" | "]" => level += 1,
            "(" | "[" if level == 0 => return tokens[cursor].text == "(",
            "(" | "[" => level -= 1,
            _ => {}
        }
    }
    false
}

/// Shared read-only source, token, and version context for `upgrade` rewrites.
struct UpgradeCtx<'a> {
    chars: &'a [char],
    tokens: &'a [Token],
    detected: Option<u32>,
    legacy: Option<u32>,
    declared: &'a HashSet<String>,
}

impl UpgradeCtx<'_> {
    /// Slices the original source characters between `from` and `to`.
    fn text(&self, from: usize, to: usize) -> String {
        self.chars[from..to].iter().collect()
    }

    /// Creates a removal edit that preserves line breaks.
    fn blank(&self, from: usize, to: usize) -> Edit {
        // Removed text keeps its line breaks.
        let kept: String = self.chars[from..to]
            .iter()
            .filter(|c| **c == '\n')
            .collect();
        Edit {
            start: from,
            end: to,
            text: kept,
        }
    }

    /// Removes the argument at index `at` (and its adjacent comma) from `call`.
    fn remove_arg(
        &self,
        call: &Call,
        at: usize,
        edits: &mut Vec<Edit>,
        removed: &mut HashSet<usize>,
    ) {
        let arg = &call.args[at];
        let comma = match at {
            0 => call.commas.first(),
            _ => call.commas.get(at - 1),
        };
        let (from, to) = match comma {
            None => (self.tokens[arg.first].start, self.tokens[arg.last].end),
            Some(&comma) if at > 0 => (self.tokens[comma].start, self.tokens[arg.last].end),
            Some(&comma) => (self.tokens[arg.first].start, self.tokens[comma].end),
        };
        edits.push(self.blank(from, to));
        removed.insert(arg.first);
    }

    /// Builds the dotted callee name for `call`.
    fn callee(&self, call: &Call) -> String {
        let mut parts = vec![self.tokens[call.name].text.clone()];
        let mut index = call.name;
        while index >= 2
            && self.tokens[index - 1].text == "."
            && self.tokens[index - 2].kind == Kind::Id
        {
            parts.insert(0, self.tokens[index - 2].text.clone());
            index -= 2;
        }
        parts.join(".")
    }
}

/// The script in v5 words, and the v4 names renamed (for a note); `tolerant` also renames
/// v4 names inside a v5 or v6 script, which TradingView would reject.
pub fn upgrade(source: &str, tolerant: bool) -> (String, Vec<String>) {
    let chars: Vec<char> = source.chars().collect();
    let declared_version = declared_version(source);
    let tolerant = tolerant && declared_version.is_none_or(|v| v >= 5);
    let detected = legacy_version(source);
    let legacy = detected.or(tolerant.then_some(4));
    let mut renamed = BTreeSet::new();
    let tokens: Vec<Token> = tokenize(&chars)
        .into_iter()
        .filter(|t| t.kind != Kind::Comment)
        .collect();
    let calls = parse_calls(&tokens);
    let by_name: HashMap<usize, usize> = calls
        .iter()
        .enumerate()
        .map(|(at, c)| (c.name, at))
        .collect();
    let declared = match legacy {
        Some(_) => declared_names(&tokens),
        None => HashSet::new(),
    };
    let mut edits: Vec<Edit> = Vec::new();
    let mut removed = HashSet::new();
    let ctx = UpgradeCtx {
        chars: &chars,
        tokens: &tokens,
        detected,
        legacy,
        declared: &declared,
    };
    for call in &calls {
        let name = ctx.callee(call);
        let bare = call.name == 0 || tokens[call.name - 1].text != ".";
        if bare {
            rewrite_call_transp(call, &name, &ctx, &mut edits, &mut removed);
        }
        if ctx.legacy.is_none() || !bare {
            continue;
        }
        rewrite_legacy_call(call, &name, &ctx, &mut edits, &mut removed, &mut renamed);
    }
    if let Some(legacy) = legacy {
        rewrite_legacy_identifiers(legacy, &by_name, &ctx, &mut edits, &mut renamed);
    }
    let output = apply(&chars, edits);
    // v5 still took `when =`; the renamed script runs with it rewritten.
    let output = match declared_version.is_none_or(|v| v <= 5) {
        true => rewrite_when(&output),
        false => output,
    };
    (output, renamed.into_iter().collect())
}

/// Folds legacy `transp` arguments (or v4 default transparency) into `color.new(...)`.
fn rewrite_call_transp(
    call: &Call,
    name: &str,
    ctx: &UpgradeCtx<'_>,
    edits: &mut Vec<Edit>,
    removed: &mut HashSet<usize>,
) {
    // `transp` went in v5: it goes into the colour, as TradingView's converter does.
    let transp_at = call
        .args
        .iter()
        .position(|a| a.name.as_deref() == Some("transp"));
    let colours = transp_colours(name);
    let default = ctx.detected.and(legacy_default_transp(name));
    if !colours.is_empty() && (transp_at.is_some() || default.is_some()) {
        let transp = match transp_at {
            Some(at) => ctx.text(call.args[at].start, call.args[at].end),
            None => default.unwrap_or(0).to_string(),
        };
        for &(place, named) in colours {
            let unnamed: Vec<&Arg> = call.args.iter().filter(|a| a.name.is_none()).collect();
            let target = call
                .args
                .iter()
                .find(|a| a.name.as_deref() == Some(named))
                .or_else(|| unnamed.get(place).copied());
            let Some(target) = target else {
                continue;
            };
            if transp_at.is_none() && colour_aware(&ctx.text(target.start, target.end)) {
                continue;
            }
            edits.push(Edit {
                start: target.start,
                end: target.start,
                text: "color.new(".into(),
            });
            edits.push(Edit {
                start: target.end,
                end: target.end,
                text: format!(", {transp})"),
            });
        }
        if let Some(at) = transp_at {
            ctx.remove_arg(call, at, edits, removed);
        }
    }
}

/// Rewrites legacy `input(...)`, `resolution` / `resolution_gaps` argument names, and `iff(...)`.
fn rewrite_legacy_call(
    call: &Call,
    name: &str,
    ctx: &UpgradeCtx<'_>,
    edits: &mut Vec<Edit>,
    removed: &mut HashSet<usize>,
    renamed: &mut BTreeSet<String>,
) {
    if name == "input" {
        let type_at = call
            .args
            .iter()
            .position(|a| a.name.as_deref() == Some("type"));
        let kind = match type_at {
            Some(at) => {
                let value = ctx.text(call.args[at].start, call.args[at].end);
                let kind = input_type(value.trim_start_matches("input."));
                if kind.is_some() {
                    ctx.remove_arg(call, at, edits, removed);
                }
                kind
            }
            None => {
                let defval = call
                    .args
                    .iter()
                    .find(|a| a.name.as_deref() == Some("defval"));
                let defval = defval.or_else(|| call.args.iter().find(|a| a.name.is_none()));
                defval.and_then(|a| infer_input_type(&ctx.text(a.start, a.end)))
            }
        };
        if let Some(kind) = kind {
            let token = &ctx.tokens[call.name];
            edits.push(Edit {
                start: token.start,
                end: token.end,
                text: format!("input.{kind}"),
            });
            renamed.insert("input".to_string());
        }
        return;
    }
    for arg in &call.args {
        if removed.contains(&arg.first) || arg.name.is_none() {
            continue;
        }
        let token = &ctx.tokens[arg.first];
        let renamed_arg = match (arg.name.as_deref(), name) {
            (Some("resolution"), "study" | "security" | "indicator") => Some("timeframe"),
            (Some("resolution_gaps"), "study") => Some("timeframe_gaps"),
            _ => None,
        };
        if let Some(word) = renamed_arg {
            edits.push(Edit {
                start: token.start,
                end: token.end,
                text: word.into(),
            });
        }
    }
    if name == "iff"
        && call.args.len() == 3
        && !ctx.declared.contains("iff")
        && call.commas.len() >= 2
    {
        let token = &ctx.tokens[call.name];
        edits.push(Edit {
            start: token.start,
            end: token.end,
            text: String::new(),
        });
        let (first, second) = (&ctx.tokens[call.commas[0]], &ctx.tokens[call.commas[1]]);
        edits.push(Edit {
            start: first.start,
            end: first.end,
            text: " ?".into(),
        });
        edits.push(Edit {
            start: second.start,
            end: second.end,
            text: " :".into(),
        });
    }
}

/// Renames legacy v2/v4 member expressions, built-in function calls, and built-in variables.
fn rewrite_legacy_identifiers(
    legacy: u32,
    by_name: &HashMap<usize, usize>,
    ctx: &UpgradeCtx<'_>,
    edits: &mut Vec<Edit>,
    renamed: &mut BTreeSet<String>,
) {
    let ta: HashSet<&str> = TA.split_whitespace().collect();
    let math: HashSet<&str> = MATH.split_whitespace().collect();
    for (index, token) in ctx.tokens.iter().enumerate() {
        if token.kind != Kind::Id || ctx.declared.contains(&token.text) {
            continue;
        }
        let previous = index.checked_sub(1).map(|at| ctx.tokens[at].text.as_str());
        let next = ctx.tokens.get(index + 1).map(|t| t.text.as_str());
        if previous == Some(".") {
            continue;
        }
        if next == Some(".") {
            let Some(field) = ctx.tokens.get(index + 2) else {
                continue;
            };
            let member = format!("{}.{}", token.text, field.text);
            if let Some(word) = member_rename(&member) {
                edits.push(Edit {
                    start: token.start,
                    end: field.end,
                    text: word.into(),
                });
                renamed.insert(member);
            }
            continue;
        }
        let is_call = by_name.contains_key(&index);
        if next == Some("=") && !is_call && inside_call(ctx.tokens, index) {
            continue;
        }
        let word = if is_call {
            let name = token.text.as_str();
            if ta.contains(name) {
                Some(format!("ta.{name}"))
            } else if math.contains(name) {
                Some(format!("math.{name}"))
            } else if name == "input" || (name == "color" && legacy > 2) {
                None
            } else {
                function_rename(name).map(str::to_string)
            }
        } else {
            let value_place = VALUE_BEFORE.contains(&previous.unwrap_or(""))
                && VALUE_AFTER.contains(&next.unwrap_or("\n"));
            variable_rename(&token.text)
                .map(str::to_string)
                .or_else(|| {
                    (legacy <= 2 && value_place)
                        .then(|| v2_value(&token.text))
                        .flatten()
                })
        };
        if let Some(word) = word {
            edits.push(Edit {
                start: token.start,
                end: token.end,
                text: word,
            });
            renamed.insert(token.text.clone());
        }
    }
}

const WHEN_FUNCTIONS: [&str; 7] = [
    "entry",
    "order",
    "exit",
    "close",
    "close_all",
    "cancel",
    "cancel_all",
];

/// `strategy.entry(..., when = cond)` becomes `(cond) ? strategy.entry(...) : na`, which skips
/// the call where `cond` is false as `when` did. A condition over several lines is joined
/// while the removed argument keeps its line breaks.
pub fn rewrite_when(source: &str) -> String {
    if !source.contains("when") {
        return source.to_string();
    }
    let chars: Vec<char> = source.chars().collect();
    let tokens: Vec<Token> = tokenize(&chars)
        .into_iter()
        .filter(|t| t.kind != Kind::Comment)
        .collect();
    let mut edits = Vec::new();
    for call in parse_calls(&tokens) {
        if call.name < 2
            || tokens[call.name - 1].text != "."
            || tokens[call.name - 2].text != "strategy"
        {
            continue;
        }
        let start = call.name - 2;
        if start > 0 && tokens[start - 1].text == "." {
            continue;
        }
        let Some(at) = call
            .args
            .iter()
            .position(|a| a.name.as_deref() == Some("when"))
        else {
            continue;
        };
        if !WHEN_FUNCTIONS.contains(&tokens[call.name].text.as_str()) {
            continue;
        }
        let arg = &call.args[at];
        let raw: String = chars[arg.start..arg.end].iter().collect();
        let condition = raw
            .lines()
            .map(|line| line.split("//").next().unwrap_or("").trim())
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let comma = match at {
            0 => call.commas.first().copied(),
            _ => call.commas.get(at - 1).copied(),
        };
        let from = match comma {
            Some(comma) if at > 0 => comma,
            _ => arg.first,
        };
        let to = match comma {
            Some(comma) if at == 0 => comma,
            _ => arg.last,
        };
        let (removed_from, removed_to) = (tokens[from].start, tokens[to].end);
        let call_start = tokens[start].start;
        let call_end = tokens[call.close].end;
        let removed: String = chars[removed_from..removed_to].iter().collect();
        // The line breaks stay, each following line with its own indent.
        let kept = removed
            .split('\n')
            .enumerate()
            .map(|(line, part)| match line {
                0 => String::new(),
                _ => part
                    .chars()
                    .take_while(|c| *c == ' ' || *c == '\t')
                    .collect(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        edits.push(Edit {
            start: call_start,
            end: call_start,
            text: format!("({condition}) ? "),
        });
        edits.push(Edit {
            start: removed_from,
            end: removed_to,
            text: kept,
        });
        edits.push(Edit {
            start: call_end,
            end: call_end,
            text: " : na".into(),
        });
    }
    apply(&chars, edits)
}

fn apply(chars: &[char], mut edits: Vec<Edit>) -> String {
    if edits.is_empty() {
        return chars.iter().collect();
    }
    edits.sort_by_key(|edit| (edit.start, edit.end));
    let mut out = String::new();
    let mut cursor = 0;
    for edit in edits {
        if edit.start < cursor {
            continue;
        }
        out.extend(&chars[cursor..edit.start]);
        out.push_str(&edit.text);
        cursor = edit.end;
    }
    out.extend(&chars[cursor..]);
    out
}
