//! The dialog of a conditional formatting rule: a new one, or one to change.

use gridcraft_engine::model::{CfOperator, CfRule, CfValueKind, Color, Fill, Style};
use serde_json::{Value as Json, json};

use super::forms::{Field, Form, Kind, PLAIN, field, when};
use super::forms_home::{CHECK, NUMBER, RANGE, TEXT, selected};

const TYPE: &str = "rule.type";
/// The rules that give cells a format, rather than draw a scale, bars or icons.
const FORMATS: &[&str] = &[
    "cellIs",
    "containsText",
    "notContainsText",
    "beginsWith",
    "endsWith",
    "timePeriod",
    "top10",
    "aboveAverage",
    "duplicate",
    "unique",
    "blanks",
    "noBlanks",
    "errors",
    "noErrors",
    "expression",
];
const TEXTS: &[&str] = &["containsText", "notContainsText", "beginsWith", "endsWith"];

const FIELDS: &[Field] = &[
    field("range", "Cells", RANGE),
    field("edit", "", Kind::Given),
    field(
        TYPE,
        "Format cells whose",
        Kind::Choice(&[
            ("value is", "cellIs"),
            ("text contains", "containsText"),
            ("text does not contain", "notContainsText"),
            ("text begins with", "beginsWith"),
            ("text ends with", "endsWith"),
            ("date is", "timePeriod"),
            ("value is in the top or bottom", "top10"),
            ("value is above or below average", "aboveAverage"),
            ("value is there twice or more", "duplicate"),
            ("value is there once", "unique"),
            ("content is empty", "blanks"),
            ("content is not empty", "noBlanks"),
            ("value is an error", "errors"),
            ("value is not an error", "noErrors"),
            ("formula is true", "expression"),
            ("place on a color scale", "colorScale"),
            ("value as a bar", "dataBar"),
            ("value as an icon", "iconSet"),
        ]),
    ),
    when(
        TYPE,
        &["cellIs"],
        field(
            "rule.operator",
            "Compared",
            Kind::Choice(&[
                ("greater than", "greater"),
                ("less than", "less"),
                ("between", "between"),
                ("not between", "notBetween"),
                ("equal to", "equal"),
                ("not equal to", "notEqual"),
                ("greater than or equal to", "greaterOrEqual"),
                ("less than or equal to", "lessOrEqual"),
            ]),
        ),
    ),
    when(TYPE, &["cellIs"], field("rule.value", "Value", TEXT)),
    when(
        "rule.operator",
        &["between", "notBetween"],
        field("rule.value2", "And", TEXT),
    ),
    when(TYPE, TEXTS, field("rule.text", "Text", TEXT)),
    when(
        TYPE,
        &["timePeriod"],
        field(
            "rule.period",
            "In",
            Kind::Choice(&[
                ("Today", "today"),
                ("Yesterday", "yesterday"),
                ("Tomorrow", "tomorrow"),
                ("The last 7 days", "last7Days"),
                ("Last week", "lastWeek"),
                ("This week", "thisWeek"),
                ("Next week", "nextWeek"),
                ("Last month", "lastMonth"),
                ("This month", "thisMonth"),
                ("Next month", "nextMonth"),
            ]),
        ),
    ),
    when(
        TYPE,
        &["top10"],
        field(
            "rule.bottom",
            "From the",
            Kind::Choice(&[("Top", "false"), ("Bottom", "true")]),
        ),
    ),
    when(TYPE, &["top10"], field("rule.rank", "How many", NUMBER)),
    when(
        TYPE,
        &["top10"],
        field("rule.percent", "Percent of the cells", CHECK),
    ),
    when(
        TYPE,
        &["aboveAverage"],
        field(
            "rule.below",
            "Side",
            Kind::Choice(&[("Above average", "false"), ("Below average", "true")]),
        ),
    ),
    when(
        TYPE,
        &["expression"],
        field("rule.formula", "Formula, as =$C2>10", TEXT),
    ),
    when(
        TYPE,
        &["colorScale"],
        field("scale.0", "Lowest", Kind::Color("No color")),
    ),
    when(
        TYPE,
        &["colorScale"],
        field("scale.1", "Middle", Kind::Color("No middle")),
    ),
    when(
        TYPE,
        &["colorScale"],
        field("scale.2", "Highest", Kind::Color("No color")),
    ),
    when(
        TYPE,
        &["dataBar"],
        field("rule.color", "Bar color", Kind::Color("Usual")),
    ),
    when(
        TYPE,
        &["dataBar"],
        field("rule.gradient", "Fade the bar out", CHECK),
    ),
    when(
        TYPE,
        &["iconSet"],
        field(
            "rule.set",
            "Icons",
            Kind::Choice(&[
                ("3 traffic lights", "3TrafficLights1"),
                ("3 arrows", "3Arrows"),
                ("3 flags", "3Flags"),
                ("3 signs", "3Signs"),
                ("3 symbols", "3Symbols"),
                ("4 arrows", "4Arrows"),
                ("4 traffic lights", "4TrafficLights"),
                ("4 ratings", "4Rating"),
                ("5 arrows", "5Arrows"),
                ("5 ratings", "5Rating"),
                ("5 quarters", "5Quarters"),
            ]),
        ),
    ),
    when(
        TYPE,
        &["iconSet"],
        field("rule.reverse", "In reverse order", CHECK),
    ),
    when(TYPE, FORMATS, field("fill", "Fill", Kind::Color("No fill"))),
    when(
        TYPE,
        FORMATS,
        field("text", "Text color", Kind::Color("Unchanged")),
    ),
    when(TYPE, FORMATS, field("bold", "Bold", CHECK)),
    when(TYPE, FORMATS, field("italic", "Italic", CHECK)),
];

