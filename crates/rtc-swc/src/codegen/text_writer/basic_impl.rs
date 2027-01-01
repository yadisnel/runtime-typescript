use std::io::Write;

use crate::common::{BytePos, LineCol, SourceMap, Span, sync::Lrc};

use super::{BindingStorage, Result, ScopeBindingRecord, ScopeRecord, WriteJs};

///
/// -----
///
/// Ported from `createTextWriter` of the typescript compiler.
///
/// https://github.com/Microsoft/TypeScript/blob/45eaf42006/src/compiler/utilities.ts#L2548
pub struct JsWriter<'a, W: Write> {
    indent: usize,
    indent_str: &'static str,
    indent_cache: String,
    line_start: bool,
    line_count: usize,
    line_pos: usize,
    new_line: &'a str,
    srcmap: Option<&'a mut Vec<(BytePos, LineCol)>>,
    /// Used to avoid including whitespaces created by indention.
    pending_srcmap: Option<BytePos>,
    wr: W,
    scopes: Option<&'a mut Vec<ScopeRecord>>,
    scope_stack: Vec<u32>,
    /// rt: whether the semicolon before a `}` is left out.
    omits_last_semi: bool,
    /// rt: the semicolon that waits for what follows it, with the places that come after it.
    pending_semi: Option<Vec<BytePos>>,
}

impl<'a, W: Write> JsWriter<'a, W> {
    pub fn new(
        cm: Lrc<SourceMap>,
        new_line: &'a str,
        wr: W,
        srcmap: Option<&'a mut Vec<(BytePos, LineCol)>>,
    ) -> Self {
        Self::new_with_scopes(cm, new_line, wr, srcmap, None)
    }

    /// A writer like [`JsWriter::new`] that also records, in `scopes`, the scope of each function, class and block it
    /// prints with the names bound in it, for the scopes of a source map.
    pub fn new_with_scopes(
        _: Lrc<SourceMap>,
        new_line: &'a str,
        wr: W,
        srcmap: Option<&'a mut Vec<(BytePos, LineCol)>>,
        scopes: Option<&'a mut Vec<ScopeRecord>>,
    ) -> Self {
        JsWriter {
            indent: Default::default(),
            indent_str: "    ",
            indent_cache: String::new(),
            line_start: true,
            line_count: 0,
            line_pos: Default::default(),
            new_line,
            srcmap,
            wr,
            pending_srcmap: Default::default(),
            scopes,
            scope_stack: Default::default(),
            omits_last_semi: false,
            pending_semi: None,
        }
    }

    /// rt: a writer that leaves out the semicolon before a `}`, which ends the statement by itself. Whoever uses it calls
    /// `commit_pending_semi` at the end.
    pub fn omitting_last_semi(mut self, omits: bool) -> Self {
        self.omits_last_semi = omits;
        self
    }

    /// rt: writes the semicolon that waits, unless a `}` follows it, and then notes the places that came after it.
    fn settle_semi(&mut self, is_needed: bool) -> Result {
        let Some(places) = self.pending_semi.take() else {
            return Ok(());
        };
        if is_needed {
            self.raw_write(";")?;
            self.update_pos(";");
        }
        for place in places {
            self.srcmap(place);
        }
        Ok(())
    }

    #[inline]
    fn write_indent_string(&mut self) -> Result {
        if !self.indent_cache.is_empty() {
            self.wr.write_all(self.indent_cache.as_bytes())?;
        }
        if self.srcmap.is_some() {
            self.line_pos += self.indent_cache.len();
        }

        Ok(())
    }

    #[inline]
    fn raw_write(&mut self, data: &str) -> Result {
        self.wr.write_all(data.as_bytes())?;

        Ok(())
    }

    #[inline(always)]
    fn write(&mut self, span: Option<Span>, data: &str) -> Result {
        if !data.is_empty() {
            if self.pending_semi.is_some() {
                self.settle_semi(data != "}")?;
            }
            if self.line_start {
                self.write_indent_string()?;
                self.line_start = false;

                if let Some(pending) = self.pending_srcmap.take() {
                    self.srcmap(pending);
                }
            }

            match span {
                Some(span) => {
                    self.srcmap(span.lo());
                    self.raw_write(data)?;
                    self.update_pos(data);
                    self.srcmap(span.hi());
                }
                None => {
                    self.raw_write(data)?;
                    self.update_pos(data);
                }
            }
        }

        Ok(())
    }

