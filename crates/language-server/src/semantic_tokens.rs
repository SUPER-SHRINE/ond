use std::collections::{BTreeMap, BTreeSet, HashMap};

use compiler::ir::ast;
use compiler::source::Span;

use crate::completion::{BuiltinInfo, builtin_info};
use crate::hover_reference::{ResolvedTarget, resolve_reference};

const NAMESPACE_TOKEN_TYPE: u32 = 0;
const TYPE_TOKEN_TYPE: u32 = 1;
const FUNCTION_TOKEN_TYPE: u32 = 2;
const PROPERTY_TOKEN_TYPE: u32 = 3;
const VARIABLE_TOKEN_TYPE: u32 = 4;
const RECEIVER_TOKEN_TYPE: u32 = 5;
const METHOD_TOKEN_TYPE: u32 = 6;
const PARAMETER_TOKEN_TYPE: u32 = 7;
const READONLY_TOKEN_MODIFIER: u32 = 1;
const DECLARATION_TOKEN_MODIFIER: u32 = 1 << 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Identifier,
    String,
    Dot,
    Other,
}

#[derive(Debug)]
struct Token<'a> {
    kind: TokenKind,
    text: &'a str,
    start: usize,
    end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SemanticToken {
    line: u32,
    start: u32,
    length: u32,
    token_type: u32,
    token_modifiers: u32,
}

pub fn package_semantic_tokens(text: &str) -> Vec<u32> {
    semantic_tokens(text, None, None, None)
}

pub fn project_semantic_tokens(
    text: &str,
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
) -> Vec<u32> {
    semantic_tokens(text, Some((project, package, file)), None, None)
}

pub(crate) fn snapshot_semantic_tokens(
    text: &str,
    project: &ast::Project,
    package: &ast::Package,
    file: &ast::File,
    sources: &compiler::source::SourceDb,
) -> Vec<u32> {
    semantic_tokens(text, Some((project, package, file)), None, Some(sources))
}

pub fn indexed_semantic_tokens(text: &str, project: &ast::Project) -> Vec<u32> {
    let styles = indexed_styles(project);
    semantic_tokens(text, None, Some(&styles), None)
}

fn semantic_tokens(
    text: &str,
    context: Option<(&ast::Project, &ast::Package, &ast::File)>,
    indexed: Option<&HashMap<String, Option<SemanticStyle>>>,
    sources: Option<&compiler::source::SourceDb>,
) -> Vec<u32> {
    let tokens = lex(text);
    let mut package_names = BTreeSet::new();
    let mut highlighted = BTreeMap::new();

    for window in tokens.windows(2) {
        if window[0].kind == TokenKind::Identifier
            && window[0].text == "package"
            && window[1].kind == TokenKind::Identifier
        {
            highlighted.insert(window[1].start, (SemanticStyle::Namespace, false));
        }
        if window[0].kind == TokenKind::Identifier
            && window[0].text == "import"
            && window[1].kind == TokenKind::String
        {
            if let Some(name) = imported_package_name(window[1].text) {
                package_names.insert(name);
            }
        }
    }

    for window in tokens.windows(2) {
        if window[0].kind == TokenKind::Identifier
            && package_names.contains(window[0].text)
            && window[1].kind == TokenKind::Dot
            && sources.is_none()
        {
            highlighted.insert(window[0].start, (SemanticStyle::Namespace, false));
        }
    }

    if let Some((project, package, file)) = context {
        let declarations = declaration_styles(project);
        for token in &tokens {
            if token.kind != TokenKind::Identifier {
                continue;
            }
            let token_span = Span::new(file.file_id, token.start, token.end);
            let style = declarations
                .get(&token_span)
                .copied()
                .map(|style| (style, true))
                .or_else(|| {
                    let resolved = if let Some(sources) = sources {
                        crate::role_context::resolve_reference(project, sources, file, token.start)?
                    } else {
                        resolve_reference(project, package, file, token.start)?
                    };
                    if resolved.reference != token_span {
                        return None;
                    }
                    match resolved.target {
                        ResolvedTarget::Declaration(target) => declarations
                            .get(&target)
                            .copied()
                            .map(|style| (style, false)),
                        ResolvedTarget::Package(_) => Some((SemanticStyle::Namespace, false)),
                    }
                });
            if let Some(style) = style {
                highlighted.insert(token.start, style);
            }
        }
    } else if let Some(indexed) = indexed {
        for token in &tokens {
            if token.kind == TokenKind::Identifier
                && let Some(Some(style)) = indexed.get(token.text)
            {
                highlighted.insert(token.start, (*style, false));
            }
        }
    }

    let semantic_tokens = tokens
        .iter()
        .filter_map(|token| {
            let (style, declaration) = highlighted.get(&token.start)?;
            let (line, start) = lsp_position(text, token.start);
            Some(SemanticToken {
                line,
                start,
                length: text[token.start..token.end]
                    .encode_utf16()
                    .count()
                    .try_into()
                    .unwrap_or(u32::MAX),
                token_type: style.token_type(),
                token_modifiers: style.token_modifiers()
                    | if *declaration {
                        DECLARATION_TOKEN_MODIFIER
                    } else {
                        0
                    },
            })
        })
        .collect::<Vec<_>>();

    encode_semantic_tokens(&semantic_tokens)
}

