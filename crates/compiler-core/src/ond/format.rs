//! Layout over the source lexemes, using grammar boundaries from the parser.
#[cfg(test)]
#[path = "format_tests.rs"]
mod tests;

use super::{FileId, Lexer, Parser, Span, TokenKind as T, can_end_statement, roles};
use crate::diagnostic::Diagnostics;
use crate::roles::{RoleConfiguration, SourceRoles};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Mark {
    #[default]
    Plain,
    Block,
    Switch,
    CaseColon,
    Asm,
    AsmLine,
    Struct,
    DeclarationGroup(T),
    List,
    ResultList,
    Composite,
    NamedComposite,
    Prefix,
    Tight,
    TightPrefix,
    End,
    Skip,
    HeaderSemi,
}

/// Format one Ond source file without loading its project or type-checking it.
pub fn format_source(file: FileId, source: &str) -> Result<String, Diagnostics> {
    let mut lexer = Lexer::new(file, source);
    lexer.comments = Some(Vec::new());
    let tokens = lexer.lex()?;

    // The possible projections of this file depend only on the names written
    // in it. Whether the manifest defines those names is a project check.
    let configuration = RoleConfiguration {
        names: tokens
            .iter()
            .enumerate()
            .filter(|(i, _)| roles::is_role_start(&tokens, *i))
            .flat_map(|(i, _)| {
                tokens[i + 1..]
                    .iter()
                    .take_while(|token| matches!(token.kind, T::Identifier | T::Comma))
                    .filter(|token| token.kind == T::Identifier)
                    .map(|token| token.text.clone())
            })
            .collect(),
        selected: None,
    };
    let regions = roles::role_regions_for_tokens(&tokens, Some(&configuration))?;
    let mut parser = Parser::new(file, tokens, source);
    parser.roles = Some(SourceRoles {
        project: Default::default(),
        configuration: Some(configuration),
        regions,
        context_valid: true,
    });
    parser.all_roles = true;
    parser.format_marks = Some(vec![Mark::Plain; parser.tokens.len()]);
    parser.parse_file()?;

    let mut lexemes: Vec<_> = parser
        .tokens
        .iter()
        .zip(parser.format_marks.unwrap())
        .enumerate()
        .filter(|(_, (token, mark))| token.kind != T::Eof && *mark != Mark::Skip)
        .map(|(index, (token, mark))| {
            let span = if mark == Mark::HeaderSemi && token.span.start == token.span.end {
                // A line-comment newline can delimit a control clause. Emit
                // its explicit semicolon before the trailing comment.
                let end = parser.tokens[index - 1].span.end;
                Span::new(file, end, end)
            } else {
                token.span
            };
            Lexeme {
                kind: Some(token.kind),
                span,
                text: if token.kind == T::Semi {
                    ";"
                } else {
                    &source[span.start..span.end]
                },
                mark,
            }
        })
        .chain(lexer.comments.unwrap().into_iter().map(|span| Lexeme {
            kind: None,
            span,
            text: &source[span.start..span.end],
            mark: Mark::Plain,
        }))
        .collect();
    // Synthetic semicolons caused by multiline comments share the comment's
    // start. Keep the separator before its trailing trivia.
    lexemes.sort_by_key(|lexeme| lexeme.span.start);
    let nodes = nest(&mut lexemes.into_iter(), None).0;
    let printer = Printer { source };
    let mut output = String::new();
    if source.starts_with('\u{feff}') {
        output.push('\u{feff}');
    }
    output.push_str(&printer.sequence(&nodes, Mark::Block, 0));
    output.push('\n');
    Ok(output)
}

#[derive(Clone, Copy)]
struct Lexeme<'a> {
    kind: Option<T>,
    span: Span,
    text: &'a str,
    mark: Mark,
}

impl Lexeme<'_> {
    fn comment(self) -> bool {
        self.kind.is_none()
    }

    fn line_comment(self) -> bool {
        self.comment() && self.text.starts_with("//")
    }
}