pub static NEW: Form = Form {
    title: "New Formatting Rule",
    command: "home.conditionalFormat",
    fields: FIELDS,
    initial: |book| {
        let mut params = selected(book);
        params["rule"] = json!({"type": "cellIs", "rank": 10, "gradient": true});
        params["fill"] = color(Color::rgb(0xFF, 0xC7, 0xCE));
        params["text"] = color(Color::rgb(0x9C, 0x00, 0x06));
        params["scale"] = json!([
            color(Color::rgb(0xF8, 0x69, 0x6B)),
            color(Color::rgb(0xFF, 0xEB, 0x84)),
            color(Color::rgb(0x63, 0xBE, 0x7B)),
        ]);
        params
    },
    finish,
    ..PLAIN
};

/// The same for a rule there is. Its cells stay as they are.
pub static EDIT: Form = Form {
    title: "Edit Formatting Rule",
    command: "home.manageRules",
    fields: FIELDS.split_at(1).1,
    ..NEW
};

fn color(color: Color) -> Json {
    serde_json::to_value(color).unwrap_or(Json::Null)
}

/// Puts the colours where the engine takes them.
fn finish(mut params: Json) -> Json {
    let taken = |params: &mut Json, key: &str| params.as_object_mut().and_then(|p| p.remove(key));
    let (fill, text) = (taken(&mut params, "fill"), taken(&mut params, "text"));
    let (bold, italic) = (taken(&mut params, "bold"), taken(&mut params, "italic"));
    let scale = taken(&mut params, "scale");
    let none = |c: &Json| *c == color(Color::Auto);
    let rule = &mut params["rule"];
    if let (Some(fill), Some(text)) = (fill, text) {
        let mut style = json!({"font": {"bold": bold, "italic": italic}});
        if !none(&text) {
            style["font"]["color"] = hex(&text);
        }
        if !none(&fill) {
            style["fill"] = json!({"pattern": "Solid", "fg": hex(&fill)});
        }
        rule["style"] = style;
    }
    if rule.get("color").is_some_and(none) {
        rule["color"] = Json::Null;
    }
    if let Some(Json::Array(scale)) = scale {
        let kinds = [
            json!({"type": "min"}),
            json!({"type": "percentile", "value": 50}),
            json!({"type": "max"}),
        ];
        let stops: Vec<Json> = kinds
            .into_iter()
            .zip(scale)
            .enumerate()
            .filter(|(i, (_, c))| *i != 1 || !none(c))
            .map(|(_, (mut stop, c))| {
                stop["color"] = hex(&c);
                stop
            })
            .collect();
        rule["stops"] = json!(stops);
    }
    if let Some(bar) = rule.get("color").filter(|c| c.is_object()) {
        rule["color"] = hex(bar);
    }
    params
}

