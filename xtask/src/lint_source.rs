//! `cargo xtask lint-source`.

use std::fs;
use std::path::Path;
use std::process::Command;
use syn::spanned::Spanned;
use syn::visit::Visit;

use anyhow::{Context, Result, ensure};

use crate::{output, repository_root};

const BANNED_MODULES: &[&str] = &[
    "util", "utils", "helper", "helpers", "common", "misc", "shared",
];

/// The only files that may contain `allow(unsafe_code)`.
const UNSAFE_ALLOWED: &[&str] = &[
    "crates/projrs-grids/src/vfs/mmap.rs",
    "crates/projrs-compute/src/buffer.rs",
];

/// Directories in which every file is a port of an upstream file.
const PORTED_DIRECTORIES: &[&str] = &[
    "crates/projrs-ops/src/projection/",
    "crates/projrs-ops/src/conversion/",
    "crates/projrs-ops/src/transformation/",
];

const MAX_REFERENCE_BYTES: u64 = 256 * 1024;
const MAX_FIXTURE_BYTES: u64 = 512 * 1024;
const MAX_TOTAL_BYTES: u64 = 26 * 1024 * 1024;

/// Runs all source checks.
///
/// # Errors
/// Returns an error that lists every violation.
pub fn run() -> Result<()> {
    let root = repository_root();
    let provenance = fs::read_to_string(root.join("docs/PROVENANCE.md"))
        .context("cannot read docs/PROVENANCE.md")?;
    let files = output(Command::new("git").args([
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
        ".",
        ":!PROJ",
        ":!.codegraph",
    ]))?;
    let mut violations = Vec::new();
    let mut fixture_bytes = 0;
    for file in files.lines() {
        let path = root.join(file);
        // A deleted file stays in the index until it is staged.
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if file.starts_with("tests/data/") {
            fixture_bytes += metadata.len();
            violations.extend(fixture_violation(file, metadata.len()));
        }
        if Path::new(file)
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            let source =
                fs::read_to_string(&path).with_context(|| format!("cannot read {file}"))?;
            violations.extend(source_violations(file, &source, &provenance));
            for upstream in upstream_paths(&source) {
                if !root.join(upstream).is_file() {
                    violations.push(format!("{file}: `{upstream}` does not exist"));
                }
            }
        }
    }
    if fixture_bytes > MAX_TOTAL_BYTES {
        violations.push(format!(
            "tests/data has {fixture_bytes} bytes, limit {MAX_TOTAL_BYTES}"
        ));
    }
    violations.extend(snapshot_violation(&provenance)?);
    ensure!(
        violations.is_empty(),
        "source rules violated:\n{}",
        violations.join("\n")
    );
    Ok(())
}

fn snapshot_violation(provenance: &str) -> Result<Option<String>> {
    let changes = output(Command::new("git").args(["status", "--porcelain", "--", "PROJ"]))?;
    if !changes.is_empty() {
        return Ok(Some(format!(
            "PROJ is read-only but has changes:\n{changes}"
        )));
    }
    let tree = output(Command::new("git").args(["rev-parse", "HEAD:PROJ"]))?;
    Ok((!provenance.contains(tree.trim())).then(|| {
        format!(
            "docs/PROVENANCE.md does not list the PROJ tree {}",
            tree.trim()
        )
    }))
}

fn fixture_violation(file: &str, bytes: u64) -> Option<String> {
    let limit = if file.starts_with("tests/data/reference/") {
        MAX_REFERENCE_BYTES
    } else {
        MAX_FIXTURE_BYTES
    };
    (bytes > limit).then(|| format!("{file}: {bytes} bytes, limit {limit}"))
}

/// Upstream files named in `// Upstream:` headers.
fn upstream_paths(source: &str) -> impl Iterator<Item = &str> {
    source
        .lines()
        .filter_map(|line| line.strip_prefix("// Upstream: "))
        // Tests name an upstream test instead: `// Upstream: <file> <suite>.<name>`.
        .filter(|path| !path.contains(' '))
}