enum Node<'a> {
    Atom(Lexeme<'a>),
    Group {
        open: Lexeme<'a>,
        body: Vec<Node<'a>>,
        close: Lexeme<'a>,
    },
}

impl<'a> Node<'a> {
    fn first(&self) -> Lexeme<'a> {
        match self {
            Self::Atom(atom) => *atom,
            Self::Group { open, .. } => *open,
        }
    }

    fn last(&self) -> Lexeme<'a> {
        match self {
            Self::Atom(atom) => *atom,
            Self::Group { close, .. } => *close,
        }
    }
}

fn nest<'a>(
    lexemes: &mut impl Iterator<Item = Lexeme<'a>>,
    end: Option<T>,
) -> (Vec<Node<'a>>, Option<Lexeme<'a>>) {
    let mut nodes = Vec::new();
    while let Some(atom) = lexemes.next() {
        if end.is_some() && atom.kind == end {
            return (nodes, Some(atom));
        }
        let closing = match atom.kind {
            Some(T::LParen) => T::RParen,
            Some(T::LBrace) => T::RBrace,
            Some(T::LBracket) => T::RBracket,
            _ => {
                nodes.push(Node::Atom(atom));
                continue;
            }
        };
        let (body, close) = nest(lexemes, Some(closing));
        nodes.push(Node::Group {
            open: atom,
            body,
            close: close.expect("parser validated matching delimiters"),
        });
    }
    (nodes, None)
}

#[derive(Clone, Default)]
struct Row<'a, 'n> {
    nodes: Vec<&'n Node<'a>>,
    blank_before: bool,
}

impl Row<'_, '_> {
    fn first(&self) -> Lexeme<'_> {
        self.nodes[0].first()
    }

    fn case_label(&self) -> bool {
        self.nodes
            .iter()
            .any(|node| node.last().mark == Mark::CaseColon)
    }
}

struct Printer<'a> {
    source: &'a str,
}