/// A colour as commands take it.
pub(super) fn hex(json: &Json) -> Json {
    match serde_json::from_value(json.clone()) {
        Ok(Color::Rgb(rgb)) => json!(format!("#{rgb:06X}")),
        Ok(Color::Theme(theme, tint)) => json!({"theme": theme, "tint": tint}),
        _ => json!("#FFFFFF"),
    }
}

const OPERATORS: [(CfOperator, &str, &str); 8] = [
    (CfOperator::Greater, "greater", "is greater than"),
    (CfOperator::Less, "less", "is less than"),
    (CfOperator::Between, "between", "is between"),
    (CfOperator::NotBetween, "notBetween", "is not between"),
    (CfOperator::Equal, "equal", "is equal to"),
    (CfOperator::NotEqual, "notEqual", "is not equal to"),
    (CfOperator::GreaterOrEqual, "greaterOrEqual", "is at least"),
    (CfOperator::LessOrEqual, "lessOrEqual", "is at most"),
];

/// A value of a comparison as it is typed: text without its quotes, a formula with its sign.
fn typed(value: &str) -> String {
    let inside = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
    match inside {
        Some(text) => text.replace("\"\"", "\""),
        None if value.parse::<f64>().is_ok() => value.into(),
        None => format!("={value}"),
    }
}

/// A rule as the dialog's parameters.
pub fn params(rule: &CfRule, index: usize) -> Json {
    let mut out = (NEW.initial)(&crate::Book::new());
    out["edit"] = json!(index);
    let mut format = |style: &Style| {
        let fill = match style.fill {
            Fill { fg, .. } if style.fill != Fill::default() => fg,
            _ => Color::Auto,
        };
        out["fill"] = color(fill);
        out["text"] = color(style.font.color);
        out["bold"] = json!(style.font.bold);
        out["italic"] = json!(style.font.italic);
    };
    let rule = match rule {
        CfRule::CellIs { op, a, b, style } => {
            format(style);
            let op = OPERATORS.iter().find(|o| o.0 == *op).map(|o| o.1);
            json!({"type": "cellIs", "operator": op, "value": typed(a), "value2": b.as_deref().map(typed)})
        }
        CfRule::Expression { formula, style } => {
            format(style);
            json!({"type": "expression", "formula": format!("={formula}")})
        }
        CfRule::ContainsText { text, style } => {
            format(style);
            json!({"type": "containsText", "text": text})
        }
        CfRule::NotContainsText { text, style } => {
            format(style);
            json!({"type": "notContainsText", "text": text})
        }
        CfRule::BeginsWith { text, style } => {
            format(style);
            json!({"type": "beginsWith", "text": text})
        }
        CfRule::EndsWith { text, style } => {
            format(style);
            json!({"type": "endsWith", "text": text})
        }
        CfRule::Blanks { style } => {
            format(style);
            json!({"type": "blanks"})
        }
        CfRule::NoBlanks { style } => {
            format(style);
            json!({"type": "noBlanks"})
        }
        CfRule::Errors { style } => {
            format(style);
            json!({"type": "errors"})
        }
        CfRule::NoErrors { style } => {
            format(style);
            json!({"type": "noErrors"})
        }
        CfRule::Duplicate { style } => {
            format(style);
            json!({"type": "duplicate"})
        }
        CfRule::Unique { style } => {
            format(style);
            json!({"type": "unique"})
        }
        CfRule::Top10 {
            bottom,
            percent,
            rank,
            style,
        } => {
            format(style);
            json!({"type": "top10", "bottom": bottom, "percent": percent, "rank": rank})
        }
        CfRule::AboveAverage { below, style, .. } => {
            format(style);
            json!({"type": "aboveAverage", "below": below})
        }
        CfRule::TimePeriod { period, style } => {
            format(style);
            json!({"type": "timePeriod", "period": period})
        }
        CfRule::ColorScale { stops } => {
            let at = |i: usize| stops.get(i).map_or(Color::Auto, |s| s.1);
            let middle = if stops.len() > 2 { at(1) } else { Color::Auto };
            let last = at(stops.len().saturating_sub(1));
            out["scale"] = json!([color(at(0)), color(middle), color(last)]);
            json!({"type": "colorScale"})
        }
        CfRule::DataBar {
            color: bar,
            gradient,
            ..
        } => json!({"type": "dataBar", "color": color(*bar), "gradient": gradient}),
        CfRule::IconSet { set, reverse, .. } => {
            json!({"type": "iconSet", "set": set, "reverse": reverse})
        }
    };
    out["rule"] = rule;
    out
}