    #[inline]
    fn update_pos(&mut self, s: &str) {
        if self.srcmap.is_none() || s.is_empty() {
            return;
        }

        let bytes = s.as_bytes();

        // Most tokens are single-byte ASCII characters with no line terminator.
        if bytes.len() == 1 {
            match bytes[0] {
                b'\n' | b'\r' => {
                    self.line_count += 1;
                    self.line_pos = 0;
                }
                _ => {
                    self.line_pos += 1;
                }
            }

            return;
        }

        // Fast path for common ASCII tokens without line breaks.
        if !bytes.iter().any(|&b| b == b'\n' || b == b'\r') {
            if s.is_ascii() {
                self.line_pos += bytes.len();
            } else {
                self.line_pos += s.encode_utf16().count();
            }
            return;
        }

        let line_start_of_s = compute_line_starts(s);
        self.line_count += line_start_of_s.line_count;

        if s.is_ascii() {
            self.line_pos = bytes.len() - line_start_of_s.byte_pos;
        } else {
            self.line_pos = s[line_start_of_s.byte_pos..].encode_utf16().count();
        }
    }

    #[inline]
    fn srcmap(&mut self, byte_pos: BytePos) {
        if byte_pos.is_dummy() && byte_pos != BytePos(u32::MAX) {
            return;
        }

        if let Some(ref mut srcmap) = self.srcmap {
            let loc = LineCol {
                line: self.line_count as u32,
                col: self.line_pos as u32,
            };

            // Generated coordinates are monotonic, so a (byte_pos, line, col)
            // entry can only repeat within the trailing run at the same
            // generated location. Scanning the tail avoids hash-set overhead
            // and extra heap allocations in the source-map hot path.
            if srcmap
                .iter()
                .rev()
                .take_while(|(_, prev_loc)| *prev_loc == loc)
                .any(|(prev_pos, _)| *prev_pos == byte_pos)
            {
                return;
            }

            srcmap.push((byte_pos, loc));
        }
    }

    #[inline]
    fn generated_pos(&self) -> LineCol {
        LineCol {
            line: self.line_count as u32,
            col: self.line_pos as u32,
        }
    }
}