impl Printer<'_> {
    fn newlines(&self, left: Lexeme<'_>, right: Lexeme<'_>) -> usize {
        self.source
            .get(left.span.end..right.span.start)
            .unwrap_or_default()
            .bytes()
            .filter(|&ch| ch == b'\n')
            .count()
    }

    fn rows<'a, 'n>(&self, nodes: &'n [Node<'a>], mode: Mark) -> Vec<Row<'a, 'n>> {
        let mut rows = Vec::new();
        let mut row = Row::default();
        let mut split = false;
        let mut has_code = false;
        for node in nodes {
            let first = node.first();
            if first.mark == Mark::End {
                // Newlines recreate the semicolon after any normal statement
                // ending. Keep an explicit semicolon if the lexer cannot.
                if first.span.start != first.span.end
                    && row.nodes.last().is_some_and(|last| {
                        !last.first().comment()
                            && !last.last().kind.is_some_and(can_end_statement)
                            && mode != Mark::Asm
                    })
                {
                    row.nodes.push(node);
                }
                split |= !row.nodes.is_empty();
                continue;
            }
            let gap = row
                .nodes
                .last()
                .map_or(0, |last| self.newlines(last.last(), first));
            let starts_item = first.mark == Mark::AsmLine
                || mode == Mark::Switch && matches!(first.kind, Some(T::Case | T::Default));
            if !row.nodes.is_empty()
                && (split && (!first.comment() || gap != 0)
                    || starts_item && has_code
                    || !has_code && gap > 1)
            {
                rows.push(std::mem::take(&mut row));
                row.blank_before = gap > 1;
                split = false;
                has_code = false;
            }
            row.nodes.push(node);
            has_code |= !first.comment();
            split |= first.mark == Mark::CaseColon || list(mode) && first.kind == Some(T::Comma);
        }
        if !row.nodes.is_empty() {
            rows.push(row);
        }
        rows
    }

    fn sequence(&self, nodes: &[Node<'_>], mode: Mark, depth: usize) -> String {
        let mut rows = self.rows(nodes, mode);
        if mode == Mark::DeclarationGroup(T::Import) {
            self.sort_imports(&mut rows);
        }
        if aligns_columns(mode) {
            return self.aligned(&rows, mode, depth);
        }
        let mut output = String::new();
        let mut at = 0;
        let mut case_body = false;
        while at < rows.len() {
            let row = &rows[at];
            if at != 0 {
                output.push('\n');
                if row.blank_before {
                    output.push('\n');
                }
            }
            let label = row.case_label();
            let row_depth = depth + usize::from(case_body && !label);
            if matches!(mode, Mark::Block | Mark::Switch)
                && let Some((end, kind, items)) = self.declaration_run(&rows, at)
            {
                output.push_str(&"    ".repeat(row_depth));
                output.push_str(rows[at].first().text);
                output.push_str(" (\n");
                if kind == T::Import {
                    let mut items = items;
                    self.sort_imports(&mut items);
                    output.push_str(&self.aligned(&items, Mark::Plain, row_depth + 1));
                } else {
                    output.push_str(&self.aligned(
                        &items,
                        Mark::DeclarationGroup(kind),
                        row_depth + 1,
                    ));
                }
                output.push('\n');
                output.push_str(&"    ".repeat(row_depth));
                output.push(')');
                at = end;
            } else {
                output.push_str(&self.row(row, mode, row_depth).text);
                at += 1;
            }
            case_body |= label;
        }
        output
    }

    fn declaration_run<'a, 'n>(
        &self,
        rows: &[Row<'a, 'n>],
        start: usize,
    ) -> Option<(usize, T, Vec<Row<'a, 'n>>)> {
        let kind = rows[start].first().kind?;
        if !matches!(kind, T::Import | T::Var | T::Const) {
            return None;
        }
        let mut items = Vec::new();
        let mut end = start;
        for row in &rows[start..] {
            if row.first().kind != Some(kind) || end != start && row.blank_before {
                break;
            }
            let spec = &row.nodes[1..];
            if let Some(group) = spec
                .iter()
                .find(|node| node.first().mark == Mark::DeclarationGroup(kind))
            {
                let Node::Group { open, body, .. } = group else {
                    unreachable!()
                };
                if spec.len() != 1 || self.opener_comments(*open, body) > 0 {
                    break;
                }
                let group_rows = self.rows(body, Mark::DeclarationGroup(kind));
                if group_rows
                    .last()
                    .is_none_or(|row| row.nodes.iter().all(|node| node.first().comment()))
                {
                    break;
                }
                items.extend(group_rows);
            } else {
                items.push(Row {
                    nodes: spec.to_vec(),
                    blank_before: false,
                });
            }
            end += 1;
        }
        (end > start + 1).then_some((end, kind, items))
    }

    fn sort_imports(&self, rows: &mut [Row<'_, '_>]) {
        let key = |row: &Row<'_, '_>| {
            row.nodes.iter().find_map(|node| {
                let atom = node.first();
                (atom.kind == Some(T::StringLit))
                    .then(|| crate::string_literal::decode(atom.text).expect("validated literal"))
            })
        };
        let mut start = 0;
        while start < rows.len() {
            if key(&rows[start]).is_none() {
                start += 1;
                continue;
            }
            let end = (start + 1..rows.len())
                .find(|&i| rows[i].blank_before || key(&rows[i]).is_none())
                .unwrap_or(rows.len());
            let blank_before = rows[start].blank_before;
            rows[start].blank_before = false;
            rows[start..end].sort_by_cached_key(key);
            rows[start].blank_before = blank_before;
            start = end;
        }
    }

    fn aligned(&self, rows: &[Row<'_, '_>], mode: Mark, depth: usize) -> String {
        let mut rendered: Vec<_> = rows.iter().map(|row| self.row(row, mode, depth)).collect();
        let boundaries = (1..rows.len()).filter(|&i| {
            let row = &rows[i];
            row.blank_before || row.first().comment()
        });
        let mut start = 0;
        for end in boundaries.chain(std::iter::once(rows.len())) {
            align_columns(&mut rendered[start..end]);
            start = end;
        }
        let mut output = String::new();
        for (row, rendered) in rows.iter().zip(rendered) {
            if !output.is_empty() {
                output.push('\n');
                if row.blank_before {
                    output.push('\n');
                }
            }
            output.push_str(&rendered.text);
        }
        output
    }

    fn row(&self, row: &Row<'_, '_>, mode: Mark, depth: usize) -> Rendered {
        let mut rendered = Rendered::default();
        let last_code = row.nodes.iter().rposition(|node| !node.first().comment());
        let mut previous = None;
        let mut saw_code = false;
        let mut syntax_line = true;
        for (i, node) in row.nodes.iter().enumerate() {
            let first = node.first();
            match previous {
                None => rendered.text.push_str(&"    ".repeat(depth)),
                Some(left) => {
                    if saw_code && self.after_comment_newline(left, first) {
                        syntax_line = false;
                    }
                    self.separator(left, first, depth, &mut rendered.text);
                }
            }
            if !saw_code && !first.comment() {
                rendered.line_start = rendered.text.rfind('\n').map_or(0, |pos| pos + 1);
                saw_code = true;
            }
            if saw_code && syntax_line {
                if first.kind == Some(T::Assign)
                    && matches!(mode, Mark::DeclarationGroup(T::Const | T::Var))
                    && rendered.columns[1].is_none()
                {
                    rendered.columns[1] = Some(rendered.text.len());
                }
                if aligns_columns(mode)
                    && first.comment()
                    && last_code == i.checked_sub(1)
                    && i != 0
                {
                    rendered.columns[2] = Some(rendered.text.len());
                }
            }
            let start = rendered.text.len();
            self.node(node, depth, &mut rendered.text);
            if first.kind == Some(T::Colon)
                && syntax_line
                && matches!(
                    mode,
                    Mark::Struct | Mark::NamedComposite | Mark::DeclarationGroup(T::Const | T::Var)
                )
                && rendered.columns[0].is_none()
            {
                rendered.columns[0] = Some(rendered.text.len());
            }
            if saw_code && rendered.text[start..].contains('\n') {
                syntax_line = false;
            }
            if list(mode) && Some(i) == last_code && first.kind != Some(T::Comma) {
                rendered.text.push(',');
            }
            previous = Some(node.last());
        }
        rendered
    }

    fn node(&self, node: &Node<'_>, depth: usize, output: &mut String) {
        let Node::Group { open, body, close } = node else {
            output.push_str(node.first().text);
            return;
        };
        output.push_str(open.text);
        if !body.is_empty() {
            if line_group(open.mark) || list(open.mark) && self.multiline(*open, body, *close) {
                let inline = self.opener_comments(*open, body);
                for node in &body[..inline] {
                    output.push(' ');
                    output.push_str(node.first().text);
                }
                output.push('\n');
                if inline != body.len() {
                    output.push_str(&self.sequence(&body[inline..], open.mark, depth + 1));
                    output.push('\n');
                }
                output.push_str(&"    ".repeat(depth));
            } else {
                let mut previous = *open;
                for node in body {
                    self.separator(previous, node.first(), depth + 1, output);
                    self.node(node, depth, output);
                    previous = node.last();
                }
                self.separator(previous, *close, depth, output);
            }
        }
        output.push_str(close.text);
    }

    fn opener_comments(&self, open: Lexeme<'_>, body: &[Node<'_>]) -> usize {
        let mut previous = open;
        for (i, node) in body.iter().enumerate() {
            let comment = node.first();
            if !comment.comment()
                || self.newlines(previous, comment) > 0
                || !comment.line_comment()
                    && body
                        .get(i + 1)
                        .is_some_and(|next| self.newlines(comment, next.first()) == 0)
            {
                return i;
            }
            previous = comment;
        }
        body.len()
    }

    fn after_comment_newline(&self, left: Lexeme<'_>, right: Lexeme<'_>) -> bool {
        left.line_comment() || (left.comment() || right.comment()) && self.newlines(left, right) > 0
    }

    fn separator(&self, left: Lexeme<'_>, right: Lexeme<'_>, depth: usize, output: &mut String) {
        if self.after_comment_newline(left, right) {
            output.push('\n');
            if self.newlines(left, right) > 1 {
                output.push('\n');
            }
            output.push_str(&"    ".repeat(depth));
        } else if space_between(left, right) {
            output.push(' ');
        }
    }

    fn multiline(&self, open: Lexeme<'_>, body: &[Node<'_>], close: Lexeme<'_>) -> bool {
        if line_group(open.mark) {
            return true;
        }
        if list(open.mark)
            && body
                .iter()
                .rev()
                .find(|node| !node.first().comment())
                .is_some_and(|last| last.first().kind == Some(T::Comma))
        {
            return true;
        }
        let mut previous = open;
        for node in body {
            let first = node.first();
            if first.line_comment()
                || first.text.contains('\n')
                || (previous.comment() || first.comment()) && self.newlines(previous, first) > 0
            {
                return true;
            }
            if let Node::Group { open, body, close } = node
                && self.multiline(*open, body, *close)
                && !body.is_empty()
            {
                return true;
            }
            previous = node.last();
        }
        previous.comment() && self.newlines(previous, close) > 0
    }
}

