//! The members of `import.meta` (003 FR-024): constants with the place of the module in its project, which are the same
//! on every machine (JD-102).

use rtc_ir::Value;
use rtc_swc::ast::{Expr, MemberExpr, MetaPropKind};

use crate::assign::written_name;
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;

/// What a URL has as it is, besides the letters and the digits.
const PLAIN: &[u8] = b"/-._~!$&'()*+,;=:@";

/// The URL of the module at `path`.
fn url_of(path: &str) -> String {
    let encoded = path.bytes().map(|byte| match byte {
        _ if byte.is_ascii_alphanumeric() || PLAIN.contains(&byte) => char::from(byte).to_string(),
        _ => format!("%{byte:02X}"),
    });
    format!("file:///{}", encoded.collect::<String>())
}

impl FunctionCx<'_, '_> {
    /// The constant that `member` reads; none when it is not of `import.meta`.
    pub fn import_meta(&mut self, member: &MemberExpr) -> Lower<Option<Value>> {
        if !matches!(bare(&member.obj), Expr::MetaProp(meta) if meta.kind == MetaPropKind::ImportMeta) {
            return Ok(None);
        }
        let path = self.cx.path;
        let text = match written_name(&member.prop).as_deref() {
            Some("url") => url_of(path),
            Some("filename") => path.to_owned(),
            Some("dirname") => path.rsplit_once('/').map_or(".", |(folder, _)| folder).to_owned(),
            _ => return self.fail(member.span, "this member of `import.meta`"),
        };
        Ok(Some(self.string(&text)))
    }
}

#[cfg(test)]
mod tests {
    use super::url_of;

    #[test]
    fn a_url_has_no_character_that_ends_its_path() {
        assert_eq!(url_of("src/routes/[id].ts"), "file:///src/routes/%5Bid%5D.ts");
        assert_eq!(url_of("src/a b/ñ?#%.ts"), "file:///src/a%20b/%C3%B1%3F%23%25.ts");
    }
}
