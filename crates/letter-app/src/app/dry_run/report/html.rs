//! Pieces of the page.

/// Names and subjects come from strangers and must stay text.
pub fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            letter if letter.is_control() => safe.push(' '),
            letter => safe.push(letter),
        }
    }
    safe
}

/// Words of a stranger, which may be written from right to left.
pub fn foreign(text: &str) -> String {
    format!("<bdi>{}</bdi>", escape(text))
}

/// `body` is markup, the other two are text.
pub fn section(title: &str, hint: &str, body: &str) -> String {
    let hint = match hint {
        "" => String::new(),
        hint => format!("<p class=\"muted\">{}</p>", escape(hint)),
    };
    let title = escape(title);
    format!("<section><h2>{title}</h2>{hint}{body}</section>")
}

/// The head of a column of words.
pub fn head(text: &str) -> String {
    format!("<th scope=\"col\">{}</th>", escape(text))
}

/// The head of a column of numbers.
pub fn number_head(text: &str) -> String {
    format!("<th scope=\"col\" class=\"number\">{}</th>", escape(text))
}

/// A table that can be wider than the page. Everything is markup.
pub fn table(heads: &[String], rows: &str) -> String {
    format!(
        "<div class=\"wide\"><table><thead><tr>{}</tr></thead>\
         <tbody>{rows}</tbody></table></div>",
        heads.concat(),
    )
}

/// A part that opens on a click. `body` is markup.
pub fn folded(title: &str, body: &str) -> String {
    let title = escape(title);
    format!("<details><summary>{title}</summary>{body}</details>")
}