#[derive(Default)]
struct Rendered {
    text: String,
    columns: [Option<usize>; 3],
    line_start: usize,
}

fn align_columns(rows: &mut [Rendered]) {
    for column in 0..3 {
        let width = |row: &Rendered| {
            row.columns[column].map(|offset| row.text[row.line_start..offset].chars().count())
        };
        if let Some(max) = rows.iter().filter_map(width).max() {
            for row in &mut *rows {
                if let Some(offset) = row.columns[column] {
                    let padding = max - width(row).unwrap_or(0);
                    row.text.insert_str(offset, &" ".repeat(padding));
                    for following in row.columns[column + 1..].iter_mut().flatten() {
                        *following += padding;
                    }
                }
            }
        }
    }
}

fn list(mark: Mark) -> bool {
    matches!(
        mark,
        Mark::List | Mark::ResultList | Mark::Composite | Mark::NamedComposite
    )
}

fn line_group(mark: Mark) -> bool {
    matches!(
        mark,
        Mark::Block | Mark::Switch | Mark::Struct | Mark::Asm | Mark::DeclarationGroup(_)
    )
}

fn aligns_columns(mark: Mark) -> bool {
    matches!(
        mark,
        Mark::Struct | Mark::NamedComposite | Mark::Asm | Mark::DeclarationGroup(T::Const | T::Var)
    )
}