impl<W: Write> WriteJs for JsWriter<'_, W> {
    #[inline]
    fn increase_indent(&mut self) -> Result {
        self.indent += 1;
        self.indent_cache.push_str(self.indent_str);
        Ok(())
    }

    #[inline]
    fn decrease_indent(&mut self) -> Result {
        self.indent -= 1;
        let new_len = self.indent_cache.len() - self.indent_str.len();
        self.indent_cache.truncate(new_len);
        Ok(())
    }

    #[inline]
    fn write_semi(&mut self, span: Option<Span>) -> Result {
        if self.omits_last_semi && span.is_none() {
            self.settle_semi(true)?;
            self.pending_semi = Some(Vec::new());
            return Ok(());
        }
        self.write(span, ";")?;
        Ok(())
    }

    #[inline]
    fn write_space(&mut self) -> Result {
        self.write(None, " ")?;
        Ok(())
    }

    #[inline]
    fn write_keyword(&mut self, span: Option<Span>, s: &'static str) -> Result {
        self.write(span, s)?;
        Ok(())
    }

    #[inline]
    fn write_operator(&mut self, span: Option<Span>, s: &str) -> Result {
        self.write(span, s)?;
        Ok(())
    }

    #[inline]
    fn write_line(&mut self) -> Result {
        self.settle_semi(true)?;
        let pending = self.pending_srcmap.take();
        if !self.line_start {
            self.raw_write(self.new_line)?;
            if self.srcmap.is_some() {
                self.line_count += 1;
                self.line_pos = 0;
            }
            self.line_start = true;

            if let Some(pending) = pending {
                self.srcmap(pending)
            }
        }

        Ok(())
    }

    #[inline]
    fn write_lit(&mut self, span: Span, s: &str) -> Result {
        if !s.is_empty() {
            self.settle_semi(true)?;
            self.srcmap(span.lo());
            self.write(None, s)?;
            self.srcmap(span.hi());
        }

        Ok(())
    }

    #[inline]
    fn write_comment(&mut self, s: &str) -> Result {
        self.write(None, s)?;
        Ok(())
    }

    #[inline]
    fn write_str_lit(&mut self, span: Span, s: &str) -> Result {
        if !s.is_empty() {
            self.settle_semi(true)?;
            self.srcmap(span.lo());
            self.write(None, s)?;
            self.srcmap(span.hi());
        }

        Ok(())
    }

    #[inline]
    fn write_str(&mut self, s: &str) -> Result {
        self.write(None, s)?;
        Ok(())
    }

    #[inline]
    fn write_symbol(&mut self, span: Span, s: &str) -> Result {
        self.write(Some(span), s)?;
        Ok(())
    }

    #[inline]
    fn write_punct(
        &mut self,
        span: Option<Span>,
        s: &'static str,
        _commit_pending_semi: bool,
    ) -> Result {
        self.write(span, s)?;
        Ok(())
    }

    #[inline]
    fn care_about_srcmap(&self) -> bool {
        self.srcmap.is_some()
    }

    #[inline]
    fn add_srcmap(&mut self, pos: BytePos) -> Result {
        if self.srcmap.is_some() {
            if let Some(places) = &mut self.pending_semi {
                places.push(pos);
            } else if self.line_start {
                self.pending_srcmap = Some(pos);
            } else {
                self.srcmap(pos);
            }
        }
        Ok(())
    }

    #[inline]
    fn commit_pending_semi(&mut self) -> Result {
        self.settle_semi(true)
    }

    #[inline(always)]
    fn has_scope_tracking(&self) -> bool {
        self.scopes.is_some()
    }

    #[inline]
    fn start_scope(
        &mut self,
        name: Option<&str>,
        kind: super::ScopeKind,
        is_stack_frame: bool,
        is_hidden: bool,
        original_span: Option<Span>,
    ) -> Result {
        let start = self.generated_pos();
        let Some(scopes) = self.scopes.as_deref_mut() else {
            return Ok(());
        };

        let idx = scopes.len() as u32;
        let parent = self.scope_stack.last().copied();
        scopes.push(ScopeRecord {
            parent,
            generated_start: start,
            generated_end: None,
            original_span,
            kind,
            is_stack_frame,
            is_hidden,
            name: name.map(str::to_owned),
            bindings: vec![],
        });
        self.scope_stack.push(idx);

        Ok(())
    }

    #[inline]
    fn end_scope(&mut self) -> Result {
        let Some(idx) = self.scope_stack.pop() else {
            return Ok(());
        };

        let end = self.generated_pos();
        if let Some(scopes) = self.scopes.as_deref_mut()
            && let Some(scope) = scopes.get_mut(idx as usize)
        {
            scope.generated_end = Some(end);
        }

        Ok(())
    }

    #[inline]
    fn add_scope_variable(
        &mut self,
        name: &str,
        expression: Option<&str>,
        storage: BindingStorage,
    ) -> Result {
        let Some(scopes) = self.scopes.as_deref() else {
            return Ok(());
        };

        let target_scope = match storage {
            BindingStorage::Hoisted => self
                .scope_stack
                .iter()
                .rev()
                .copied()
                .find(|idx| scopes[*idx as usize].kind.is_hoist_target())
                .or_else(|| self.scope_stack.last().copied()),
            BindingStorage::Lexical => self.scope_stack.last().copied(),
        };

        let Some(target_scope) = target_scope else {
            return Ok(());
        };

        let Some(scopes) = self.scopes.as_deref_mut() else {
            return Ok(());
        };
        let scope = &mut scopes[target_scope as usize];
        if scope.bindings.iter().any(|binding| binding.name == name) {
            return Ok(());
        }

        scope.bindings.push(ScopeBindingRecord {
            name: name.to_string(),
            expression: expression.map(str::to_owned),
            storage,
        });

        Ok(())
    }
}

#[derive(Debug)]
struct LineStart {
    line_count: usize,
    byte_pos: usize,
}
fn compute_line_starts(s: &str) -> LineStart {
    compute_line_starts_from_bytes(s.as_bytes())
}

#[inline]
fn compute_line_starts_from_bytes(bytes: &[u8]) -> LineStart {
    let mut count = 0;
    let mut line_start = 0;
    let mut pos = 0;

    while pos < bytes.len() {
        match bytes[pos] {
            b'\r' => {
                count += 1;
                pos += 1;
                if pos < bytes.len() && bytes[pos] == b'\n' {
                    pos += 1;
                } else {
                    // already moved over '\r'
                }
                line_start = pos;
            }
            b'\n' => {
                count += 1;
                pos += 1;
                line_start = pos;
            }
            _ => {
                pos += 1;
            }
        }
    }

    LineStart {
        line_count: count,
        byte_pos: line_start,
    }
}
