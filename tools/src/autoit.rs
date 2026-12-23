//! Reads AutoIt files. Only as much of the language as the ID files and the vanquishes use.

/// A statement outside of functions, with its continued lines joined and comments removed.
#[derive(Debug, PartialEq)]
pub struct Statement {
    /// Line it begins on, from 1.
    pub line: usize,
    pub text: String,
    /// `#Region` names around it, outermost first.
    pub regions: Vec<String>,
}

/// What a constant is set to.
#[derive(Debug, PartialEq)]
pub enum Value {
    Number(i64),
    Text(String),
    /// The name of another constant, upper case and without `$`.
    Reference(String),
    /// A choice such as `IsX() Or IsY() ? $A : $B`: conditions with their value, and the value if none is true.
    Choice(Vec<(Vec<String>, String)>, String),
    /// A list, a map, or anything else that is not a single value.
    Other,
}

/// The line up to a `;` that is not inside a text.
fn without_comment(line: &str) -> &str {
    let mut quote = None;
    for (index, c) in line.char_indices() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c == ';' => return &line[..index],
            None => {}
        }
    }
    line
}

/// Splits a file into statements. A function is one statement, `Func Name(...)`, without what is inside.
pub fn statements(source: &str) -> Vec<Statement> {
    let mut found: Vec<Statement> = Vec::new();
    let mut regions: Vec<String> = Vec::new();
    let mut in_block_comment = false;
    let mut in_function = false;
    let mut continued = false;

    for (index, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if in_block_comment {
            in_block_comment = !(lower.starts_with("#ce") || lower.starts_with("#comments-end"));
            continue;
        }
        if lower.starts_with("#cs") || lower.starts_with("#comments-start") {
            in_block_comment = true;
            continue;
        }
        if lower.starts_with("#endregion") {
            regions.pop();
            continue;
        }
        if lower.starts_with("#region") {
            regions.push(trimmed["#region".len()..].trim().to_owned());
            continue;
        }
        if trimmed.starts_with('#') {
            continue;
        }
        if in_function {
            in_function = !lower.starts_with("endfunc");
            continue;
        }

        let code = without_comment(trimmed).trim();
        let (code, goes_on) = match code.strip_suffix('_') {
            Some(rest) if rest.is_empty() || rest.ends_with(char::is_whitespace) => {
                (rest.trim_end(), true)
            }
            _ => (code, false),
        };
        match found.last_mut() {
            Some(last) if continued => {
                last.text.push(' ');
                last.text.push_str(code);
            }
            _ if code.is_empty() => {}
            _ => found.push(Statement {
                line: index + 1,
                text: code.to_owned(),
                regions: regions.clone(),
            }),
        }
        continued = goes_on;
        in_function = lower.starts_with("func ");
    }
    found
}

/// The statements inside a function, `None` if there is no such function.
pub fn function(source: &str, name: &str) -> Option<Vec<Statement>> {
    let is_start = |line: &str| {
        let (word, rest) = line.trim_start().split_at_checked(5).unwrap_or_default();
        let found = rest.split('(').next().unwrap_or_default().trim();
        word.eq_ignore_ascii_case("func ") && found.eq_ignore_ascii_case(name)
    };
    let start = source.lines().position(is_start)?;
    let inside: Vec<&str> = source
        .lines()
        .skip(start + 1)
        .take_while(|line| !line.trim().to_ascii_lowercase().starts_with("endfunc"))
        .collect();
    let mut found = statements(&inside.join("\n"));
    for statement in &mut found {
        statement.line += start + 1;
    }
    Some(found)
}

/// Name and arguments of a statement or value that is only a function call.
pub fn call(text: &str) -> Option<(&str, Vec<&str>)> {
    let (name, rest) = text.trim().split_once('(')?;
    let inside = rest.strip_suffix(')')?;
    (!name.is_empty() && name.chars().all(is_name)).then(|| (name, split(inside)))
}