/// Violations in one Rust file.
#[must_use]
pub fn source_violations(file: &str, source: &str, provenance: &str) -> Vec<String> {
    let mut violations = Vec::new();
    let mut report = |message: String| violations.push(format!("{file}: {message}"));

    let path = Path::new(file);
    let is_module_file = path.file_stem().is_some_and(|stem| stem == "mod");
    let module = if is_module_file {
        path.parent().and_then(Path::file_name)
    } else {
        path.file_stem()
    };
    if let Some(name) = module.and_then(|name| name.to_str())
        && BANNED_MODULES.contains(&name)
    {
        report(format!(
            "module name `{name}` says nothing about its content"
        ));
    }
    // The rules below would match their own text in this crate.
    if file.starts_with("xtask/") {
        return violations;
    }
    let is_library_source = file.contains("/src/");
    for (index, line) in source.lines().enumerate() {
        let code = line.trim_start();
        if code.starts_with("//") {
            continue;
        }
        let number = index + 1;
        if is_library_source && (code.starts_with("#[test]") || code.contains("cfg(test)")) {
            report(format!("line {number}: tests belong outside `src/`"));
        }
        if code.contains("allow(unsafe_code)") && !UNSAFE_ALLOWED.contains(&file) {
            report(format!(
                "line {number}: unsafe code is not allowed in this file"
            ));
        }
        if code.contains("fast_math") {
            report(format!("line {number}: fast-math is never allowed"));
        }
        let without_spaces: String = code.split_whitespace().collect();
        if without_spaces.contains("{message:String}") {
            report(format!(
                "line {number}: error variants need structured fields"
            ));
        }
    }
    let is_ported = PORTED_DIRECTORIES
        .iter()
        .any(|directory| file.starts_with(directory));
    if is_ported && !is_module_file && upstream_paths(source).next().is_none() {
        report("missing `// Upstream: PROJ/src/...` header".to_owned());
    }
    for upstream in upstream_paths(source) {
        let is_listed = provenance
            .lines()
            .any(|line| line.contains(file) && line.contains(upstream));
        if !is_listed {
            report(format!(
                "docs/PROVENANCE.md does not list `{upstream}` for this file"
            ));
        }
    }
    if file.starts_with("crates/projrs-kernels/src/") {
        violations.extend(kernel_fma_violations(file, source));
    }
    violations
}

/// Finds multiply-adds in kernels that are not written as `fma`. A compiler for a GPU may
/// fuse them or not, so the result would depend on the driver.
fn kernel_fma_violations(file: &str, source: &str) -> Vec<String> {
    let Ok(parsed) = syn::parse_file(source) else {
        return Vec::new();
    };
    let mut visitor = KernelFmaVisitor {
        file,
        in_cube: false,
        in_index: false,
        in_comptime: false,
        violations: Vec::new(),
    };
    syn::visit::visit_file(&mut visitor, &parsed);
    visitor.violations
}

struct KernelFmaVisitor<'a> {
    file: &'a str,
    in_cube: bool,
    in_index: bool,
    in_comptime: bool,
    violations: Vec<String>,
}

impl<'ast> syn::visit::Visit<'ast> for KernelFmaVisitor<'_> {
    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        let was_cube = self.in_cube;
        let is_cube = node.attrs.iter().any(is_cube_attr);
        if is_cube {
            self.in_cube = true;
        }
        syn::visit::visit_item_fn(self, node);
        self.in_cube = was_cube;
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        let was_cube = self.in_cube;
        let is_cube = node.attrs.iter().any(is_cube_attr);
        if is_cube {
            self.in_cube = true;
        }
        syn::visit::visit_impl_item_fn(self, node);
        self.in_cube = was_cube;
    }

    fn visit_expr(&mut self, node: &'ast syn::Expr) {
        if !self.in_cube {
            syn::visit::visit_expr(self, node);
            return;
        }
        if self.in_index || self.in_comptime {
            return;
        }
        match node {
            syn::Expr::Index(expr_index) => {
                syn::visit::visit_expr(self, &expr_index.expr);
                let was = self.in_index;
                self.in_index = true;
                syn::visit::visit_expr(self, &expr_index.index);
                self.in_index = was;
                return;
            }
            syn::Expr::Macro(expr_macro) => {
                if is_comptime_macro(&expr_macro.mac) {
                    let was = self.in_comptime;
                    self.in_comptime = true;
                    syn::visit::visit_macro(self, &expr_macro.mac);
                    self.in_comptime = was;
                    return;
                }
                self.visit_macro_tokens_as_exprs(&expr_macro.mac.tokens);
                return;
            }
            syn::Expr::Binary(bin)
                if is_add_sub_or_assign(&bin.op)
                    && (is_mul_operand(&bin.left) || is_mul_operand(&bin.right)) =>
            {
                let line = bin.op.span().start().line;
                self.violations.push(format!(
                    "{}: line {line}: write this multiply-add as `fma`",
                    self.file
                ));
            }
            _ => {}
        }
        syn::visit::visit_expr(self, node);
    }

    fn visit_local(&mut self, node: &'ast syn::Local) {
        if self.in_cube && !self.in_index && !self.in_comptime && is_skipped_first_let(node) {
            if let Some(init) = &node.init
                && let Some((_, diverge)) = &init.diverge
            {
                syn::visit::visit_expr(self, diverge);
            }
            return;
        }
        syn::visit::visit_local(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        if self.in_cube && !self.in_index && !self.in_comptime {
            if is_comptime_macro(node) {
                let was = self.in_comptime;
                self.in_comptime = true;
                syn::visit::visit_macro(self, node);
                self.in_comptime = was;
                return;
            }
            self.visit_macro_tokens_as_exprs(&node.tokens);
            return;
        }
        syn::visit::visit_macro(self, node);
    }
}

