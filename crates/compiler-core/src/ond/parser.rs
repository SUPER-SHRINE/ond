struct Parser {
    source: String,
    file_id: FileId,
    tokens: Vec<Token>,
    cursor: usize,
    diagnostics: Diagnostics,
    header: HeaderMode,
    roles: Option<crate::roles::SourceRoles>,
    all_roles: bool,
    format_marks: Option<Vec<Mark>>,
    format_mark_undo: Option<Vec<(usize, Mark)>>,
}

impl Parser {
    fn new(file_id: FileId, tokens: Vec<Token>, source: &str) -> Self {
        Self {
            source: source.into(),
            file_id,
            tokens,
            cursor: 0,
            diagnostics: Diagnostics::new(),
            header: HeaderMode::None,
            roles: None,
            all_roles: false,
            format_marks: None,
            format_mark_undo: None,
        }
    }

    fn parse_file(&mut self) -> Result<ast::File, Diagnostics> {
        let package_span = self.expect(TokenKind::Package, "`package`")?;
        let package_name = self.expect_ident()?;
        self.expect_semi()?;

        let mut imports = Vec::new();
        let mut decls = Vec::new();
        self.source_items(&mut imports, &mut decls, false)?;
        self.validate_import_order(&imports, &decls)?;
        self.project_items(&mut imports, &mut decls);

        let end = self.current().span;
        if self.diagnostics.is_empty() {
            Ok(ast::File {
                file_id: self.file_id,
                span: Span::new(self.file_id, 0, end.end),
                package: ast::PackageClause {
                    name: package_name.name,
                    span: join_spans(package_span, package_name.span),
                },
                imports,
                decls,
            })
        } else {
            Err(mem::take(&mut self.diagnostics))
        }
    }

    fn parse_top_level_decl(&mut self) -> Result<ast::TopLevelDecl, Diagnostics> {
        if self.at(TokenKind::Identifier) && self.current().text == "operator" {
            return Ok(ast::TopLevelDecl::Operator(self.parse_operator_decl()?));
        }
        let decl = match self.current().kind {
            TokenKind::Const => ast::TopLevelDecl::Const(self.parse_const_decl()?),
            TokenKind::Var => ast::TopLevelDecl::Var(self.parse_var_decl()?),
            TokenKind::Type => ast::TopLevelDecl::Type(self.parse_type_decl()?),
            TokenKind::Func => ast::TopLevelDecl::Func(self.parse_func_decl()?),
            _ => return Err(self.error_here("expected top-level declaration")),
        };
        Ok(decl)
    }

    fn parse_operator_decl(&mut self) -> Result<ast::OperatorDecl, Diagnostics> {
        let start = self.bump().span;
        self.expect(TokenKind::LParen, "`(`")?;
        let receiver_name = self.expect_binding_ident()?;
        self.expect(TokenKind::Colon, "`:`")?;
        let receiver_ty = self.parse_type()?;
        let receiver = ast::Field {
            span: join_spans(receiver_name.span, type_span(&receiver_ty)),
            name: receiver_name,
            ty: receiver_ty,
            embedded: false,
        };
        self.expect(TokenKind::RParen, "`)`")?;
        let name = match self.current().kind {
            TokenKind::Plus => {
                self.bump();
                ast::OperatorName::Add
            }
            TokenKind::Minus => {
                self.bump();
                ast::OperatorName::Sub
            }
            TokenKind::Star => {
                self.bump();
                ast::OperatorName::Mul
            }
            TokenKind::Slash => {
                self.bump();
                ast::OperatorName::Div
            }
            TokenKind::Percent => {
                self.bump();
                ast::OperatorName::Rem
            }
            _ => return Err(self.error_here("expected overloadable operator")),
        };
        let mut signature = self.parse_signature()?;
        if signature.variadic {
            return Err(self.error_here("operator signatures require fixed parameters"));
        }
        signature.params.insert(0, receiver);
        let body = self.parse_block()?;
        Ok(ast::OperatorDecl {
            name,
            signature,
            span: join_spans(start, body.span),
            body,
        })
    }

    fn parse_const_decl(&mut self) -> Result<ast::ConstDecl, Diagnostics> {
        let start = self.bump().span;
        if self.at(TokenKind::LParen) {
            self.mark(Mark::DeclarationGroup(TokenKind::Const));
            self.bump();
            let mut specs = Vec::new();
            while !self.at(TokenKind::RParen) {
                specs.push(self.parse_const_spec()?);
                self.expect_semi()?;
            }
            let end = self.expect(TokenKind::RParen, "`)`")?;
            Ok(ast::ConstDecl {
                specs,
                span: join_spans(start, end),
            })
        } else {
            let spec = self.parse_const_spec()?;
            Ok(ast::ConstDecl {
                span: join_spans(start, spec.span),
                specs: vec![spec],
            })
        }
    }

    fn parse_const_spec(&mut self) -> Result<ast::ConstSpec, Diagnostics> {
        let names = self.parse_identifier_list()?;
        let mut end = names
            .last()
            .map(|ident| ident.span)
            .unwrap_or(Span::synthetic());
        let ty = if self.at(TokenKind::Colon) {
            self.bump();
            let ty = self.parse_type()?;
            end = type_span(&ty);
            Some(ty)
        } else {
            None
        };
        self.expect(TokenKind::Assign, "`=`")?;
        let values = self.parse_expression_list()?;
        if let Some(value) = values.last() {
            end = value.span();
        }
        Ok(ast::ConstSpec {
            span: join_spans(names[0].span, end),
            names,
            ty,
            values,
        })
    }

