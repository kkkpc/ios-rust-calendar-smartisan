#![deny(unsafe_op_in_unsafe_fn)]

use std::fmt::{self, Display, Formatter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawComponent {
    pub name: String,
    pub properties: Vec<RawProperty>,
    pub components: Vec<RawComponent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawProperty {
    pub name: String,
    pub parameters: Vec<RawParameter>,
    /// The unfolded wire value. Use [Self::text_value] for an ICS TEXT value.
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawParameter {
    pub name: String,
    pub values: Vec<String>,
}

impl RawProperty {
    pub fn new_text(name: &str, text: &str) -> Self {
        Self {
            name: name.to_ascii_uppercase(),
            parameters: Vec::new(),
            value: escape_text(text),
        }
    }

    pub fn text_value(&self) -> String {
        unescape_text(&self.value)
    }
}

/// Tokenizes complete components, including nested components. Invalid
/// property lines and unclosed components are skipped.
pub fn parse(input: &str) -> Vec<RawComponent> {
    let mut components = Vec::new();
    let mut stack: Vec<RawComponent> = Vec::new();
    for line in unfold(input) {
        let Some(property) = parse_property(&line) else {
            continue;
        };
        match property.name.as_str() {
            "BEGIN" if property.parameters.is_empty() && !property.value.is_empty() => {
                stack.push(RawComponent {
                    name: property.value.to_ascii_uppercase(),
                    properties: Vec::new(),
                    components: Vec::new(),
                });
            }
            "END" if property.parameters.is_empty() => {
                if stack.last().is_some_and(|component| component.name.eq_ignore_ascii_case(&property.value)) {
                    if let Some(component) = stack.pop() {
                        if let Some(parent) = stack.last_mut() {
                            parent.components.push(component);
                        } else {
                            components.push(component);
                        }
                    }
                }
            }
            "BEGIN" | "END" => {}
            _ => {
                if let Some(component) = stack.last_mut() {
                    component.properties.push(property);
                }
            }
        }
    }
    components
}

fn unfold(input: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in input.lines() {
        if let Some(continuation) = line.strip_prefix([' ', '\t']) {
            if let Some(previous) = lines.last_mut() {
                previous.push_str(continuation);
            }
        } else {
            lines.push(line.to_owned());
        }
    }
    lines
}

fn unquoted(delimiter: char) -> impl FnMut(char) -> bool {
    let mut quoted = false;
    move |ch| {
        if ch == '"' {
            quoted = !quoted;
        }
        !quoted && ch == delimiter
    }
}

fn parse_property(line: &str) -> Option<RawProperty> {
    let (head, value) = line.split_once(unquoted(':'))?;
    let mut fields = head.split(unquoted(';'));
    let name = fields.next()?;
    if name.is_empty() {
        return None;
    }
    let mut parameters = Vec::new();
    for field in fields {
        let (name, values) = field.split_once('=')?;
        if name.is_empty() {
            return None;
        }
        let values = values.split(unquoted(',')).map(|value| {
            if let Some(quoted) = value.strip_prefix('"') {
                quoted.strip_suffix('"').map(str::to_owned)
            } else {
                (!value.contains('"')).then(|| value.to_owned())
            }
        }).collect::<Option<_>>()?;
        parameters.push(RawParameter { name: name.to_ascii_uppercase(), values });
    }
    Some(RawProperty { name: name.to_ascii_uppercase(), parameters, value: value.to_owned() })
}

impl Display for RawComponent {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "BEGIN:{}\r\n", self.name)?;
        for property in &self.properties {
            write!(f, "{}", property.name)?;
            for parameter in &property.parameters {
                write!(f, ";{}=", parameter.name)?;
                for (index, value) in parameter.values.iter().enumerate() {
                    if index > 0 {
                        f.write_str(",")?;
                    }
                    if value.contains([',', ';', ':']) {
                        write!(f, "\"{value}\"")?;
                    } else {
                        f.write_str(value)?;
                    }
                }
            }
            write!(f, ":{}\r\n", property.value)?;
        }
        for component in &self.components {
            write!(f, "{component}")?;
        }
        write!(f, "END:{}\r\n", self.name)
    }
}

pub fn escape_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' | '\n' => {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                escaped.push_str("\\n");
            }
            '\\' | ';' | ',' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped
}

pub fn unescape_text(text: &str) -> String {
    let mut unescaped = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            unescaped.push(ch);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => unescaped.push('\n'),
            Some(escaped @ ('\\' | ';' | ',')) => unescaped.push(escaped),
            Some(other) => {
                unescaped.push('\\');
                unescaped.push(other);
            }
            None => unescaped.push('\\'),
        }
    }
    unescaped
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(input: &str) -> RawComponent {
        let mut parsed = parse(input);
        assert_eq!(parsed.len(), 1);
        let component = parsed.pop().unwrap();
        assert_eq!(parse(&component.to_string()), vec![component.clone()]);
        component
    }

    #[test]
    fn nested_calendar_preserves_structured_values() {
        let calendar = roundtrip("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        assert_eq!(calendar.components[0].properties[0].value, "FREQ=WEEKLY;BYDAY=MO,WE");
    }

    #[test]
    fn unfolds_space_and_tab_continuations() {
        let event = roundtrip("BEGIN:VEVENT\r\nSUMMARY:Meet\r\n  at the\r\n\t office\r\nEND:VEVENT\r\n");
        assert_eq!(event.properties[0].text_value(), "Meet at the office");
    }

    #[test]
    fn tokenizes_quoted_parameters_and_parameter_lists() {
        let event = roundtrip("BEGIN:VEVENT\nATTENDEE;CN=\"A: B; C, D\";ROLE=CHAIR;MEMBER=\"mailto:a@example.com\",\"mailto:b@example.com\":mailto:c@example.com\nEND:VEVENT\n");
        let property = &event.properties[0];
        assert_eq!(property.parameters[0].values, ["A: B; C, D"]);
        assert_eq!(property.parameters[2].values, ["mailto:a@example.com", "mailto:b@example.com"]);
        assert_eq!(property.value, "mailto:c@example.com");
    }

    #[test]
    fn escaped_text_roundtrips_through_a_property() {
        let event = roundtrip(r"BEGIN:VEVENT
DESCRIPTION:你好\Nline 2\,semicolon\;backslash\\
END:VEVENT");
        let text = "你好\nline 2,semicolon;backslash\\";
        assert_eq!(event.properties[0].text_value(), text);
        assert_eq!(RawProperty::new_text("description", text).text_value(), text);
        assert_eq!(unescape_text(&escape_text("a\r\nb\rc")), "a\nb\nc");
    }

    #[test]
    fn skips_unclosed_components() {
        assert!(parse("BEGIN:VEVENT\nSUMMARY:Unfinished\nEND:VTODO").is_empty());
    }
}