impl KernelFmaVisitor<'_> {
    /// Reads the arguments of a macro as expressions, if they are some.
    fn visit_macro_tokens_as_exprs(&mut self, tokens: &proc_macro2::TokenStream) {
        let parser = |input: syn::parse::ParseStream<'_>| {
            let punctuated =
                syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated(input)?;
            Ok(punctuated)
        };
        if let Ok(exprs) = syn::parse::Parser::parse2(parser, tokens.clone()) {
            for expr in &exprs {
                self.visit_expr(expr);
            }
            return;
        }
        if let Ok(expr) = syn::parse2::<syn::Expr>(tokens.clone()) {
            self.visit_expr(&expr);
        }
    }
}

fn is_cube_attr(attr: &syn::Attribute) -> bool {
    let path = attr.path();
    if !path.is_ident("cube") {
        return false;
    }
    matches!(attr.meta, syn::Meta::Path(_) | syn::Meta::List(_))
}

fn is_comptime_macro(mac: &syn::Macro) -> bool {
    mac.path.is_ident("comptime")
}

fn is_add_sub_or_assign(op: &syn::BinOp) -> bool {
    matches!(
        op,
        syn::BinOp::Add(_)
            | syn::BinOp::Sub(_)
            | syn::BinOp::AddAssign(_)
            | syn::BinOp::SubAssign(_)
    )
}

fn is_mul_operand(expr: &syn::Expr) -> bool {
    let expr = strip_parens_and_unary_minus(expr);
    matches!(expr, syn::Expr::Binary(bin) if matches!(bin.op, syn::BinOp::Mul(_)))
}

fn strip_parens_and_unary_minus(expr: &syn::Expr) -> &syn::Expr {
    match expr {
        syn::Expr::Paren(inner) => strip_parens_and_unary_minus(&inner.expr),
        syn::Expr::Group(inner) => strip_parens_and_unary_minus(&inner.expr),
        syn::Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Neg(_)) => {
            strip_parens_and_unary_minus(&unary.expr)
        }
        _ => expr,
    }
}

/// Whether this calculates an index, which kernels call `first`.
fn is_skipped_first_let(local: &syn::Local) -> bool {
    let syn::Pat::Ident(pat_ident) = &local.pat else {
        return false;
    };
    if pat_ident.ident != "first" {
        return false;
    }
    let Some(init) = &local.init else {
        return false;
    };
    !contains_float_literal(&init.expr)
}

fn contains_float_literal(expr: &syn::Expr) -> bool {
    struct Finder(bool);
    impl<'ast> syn::visit::Visit<'ast> for Finder {
        fn visit_expr_lit(&mut self, node: &'ast syn::ExprLit) {
            if let syn::Lit::Float(_) = &node.lit {
                self.0 = true;
            }
            syn::visit::visit_expr_lit(self, node);
        }
        fn visit_lit(&mut self, node: &'ast syn::Lit) {
            if let syn::Lit::Float(_) = node {
                self.0 = true;
            }
            syn::visit::visit_lit(self, node);
        }
    }
    let mut finder = Finder(false);
    syn::visit::visit_expr(&mut finder, expr);
    finder.0
}