    fn parse_var_decl(&mut self) -> Result<ast::VarDecl, Diagnostics> {
        let start = self.bump().span;
        if self.at(TokenKind::LParen) {
            self.mark(Mark::DeclarationGroup(TokenKind::Var));
            self.bump();
            let mut specs = Vec::new();
            while !self.at(TokenKind::RParen) {
                specs.push(self.parse_var_spec()?);
                self.expect_semi()?;
            }
            let end = self.expect(TokenKind::RParen, "`)`")?;
            Ok(ast::VarDecl {
                specs,
                span: join_spans(start, end),
            })
        } else {
            let spec = self.parse_var_spec()?;
            Ok(ast::VarDecl {
                span: join_spans(start, spec.span),
                specs: vec![spec],
            })
        }
    }

    fn parse_var_spec(&mut self) -> Result<ast::VarSpec, Diagnostics> {
        let names = self.parse_identifier_list()?;
        let mut ty = None;
        let mut values = Vec::new();
        let mut end = names
            .last()
            .map(|ident| ident.span)
            .unwrap_or(Span::synthetic());
        if self.at(TokenKind::Colon) {
            self.bump();
            let parsed = self.parse_type()?;
            end = type_span(&parsed);
            ty = Some(parsed);
        }
        if self.at(TokenKind::Assign) {
            self.bump();
            values = self.parse_expression_list()?;
            if let Some(value) = values.last() {
                end = value.span();
            }
        }
        Ok(ast::VarSpec {
            span: join_spans(names[0].span, end),
            names,
            ty,
            values,
        })
    }

    fn parse_type_decl(&mut self) -> Result<ast::TypeDecl, Diagnostics> {
        let start = self.bump().span;
        if self.at(TokenKind::LParen) {
            self.mark(Mark::DeclarationGroup(TokenKind::Type));
            self.bump();
            let mut specs = Vec::new();
            while !self.at(TokenKind::RParen) {
                specs.push(self.parse_type_spec()?);
                self.expect_semi()?;
            }
            let end = self.expect(TokenKind::RParen, "`)`")?;
            Ok(ast::TypeDecl {
                specs,
                span: join_spans(start, end),
            })
        } else {
            let spec = self.parse_type_spec()?;
            Ok(ast::TypeDecl {
                span: join_spans(start, spec.span),
                specs: vec![spec],
            })
        }
    }

    fn parse_type_spec(&mut self) -> Result<ast::TypeSpec, Diagnostics> {
        let name = self.expect_binding_ident()?;
        let ty = self.parse_type()?;
        Ok(ast::TypeSpec {
            span: join_spans(name.span, type_span(&ty)),
            name,
            ty,
        })
    }

    fn parse_func_decl(&mut self) -> Result<ast::FuncDecl, Diagnostics> {
        let start = self.bump().span;
        let receiver = if self.at(TokenKind::LParen) {
            self.bump();
            let name = self.expect_binding_ident()?;
            self.expect(TokenKind::Colon, "`:`")?;
            let ty = self.parse_type()?;
            let span = join_spans(name.span, type_span(&ty));
            self.expect(TokenKind::RParen, "`)`")?;
            Some(Box::new(ast::Field { name, ty, embedded: false, span }))
        } else {
            None
        };
        let name = self.expect_binding_ident()?;
        let signature = self.parse_signature()?;
        let body = self.parse_block()?;
        Ok(ast::FuncDecl {
            span: join_spans(start, body.span),
            receiver,
            name,
            signature,
            body,
        })
    }

    fn parse_type(&mut self) -> Result<ast::Type, Diagnostics> {
        self.parse_type_before_postfix(false)
    }

    fn parse_type_before_postfix(&mut self, postfix: bool) -> Result<ast::Type, Diagnostics> {
        match self.current().kind {
            TokenKind::Identifier
                if self.current().text == "raw" && self.peek_kind(1) == Some(TokenKind::Star) =>
            {
                let start = self.bump().span;
                self.mark(Mark::TightPrefix);
                self.bump();
                let inner = self.parse_type_before_postfix(postfix)?;
                let span = join_spans(start, type_span(&inner));
                Ok(ast::Type::RawPointer(Box::new(inner), span))
            }
            TokenKind::Identifier
                if self.current().text == "map" && self.peek_kind(1) == Some(TokenKind::LBracket) =>
            {
                if !postfix {
                    return self.parse_map_type(false);
                }
                self.parse_map_type_or_index()
            }
            TokenKind::Identifier => Ok(ast::Type::Named(self.parse_path()?)),
            TokenKind::Star => {
                self.mark(Mark::Prefix);
                let start = self.bump().span;
                let inner = self.parse_type_before_postfix(postfix)?;
                let end = type_span(&inner);
                Ok(ast::Type::Pointer(Box::new(inner), join_spans(start, end)))
            }
            TokenKind::LBracket => {
                let start = self.bump().span;
                if self.at(TokenKind::RBracket) {
                    self.mark(Mark::Prefix);
                    self.bump();
                    let element = self.parse_type_before_postfix(postfix)?;
                    let span = join_spans(start, type_span(&element));
                    return Ok(ast::Type::Slice(Box::new(element), span));
                }
                let len = if self.at(TokenKind::Ellipsis) {
                    self.bump();
                    None
                } else {
                    Some(Box::new(self.parse_expression()?))
                };
                self.mark(Mark::Prefix);
                self.expect(TokenKind::RBracket, "`]`")?;
                let element = self.parse_type_before_postfix(postfix)?;
                Ok(ast::Type::Array {
                    span: join_spans(start, type_span(&element)),
                    len,
                    element: Box::new(element),
                })
            }
            TokenKind::Struct => {
                let start = self.bump().span;
                self.mark(Mark::Struct);
                self.expect(TokenKind::LBrace, "`{`")?;
                let mut fields = Vec::new();
                while !self.at(TokenKind::RBrace) {
                    if self.peek_kind(1) == Some(TokenKind::Colon) {
                        let name = self.expect_ident()?;
                        self.expect(TokenKind::Colon, "`:`")?;
                        let ty = self.parse_type()?;
                        let span = join_spans(name.span, type_span(&ty));
                        fields.push(ast::Field { name, ty, embedded: false, span });
                    } else {
                        let path = self.parse_path()?;
                        let name = path.segments.last().expect("nonempty path").clone();
                        let span = path.span;
                        fields.push(ast::Field { name, ty: ast::Type::Named(path), embedded: true, span });
                    }
                    self.expect_semi()?;
                }
                let end = self.expect(TokenKind::RBrace, "`}`")?;
                Ok(ast::Type::Struct {
                    fields,
                    span: join_spans(start, end),
                })
            }
            TokenKind::Interface => {
                let start = self.bump().span;
                self.mark(Mark::Block);
                self.expect(TokenKind::LBrace, "`{`")?;
                let mut members = Vec::new();
                while !self.at(TokenKind::RBrace) {
                    let member = if self.peek_kind(1) == Some(TokenKind::LParen) {
                        let name = self.expect_binding_ident()?;
                        let signature = self.parse_type_signature(false)?;
                        ast::InterfaceMember::Method(name, signature)
                    } else {
                        ast::InterfaceMember::Embedded(self.parse_path()?)
                    };
                    members.push(member);
                    self.expect_semi()?;
                }
                let end = self.expect(TokenKind::RBrace, "`}`")?;
                Ok(ast::Type::Interface { members, span: join_spans(start, end) })
            }
            TokenKind::Func => {
                let start = self.bump().span;
                let signature = self.parse_type_signature(false)?;
                Ok(ast::Type::Func {
                    span: join_spans(start, signature.span),
                    signature,
                })
            }
            _ => Err(self.error_here("expected type")),
        }
    }