/// Whether the dialog holds all there is to a rule. One it does not is not offered for changing,
/// which would lose the rest.
pub fn is_whole(rule: &CfRule) -> bool {
    match rule {
        CfRule::AboveAverage { equal, std_dev, .. } => !equal && *std_dev == 0,
        CfRule::ColorScale { stops } => {
            let usual = |(i, stop): (usize, &(CfValueKind, Color))| match &stop.0 {
                CfValueKind::Min => i == 0,
                CfValueKind::Max => i + 1 == stops.len(),
                CfValueKind::Percentile(p) => *p == 50.0 && i == 1,
                _ => false,
            };
            stops.iter().enumerate().all(usual)
        }
        CfRule::DataBar {
            min,
            max,
            show_value,
            ..
        } => *min == CfValueKind::Min && *max == CfValueKind::Max && *show_value,
        CfRule::IconSet {
            thresholds,
            show_value,
            set,
            ..
        } => {
            let Kind::Choice(sets) = FIELDS
                .iter()
                .find(|f| f.key == "rule.set")
                .map_or(Kind::Text, |f| f.kind)
            else {
                return false;
            };
            thresholds.is_empty() && *show_value && sets.iter().any(|s| s.1 == set)
        }
        _ => true,
    }
}

/// A rule in words.
pub fn words(rule: &CfRule) -> String {
    match rule {
        CfRule::CellIs { op, a, b, .. } => {
            let op = OPERATORS.iter().find(|o| o.0 == *op).map_or("is", |o| o.2);
            let b = b.as_ref().map(|b| format!(" and {}", typed(b)));
            format!("Value {op} {}{}", typed(a), b.unwrap_or_default())
        }
        CfRule::Expression { formula, .. } => format!("={formula}"),
        CfRule::ContainsText { text, .. } => format!("Text contains \u{201c}{text}\u{201d}"),
        CfRule::NotContainsText { text, .. } => {
            format!("Text does not contain \u{201c}{text}\u{201d}")
        }
        CfRule::BeginsWith { text, .. } => format!("Text begins with \u{201c}{text}\u{201d}"),
        CfRule::EndsWith { text, .. } => format!("Text ends with \u{201c}{text}\u{201d}"),
        CfRule::Blanks { .. } => "Empty cells".into(),
        CfRule::NoBlanks { .. } => "Cells that are not empty".into(),
        CfRule::Errors { .. } => "Errors".into(),
        CfRule::NoErrors { .. } => "No errors".into(),
        CfRule::Duplicate { .. } => "Values there twice or more".into(),
        CfRule::Unique { .. } => "Values there once".into(),
        CfRule::Top10 {
            bottom,
            percent,
            rank,
            ..
        } => {
            let side = if *bottom { "Bottom" } else { "Top" };
            format!("{side} {rank}{}", if *percent { "%" } else { "" })
        }
        CfRule::AboveAverage { below, .. } => {
            let side = if *below { "Below" } else { "Above" };
            format!("{side} average")
        }
        CfRule::TimePeriod { period, .. } => {
            let Some(Kind::Choice(periods)) = FIELDS
                .iter()
                .find(|f| f.key == "rule.period")
                .map(|f| f.kind)
            else {
                return "Date".into();
            };
            let name = periods.iter().find(|p| p.1 == period);
            format!("Date: {}", name.map_or(period.as_str(), |p| p.0))
        }
        CfRule::ColorScale { stops } => format!("Color scale of {}", stops.len()),
        CfRule::DataBar { .. } => "Data bars".into(),
        CfRule::IconSet { set, .. } => format!("Icons: {set}"),
    }
}
