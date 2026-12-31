//! How wide the columns of a printed list are, and how a text is broken into the lines of one.

/// The column widths are for an A3 drawing area this wide.
pub const A3_AREA: f64 = 390.0;

/// About how many millimetres a character of the report table text takes, for wrapping a long list of tags.
pub(crate) const TABLE_CHAR_MM: f64 = 1.45;

/// `text` broken into lines of at most `per` characters at its spaces; a word longer than a line keeps a line of its
/// own (drawn narrower to fit).
pub(crate) fn wrap_words(text: &str, per: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > per {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    out.push(line);
    out
}

/// `text` in a column `width` wide as lines that are never cut: broken at its spaces, and a word longer than a line
/// after its last `_`, `.`, `:`, `/` or `-` that fits, else where the line is full.
pub(crate) fn whole_lines(text: &str, width: f64) -> Vec<String> {
    let per = ((width - 2.0) / TABLE_CHAR_MM).floor().max(4.0) as usize;
    let mut out = Vec::new();
    for line in wrap_words(text, per) {
        let mut rest: Vec<char> = line.chars().collect();
        while rest.len() > per {
            let at = rest.iter().take(per).rposition(|c| "_.:/-".contains(*c)).filter(|i| *i > 0).map_or(per, |i| i + 1);
            let tail = rest.split_off(at);
            out.push(rest.into_iter().collect());
            rest = tail;
        }
        out.push(rest.into_iter().collect());
    }
    out
}

/// `needs` fitted into `width`: a column that needs less than an equal share gets what it needs, the others share the
/// rest. What is left when all have what they need is shared out.
pub(crate) fn fitted_widths(needs: &[f64], width: f64) -> Vec<f64> {
    let total: f64 = needs.iter().sum();
    if total <= width {
        return needs.iter().map(|n| n * width / total.max(1.0)).collect();
    }
    let mut order: Vec<f64> = needs.to_vec();
    order.sort_by(f64::total_cmp);
    let (mut left, mut columns) = (width, order.len());
    for n in order {
        if n > left / columns as f64 {
            break;
        }
        left -= n;
        columns -= 1;
    }
    let share = left / columns.max(1) as f64;
    needs.iter().map(|n| n.min(share)).collect()
}

/// The width a column of a table needs for `chars` characters on a line, with a gap to the next.
pub(crate) fn width_for(chars: usize) -> f64 {
    chars as f64 * TABLE_CHAR_MM + 3.0
}