    fn parse_map_type_or_index(&mut self) -> Result<ast::Type, Diagnostics> {
        // A conversion can also name a type called map followed by an index.
        self.try_parse(|parser| parser.parse_map_type(true).ok())
            .map_or_else(|| Ok(ast::Type::Named(self.parse_path()?)), Ok)
    }

    fn try_parse<T>(&mut self, parse: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let checkpoint = self.cursor;
        let owns_undo = self.format_marks.is_some() && self.format_mark_undo.is_none();
        if owns_undo {
            self.format_mark_undo = Some(Vec::new());
        }
        let undo_start = self.format_mark_undo.as_ref().map_or(0, Vec::len);
        let parsed = parse(self);
        if parsed.is_none() {
            if let (Some(marks), Some(undo)) = (&mut self.format_marks, &mut self.format_mark_undo) {
                for (index, previous) in undo.drain(undo_start..).rev() {
                    marks[index] = previous;
                }
            }
            self.cursor = checkpoint;
        }
        if owns_undo {
            self.format_mark_undo = None;
        }
        parsed
    }

    fn parse_map_type(&mut self, postfix: bool) -> Result<ast::Type, Diagnostics> {
        let start = self.bump().span;
        self.mark(Mark::Tight);
        self.bump();
        let key = Box::new(self.parse_type()?);
        self.mark(Mark::Prefix);
        self.expect(TokenKind::RBracket, "`]`")?;
        let value = Box::new(self.parse_type_before_postfix(postfix)?);
        let span = join_spans(start, type_span(&value));
        Ok(ast::Type::Map { key, value, span })
    }

    fn parse_block(&mut self) -> Result<ast::Block, Diagnostics> {
        self.mark(Mark::Block);
        let start = self.expect(TokenKind::LBrace, "`{`")?;
        let mut statements = Vec::new();
        while !self.at(TokenKind::RBrace) {
            if self.at(TokenKind::Semi) {
                self.mark(Mark::Skip);
                self.bump();
                continue;
            }
            statements.push(self.parse_statement()?);
            self.expect_semi()?;
        }
        let end = self.expect(TokenKind::RBrace, "`}`")?;
        Ok(ast::Block {
            statements,
            span: join_spans(start, end),
        })
    }

    pub(super) fn parse_statement(&mut self) -> Result<ast::Stmt, Diagnostics> {
        if self.role_start() {
            return self.role_statement();
        }
        if self.asm_start() {
            return self.parse_asm().map(ast::Stmt::InlineAssembly);
        }
        match self.current().kind {
            TokenKind::Const => Ok(ast::Stmt::Const(self.parse_const_decl()?)),
            TokenKind::Var => Ok(ast::Stmt::Var(self.parse_var_decl()?)),
            TokenKind::Return => {
                let start = self.bump().span;
                let values = if self.at(TokenKind::Semi) || self.at(TokenKind::RBrace) {
                    Vec::new()
                } else {
                    self.parse_expression_list()?
                };
                let end = values.last().map(ast::Expr::span).unwrap_or(start);
                Ok(ast::Stmt::Return(ast::ReturnStmt {
                    span: join_spans(start, end),
                    values,
                }))
            }
            TokenKind::Unsafe => {
                let start = self.bump().span;
                let mut block = self.parse_block()?;
                block.span = join_spans(start, block.span);
                Ok(ast::Stmt::Unsafe(block))
            }
            TokenKind::Defer => {
                let start = self.bump().span;
                if self.at(TokenKind::LBrace) {
                    return Err(self.error_here("defer requires a function or method call"));
                }
                let call = self.parse_expression()?;
                if !matches!(call, ast::Expr::Call { .. }) {
                    return Err(Diagnostics::from_single(Diagnostic::error(
                        call.span(),
                        "defer requires a function or method call",
                    )));
                }
                Ok(ast::Stmt::Defer(ast::DeferStmt {
                    span: join_spans(start, call.span()),
                    call,
                }))
            }
            TokenKind::Identifier
                if self.current().text == "trap"
                    && self.peek_kind(1) == Some(TokenKind::StringLit) =>
            {
                let start = self.bump().span;
                let message = self.bump();
                let decoded = crate::string_literal::decode(&message.text)
                    .and_then(|bytes| {
                        String::from_utf8(bytes)
                            .map_err(|_| "trap message must be valid UTF-8".to_string())
                    })
                    .map_err(|error| {
                        Diagnostics::from_single(Diagnostic::error(message.span, error))
                    })?;
                Ok(ast::Stmt::Trap {
                    message: decoded,
                    span: join_spans(start, message.span),
                })
            }
            TokenKind::Break => {
                let span = self.bump().span;
                Ok(ast::Stmt::Break(span))
            }
            TokenKind::Continue => {
                let span = self.bump().span;
                Ok(ast::Stmt::Continue(span))
            }
            TokenKind::If => Ok(ast::Stmt::If(self.parse_if_stmt()?)),
            TokenKind::For => Ok(ast::Stmt::For(self.parse_for_stmt()?)),
            TokenKind::Switch => Ok(ast::Stmt::Switch(self.parse_switch_stmt()?)),
            TokenKind::Fallthrough => Ok(ast::Stmt::Fallthrough(self.bump().span)),
            TokenKind::LBrace => Ok(ast::Stmt::Block(self.parse_block()?)),
            _ => checked_simple_statement(self.parse_simple_stmt()?),
        }
    }