/// Splits at the commas that are not inside a text or brackets.
pub fn split(list: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0;
    let mut quote = None;
    for (index, c) in list.char_indices() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '(' | '[') => depth += 1,
            (None, ')' | ']') => depth -= 1,
            (None, ',') if depth == 0 => {
                parts.push(list[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if !list.trim().is_empty() {
        parts.push(list[start..].trim());
    }
    parts
}

/// Name (upper case, without `$`) and value of a variable that a statement declares.
pub fn declaration(statement: &str) -> Option<(String, Value)> {
    let mut rest = statement;
    let mut declares = false;
    while let Some((word, after)) = rest.split_once(char::is_whitespace) {
        if !["global", "local", "const"].contains(&word.to_ascii_lowercase().as_str()) {
            break;
        }
        declares = true;
        rest = after.trim_start();
    }
    if !declares {
        return None;
    }
    let rest = rest.strip_prefix('$')?;
    let end = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
    let (name, rest) = rest.split_at(end);
    let value = match rest.split_once('=') {
        // `$NAME[2] = ...` is a list too
        Some((before, value)) if before.trim().is_empty() => parse_value(value.trim()),
        _ => Value::Other,
    };
    Some((name.to_ascii_uppercase(), value))
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn parse_value(value: &str) -> Value {
    if let Some(number) = parse_number(value) {
        return Value::Number(number);
    }
    if let Some(name) = parse_reference(value) {
        return Value::Reference(name);
    }
    if value.starts_with(['\'', '"'])
        && let [text] = texts(value).as_slice()
    {
        return Value::Text(text.clone());
    }
    parse_choice(value).unwrap_or(Value::Other)
}

pub fn parse_number(text: &str) -> Option<i64> {
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

fn parse_reference(text: &str) -> Option<String> {
    let name = text.strip_prefix('$')?;
    (!name.is_empty() && name.chars().all(is_name)).then(|| name.to_ascii_uppercase())
}

fn parse_choice(text: &str) -> Option<Value> {
    let mut choices = Vec::new();
    let mut rest = text;
    while let Some((conditions, after)) = rest.split_once('?') {
        let (value, otherwise) = after.split_once(':')?;
        let conditions = conditions
            .split(" Or ")
            .map(|call| {
                let name = call.trim().strip_suffix("()")?;
                name.chars().all(is_name).then(|| name.to_owned())
            })
            .collect::<Option<_>>()?;
        choices.push((conditions, parse_reference(value.trim())?));
        rest = otherwise;
    }
    (!choices.is_empty())
        .then(|| parse_reference(rest.trim()))?
        .map(|otherwise| Value::Choice(choices, otherwise))
}

/// The constants named in a list, upper case and without `$`.
pub fn references(statement: &str) -> Vec<String> {
    let list = statement.split_once('=').map_or("", |(_, list)| list);
    list.split('$')
        .skip(1)
        .map(|part| {
            part.chars()
                .take_while(|c| is_name(*c))
                .collect::<String>()
                .to_ascii_uppercase()
        })
        .collect()
}

/// The texts in a statement. Inside a text, a doubled quote stands for one.
pub fn texts(statement: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = statement.chars().peekable();
    while let Some(quote) = chars.find(|c| *c == '\'' || *c == '"') {
        let mut text = String::new();
        while let Some(c) = chars.next() {
            if c != quote {
                text.push(c);
            } else if chars.next_if_eq(&quote).is_some() {
                text.push(quote);
            } else {
                break;
            }
        }
        found.push(text);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_continued_lines_and_leaves_out_comments() {
        let source = "\
#CS
Global Const $ID_NOT = 1
#CE
#Region Outer
#Region Lists
Global Const $LIST[] = [ _
	$ID_A, _
	_ ; $ID_COMMENTED, _
	$ID_B _ ; the last one
]
#EndRegionLists
;Global Const $ID_OLD = 5
Global Const $ID_A = 1	; first
";
        let found = statements(source);
        assert_eq!(found.len(), 2);
        assert_eq!(references(&found[0].text), ["ID_A", "ID_B"]);
        assert_eq!((found[0].line, found[0].regions.len()), (6, 2));
        assert_eq!(found[1].text, "Global Const $ID_A = 1");
        assert_eq!(found[1].regions, ["Outer"]);
    }

    #[test]
    fn leaves_out_what_is_inside_functions() {
        let source = "Func Fill()\n\tLocal Const $ID_X = 1\nEndFunc\nGlobal Const $ID_Y = 2";
        let texts: Vec<_> = statements(source).into_iter().map(|s| s.text).collect();
        assert_eq!(texts, ["Func Fill()", "Global Const $ID_Y = 2"]);
    }

    #[test]
    fn reads_what_is_inside_one_function() {
        let source = "Func Go()\n\tMove(1, 2)\nEndFunc\n\nFunc GoHome($a)\n\t; home\n\tMove(-3, _\n\t\t4)\nEndFunc";
        let found = function(source, "gohome").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].line, &*found[0].text), (7, "Move(-3, 4)"));
        assert_eq!(function(source, "GoAway"), None);
    }

    #[test]
    fn splits_only_at_the_commas_between_arguments() {
        assert_eq!(
            call("Talk(Nearest(1, 2), 'a, b', [3, 4])"),
            Some(("Talk", vec!["Nearest(1, 2)", "'a, b'", "[3, 4]"]))
        );
        assert_eq!(call("Talk()"), Some(("Talk", vec![])));
        assert_eq!(call("If Talk()"), None);
    }

    #[test]
    fn reads_every_kind_of_value() {
        let value = |text: &str| declaration(text).unwrap().1;
        assert_eq!(value("Global Const $A = 0x14"), Value::Number(20));
        assert_eq!(value("Global Const $A\t= -2"), Value::Number(-2));
        assert_eq!(
            value("Global Const $A = '0500D822'"),
            Value::Text("0500D822".into())
        );
        assert_eq!(
            value("Global Const $A = $ID_b"),
            Value::Reference("ID_B".into())
        );
        assert_eq!(value("Global Const $A[] = [1, 2]"), Value::Other);
        assert_eq!(value("Global $A[]"), Value::Other);
        assert_eq!(value("Global Const $A = MapFromArray($B)"), Value::Other);
        assert_eq!(
            value("Global Const $A = IsX() Or IsY() ? $B : IsZ() ? $C : $D"),
            Value::Choice(
                vec![
                    (vec!["IsX".into(), "IsY".into()], "B".into()),
                    (vec!["IsZ".into()], "C".into()),
                ],
                "D".into()
            )
        );
        assert_eq!(declaration("Fill()"), None);
    }

    #[test]
    fn a_text_may_hold_quotes_and_semicolons() {
        let found = statements("Global Const $A[] = ['Wayfarer''s; Reverie', \"Gwen's\"] ; note");
        assert_eq!(texts(&found[0].text), ["Wayfarer's; Reverie", "Gwen's"]);
    }
}