pub(crate) fn builtin_call_at(text: &str, offset: usize) -> Option<(BuiltinInfo, usize, usize)> {
    let tokens = lex(text);
    tokens.windows(2).find_map(|window| {
        let name = &window[0];
        let open = &window[1];
        if name.kind == TokenKind::Identifier
            && name.start <= offset
            && offset < name.end
            && open.kind == TokenKind::Other
            && open.text == "("
        {
            Some((builtin_info(name.text)?, name.start, name.end))
        } else {
            None
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SemanticStyle {
    Namespace,
    Type,
    Function,
    Method,
    Parameter,
    Variable,
    Constant,
    Field,
    Receiver,
}

impl SemanticStyle {
    fn token_type(self) -> u32 {
        match self {
            Self::Namespace => NAMESPACE_TOKEN_TYPE,
            Self::Type => TYPE_TOKEN_TYPE,
            Self::Function => FUNCTION_TOKEN_TYPE,
            Self::Method => METHOD_TOKEN_TYPE,
            Self::Parameter => PARAMETER_TOKEN_TYPE,
            Self::Variable => VARIABLE_TOKEN_TYPE,
            Self::Field => PROPERTY_TOKEN_TYPE,
            Self::Constant => VARIABLE_TOKEN_TYPE,
            Self::Receiver => RECEIVER_TOKEN_TYPE,
        }
    }

    fn token_modifiers(self) -> u32 {
        match self {
            Self::Constant => READONLY_TOKEN_MODIFIER,
            _ => 0,
        }
    }
}

fn declaration_styles(project: &ast::Project) -> HashMap<Span, SemanticStyle> {
    let mut declarations = HashMap::new();
    for package in &project.packages {
        for file in &package.files {
            for decl in &file.decls {
                collect_top_level_decl(decl, &mut declarations);
            }
        }
    }
    declarations
}

fn indexed_styles(project: &ast::Project) -> HashMap<String, Option<SemanticStyle>> {
    let mut styles = HashMap::new();
    for package in &project.packages {
        for file in &package.files {
            for decl in &file.decls {
                collect_indexed_top_level_decl(decl, &mut styles);
            }
        }
    }
    styles
}

fn collect_indexed_top_level_decl(
    decl: &ast::TopLevelDecl,
    styles: &mut HashMap<String, Option<SemanticStyle>>,
) {
    match decl {
        ast::TopLevelDecl::Const(decl) => collect_indexed_const_decl(decl, styles),
        ast::TopLevelDecl::Var(decl) => {
            for spec in &decl.specs {
                if let Some(ty) = &spec.ty {
                    collect_indexed_type(ty, styles);
                }
            }
        }
        ast::TopLevelDecl::Type(decl) => {
            for spec in &decl.specs {
                insert_indexed_style(styles, &spec.name.name, SemanticStyle::Type);
                collect_indexed_type(&spec.ty, styles);
            }
        }
        ast::TopLevelDecl::Func(decl) => {
            insert_indexed_style(styles, &decl.name.name, SemanticStyle::Function);
            if let Some(receiver) = &decl.receiver {
                insert_indexed_style(styles, &receiver.name.name, SemanticStyle::Receiver);
                collect_indexed_type(&receiver.ty, styles);
            }
            for param in &decl.signature.params {
                collect_indexed_type(&param.ty, styles);
            }
            for result in &decl.signature.results {
                collect_indexed_type(result, styles);
            }
            collect_indexed_block(&decl.body, styles);
        }
        ast::TopLevelDecl::Operator(_) => {}
    }
}

fn collect_indexed_const_decl(
    decl: &ast::ConstDecl,
    styles: &mut HashMap<String, Option<SemanticStyle>>,
) {
    for spec in &decl.specs {
        for name in &spec.names {
            insert_indexed_style(styles, &name.name, SemanticStyle::Constant);
        }
        if let Some(ty) = &spec.ty {
            collect_indexed_type(ty, styles);
        }
    }
}

fn collect_indexed_type(ty: &ast::Type, styles: &mut HashMap<String, Option<SemanticStyle>>) {
    match ty {
        ast::Type::Named(_) => {}
        ast::Type::Pointer(inner, _) | ast::Type::RawPointer(inner, _) => {
            collect_indexed_type(inner, styles)
        }
        ast::Type::Array { element, .. } | ast::Type::Slice(element, _) => {
            collect_indexed_type(element, styles)
        }
        ast::Type::Map { key, value, .. } => {
            collect_indexed_type(key, styles);
            collect_indexed_type(value, styles);
        }
        ast::Type::Struct { fields, .. } => {
            for field in fields {
                if !field.embedded {
                    insert_indexed_style(styles, &field.name.name, SemanticStyle::Field);
                }
                collect_indexed_type(&field.ty, styles);
            }
        }
        ast::Type::Func { signature, .. } => collect_indexed_signature(signature, styles),
        ast::Type::Interface { members, .. } => {
            for member in members {
                if let ast::InterfaceMember::Method(name, signature) = member {
                    insert_indexed_style(styles, &name.name, SemanticStyle::Method);
                    collect_indexed_signature(signature, styles);
                }
            }
        }
    }
}

fn collect_indexed_signature(
    signature: &ast::TypeSignature,
    styles: &mut HashMap<String, Option<SemanticStyle>>,
) {
    for ty in signature
        .params
        .iter()
        .map(|param| &param.ty)
        .chain(&signature.results)
    {
        collect_indexed_type(ty, styles);
    }
}

fn collect_indexed_block(block: &ast::Block, styles: &mut HashMap<String, Option<SemanticStyle>>) {
    for stmt in &block.statements {
        match stmt {
            ast::Stmt::Const(decl) => collect_indexed_const_decl(decl, styles),
            ast::Stmt::Var(decl) => {
                for spec in &decl.specs {
                    if let Some(ty) = &spec.ty {
                        collect_indexed_type(ty, styles);
                    }
                }
            }
            ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => {
                collect_indexed_block(block, styles)
            }
            ast::Stmt::Defer(stmt) => {
                if let Some(body) = crate::util::deferred_lambda(stmt) {
                    collect_indexed_block(body, styles);
                }
            }
            ast::Stmt::If(stmt) => {
                if let Some(init) = stmt.init.as_deref() {
                    collect_indexed_stmt(init, styles);
                }
                collect_indexed_block(&stmt.then_block, styles);
                if let Some(other) = stmt.else_branch.as_deref() {
                    collect_indexed_stmt(other, styles);
                }
            }
            ast::Stmt::Switch(stmt) => {
                for clause in &stmt.clauses {
                    collect_indexed_block(&clause.body, styles);
                }
            }
            ast::Stmt::For(stmt) => {
                if let ast::ForKind::ThreeClause { init, post, .. } = &stmt.kind {
                    if let Some(init) = init.as_deref() {
                        collect_indexed_stmt(init, styles);
                    }
                    if let Some(post) = post.as_deref() {
                        collect_indexed_stmt(post, styles);
                    }
                }
                collect_indexed_block(&stmt.body, styles);
            }
            _ => {}
        }
    }
}

fn collect_indexed_stmt(stmt: &ast::Stmt, styles: &mut HashMap<String, Option<SemanticStyle>>) {
    match stmt {
        ast::Stmt::Const(decl) => collect_indexed_const_decl(decl, styles),
        ast::Stmt::Var(decl) => {
            for spec in &decl.specs {
                if let Some(ty) = &spec.ty {
                    collect_indexed_type(ty, styles);
                }
            }
        }
        ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => collect_indexed_block(block, styles),
        ast::Stmt::Defer(defer) => {
            if let Some(body) = crate::util::deferred_lambda(defer) {
                collect_indexed_block(body, styles);
            }
        }
        ast::Stmt::If(stmt) => {
            collect_indexed_block(&stmt.then_block, styles);
            if let Some(other) = stmt.else_branch.as_deref() {
                collect_indexed_stmt(other, styles);
            }
        }
        ast::Stmt::Switch(stmt) => {
            for clause in &stmt.clauses {
                collect_indexed_block(&clause.body, styles);
            }
        }
        ast::Stmt::For(stmt) => collect_indexed_block(&stmt.body, styles),
        _ => {}
    }
}

fn insert_indexed_style(
    styles: &mut HashMap<String, Option<SemanticStyle>>,
    name: &str,
    style: SemanticStyle,
) {
    styles
        .entry(name.to_string())
        .and_modify(|current| {
            if *current != Some(style) {
                *current = None;
            }
        })
        .or_insert(Some(style));
}

fn collect_top_level_decl(
    decl: &ast::TopLevelDecl,
    declarations: &mut HashMap<Span, SemanticStyle>,
) {
    match decl {
        ast::TopLevelDecl::Const(decl) => collect_const_decl(decl, declarations),
        ast::TopLevelDecl::Var(decl) => {
            for spec in &decl.specs {
                for name in &spec.names {
                    declarations.insert(name.span, SemanticStyle::Variable);
                }
                if let Some(ty) = &spec.ty {
                    collect_type(ty, declarations);
                }
            }
        }
        ast::TopLevelDecl::Type(decl) => {
            for spec in &decl.specs {
                declarations.insert(spec.name.span, SemanticStyle::Type);
                collect_type(&spec.ty, declarations);
            }
        }
        ast::TopLevelDecl::Func(decl) => {
            declarations.insert(
                decl.name.span,
                if decl.receiver.is_some() {
                    SemanticStyle::Method
                } else {
                    SemanticStyle::Function
                },
            );
            if let Some(receiver) = &decl.receiver {
                declarations.insert(receiver.name.span, SemanticStyle::Receiver);
                collect_type(&receiver.ty, declarations);
            }
            for param in &decl.signature.params {
                declarations.insert(param.name.span, SemanticStyle::Parameter);
                collect_type(&param.ty, declarations);
            }
            for name in decl.signature.result_names.values() {
                declarations.insert(name.span, SemanticStyle::Variable);
            }
            for result in &decl.signature.results {
                collect_type(result, declarations);
            }
            collect_block(&decl.body, declarations);
        }
        ast::TopLevelDecl::Operator(decl) => {
            if let Some(receiver) = decl.signature.params.first() {
                declarations.insert(receiver.name.span, SemanticStyle::Receiver);
                collect_type(&receiver.ty, declarations);
            }
            for param in decl.signature.params.iter().skip(1) {
                declarations.insert(param.name.span, SemanticStyle::Parameter);
                collect_type(&param.ty, declarations);
            }
            for name in decl.signature.result_names.values() {
                declarations.insert(name.span, SemanticStyle::Variable);
            }
            for result in &decl.signature.results {
                collect_type(result, declarations);
            }
            collect_block(&decl.body, declarations);
        }
    }
}

fn collect_const_decl(decl: &ast::ConstDecl, declarations: &mut HashMap<Span, SemanticStyle>) {
    for spec in &decl.specs {
        for name in &spec.names {
            declarations.insert(name.span, SemanticStyle::Constant);
        }
        if let Some(ty) = &spec.ty {
            collect_type(ty, declarations);
        }
    }
}

fn collect_type(ty: &ast::Type, declarations: &mut HashMap<Span, SemanticStyle>) {
    match ty {
        ast::Type::Named(_) => {}
        ast::Type::Pointer(inner, _) | ast::Type::RawPointer(inner, _) => {
            collect_type(inner, declarations)
        }
        ast::Type::Array { element, .. } | ast::Type::Slice(element, _) => {
            collect_type(element, declarations)
        }
        ast::Type::Map { key, value, .. } => {
            collect_type(key, declarations);
            collect_type(value, declarations);
        }
        ast::Type::Struct { fields, .. } => {
            for field in fields {
                if !field.embedded {
                    declarations.insert(field.name.span, SemanticStyle::Field);
                }
                collect_type(&field.ty, declarations);
            }
        }
        ast::Type::Func { signature, .. } => collect_signature(signature, declarations),
        ast::Type::Interface { members, .. } => {
            for member in members {
                if let ast::InterfaceMember::Method(name, signature) = member {
                    declarations.insert(name.span, SemanticStyle::Method);
                    collect_signature(signature, declarations);
                }
            }
        }
    }
}

fn collect_signature(
    signature: &ast::TypeSignature,
    declarations: &mut HashMap<Span, SemanticStyle>,
) {
    for param in &signature.params {
        if let Some(name) = &param.name {
            declarations.insert(name.span, SemanticStyle::Parameter);
        }
        collect_type(&param.ty, declarations);
    }
    for name in signature.result_names.values() {
        declarations.insert(name.span, SemanticStyle::Parameter);
    }
    for result in &signature.results {
        collect_type(result, declarations);
    }
}

fn collect_block(block: &ast::Block, declarations: &mut HashMap<Span, SemanticStyle>) {
    for stmt in &block.statements {
        collect_stmt(stmt, declarations);
    }
}

fn collect_stmt(stmt: &ast::Stmt, declarations: &mut HashMap<Span, SemanticStyle>) {
    match stmt {
        ast::Stmt::InlineAssembly(_) => {}
        ast::Stmt::Const(decl) => collect_const_decl(decl, declarations),
        ast::Stmt::Var(decl) => {
            for spec in &decl.specs {
                for name in &spec.names {
                    declarations.insert(name.span, SemanticStyle::Variable);
                }
                if let Some(ty) = &spec.ty {
                    collect_type(ty, declarations);
                }
            }
        }
        ast::Stmt::ShortVar(decl) => {
            for name in &decl.names {
                declarations.insert(name.span, SemanticStyle::Variable);
            }
        }
        ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => collect_block(block, declarations),
        ast::Stmt::Defer(stmt) => {
            if let Some(body) = crate::util::deferred_lambda(stmt) {
                collect_block(body, declarations);
            }
        }
        ast::Stmt::If(stmt) => {
            if let Some(init) = stmt.init.as_deref() {
                collect_stmt(init, declarations);
            }
            collect_block(&stmt.then_block, declarations);
            if let Some(other) = stmt.else_branch.as_deref() {
                collect_stmt(other, declarations);
            }
        }
        ast::Stmt::Switch(stmt) => {
            for clause in &stmt.clauses {
                collect_block(&clause.body, declarations);
            }
        }

        ast::Stmt::For(stmt) => {
            if let ast::ForKind::ThreeClause { init, post, .. } = &stmt.kind {
                if let Some(init) = init.as_deref() {
                    collect_stmt(init, declarations);
                }
                if let Some(post) = post.as_deref() {
                    collect_stmt(post, declarations);
                }
            }
            if let ast::ForKind::Iteration { bindings, .. } = &stmt.kind {
                for name in bindings.iter().filter(|name| name.name != "_") {
                    declarations.insert(name.span, SemanticStyle::Variable);
                }
            }
            collect_block(&stmt.body, declarations);
        }
        ast::Stmt::Assign(_)
        | ast::Stmt::Expr(_)
        | ast::Stmt::Return(_)
        | ast::Stmt::Break(_)
        | ast::Stmt::Continue(_)
        | ast::Stmt::Fallthrough(_)
        | ast::Stmt::Trap { .. } => {}
    }
}

fn imported_package_name(literal: &str) -> Option<&str> {
    let path = literal.strip_prefix('"')?.strip_suffix('"')?;
    path.rsplit('/').find(|component| !component.is_empty())
}

fn encode_semantic_tokens(tokens: &[SemanticToken]) -> Vec<u32> {
    let mut data = Vec::with_capacity(tokens.len() * 5);
    let mut previous_line = 0;
    let mut previous_start = 0;

    for token in tokens {
        let delta_line = token.line - previous_line;
        let delta_start = if delta_line == 0 {
            token.start - previous_start
        } else {
            token.start
        };
        data.extend([
            delta_line,
            delta_start,
            token.length,
            token.token_type,
            token.token_modifiers,
        ]);
        previous_line = token.line;
        previous_start = token.start;
    }

    data
}

fn lsp_position(text: &str, offset: usize) -> (u32, u32) {
    let prefix = &text[..offset];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() as u32;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let character = text[line_start..offset].encode_utf16().count() as u32;
    (line, character)
}

fn lex(text: &str) -> Vec<Token<'_>> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                index += 2;
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                index += 2;
                while index < bytes.len() {
                    if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
                        index += 2;
                        break;
                    }
                    index += 1;
                }
            }
            b'"' => {
                let start = index;
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index = (index + 2).min(bytes.len());
                    } else if bytes[index] == b'"' {
                        index += 1;
                        break;
                    } else {
                        index += 1;
                    }
                }
                tokens.push(Token {
                    kind: TokenKind::String,
                    text: &text[start..index],
                    start,
                    end: index,
                });
            }
            b'`' => {
                let start = index;
                index += 1;
                while index < bytes.len() && bytes[index] != b'`' {
                    index += 1;
                }
                index = (index + 1).min(bytes.len());
                tokens.push(Token {
                    kind: TokenKind::String,
                    text: &text[start..index],
                    start,
                    end: index,
                });
            }
            b'.' => {
                tokens.push(Token {
                    kind: TokenKind::Dot,
                    text: &text[index..index + 1],
                    start: index,
                    end: index + 1,
                });
                index += 1;
            }
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                index += 1;
                while index < bytes.len()
                    && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
                {
                    index += 1;
                }
                tokens.push(Token {
                    kind: TokenKind::Identifier,
                    text: &text[start..index],
                    start,
                    end: index,
                });
            }
            byte if byte.is_ascii_whitespace() => index += 1,
            _ => {
                let start = index;
                let width = text[index..].chars().next().map_or(1, char::len_utf8);
                index += width;
                tokens.push(Token {
                    kind: TokenKind::Other,
                    text: &text[start..index],
                    start,
                    end: index,
                });
            }
        }
    }

    tokens
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use compiler::ir::ast;
    use compiler::source::SourceDb;

    use super::{indexed_semantic_tokens, package_semantic_tokens, project_semantic_tokens};

    #[test]
    fn highlights_declared_and_imported_package_names() {
        let source = "package main\n\nimport \"shared\"\n\nfunc run() {\n    shared.Read()\n}\n";
        assert_eq!(
            package_semantic_tokens(source),
            vec![0, 8, 4, 0, 0, 5, 4, 6, 0, 0]
        );
    }

    #[test]
    fn does_not_highlight_struct_receivers_or_comments() {
        let source = "package main\nimport \"shared\"\nfunc run() {\n    value.Field\n    // shared.Read()\n}\n";
        assert_eq!(package_semantic_tokens(source), vec![0, 8, 4, 0, 0]);
    }

    #[test]
    fn uses_utf16_columns_after_unicode_text() {
        let source = "/* 日本語 */ package main\nimport \"dir/shared\"\nshared.Read()\n";
        assert_eq!(
            package_semantic_tokens(source),
            vec![0, 18, 4, 0, 0, 2, 0, 6, 0, 0]
        );
    }

    #[test]
    fn classifies_type_constant_function_and_field_declarations_and_references() {
        let source = "package main\ntype Item struct { Value: u32; }\nconst Limit: u32 = 1\nfunc Read(item: Item) -> u32 { return item.Value + Limit; }\nfunc main() { Read(Item{Value: Limit}); }\n";
        let (project, package, file) = single_file_project(source);
        let decoded = decode(
            source,
            &project_semantic_tokens(source, &project, &package, &file),
        );

        assert!(decoded.contains(&("Item", 1, 2)), "{decoded:?}");
        assert!(decoded.contains(&("Limit", 4, 3)), "{decoded:?}");
        assert!(decoded.contains(&("Read", 2, 2)), "{decoded:?}");
        assert!(decoded.contains(&("Read", 2, 0)), "{decoded:?}");
        assert!(decoded.contains(&("Value", 3, 2)), "{decoded:?}");
        assert!(decoded.contains(&("Value", 3, 0)), "{decoded:?}");
        assert!(
            decoded
                .iter()
                .filter(|(name, token_type, _)| name == &"Item" && *token_type == 1)
                .count()
                >= 3
        );
        assert!(
            decoded
                .iter()
                .filter(|(name, token_type, _)| name == &"Limit" && *token_type == 4)
                .count()
                >= 3
        );
        assert!(
            decoded
                .iter()
                .filter(|(name, token_type, _)| name == &"Read" && *token_type == 2)
                .count()
                >= 2
        );
        assert!(
            decoded
                .iter()
                .filter(|(name, token_type, _)| name == &"Value" && *token_type == 3)
                .count()
                >= 3
        );
    }

    #[test]
    fn classifies_method_receiver_declaration_and_references_separately() {
        let source = "package main\ntype Counter struct {}\nfunc (counter: *Counter) Reset() { counter.Reset() }\nfunc main() {}\n";
        let (project, package, file) = single_file_project(source);
        let decoded = decode(
            source,
            &project_semantic_tokens(source, &project, &package, &file),
        );
        assert_eq!(
            decoded
                .iter()
                .filter(|(name, token_type, _)| name == &"counter" && *token_type == 5)
                .count(),
            2,
            "{decoded:?}"
        );
        assert!(decoded.contains(&("Reset", 6, 2)), "{decoded:?}");
        assert!(decoded.contains(&("Reset", 6, 0)), "{decoded:?}");
    }

    #[test]
    fn receiver_chains_classify_each_receiver_and_field() {
        let source = "package main\ntype Cache struct { t: u32; value: u32 }\ntype Store struct { cache: Cache; Level: u32 }\nfunc (store: *Store) Ready(t: u32) -> bool { if store.cache.t != t { store.cache.value = store.cache.t; return store.Level > store.cache.t }; return false }\n";
        let (project, package, file) = single_file_project(source);
        let decoded = decode(
            source,
            &project_semantic_tokens(source, &project, &package, &file),
        );

        assert_eq!(
            decoded
                .iter()
                .filter(|(name, token_type, _)| name == &"store" && *token_type == 5)
                .count(),
            6,
            "{decoded:?}"
        );
        for (field, expected_count) in [("cache", 5), ("t", 4), ("value", 2), ("Level", 2)] {
            let actual_count = decoded
                .iter()
                .filter(|(name, token_type, _)| name == &field && *token_type == 3)
                .count();
            assert_eq!(actual_count, expected_count, "field {field}: {decoded:?}");
        }
    }

    #[test]
    fn classifies_function_declaration_and_call_separately() {
        let source = "package main\nfunc NewList(value: u32) -> u32 { return value }\nfunc main() { value := NewList(1); _ = value }\n";
        let (project, package, file) = single_file_project(source);
        let decoded = decode(
            source,
            &project_semantic_tokens(source, &project, &package, &file),
        );

        assert!(decoded.contains(&("NewList", 2, 2)), "{decoded:?}");
        assert!(decoded.contains(&("NewList", 2, 0)), "{decoded:?}");
    }

    #[test]
    fn highlights_addressable_literal_type() {
        let source = "package main\ntype Element struct { value:u32 }\nfunc Allocate(count: u32) -> *Element { return &Element{value:count} }\n";
        let (project, package, file) = single_file_project(source);
        let decoded = decode(
            source,
            &project_semantic_tokens(source, &project, &package, &file),
        );

        assert!(decoded.contains(&("Element", 1, 2)), "{decoded:?}");
        assert!(decoded.contains(&("Element", 1, 0)), "{decoded:?}");
    }

    #[test]
    fn distinguishes_methods_parameters_variables_and_types() {
        let source = "package main\ntype Box struct { value: u32 }\nfunc (box: *Box) Read(fallback: u32) -> u32 { local := fallback; _ = box; return local }\noperator (box: *Box) +(index: u32) -> *u32 { _ = index; return &box.value }\n";
        let (project, package, file) = single_file_project(source);
        let decoded = decode(
            source,
            &project_semantic_tokens(source, &project, &package, &file),
        );

        assert!(decoded.contains(&("Read", 6, 2)), "{decoded:?}");
        assert!(decoded.contains(&("fallback", 7, 0)), "{decoded:?}");
        assert!(decoded.contains(&("index", 7, 0)), "{decoded:?}");
        assert!(decoded.contains(&("local", 4, 0)), "{decoded:?}");
        assert!(
            decoded
                .iter()
                .filter(|(name, token_type, _)| name == &"Box" && *token_type == 1)
                .count()
                == 3,
            "{decoded:?}"
        );
    }

    #[test]
    fn leaves_here_to_textmate_highlighting() {
        let source = "package main\nfunc main(){var location=here()}\n";
        let (project, package, file) = single_file_project(source);
        let decoded = decode(
            source,
            &project_semantic_tokens(source, &project, &package, &file),
        );

        assert!(!decoded.iter().any(|(name, _, _)| name == &"here"));
    }

    #[test]
    fn classifies_imported_members_by_their_declarations() {
        let main = "package main\nimport \"shared\"\nfunc main() { shared.Run(); var value: shared.Item; value = shared.Limit; }\n";
        let shared = "package shared\nfunc Run() {}\nconst Limit: u32 = 1\ntype Item u32\n";
        let mut sources = SourceDb::default();
        let main_id = sources.add_file(PathBuf::from("main.ond"), main.to_string());
        let shared_id = sources.add_file(PathBuf::from("shared.ond"), shared.to_string());
        let main_file = compiler::parse_source_file(main_id, main).unwrap();
        let shared_file = compiler::parse_source_file(shared_id, shared).unwrap();
        let main_package = ast::Package {
            logical_path: ".".to_string(),
            files: vec![main_file.clone()],
        };
        let project = ast::Project {
            packages: vec![
                main_package.clone(),
                ast::Package {
                    logical_path: "shared".to_string(),
                    files: vec![shared_file],
                },
            ],
        };
        let decoded = decode(
            main,
            &project_semantic_tokens(main, &project, &main_package, &main_file),
        );

        assert!(decoded.contains(&("shared", 0, 0)), "{decoded:?}");
        assert!(decoded.contains(&("Run", 2, 0)), "{decoded:?}");
        assert!(decoded.contains(&("Item", 1, 0)), "{decoded:?}");
        assert!(decoded.contains(&("Limit", 4, 1)), "{decoded:?}");
    }

    #[test]
    fn receiver_chains_classify_imported_nested_members_by_declaration() {
        let main = "package main\nfunc (self: *Store) F() { _ = self.cache.Direct; _ = self.cache.Named.Public; _ = self.cache.Anonymous.private }\nfunc (self: LocalPointer) Read() -> func() -> u32 { return func() -> u32 { return self.Cache.Pointer() } }\n";
        let helper = "package main\nimport types \"shared\"\ntype Store struct { cache: types.Cache }\ntype LocalPointer types.StorePointer\n";
        let shared = "package shared\ntype Cache struct { Direct: u32; Named: hidden; Anonymous: struct { private: u32 } }\ntype hidden struct { Public: u32 }\ntype StorePointer *Container\ntype Container struct { Cache: Cache }\nfunc (c: *Cache) Pointer() -> u32 { return c.Direct }\n";
        let mut sources = SourceDb::default();
        let main_id = sources.add_file(PathBuf::from("main.ond"), main.to_string());
        let helper_id = sources.add_file(PathBuf::from("helper.ond"), helper.to_string());
        let shared_id = sources.add_file(PathBuf::from("shared/shared.ond"), shared.to_string());
        let main_file = compiler::parse_source_file(main_id, main).unwrap();
        let helper_file = compiler::parse_source_file(helper_id, helper).unwrap();
        let shared_file = compiler::parse_source_file(shared_id, shared).unwrap();
        let main_package = ast::Package {
            logical_path: ".".to_string(),
            files: vec![main_file.clone(), helper_file],
        };
        let project = ast::Project {
            packages: vec![
                main_package.clone(),
                ast::Package {
                    logical_path: "shared".to_string(),
                    files: vec![shared_file],
                },
            ],
        };
        let decoded = decode(
            main,
            &project_semantic_tokens(main, &project, &main_package, &main_file),
        );
        assert!(decoded.contains(&("Direct", 3, 0)), "{decoded:?}");
        assert!(decoded.contains(&("Public", 3, 0)), "{decoded:?}");
        assert!(!decoded.contains(&("private", 3, 0)), "{decoded:?}");
        assert!(decoded.contains(&("Pointer", 6, 0)), "{decoded:?}");
    }

    #[test]
    fn receiver_chains_ignore_type_positions_and_pointer_depth() {
        let source = "package main\ntype Cache struct { T: u32 }\ntype Store struct { indirect: **Cache; cache: Cache }\nfunc Count() -> u32 { return 0 }\nfunc (self: *Store) F() { var v: self.cache.T; _ = self.indirect.T; f := func() -> u32 { self := Count(); return self.cache.T } }\n";
        let (project, package, file) = single_file_project(source);
        let decoded = decode(
            source,
            &project_semantic_tokens(source, &project, &package, &file),
        );
        assert!(!decoded.contains(&("T", 3, 0)), "{decoded:?}");
        assert_eq!(
            decoded
                .iter()
                .filter(|token| **token == ("self", 5, 0))
                .count(),
            1,
            "{decoded:?}"
        );
    }

    #[test]
    fn receiver_chains_respect_captured_value_addressability() {
        for (receiver, should_highlight) in [("self: Store", false), ("self: *Store", true)] {
            let source = format!(
                "package main\ntype Cache struct {{ T: u32 }}\ntype Store struct {{ cache: Cache }}\nfunc (c: *Cache) Pointer() -> u32 {{ return c.T }}\nfunc ({receiver}) F() -> func() -> u32 {{ return func() -> u32 {{ return self.cache.Pointer() }} }}\n"
            );
            let (project, package, file) = single_file_project(&source);
            let decoded = decode(
                &source,
                &project_semantic_tokens(&source, &project, &package, &file),
            );
            assert_eq!(
                decoded.contains(&("Pointer", 6, 0)),
                should_highlight,
                "{decoded:?}"
            );
            assert!(decoded.contains(&("self", 5, 0)), "{decoded:?}");
            assert!(decoded.contains(&("cache", 3, 0)), "{decoded:?}");
        }
    }

    #[test]
    fn receiver_chains_distinguish_local_constants_and_captured_variables() {
        for (body, should_highlight) in [
            (
                "const item: Store = Store{cache: Cache{T: 1}}; return func() -> u32 { return item.cache.Pointer() }",
                true,
            ),
            (
                "var (\n  item: Store\n  f = func() -> u32 { return item.cache.Pointer() }\n )\n return f",
                false,
            ),
        ] {
            let source = format!(
                "package main\ntype Cache struct {{ T: u32 }}\ntype Store struct {{ cache: Cache }}\nfunc (c: *Cache) Pointer() -> u32 {{ return c.T }}\nfunc F() -> func() -> u32 {{ {body} }}\n"
            );
            let (project, package, file) = single_file_project(&source);
            let decoded = decode(
                &source,
                &project_semantic_tokens(&source, &project, &package, &file),
            );
            assert_eq!(
                decoded.contains(&("Pointer", 6, 0)),
                should_highlight,
                "{decoded:?}"
            );
        }
    }

    #[test]
    fn retains_indexed_classifications_for_incomplete_source() {
        let valid = "package main\ntype Item struct { Value: u32; }\nconst Limit: u32 = 1\nfunc Read(item: Item) -> u32 { return item.Value + Limit; }\n";
        let incomplete = "package main\ntype Item struct { Value: u32; }\nconst Limit: u32 = 1\nfunc Read(item: Item) -> u32 { return item.Value + Limit\n";
        let (project, _, _) = single_file_project(valid);
        let decoded = decode(incomplete, &indexed_semantic_tokens(incomplete, &project));

        assert!(decoded.contains(&("Item", 1, 0)), "{decoded:?}");
        assert!(decoded.contains(&("Limit", 4, 1)), "{decoded:?}");
        assert!(decoded.contains(&("Read", 2, 0)), "{decoded:?}");
        assert!(decoded.contains(&("Value", 3, 0)), "{decoded:?}");
    }

    fn single_file_project(source: &str) -> (ast::Project, ast::Package, ast::File) {
        let mut sources = SourceDb::default();
        let file_id = sources.add_file(PathBuf::from("main.ond"), source.to_string());
        let file = compiler::parse_source_file(file_id, source).unwrap();
        let package = ast::Package {
            logical_path: ".".to_string(),
            files: vec![file.clone()],
        };
        let project = ast::Project {
            packages: vec![package.clone()],
        };
        (project, package, file)
    }

    fn decode<'a>(source: &'a str, data: &[u32]) -> Vec<(&'a str, u32, u32)> {
        let lines = source.lines().collect::<Vec<_>>();
        let mut line = 0;
        let mut start = 0;
        data.chunks_exact(5)
            .map(|token| {
                line += token[0];
                start = if token[0] == 0 {
                    start + token[1]
                } else {
                    token[1]
                };
                let text = &lines[line as usize][start as usize..(start + token[2]) as usize];
                (text, token[3], token[4])
            })
            .collect()
    }
}