    fn parse_if_stmt(&mut self) -> Result<ast::IfStmt, Diagnostics> {
        let start = self.bump().span;
        let first = if self.at(TokenKind::Semi) {
            None
        } else {
            Some(self.in_header(HeaderMode::Init, |p| p.parse_simple_or_expr())?)
        };
        let (init, condition) = if self.at(TokenKind::Semi) {
            self.mark(Mark::HeaderSemi);
            self.bump();
            let condition = self.in_header(HeaderMode::Body, |p| p.parse_expression())?;
            (
                first
                    .map(|first| first.into_stmt().map(Box::new))
                    .transpose()?,
                condition,
            )
        } else {
            (
                None,
                first
                    .ok_or_else(|| self.error_here("expected condition"))?
                    .into_expr()?,
            )
        };
        let then_block = self.parse_block()?;
        let else_branch = if self.at(TokenKind::Else) {
            self.bump();
            Some(Box::new(match self.current().kind {
                TokenKind::If => ast::Stmt::If(self.parse_if_stmt()?),
                TokenKind::LBrace => ast::Stmt::Block(self.parse_block()?),
                _ => return Err(self.error_here("expected `if` or block after `else`")),
            }))
        } else {
            None
        };
        let end = else_branch
            .as_ref()
            .map(|stmt| stmt_span(stmt))
            .unwrap_or(then_block.span);
        Ok(ast::IfStmt {
            init,
            condition,
            then_block,
            else_branch,
            span: join_spans(start, end),
        })
    }

    fn parse_for_stmt(&mut self) -> Result<ast::ForStmt, Diagnostics> {
        let start = self.bump().span;
        let kind = if self.at(TokenKind::LBrace) {
            ast::ForKind::Infinite
        } else if self.iteration_header() {
            let mut bindings = vec![self.expect_binding_ident()?];
            while self.at(TokenKind::Comma) {
                self.bump();
                bindings.push(self.expect_binding_ident()?);
            }
            self.expect(TokenKind::In, "`in`")?;
            let source = self.in_header(HeaderMode::Body, |p| p.parse_expression())?;
            ast::ForKind::Iteration { bindings, source }
        } else {
            let first = if self.at(TokenKind::Semi) {
                None
            } else {
                Some(self.in_header(HeaderMode::Init, |p| p.parse_simple_or_expr())?)
            };
            if self.at(TokenKind::Semi) {
                self.mark(Mark::HeaderSemi);
                self.bump();
                let condition = if self.at(TokenKind::Semi) {
                    None
                } else {
                    Some(self.in_header(HeaderMode::Body, |p| p.parse_expression())?)
                };
                self.mark(Mark::HeaderSemi);
                self.expect(TokenKind::Semi, "`;`")?;
                let post = if self.at(TokenKind::LBrace) {
                    None
                } else {
                    Some(Box::new(checked_simple_statement(
                        self.in_header(HeaderMode::Body, |p| p.parse_simple_stmt())?,
                    )?))
                };
                ast::ForKind::ThreeClause {
                    init: first
                        .map(|first| first.into_stmt().map(Box::new))
                        .transpose()?,
                    condition,
                    post,
                }
            } else if let Some(SimpleOrExpr::Expr(condition)) = first {
                ast::ForKind::While(condition)
            } else {
                return Err(self.error_here("expected loop condition or `;`"));
            }
        };
        let body = self.parse_block()?;
        Ok(ast::ForStmt {
            span: join_spans(start, body.span),
            kind,
            body,
        })
    }

    fn iteration_header(&self) -> bool {
        let mut offset = 0;
        while self.peek_kind(offset) == Some(TokenKind::Identifier) {
            match self.peek_kind(offset + 1) {
                Some(TokenKind::In) => return true,
                Some(TokenKind::Comma) => offset += 2,
                _ => break,
            }
        }
        false
    }

