use crate::ast::*;
use crate::common::Spanned;

use crate::codegen::{ListFormat, util::StartsWithAlphaNum};

impl crate::codegen::Node for ModuleDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        match self {
            ModuleDecl::Import(d) => emit_node_inner!(emitter, true, d),
            ModuleDecl::ExportDecl(d) => emit_node_inner!(emitter, true, d),
            ModuleDecl::ExportNamed(d) => emit_node_inner!(emitter, true, d),
            ModuleDecl::ExportDefaultDecl(d) => emit_node_inner!(emitter, true, d),
            ModuleDecl::ExportDefaultExpr(n) => emit_node_inner!(emitter, true, n),
            ModuleDecl::ExportAll(d) => emit_node_inner!(emitter, true, d),
            ModuleDecl::TsExportAssignment(n) => emit_node_inner!(emitter, true, n),
            ModuleDecl::TsImportEquals(n) => emit_node_inner!(emitter, true, n),
            ModuleDecl::TsNamespaceExport(n) => emit_node_inner!(emitter, true, n),
        }

        emitter.emit_trailing_comments_of_pos(self.span().hi, true, true)?;

        if !emitter.cfg.minify {
            emitter.wr.write_line()?;
        }

        Ok(())
    }
}

impl crate::codegen::Node for ExportDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        srcmap!(emitter, self, true);

        match &self.decl {
            Decl::Class(decl) => {
                for dec in &decl.class.decorators {
                    emit_node_inner!(emitter, true, dec);
                }

                keyword!(emitter, "export");

                space!(emitter);
                emitter.emit_class_decl_inner(decl, true)?;
            }
            _ => {
                keyword!(emitter, "export");

                space!(emitter);
                emit_node_inner!(emitter, true, self.decl);
            }
        }

        Ok(())
    }
}

impl crate::codegen::Node for ExportDefaultExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        srcmap!(emitter, self, true);

        keyword!(emitter, "export");

        space!(emitter);
        keyword!(emitter, "default");
        {
            let starts_with_alpha_num = self.expr.starts_with_alpha_num();
            if starts_with_alpha_num {
                space!(emitter);
            } else {
                formatting_space!(emitter);
            }
            emit_node_inner!(emitter, true, self.expr);
        }
        semi!(emitter);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ExportDefaultDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "export");

        space!(emitter);
        keyword!(emitter, "default");
        space!(emitter);
        match self.decl {
            DefaultDecl::Class(ref n) => emit_node_inner!(emitter, true, n),
            DefaultDecl::Fn(ref n) => emit_node_inner!(emitter, true, n),
            DefaultDecl::TsInterfaceDecl(ref n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for ImportDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "import");

        if self.type_only {
            space!(emitter);
            keyword!(emitter, "type");
        }

        match self.phase {
            ImportPhase::Evaluation => {}
            ImportPhase::Source => {
                space!(emitter);
                keyword!(emitter, "source");
            }
            ImportPhase::Defer => {
                space!(emitter);
                keyword!(emitter, "defer");
            }
        }

        let starts_with_ident = !self.specifiers.is_empty()
            && matches!(&self.specifiers[0], ImportSpecifier::Default(_));
        if starts_with_ident {
            space!(emitter);
        } else {
            formatting_space!(emitter);
        }

        let mut specifiers = Vec::new();
        let mut emitted_default = false;
        let mut emitted_ns = false;
        for specifier in &self.specifiers {
            match specifier {
                ImportSpecifier::Named(s) => {
                    specifiers.push(s);
                }
                ImportSpecifier::Default(s) => {
                    emit_node_inner!(emitter, true, s.local);
                    emitted_default = true;
                }
                ImportSpecifier::Namespace(ns) => {
                    if emitted_default {
                        punct!(emitter, ",");
                        formatting_space!(emitter);
                    }

                    emitted_ns = true;

                    assert!(self.specifiers.len() <= 2);
                    punct!(emitter, "*");
                    formatting_space!(emitter);
                    keyword!(emitter, "as");
                    space!(emitter);
                    emit_node_inner!(emitter, true, ns.local);
                }
            }
        }

        if specifiers.is_empty() {
            if emitted_ns || emitted_default {
                space!(emitter);
                keyword!(emitter, "from");
                formatting_space!(emitter);
            }
        } else {
            if emitted_default {
                punct!(emitter, ",");
                formatting_space!(emitter);
            }

            punct!(emitter, "{");
            emitter.emit_list(
                self.span(),
                &specifiers,
                ListFormat::NAMED_IMPORTS_OR_EXPORTS_ELEMENTS,
            )?;
            punct!(emitter, "}");
            formatting_space!(emitter);

            keyword!(emitter, "from");
            formatting_space!(emitter);
        }

        emit_node_inner!(emitter, true, self.src);

        if let Some(with) = &self.with {
            formatting_space!(emitter);
            if emitter.cfg.emit_assert_for_import_attributes {
                keyword!(emitter, "assert");
            } else {
                keyword!(emitter, "with")
            };
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, with);
        }

        semi!(emitter);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ImportNamedSpecifier {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        srcmap!(emitter, self, true);

        if self.is_type_only {
            keyword!(emitter, "type");
            space!(emitter);
        }

        if let Some(ref imported) = self.imported {
            emit_node_inner!(emitter, true, imported);
            space!(emitter);
            keyword!(emitter, "as");
            space!(emitter);
        }

        emit_node_inner!(emitter, true, self.local);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ExportSpecifier {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            // rt: the original stopped here (`unimplemented!`); the default of `export v from "m"` is its name.
            ExportSpecifier::Default(node) => emit_node_inner!(emitter, true, node.exported),
            ExportSpecifier::Namespace(node) => emit_node_inner!(emitter, true, node),
            ExportSpecifier::Named(node) => emit_node_inner!(emitter, true, node),
        }

        Ok(())
    }
}