fn space_between(left: Lexeme<'_>, right: Lexeme<'_>) -> bool {
    if matches!(right.kind, Some(T::RBrace | T::RBracket | T::RParen)) {
        return false;
    }
    if right.kind == Some(T::Semi) {
        return matches!(left.kind, Some(T::For | T::If));
    }
    if matches!(
        right.kind,
        Some(T::Comma | T::Colon | T::Increment | T::Decrement)
    ) {
        return false;
    }
    if left.comment() || right.comment() {
        return true;
    }
    if matches!(left.kind, Some(T::LBrace | T::LBracket | T::LParen)) {
        return false;
    }
    if left.kind == Some(T::Dot) {
        return false;
    }
    if right.kind == Some(T::Dot) {
        return matches!(left.kind, Some(T::IntLit | T::FloatLit));
    }
    if matches!(
        right.mark,
        Mark::Tight | Mark::List | Mark::Composite | Mark::NamedComposite
    ) || right.mark == Mark::TightPrefix && right.kind == Some(T::Star)
    {
        return false;
    }
    if matches!(left.mark, Mark::Prefix | Mark::TightPrefix) {
        return matches!(
            (left.kind, right.kind),
            (Some(T::Plus), Some(T::Plus))
                | (Some(T::Minus), Some(T::Minus))
                | (Some(T::Amp), Some(T::Amp | T::Caret))
        );
    }
    true
}