    fn parse_simple_stmt(&mut self) -> Result<ast::Stmt, Diagnostics> {
        let exprs = self.parse_expression_list()?;
        if self.at(TokenKind::ColonAssign) {
            let span = self.bump().span;
            let values = self.header_values()?;
            let mut names = Vec::with_capacity(exprs.len());
            for expr in exprs {
                match expr {
                    ast::Expr::Name(path) if path.segments.len() == 1 => {
                        let name = path.segments.into_iter().next().unwrap();
                        Self::check_binding_ident(&name)?;
                        names.push(name)
                    }
                    other => {
                        return Err(Diagnostics::from_single(Diagnostic::error(
                            other.span(),
                            "left-hand side of `:=` must be identifier",
                        )));
                    }
                }
            }
            Ok(ast::Stmt::ShortVar(ast::ShortVarDecl {
                span: join_spans(
                    names[0].span,
                    values.last().map(ast::Expr::span).unwrap_or(span),
                ),
                names,
                values,
            }))
        } else if self.at(TokenKind::Assign) {
            self.bump();
            let values = self.header_values()?;
            let start = exprs[0].span();
            let end = values.last().map(ast::Expr::span).unwrap_or(start);
            Ok(ast::Stmt::Assign(ast::AssignStmt {
                span: join_spans(start, end),
                targets: exprs,
                values,
                op: None,
                implicit_one: false,
            }))
        } else if let Some(op) = current_assignment(self.current().kind) {
            if exprs.len() != 1 {
                return Err(self.error_here("compound assignment requires one target"));
            }
            self.bump();
            let value = self.parse_expression()?;
            let start = exprs[0].span();
            let end = value.span();
            Ok(ast::Stmt::Assign(ast::AssignStmt {
                span: join_spans(start, end),
                targets: exprs,
                values: vec![value],
                op: Some(op),
                implicit_one: false,
            }))
        } else if matches!(
            self.current().kind,
            TokenKind::Increment | TokenKind::Decrement
        ) {
            if exprs.len() != 1 {
                return Err(self.error_here("increment or decrement requires one target"));
            }
            let token = self.bump();
            let op = if token.kind == TokenKind::Increment {
                ast::BinaryOp::Add
            } else {
                ast::BinaryOp::Sub
            };
            let start = exprs[0].span();
            Ok(ast::Stmt::Assign(ast::AssignStmt {
                span: join_spans(start, token.span),
                targets: exprs,
                values: Vec::new(),
                op: Some(op),
                implicit_one: true,
            }))
        } else if exprs.len() == 1 {
            let expr = exprs.into_iter().next().unwrap();
            let span = expr.span();
            Ok(ast::Stmt::Expr(ast::ExprStmt { expr, span }))
        } else {
            Err(self.error_here("expected assignment or single expression statement"))
        }
    }

    fn parse_simple_or_expr(&mut self) -> Result<SimpleOrExpr, Diagnostics> {
        let checkpoint = self.cursor;
        match self.parse_simple_stmt() {
            Ok(ast::Stmt::Expr(expr_stmt)) => Ok(SimpleOrExpr::Expr(expr_stmt.expr)),
            Ok(stmt) => Ok(SimpleOrExpr::Stmt(stmt)),
            Err(_) => {
                self.cursor = checkpoint;
                self.parse_expression().map(SimpleOrExpr::Expr)
            }
        }
    }

    pub(super) fn parse_expression_list(&mut self) -> Result<Vec<ast::Expr>, Diagnostics> {
        let mut values = vec![self.parse_expression()?];
        while self.at(TokenKind::Comma) {
            self.bump();
            values.push(self.parse_expression()?);
        }
        Ok(values)
    }

    pub(super) fn parse_expression(&mut self) -> Result<ast::Expr, Diagnostics> {
        self.parse_binary_expr(1)
    }