impl crate::codegen::Node for ExportNamespaceSpecifier {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        punct!(emitter, "*");
        formatting_space!(emitter);
        keyword!(emitter, "as");
        space!(emitter);
        emit_node_inner!(emitter, true, self.name);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ExportNamedSpecifier {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        if self.is_type_only {
            keyword!(emitter, "type");
            space!(emitter);
        }

        if let Some(exported) = &self.exported {
            emit_node_inner!(emitter, true, self.orig);
            space!(emitter);
            keyword!(emitter, "as");
            space!(emitter);
            emit_node_inner!(emitter, true, exported);
        } else {
            emit_node_inner!(emitter, true, self.orig);
        }
        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for NamedExport {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        struct Specifiers<'a> {
            default_spec: Option<&'a ExportSpecifier>,
            has_namespace_spec: bool,
            namespace_spec: Option<&'a ExportNamespaceSpecifier>,
            has_named_specs: bool,
            named_specs: Vec<&'a ExportSpecifier>,
        }
        let Specifiers {
            default_spec,
            has_namespace_spec,
            namespace_spec,
            has_named_specs,
            named_specs,
        } = self.specifiers.iter().fold(
            Specifiers {
                default_spec: None,
                has_namespace_spec: false,
                namespace_spec: None,
                has_named_specs: false,
                named_specs: Vec::new(),
            },
            |mut result, s| match s {
                ExportSpecifier::Default(_) => {
                    result.default_spec = Some(s);
                    result
                }
                ExportSpecifier::Namespace(spec) => {
                    result.has_namespace_spec = true;
                    // There can only be one namespace export specifier.
                    if result.namespace_spec.is_none() {
                        result.namespace_spec = Some(spec)
                    }
                    result
                }
                spec => {
                    result.has_named_specs = true;
                    result.named_specs.push(spec);
                    result
                }
            },
        );

        keyword!(emitter, "export");

        if self.type_only {
            space!(emitter);
            keyword!(emitter, "type");
        }
        // rt: `export v from "m"` (with `export_default_from`) names its default first, without braces.
        if let Some(spec) = default_spec {
            space!(emitter);
            emit_node_inner!(emitter, true, spec);
            if has_namespace_spec || has_named_specs {
                punct!(emitter, ",");
                formatting_space!(emitter);
            }
        } else {
            formatting_space!(emitter);
        }

        if let Some(spec) = namespace_spec {
            emit_node_inner!(emitter, true, spec);
            if has_named_specs {
                punct!(emitter, ",");
                formatting_space!(emitter);
            }
        }
        let braces = has_named_specs || !(has_namespace_spec || default_spec.is_some());
        if braces {
            punct!(emitter, "{");
            emitter.emit_list(
                self.span,
                &named_specs,
                ListFormat::NAMED_IMPORTS_OR_EXPORTS_ELEMENTS,
            )?;
            punct!(emitter, "}");
        }

        if let Some(ref src) = self.src {
            if braces {
                formatting_space!(emitter);
            } else {
                space!(emitter);
            }
            keyword!(emitter, "from");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, src);

            if let Some(with) = &self.with {
                formatting_space!(emitter);
                if emitter.cfg.emit_assert_for_import_attributes {
                    keyword!(emitter, "assert");
                } else {
                    keyword!(emitter, "with")
                };
                formatting_space!(emitter);
                emit_node_inner!(emitter, true, with);
            }
        }
        semi!(emitter);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ExportAll {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "export");

        if self.type_only {
            space!(emitter);
            keyword!(emitter, "type");
            space!(emitter);
        } else {
            formatting_space!(emitter);
        }

        punct!(emitter, "*");
        formatting_space!(emitter);
        keyword!(emitter, "from");
        formatting_space!(emitter);
        emit_node_inner!(emitter, true, self.src);

        if let Some(with) = &self.with {
            formatting_space!(emitter);
            if emitter.cfg.emit_assert_for_import_attributes {
                keyword!(emitter, "assert");
            } else {
                keyword!(emitter, "with")
            };
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, with);
        }

        semi!(emitter);

        srcmap!(emitter, self, false);

        Ok(())
    }
}
