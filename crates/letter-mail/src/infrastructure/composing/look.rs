//! The look of an original inside a new message. Its rules must not reach the
//! words around it, nothing in it may stand over them, and whoever opens the
//! message must not load anything from the author of the original.

use cssparser::{
    AtRuleParser, BasicParseError, BasicParseErrorKind, CowRcStr, Delimiter, ParseError, Parser,
    ParserState, QualifiedRuleParser, StyleSheetParser,
};

/// The class of the element around an original.
pub(super) const SCOPE: &str = "letter-original";
/// All rules of one original. Gmail reads 16 KB of them, others little more.
const LONGEST_SHEET: usize = 256 * 1024;
/// `@media` inside `@media`.
const MAX_DEPTH: usize = 4;
/// Selectors of the page itself, which is the element around the original now.
const PAGE: &[&str] = &["html", ":root", "body"];

/// The rules with every selector limited to the original. A sheet that is too
/// long is left out.
pub(super) fn scoped(sheet: &str) -> String {
    if sheet.len() > LONGEST_SHEET {
        return String::new();
    }
    Rules { depth: 0 }.read(&mut Parser::new(sheet))
}

/// The declarations of a rule or an element without those that load something
/// or leave their place.
pub(super) fn harmless(style: &str) -> String {
    declarations(&mut Parser::new(style))
}

/// Whether an address leads to something that does not travel with the message.
pub(super) fn is_remote(address: &str) -> bool {
    let address = address.trim_matches(|sign: char| sign.is_whitespace() || "\"'".contains(sign));
    ["cid:", "data:"].iter().all(|scheme| {
        address
            .get(..scheme.len())
            .is_none_or(|start| !start.eq_ignore_ascii_case(scheme))
    })
}

struct Rules {
    depth: usize,
}

impl Rules {
    fn read(&mut self, input: &mut Parser<'_>) -> String {
        StyleSheetParser::new(input, self).flatten().collect()
    }
}

impl<'i> QualifiedRuleParser<'i> for Rules {
    type Prelude = Vec<String>;
    type QualifiedRule = String;
    type Error = ();

    fn parse_prelude(
        &mut self,
        input: &mut Parser<'i>,
    ) -> Result<Self::Prelude, ParseError<Self::Error>> {
        input.parse_comma_separated(|input| Ok(within(rest(input)?)))
    }

    fn parse_block(
        &mut self,
        selectors: Self::Prelude,
        _: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<String, ParseError<Self::Error>> {
        Ok(format!(
            "{}{{{}}}\n",
            selectors.join(","),
            declarations(input)
        ))
    }
}

impl<'i> AtRuleParser<'i> for Rules {
    type Prelude = &'i str;
    type AtRule = String;
    type Error = ();

    /// Other rules load something or give a name that the whole page shares.
    fn parse_prelude(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
    ) -> Result<Self::Prelude, ParseError<Self::Error>> {
        if name.eq_ignore_ascii_case("media") && self.depth < MAX_DEPTH {
            rest(input)
        } else {
            Err(ParseError::from_basic_kind(
                BasicParseErrorKind::AtRuleInvalid,
            ))
        }
    }

    fn parse_block(
        &mut self,
        condition: Self::Prelude,
        _: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<String, ParseError<Self::Error>> {
        self.depth += 1;
        let inner = self.read(input);
        self.depth -= 1;
        Ok(format!("@media {condition}{{\n{inner}}}\n"))
    }
}

/// All that is left, as it was written. A bracket without a partner could end
/// more than the rule it stands in.
fn rest<'i>(input: &mut Parser<'i>) -> Result<&'i str, ParseError<()>> {
    input.skip_whitespace();
    let start = input.position();
    while let Ok(token) = input.next() {
        if token.is_parse_error() {
            return Err(BasicParseError::unexpected_token().into());
        }
    }
    Ok(input.slice_from(start).trim_end())
}

/// A selector for the same elements below the original only.
fn within(selector: &str) -> String {
    let mut selector = selector;
    while let Some(after) = PAGE.iter().find_map(|page| {
        let (start, after) = selector.split_at_checked(page.len())?;
        let goes_on = after.starts_with(|sign: char| sign.is_alphanumeric() || "-_".contains(sign));
        (start.eq_ignore_ascii_case(page) && !goes_on).then_some(after)
    }) {
        selector = after.trim_start_matches(|sign: char| sign.is_whitespace() || sign == '>');
    }
    format!(".{SCOPE} {selector}").trim_end().to_owned()
}

fn declarations(input: &mut Parser<'_>) -> String {
    let mut kept = String::new();
    while !input.is_exhausted() {
        let read = input.parse_until_after(Delimiter::Semicolon, |input| {
            let name = input.expect_ident_cloned()?;
            input.expect_colon()?;
            Ok::<_, ParseError<()>>((name.to_ascii_lowercase(), rest(input)?))
        });
        if let Ok((name, value)) = read
            && stays(&name, value)
        {
            kept.push_str(&format!("{name}:{value};"));
        }
    }
    kept
}

fn stays(name: &str, value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let leaves_its_place = match name {
        "position" | "transform" | "translate" => true,
        _ => {
            name.starts_with("margin")
                && value
                    .split_whitespace()
                    .any(|size| size.starts_with('-') || size.contains("calc"))
        }
    };
    // An escape could hide the name of a function.
    let loads = value.contains(['\\', '@'])
        || ["image-set(", "image(", "src("]
            .iter()
            .any(|function| value.contains(function))
        || value.split("url(").skip(1).any(is_remote);
    !leaves_its_place && !loads
}
