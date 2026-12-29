//! The statements of a generated program.

use super::{Kind, Variable, Writer};

/// How many blocks go one inside another.
const MAX_BLOCKS: usize = 4;

impl Writer {
    /// Writes up to `count` statements in the block of the code.
    pub(super) fn statements(&mut self, count: u32) {
        for _ in 0..count {
            if self.left == 0 {
                return;
            }
            self.left -= 1;
            self.statement();
        }
    }

    fn statement(&mut self) {
        let has_room = self.indent < MAX_BLOCKS;
        match self.random.below(16) {
            0..=4 => self.declaration(),
            5 | 6 => self.assignment(),
            7 | 8 => self.printing(),
            9 if has_room => self.choice(),
            10 if has_room => self.selection(),
            11 | 12 if has_room => self.repetition(),
            13 if has_room => self.attempt(),
            14 => self.change(),
            15 if self.waits => self.waiting(),
            _ => self.declaration(),
        }
    }

    fn declaration(&mut self) {
        let kind = self.kind();
        let value = self.expression(kind, 1);
        let changes = self.random.one_in(2);
        let (word, name) = (if changes { "let" } else { "const" }, self.name("v"));
        self.line(&format!("{word} {name}: {} = {value};", kind.name()));
        self.scope.push(Variable { name, kind, changes });
    }

    fn assignment(&mut self) {
        let found: Vec<Variable> = self.scope.iter().filter(|one| one.changes).cloned().collect();
        let Some(count) = u32::try_from(found.len()).ok().filter(|count| *count > 0) else {
            return self.declaration();
        };
        let Variable { name, kind, .. } = &found[self.random.below(count) as usize];
        let value = self.expression(*kind, 1);
        // In a loop, a text or an array that is added to itself would double at each turn.
        let operator = if *kind == Kind::Number { *self.random.one(&[&"=", &"+=", &"-=", &"*="]) } else { "=" };
        if self.loops > 0 && matches!(kind, Kind::Text | Kind::Numbers | Kind::Texts | Kind::Point) {
            let value = self.leaf_of(*kind);
            return self.line(&format!("{name} = {value};"));
        }
        self.line(&format!("{name} {operator} {value};"));
    }

    fn leaf_of(&mut self, kind: Kind) -> String {
        self.expression(kind, super::MAX_DEPTH)
    }

    fn printing(&mut self) {
        let kind = self.kind();
        let value = self.expression(kind, 1);
        let text = self.text_of(&value, kind);
        self.line(&format!("print({text});"));
    }

    /// A block with its own variables.
    fn block(&mut self, count: u32) {
        let outer = self.scope.len();
        self.indent += 1;
        self.statements(count);
        self.indent -= 1;
        self.scope.truncate(outer);
    }

    fn choice(&mut self) {
        let test = self.test(1);
        self.line(&format!("if ({test}) {{"));
        let count = 1 + self.random.below(3);
        self.block(count);
        if self.random.one_in(2) {
            self.line("} else {");
            let count = 1 + self.random.below(3);
            self.block(count);
        }
        self.line("}");
    }

    fn selection(&mut self) {
        let value = self.expression(Kind::Number, 2);
        self.line(&format!("switch (Math.abs(n({value})) % 4) {{"));
        self.indent += 1;
        for case in 0..=self.random.below(3) {
            self.line(&format!("case {case}: {{"));
            self.block(2);
            self.line("  break;");
            self.line("}");
        }
        self.line("default: {");
        self.block(1);
        self.line("}");
        self.indent -= 1;
        self.line("}");
    }

    fn repetition(&mut self) {
        let turns = 1 + self.random.below(5);
        let name = self.name("i");
        let kind = if self.random.one_in(3) {
            let list = self.expression(Kind::Numbers, 3);
            self.line(&format!("for (const {name} of {list}.slice(0, {turns})) {{"));
            Kind::Number
        } else {
            self.line(&format!("for (let {name} = 0; {name} < {turns}; {name} += 1) {{"));
            Kind::Number
        };
        self.scope.push(Variable { name, kind, changes: false });
        self.loops += 1;
        if self.random.one_in(4) {
            let (test, word) = (self.test(2), *self.random.one(&[&"break", &"continue"]));
            self.line(&format!("  if ({test}) {{"));
            self.line(&format!("    {word};"));
            self.line("  }");
        }
        let count = 1 + self.random.below(3);
        self.block(count);
        self.loops -= 1;
        self.scope.pop();
        self.line("}");
    }

    fn attempt(&mut self) {
        let error = self.name("e");
        self.line("try {");
        let count = 1 + self.random.below(2);
        self.block(count);
        let (test, message) = (self.test(2), self.expression(Kind::Text, 3));
        self.line(&format!("  if ({test}) {{"));
        self.line(&format!("    throw new RangeError({message});"));
        self.line("  }");
        self.line(&format!("}} catch ({error}) {{"));
        self.line(&format!(
            "  print({error} instanceof Error ? `${{{error}.name}}: ${{{error}.message}}` : \"other\");"
        ));
        if self.random.one_in(2) {
            self.line("} finally {");
            self.block(1);
        }
        self.line("}");
    }

    /// Changes an object that a variable has.
    fn change(&mut self) {
        let kinds = [Kind::Numbers, Kind::Table, Kind::Marks, Kind::Shape];
        let found: Vec<Variable> = self.scope.iter().filter(|one| kinds.contains(&one.kind)).cloned().collect();
        let Some(count) = u32::try_from(found.len()).ok().filter(|count| *count > 0) else {
            return self.declaration();
        };
        let Variable { name, kind, .. } = &found[self.random.below(count) as usize];
        let value = self.expression(Kind::Number, 2);
        let text = match kind {
            Kind::Numbers => format!("{name}.push({value});"),
            Kind::Table => format!("{name}.set({}, {value});", self.expression(Kind::Text, 3)),
            Kind::Marks => format!("{name}.{}({value});", self.random.one(&["add", "delete"])),
            _ => format!("{name}.grow({value});"),
        };
        self.line(&text);
    }

    /// Waits for promises, and prints in which order their code runs.
    fn waiting(&mut self) {
        let value = self.expression(Kind::Number, 3);
        match self.random.below(3) {
            0 => {
                let name = self.name("v");
                self.line(&format!("const {name}: number = await Promise.resolve({value});"));
                self.scope.push(Variable { name, kind: Kind::Number, changes: false });
            }
            1 => {
                let name = self.name("v");
                let other = self.expression(Kind::Number, 3);
                self.line(&format!("const {name}: number[] = await Promise.all(["));
                self.line(&format!("  Promise.resolve({value}),"));
                self.line(&format!("  Promise.resolve({other}).then((value) => {{"));
                self.line(&format!("    print(\"then of {name}\");"));
                self.line("    return value;");
                self.line("  }),");
                self.line("]);");
                self.scope.push(Variable { name, kind: Kind::Numbers, changes: false });
            }
            _ => {
                let error = self.name("e");
                let message = self.expression(Kind::Text, 4);
                self.line("try {");
                self.line(&format!("  await Promise.reject(new TypeError({message}));"));
                self.line(&format!("}} catch ({error}) {{"));
                self.line(&format!("  print({error} instanceof Error ? {error}.message : \"other\");"));
                self.line("}");
            }
        }
    }
}