    fn parse_binary_expr(&mut self, min_prec: u8) -> Result<ast::Expr, Diagnostics> {
        let mut lhs = self.parse_unary_expr()?;
        loop {
            let Some((op, prec)) = current_binary(self.current().kind) else {
                break;
            };
            if prec < min_prec {
                break;
            }
            self.bump();
            let rhs = self.parse_binary_expr(prec + 1)?;
            let span = join_spans(lhs.span(), rhs.span());
            lhs = ast::Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
                span,
            };
        }
        Ok(lhs)
    }

    fn parse_unary_expr(&mut self) -> Result<ast::Expr, Diagnostics> {
        let Some(op) = current_unary(self.current().kind) else {
            return self.parse_postfix_expr();
        };
        self.mark(Mark::Prefix);
        let span = self.bump().span;
        let expr = self.parse_unary_expr()?;
        let end = expr.span();
        Ok(ast::Expr::Unary {
            op,
            span: join_spans(span, end),
            expr: Box::new(expr),
        })
    }

    fn parse_postfix_expr(&mut self) -> Result<ast::Expr, Diagnostics> {
        let mut expr = self.parse_primary_expr()?;
        loop {
            match self.current().kind {
                TokenKind::LParen => {
                    let start = expr.span();
                    let (args, end) = self.parse_call_arguments()?;
                    expr = ast::Expr::Call {
                        span: join_spans(start, end),
                        callee: Box::new(expr),
                        args,
                    };
                }
                TokenKind::LBracket => {
                    let start = expr.span();
                    self.mark(Mark::Tight);
                    self.bump();
                    let index = self.in_header(HeaderMode::None, |p| p.parse_expression())?;
                    if self.at(TokenKind::Colon) {
                        self.mark(Mark::TightPrefix);
                        self.bump();
                        let hi = self.in_header(HeaderMode::None, |p| p.parse_expression())?;
                        let end = self.expect(TokenKind::RBracket, "`]`")?;
                        expr = ast::Expr::SliceRange {
                            span: join_spans(start, end),
                            base: Box::new(expr),
                            lo: Box::new(index),
                            hi: Box::new(hi),
                        };
                        continue;
                    }
                    let end = self.expect(TokenKind::RBracket, "`]`")?;
                    expr = ast::Expr::Index {
                        span: join_spans(start, end),
                        base: Box::new(expr),
                        index: Box::new(index),
                    };
                }
                TokenKind::Dot => {
                    let start = expr.span();
                    self.bump();
                    let field = self.expect_ident()?;
                    expr = ast::Expr::Selector {
                        span: join_spans(start, field.span),
                        base: Box::new(expr),
                        field,
                    };
                }
                TokenKind::As => {
                    let start = expr.span();
                    self.bump();
                    expr = if self.at(TokenKind::Identifier)
                        && self.current().text == "bits"
                        && self.peek_kind(1) == Some(TokenKind::Identifier)
                    {
                        self.bump();
                        let ty = ast::Type::Named(self.parse_path()?);
                        ast::Expr::BitCast {
                            span: join_spans(start, type_span(&ty)),
                            expr: Box::new(expr),
                            ty,
                        }
                    } else {
                        let ty = self.parse_type_before_postfix(true)?;
                        ast::Expr::Cast {
                            span: join_spans(start, type_span(&ty)),
                            expr: Box::new(expr),
                            ty,
                        }
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_call_arguments(&mut self) -> Result<(Vec<ast::Expr>, Span), Diagnostics> {
        self.mark(Mark::List);
        self.bump();
        let mut args = Vec::new();
        if !self.at(TokenKind::RParen) {
            loop {
                let arg = self.in_header(HeaderMode::None, |p| p.parse_expression())?;
                args.push(if self.at(TokenKind::Ellipsis) {
                    self.mark(Mark::Tight);
                    let span = join_spans(arg.span(), self.bump().span);
                    ast::Expr::Spread(Box::new(arg), span)
                } else {
                    arg
                });
                if !self.at(TokenKind::Comma) {
                    break;
                }
                self.bump();
                if self.at(TokenKind::RParen) {
                    break;
                }
            }
        }
        let end = self.expect(TokenKind::RParen, "`)`")?;
        Ok((args, end))
    }

    fn parse_primary_expr(&mut self) -> Result<ast::Expr, Diagnostics> {
        match self.current().kind {
            TokenKind::Func => {
                let start = self.bump().span;
                let signature = self.parse_signature()?;
                let body = self.in_header(HeaderMode::None, |p| p.parse_block())?;
                Ok(ast::Expr::Lambda {
                    span: join_spans(start, body.span),
                    signature,
                    body: Box::new(body),
                })
            }
            TokenKind::Identifier => {
                if self.current().text == "make" && self.peek_kind(1) == Some(TokenKind::LParen) {
                    let start = self.bump().span;
                    self.mark(Mark::List);
                    self.bump();
                    let ty = self.parse_type()?;
                    let mut args = Vec::new();
                    while self.at(TokenKind::Comma) {
                        self.bump();
                        if self.at(TokenKind::RParen) {
                            break;
                        }
                        args.push(self.in_header(HeaderMode::None, |p| p.parse_expression())?);
                    }
                    let end = self.expect(TokenKind::RParen, "`)`")?;
                    return Ok(ast::Expr::MakeSlice { ty, args, span: join_spans(start, end) });
                }
                if self.current().text == "map"
                    && self.peek_kind(1) == Some(TokenKind::LBracket)
                    && let Some(ty) = self.try_parse(|parser| {
                        let ty = parser.parse_map_type(false).ok()?;
                        parser.named_composite_literal_starts().then_some(ty)
                    })
                {
                    return self.parse_composite_literal(ty);
                }
                let path = self.parse_path()?;
                if self.at(TokenKind::LBrace) && self.named_composite_literal_starts() {
                    self.parse_composite_literal(ast::Type::Named(path))
                } else {
                    Ok(ast::Expr::Name(path))
                }
            }
            TokenKind::IntLit => {
                let token = self.bump();
                Ok(ast::Expr::Literal(ast::Literal::Int(
                    token.text, token.span,
                )))
            }
            TokenKind::FloatLit => {
                let token = self.bump();
                Ok(ast::Expr::Literal(ast::Literal::Float(
                    token.text, token.span,
                )))
            }
            TokenKind::StringLit => {
                let token = self.bump();
                Ok(ast::Expr::Literal(ast::Literal::String(
                    token.text, token.span,
                )))
            }
            TokenKind::True => {
                let span = self.bump().span;
                Ok(ast::Expr::Literal(ast::Literal::Bool(true, span)))
            }
            TokenKind::False => {
                let span = self.bump().span;
                Ok(ast::Expr::Literal(ast::Literal::Bool(false, span)))
            }
            TokenKind::Nil => {
                let span = self.bump().span;
                Ok(ast::Expr::Literal(ast::Literal::Nil(span)))
            }
            TokenKind::LParen => {
                self.bump();
                let expr = self.in_header(HeaderMode::None, |p| p.parse_expression())?;
                self.expect(TokenKind::RParen, "`)`")?;
                Ok(expr)
            }
            TokenKind::LBracket => {
                let ty = self.parse_type()?;
                self.parse_composite_literal(ty)
            }
            _ => Err(self.error_here("expected expression")),
        }
    }

    fn parse_composite_literal(&mut self, ty: ast::Type) -> Result<ast::Expr, Diagnostics> {
        let start = type_span(&ty);
        self.mark(if matches!(ty, ast::Type::Named(_)) {
            Mark::NamedComposite
        } else {
            Mark::Composite
        });
        self.expect(TokenKind::LBrace, "`{`")?;
        let mut elements = Vec::new();
        if !self.at(TokenKind::RBrace) {
            loop {
                let first = self.in_header(HeaderMode::None, |p| p.parse_expression())?;
                let (key, value, span) = if self.at(TokenKind::Colon) {
                    self.bump();
                    let value = self.in_header(HeaderMode::None, |p| p.parse_expression())?;
                    let span = join_spans(first.span(), value.span());
                    (Some(first), value, span)
                } else {
                    let span = first.span();
                    (None, first, span)
                };
                elements.push(ast::CompositeElement { key, value, span });
                if !self.at(TokenKind::Comma) {
                    break;
                }
                self.bump();
                if self.at(TokenKind::RBrace) {
                    break;
                }
            }
        }
        let end = self.expect(TokenKind::RBrace, "`}`")?;
        Ok(ast::Expr::Composite {
            span: join_spans(start, end),
            ty,
            elements,
        })
    }

    fn parse_path(&mut self) -> Result<ast::Path, Diagnostics> {
        let first = self.expect_ident()?;
        let mut segments = vec![first];
        while self.at(TokenKind::Dot) && self.peek_kind(1) == Some(TokenKind::Identifier) {
            self.bump();
            segments.push(self.expect_ident()?);
        }
        let start = segments
            .first()
            .map(|segment| segment.span)
            .unwrap_or(Span::synthetic());
        let end = segments.last().map(|segment| segment.span).unwrap_or(start);
        Ok(ast::Path {
            span: join_spans(start, end),
            segments,
        })
    }

    fn parse_identifier_list(&mut self) -> Result<Vec<ast::Ident>, Diagnostics> {
        let mut names = vec![self.expect_binding_ident()?];
        while self.at(TokenKind::Comma) {
            self.bump();
            names.push(self.expect_binding_ident()?);
        }
        Ok(names)
    }

    fn check_binding_ident(name: &ast::Ident) -> Result<(), Diagnostics> {
        if crate::identifier::reserved_builtin(&name.name) {
            let category = if crate::identifier::builtin_type(&name.name) {
                "builtin type name"
            } else {
                "builtin name"
            };
            Err(Diagnostics::from_single(Diagnostic::error(
                name.span,
                format!(
                    "{category} `{}` cannot be used as a declaration name",
                    name.name
                ),
            )))
        } else {
            Ok(())
        }
    }

    fn expect_binding_ident(&mut self) -> Result<ast::Ident, Diagnostics> {
        let name = self.expect_ident()?;
        Self::check_binding_ident(&name)?;
        Ok(name)
    }

    fn expect_ident(&mut self) -> Result<ast::Ident, Diagnostics> {
        if !self.at(TokenKind::Identifier) {
            return Err(self.error_here("expected identifier"));
        }
        let token = self.bump();
        Ok(ast::Ident {
            name: token.text,
            span: token.span,
        })
    }

    fn expect_string_lit(&mut self) -> Result<String, Diagnostics> {
        if !self.at(TokenKind::StringLit) {
            return Err(self.error_here("expected string literal"));
        }
        Ok(self.bump().text)
    }

    pub(super) fn expect_semi(&mut self) -> Result<Span, Diagnostics> {
        if self.at(TokenKind::RBrace) || self.at(TokenKind::RParen) {
            Ok(self.current().span)
        } else {
            self.mark(Mark::End);
            self.expect(TokenKind::Semi, "`;` or newline")
        }
    }

    fn expect(&mut self, kind: TokenKind, expected: &str) -> Result<Span, Diagnostics> {
        if self.at(kind) {
            Ok(self.bump().span)
        } else {
            Err(self.error_here(format!("expected {expected}")))
        }
    }

    fn error_here(&self, message: impl Into<String>) -> Diagnostics {
        Diagnostics::from_single(Diagnostic::error(self.current().span, message))
    }

    fn at(&self, kind: TokenKind) -> bool {
        self.current().kind == kind
    }

    fn peek_kind(&self, offset: usize) -> Option<TokenKind> {
        self.tokens
            .get(self.cursor + offset)
            .map(|token| token.kind)
    }

    fn peek_kind_skipping_semi(&self, mut offset: usize) -> Option<TokenKind> {
        while let Some(kind) = self.peek_kind(offset) {
            if kind != TokenKind::Semi {
                return Some(kind);
            }
            offset += 1;
        }
        None
    }

    fn named_composite_literal_starts(&mut self) -> bool {
        if !self.at(TokenKind::LBrace) {
            return false;
        }
        // Outside a control header, a following brace can only start a literal.
        // Named arrays allow positional elements and arbitrary constant keys,
        // not just the `field: value` form used by structs.
        if self.header == HeaderMode::None {
            return true;
        }
        if self.peek_kind_skipping_semi(1) == Some(TokenKind::RBrace) {
            return self.empty_composite_in_header();
        }
        // A keyed element distinguishes a composite from a block in a header.
        // Look through the whole key so constants and other expressions work too.
        let mut keyed = false;
        let _ = self.try_parse::<()>(|parser| {
            parser.bump();
            keyed = parser
                .in_header(HeaderMode::None, Self::parse_expression)
                .is_ok() && parser.at(TokenKind::Colon);
            None
        });
        keyed
    }

    fn current(&self) -> &Token {
        &self.tokens[self.cursor]
    }

    fn mark(&mut self, mark: Mark) {
        if let Some(marks) = &mut self.format_marks {
            if let Some(undo) = &mut self.format_mark_undo {
                undo.push((self.cursor, marks[self.cursor]));
            }
            marks[self.cursor] = mark;
        }
    }

    fn bump(&mut self) -> Token {
        let token = self.tokens[self.cursor].clone();
        self.cursor += 1;
        token
    }
}

fn checked_simple_statement(stmt: ast::Stmt) -> Result<ast::Stmt, Diagnostics> {
    if let ast::Stmt::Expr(expr) = &stmt {
        if !matches!(expr.expr, ast::Expr::Call { .. }) {
            return Err(Diagnostics::from_single(Diagnostic::error(
                expr.span,
                "expression statement must be a function call",
            )));
        }
    }
    Ok(stmt)
}

enum SimpleOrExpr {
    Stmt(ast::Stmt),
    Expr(ast::Expr),
}

impl SimpleOrExpr {
    fn into_stmt(self) -> Result<ast::Stmt, Diagnostics> {
        match self {
            Self::Stmt(stmt) => checked_simple_statement(stmt),
            Self::Expr(expr @ ast::Expr::Call { .. }) => Ok(ast::Stmt::Expr(ast::ExprStmt {
                span: expr.span(),
                expr,
            })),
            Self::Expr(expr) => Err(Diagnostics::from_single(Diagnostic::error(
                expr.span(),
                "expected simple statement",
            ))),
        }
    }

    fn into_expr(self) -> Result<ast::Expr, Diagnostics> {
        match self {
            Self::Expr(expr) => Ok(expr),
            Self::Stmt(stmt) => Err(Diagnostics::from_single(Diagnostic::error(
                stmt_span(&stmt),
                "expected expression",
            ))),
        }
    }
}

fn current_unary(kind: TokenKind) -> Option<ast::UnaryOp> {
    Some(match kind {
        TokenKind::Plus => ast::UnaryOp::Plus,
        TokenKind::Minus => ast::UnaryOp::Minus,
        TokenKind::Bang => ast::UnaryOp::Not,
        TokenKind::Caret => ast::UnaryOp::BitNot,
        TokenKind::Star => ast::UnaryOp::Deref,
        TokenKind::Amp => ast::UnaryOp::AddrOf,
        _ => return None,
    })
}

fn current_binary(kind: TokenKind) -> Option<(ast::BinaryOp, u8)> {
    Some(match kind {
        TokenKind::OrOr => (ast::BinaryOp::OrOr, 1),
        TokenKind::AndAnd => (ast::BinaryOp::AndAnd, 2),
        TokenKind::EqEq => (ast::BinaryOp::Eq, 3),
        TokenKind::NotEq => (ast::BinaryOp::Ne, 3),
        TokenKind::Lt => (ast::BinaryOp::Lt, 3),
        TokenKind::Le => (ast::BinaryOp::Le, 3),
        TokenKind::Gt => (ast::BinaryOp::Gt, 3),
        TokenKind::Ge => (ast::BinaryOp::Ge, 3),
        TokenKind::Plus => (ast::BinaryOp::Add, 4),
        TokenKind::Minus => (ast::BinaryOp::Sub, 4),
        TokenKind::Pipe => (ast::BinaryOp::BitOr, 4),
        TokenKind::Caret => (ast::BinaryOp::BitXor, 4),
        TokenKind::Star => (ast::BinaryOp::Mul, 5),
        TokenKind::Slash => (ast::BinaryOp::Div, 5),
        TokenKind::Percent => (ast::BinaryOp::Rem, 5),
        TokenKind::ShiftLeft => (ast::BinaryOp::ShiftLeft, 5),
        TokenKind::ShiftRight => (ast::BinaryOp::ShiftRight, 5),
        TokenKind::Amp => (ast::BinaryOp::BitAnd, 5),
        TokenKind::AmpCaret => (ast::BinaryOp::BitAndNot, 5),
        _ => return None,
    })
}

fn current_assignment(kind: TokenKind) -> Option<ast::BinaryOp> {
    Some(match kind {
        TokenKind::PlusAssign => ast::BinaryOp::Add,
        TokenKind::MinusAssign => ast::BinaryOp::Sub,
        TokenKind::StarAssign => ast::BinaryOp::Mul,
        TokenKind::SlashAssign => ast::BinaryOp::Div,
        TokenKind::PercentAssign => ast::BinaryOp::Rem,
        TokenKind::AmpAssign => ast::BinaryOp::BitAnd,
        TokenKind::PipeAssign => ast::BinaryOp::BitOr,
        TokenKind::CaretAssign => ast::BinaryOp::BitXor,
        TokenKind::AmpCaretAssign => ast::BinaryOp::BitAndNot,
        TokenKind::ShiftLeftAssign => ast::BinaryOp::ShiftLeft,
        TokenKind::ShiftRightAssign => ast::BinaryOp::ShiftRight,
        _ => return None,
    })
}

fn join_spans(start: Span, end: Span) -> Span {
    Span::new(start.file, start.start, end.end)
}

fn type_span(ty: &ast::Type) -> Span {
    match ty {
        ast::Type::Named(path) => path.span,
        ast::Type::Pointer(_, span)
        | ast::Type::RawPointer(_, span)
        | ast::Type::Map { span, .. }
        | ast::Type::Slice(_, span)
        | ast::Type::Array { span, .. }
        | ast::Type::Struct { span, .. }
        | ast::Type::Interface { span, .. }
        | ast::Type::Func { span, .. } => *span,
    }
}

fn stmt_span(stmt: &ast::Stmt) -> Span {
    match stmt {
        ast::Stmt::Const(decl) => decl.span,
        ast::Stmt::Var(decl) => decl.span,
        ast::Stmt::ShortVar(decl) => decl.span,
        ast::Stmt::Assign(decl) => decl.span,
        ast::Stmt::Expr(decl) => decl.span,
        ast::Stmt::Return(decl) => decl.span,
        ast::Stmt::Break(span) | ast::Stmt::Continue(span) | ast::Stmt::Fallthrough(span) => *span,
        ast::Stmt::Defer(statement) => statement.span,
        ast::Stmt::InlineAssembly(statement) => statement.span,
        ast::Stmt::Trap { span, .. } => *span,
        ast::Stmt::Block(block) | ast::Stmt::Unsafe(block) => block.span,
        ast::Stmt::If(stmt) => stmt.span,
        ast::Stmt::For(stmt) => stmt.span,
        ast::Stmt::Switch(stmt) => stmt.span,
    }
}

impl Diagnostics {
    fn from_single(diagnostic: Diagnostic) -> Self {
        let mut diagnostics = Diagnostics::new();
        diagnostics.push(diagnostic);
        diagnostics
    }
}
