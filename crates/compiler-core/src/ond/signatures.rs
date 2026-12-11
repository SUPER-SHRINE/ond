//! Declaration signatures and function-type signatures share type-list parsing.
use super::*;

impl Parser {
    pub(super) fn parse_signature(&mut self) -> Result<ast::Signature, Diagnostics> {
        let signature = self.parse_type_signature(true)?;
        let params = signature
            .params
            .into_iter()
            .map(|parameter| ast::Field {
                name: parameter
                    .name
                    .expect("declaration parser requires parameter names"),
                ty: parameter.ty,
                embedded: false,
                span: parameter.span,
            })
            .collect();
        Ok(ast::Signature {
            params,
            variadic: signature.variadic,
            results: signature.results,
            span: signature.span,
        })
    }

    pub(super) fn parse_type_signature(
        &mut self,
        require_names: bool,
    ) -> Result<ast::TypeSignature, Diagnostics> {
        self.mark(Mark::List);
        let start = self.expect(TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        let mut variadic = false;
        if !self.at(TokenKind::RParen) {
            loop {
                let name = if require_names
                    || (self.at(TokenKind::Identifier)
                        && self.peek_kind(1) == Some(TokenKind::Colon))
                {
                    let name = self.expect_ident()?;
                    if require_names {
                        Self::check_binding_ident(&name)?;
                    }
                    self.expect(TokenKind::Colon, "`:`")?;
                    Some(name)
                } else {
                    None
                };
                let ellipsis = self.at(TokenKind::Ellipsis).then(|| {
                    self.mark(Mark::Prefix);
                    self.bump().span
                });
                let mut ty = self.parse_type()?;
                if let Some(ellipsis) = ellipsis {
                    variadic = true;
                    let span = join_spans(ellipsis, type_span(&ty));
                    ty = ast::Type::Slice(Box::new(ty), span);
                }
                let span = name
                    .as_ref()
                    .map_or(type_span(&ty), |name| join_spans(name.span, type_span(&ty)));
                params.push(ast::TypeParameter { name, ty, span });
                if !self.at(TokenKind::Comma) {
                    break;
                }
                self.bump();
                if self.at(TokenKind::RParen) {
                    break;
                }
                if variadic {
                    return Err(self.error_here("variadic parameter must be last"));
                }
            }
        }
        let mut end = self.expect(TokenKind::RParen, "`)`")?;
        let mut results = Vec::new();
        if self.at(TokenKind::Arrow) {
            self.bump();
            if self.at(TokenKind::LParen) {
                self.mark(Mark::ResultList);
                self.bump();
                if self.at(TokenKind::RParen) {
                    return Err(self.error_here(
                        "empty result list is not allowed; omit `->` for zero return values",
                    ));
                }
                if !self.at(TokenKind::RParen) {
                    loop {
                        let ty = self.parse_type()?;
                        results.push(ty);
                        if !self.at(TokenKind::Comma) {
                            break;
                        }
                        self.bump();
                        if self.at(TokenKind::RParen) {
                            break;
                        }
                    }
                }
                end = self.expect(TokenKind::RParen, "`)`")?;
            } else {
                let ty = self.parse_type()?;
                end = type_span(&ty);
                results.push(ty);
            }
        }
        Ok(ast::TypeSignature {
            params,
            variadic,
            results,
            span: join_spans(start, end),
        })
    }
}
