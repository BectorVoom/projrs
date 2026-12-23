//! Finds public items and tests in Rust source text.
//!
//! The coverage checks use this to confirm that a named path can be reached from
//! outside its crate, and that a named test really runs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use syn::{Fields, ImplItem, Item, TraitItem, UseTree, Visibility};
use walkdir::WalkDir;

/// Re-exports followed for one path. Stops circular ones.
const MAX_DEPTH: usize = 16;

/// Public items of some crates, and the tests that cover them.
#[derive(Debug, Default)]
pub struct RustIndex {
    crates: BTreeMap<String, Crate>,
    tests: BTreeMap<String, Vec<TestFunction>>,
}

#[derive(Debug, Default)]
struct Crate {
    /// Modules by path. The root has an empty path.
    modules: BTreeMap<Vec<String>, Module>,
    /// Public members by type name and member name.
    members: BTreeSet<(String, String)>,
    /// Bodies of `macro_rules!` macros without parameters, by name.
    macros: BTreeMap<String, TokenStream>,
}

#[derive(Debug, Default)]
struct Module {
    entries: BTreeMap<String, Entry>,
    /// Targets of `pub use path::*`.
    globs: Vec<Vec<String>>,
}

#[derive(Debug)]
struct Entry {
    is_public: bool,
    kind: EntryKind,
}

#[derive(Debug)]
enum EntryKind {
    Item,
    Module,
    Alias(Vec<String>),
}

#[derive(Debug)]
struct TestFunction {
    is_ignored: bool,
    is_empty: bool,
    /// All names used in the file of the test.
    names: std::rc::Rc<BTreeSet<String>>,
}

impl RustIndex {
    /// Reads all library crates and all tests of the repository.
    ///
    /// # Errors
    /// Returns an error if a file cannot be read or parsed.
    pub fn of_repository(root: &Path) -> Result<Self> {
        let mut index = Self::default();
        index.add_test_directory(&root.join("tests"))?;
        for entry in fs::read_dir(root.join("crates"))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().replace('-', "_");
            let files = rust_files(&entry.path().join("src"))?;
            index.add_crate(&name, &files)?;
            index.add_test_directory(&entry.path().join("tests"))?;
        }
        Ok(index)
    }

    fn add_test_directory(&mut self, directory: &Path) -> Result<()> {
        if directory.exists() {
            for (path, source) in rust_files(directory)? {
                self.add_tests(&source)
                    .with_context(|| format!("cannot read tests in {path}"))?;
            }
        }
        Ok(())
    }

    /// Adds a crate. `files` maps paths below `src/` to their text.
    ///
    /// # Errors
    /// Returns an error if a file is missing or not valid Rust.
    pub fn add_crate(&mut self, name: &str, files: &BTreeMap<String, String>) -> Result<()> {
        let mut added = Crate::default();
        let source = files
            .get("lib.rs")
            .with_context(|| format!("{name} has no lib.rs"))?;
        let file = syn::parse_file(source).with_context(|| format!("cannot parse {name}"))?;
        added.add_items(&[], &file.items, files)?;
        self.crates.insert(name.to_owned(), added);
        Ok(())
    }

    /// Adds the tests of one source file.
    ///
    /// # Errors
    /// Returns an error if the text is not valid Rust.
    pub fn add_tests(&mut self, source: &str) -> Result<()> {
        let tokens: TokenStream = source
            .parse()
            .map_err(|error| anyhow::anyhow!("not valid Rust: {error}"))?;
        let mut names = BTreeSet::new();
        collect_names(tokens.clone(), &mut names);
        self.collect_tests(tokens, &std::rc::Rc::new(names));
        Ok(())
    }

    /// Returns true if code outside the crate can use `path`.
    #[must_use]
    pub fn is_public(&self, path: &str) -> bool {
        let segments: Vec<String> = path.split("::").map(str::to_owned).collect();
        segments.len() > 1 && self.resolve(&segments, true, 0)
    }

    /// Checks that `test` runs, and that its file uses the last name in `path`.
    ///
    /// # Errors
    /// Returns the problem.
    pub fn check_test(&self, test: &str, path: Option<&str>) -> Result<(), String> {
        let Some(found) = self.tests.get(test) else {
            return Err(format!("names no existing test (`{test}`)"));
        };
        if found.iter().all(|test| test.is_ignored) {
            return Err(format!("names an ignored test (`{test}`)"));
        }
        if found.iter().all(|test| test.is_empty) {
            return Err(format!("names an empty test (`{test}`)"));
        }
        let Some(name) = path.and_then(|path| path.rsplit("::").next()) else {
            return Ok(());
        };
        if found.iter().any(|test| test.names.contains(name)) {
            Ok(())
        } else {
            Err(format!(
                "names a test (`{test}`) that does not use `{name}`"
            ))
        }
    }

    fn resolve(&self, segments: &[String], must_be_public: bool, depth: usize) -> bool {
        let Some((crate_name, rest)) = segments.split_first() else {
            return false;
        };
        let Some(found) = self.crates.get(crate_name) else {
            return false;
        };
        depth < MAX_DEPTH && self.resolve_in(crate_name, found, &[], rest, must_be_public, depth)
    }

    fn resolve_in(
        &self,
        crate_name: &str,
        found: &Crate,
        module_path: &[String],
        rest: &[String],
        must_be_public: bool,
        depth: usize,
    ) -> bool {
        let Some((name, after)) = rest.split_first() else {
            return true;
        };
        let Some(module) = found.modules.get(module_path) else {
            return false;
        };
        let direct = module
            .entries
            .get(name)
            .filter(|entry| entry.is_public || !must_be_public);
        if let Some(entry) = direct {
            return match &entry.kind {
                EntryKind::Item => match after {
                    [] => true,
                    [member] => found.members.contains(&(name.clone(), member.clone())),
                    _ => false,
                },
                EntryKind::Module => {
                    let mut child = module_path.to_vec();
                    child.push(name.clone());
                    self.resolve_in(crate_name, found, &child, after, must_be_public, depth)
                }
                EntryKind::Alias(target) => {
                    let mut path = self.absolute(crate_name, found, module_path, target);
                    path.extend_from_slice(after);
                    self.resolve(&path, false, depth + 1)
                }
            };
        }
        module.globs.iter().any(|target| {
            let target = self.absolute(crate_name, found, module_path, target);
            // A glob only brings in public items of its target.
            target.split_first().is_some_and(|(name, path)| {
                depth < MAX_DEPTH
                    && self.crates.get(name).is_some_and(|found| {
                        self.resolve_in(name, found, path, rest, true, depth + 1)
                    })
            })
        })
    }

    /// Turns the path of a `use` into one that starts with a crate name.
    fn absolute(
        &self,
        crate_name: &str,
        found: &Crate,
        module_path: &[String],
        target: &[String],
    ) -> Vec<String> {
        let mut base = vec![crate_name.to_owned()];
        let mut rest = target;
        match target.first().map(String::as_str) {
            Some("crate") => rest = &target[1..],
            Some("self") => {
                base.extend_from_slice(module_path);
                rest = &target[1..];
            }
            Some("super") => {
                let supers = target.iter().take_while(|name| *name == "super").count();
                let kept = module_path.len().saturating_sub(supers);
                base.extend_from_slice(&module_path[..kept]);
                rest = &target[supers..];
            }
            Some(name) => {
                let entry = found
                    .modules
                    .get(module_path)
                    .and_then(|module| module.entries.get(name));
                // `pub use some_crate;` names the crate, not itself.
                let is_local = entry.is_some_and(
                    |entry| !matches!(&entry.kind, EntryKind::Alias(target) if target == &[name]),
                );
                if !is_local && self.crates.contains_key(name) {
                    base.clear();
                } else {
                    base.extend_from_slice(module_path);
                }
            }
            None => {}
        }
        base.extend_from_slice(rest);
        base
    }

    fn collect_tests(&mut self, tokens: TokenStream, names: &std::rc::Rc<BTreeSet<String>>) {
        let (mut is_test, mut is_ignored) = (false, false);
        let mut tokens = tokens.into_iter().peekable();
        while let Some(token) = tokens.next() {
            match token {
                TokenTree::Punct(punct) if punct.as_char() == '#' => {
                    if let Some(TokenTree::Group(group)) = tokens.peek() {
                        match attribute_name(group.stream()).as_deref() {
                            Some("test") => is_test = true,
                            Some("ignore") => is_ignored = true,
                            _ => {}
                        }
                        tokens.next();
                    }
                }
                TokenTree::Ident(ident) if ident == "fn" => {
                    let Some(TokenTree::Ident(name)) = tokens.next() else {
                        continue;
                    };
                    let body = tokens.by_ref().find_map(|token| match token {
                        TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => {
                            Some(group.stream())
                        }
                        _ => None,
                    });
                    if is_test {
                        self.tests
                            .entry(name.to_string())
                            .or_default()
                            .push(TestFunction {
                                is_ignored,
                                is_empty: body.is_none_or(|body| body.is_empty()),
                                names: names.clone(),
                            });
                    }
                    (is_test, is_ignored) = (false, false);
                }
                // Modules and macros such as `proptest!`.
                TokenTree::Group(group) => {
                    self.collect_tests(group.stream(), names);
                    (is_test, is_ignored) = (false, false);
                }
                _ => {}
            }
        }
    }
}

impl Crate {
    fn add_items(
        &mut self,
        module_path: &[String],
        items: &[Item],
        files: &BTreeMap<String, String>,
    ) -> Result<()> {
        let mut module = Module::default();
        for item in items {
            if let Item::Macro(item) = item
                && let (Some(name), Some(body)) = (&item.ident, macro_body(&item.mac.tokens))
            {
                self.macros.insert(name.to_string(), body);
            }
        }
        for item in items {
            let (name, visibility) = match item {
                Item::Mod(item) => {
                    let name = item.ident.to_string();
                    let mut child = module_path.to_vec();
                    child.push(name.clone());
                    if let Some((_, items)) = &item.content {
                        self.add_items(&child, items, files)?;
                    } else {
                        let source = module_source(&child, files)?;
                        let file = syn::parse_file(source)
                            .with_context(|| format!("cannot parse {}", child.join("::")))?;
                        self.add_items(&child, &file.items, files)?;
                    }
                    module.add(name, &item.vis, EntryKind::Module);
                    continue;
                }
                Item::Use(item) => {
                    module.add_use(&item.vis, &item.tree, &mut Vec::new());
                    continue;
                }
                Item::Impl(item) => {
                    self.add_implementation(item)?;
                    continue;
                }
                Item::Struct(item) => {
                    if let Fields::Named(fields) = &item.fields {
                        for field in &fields.named {
                            if let (Some(name), true) = (&field.ident, is_public(&field.vis)) {
                                self.add_member(&item.ident, name);
                            }
                        }
                    }
                    (&item.ident, &item.vis)
                }
                Item::Enum(item) => {
                    for variant in &item.variants {
                        self.add_member(&item.ident, &variant.ident);
                    }
                    (&item.ident, &item.vis)
                }
                Item::Trait(item) => {
                    for member in &item.items {
                        match member {
                            TraitItem::Fn(member) => {
                                self.add_member(&item.ident, &member.sig.ident);
                            }
                            TraitItem::Const(member) => {
                                self.add_member(&item.ident, &member.ident);
                            }
                            _ => {}
                        }
                    }
                    (&item.ident, &item.vis)
                }
                Item::Fn(item) => (&item.sig.ident, &item.vis),
                Item::Const(item) => (&item.ident, &item.vis),
                Item::Static(item) => (&item.ident, &item.vis),
                Item::Type(item) => (&item.ident, &item.vis),
                _ => continue,
            };
            module.add(name.to_string(), visibility, EntryKind::Item);
        }
        self.modules.insert(module_path.to_vec(), module);
        Ok(())
    }

    fn add_implementation(&mut self, item: &syn::ItemImpl) -> Result<()> {
        let syn::Type::Path(implementer) = &*item.self_ty else {
            return Ok(());
        };
        let Some(implementer) = implementer.path.segments.last() else {
            return Ok(());
        };
        // Members of a trait are as visible as the trait.
        self.add_implemented(&implementer.ident, &item.items, item.trait_.is_some())
    }

    fn add_implemented(
        &mut self,
        owner: &syn::Ident,
        items: &[ImplItem],
        is_trait: bool,
    ) -> Result<()> {
        for member in items {
            match member {
                ImplItem::Fn(member) if is_trait || is_public(&member.vis) => {
                    self.add_member(owner, &member.sig.ident);
                }
                ImplItem::Const(member) if is_trait || is_public(&member.vis) => {
                    self.add_member(owner, &member.ident);
                }
                ImplItem::Macro(member) => {
                    let name = member.mac.path.segments.last();
                    let body = name.and_then(|name| self.macros.get(&name.ident.to_string()));
                    if let Some(body) = body.cloned() {
                        let added = syn::parse::Parser::parse2(parse_members, body)
                            .with_context(|| format!("cannot parse a macro in {owner}"))?;
                        self.add_implemented(owner, &added, is_trait)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn add_member(&mut self, owner: &syn::Ident, name: &syn::Ident) {
        self.members.insert((owner.to_string(), name.to_string()));
    }
}

impl Module {
    fn add(&mut self, name: String, visibility: &Visibility, kind: EntryKind) {
        let is_public = is_public(visibility);
        // A function and a type can share a name. Keep the visible one.
        if is_public || !self.entries.contains_key(&name) {
            self.entries.insert(name, Entry { is_public, kind });
        }
    }

    fn add_use(&mut self, visibility: &Visibility, tree: &UseTree, path: &mut Vec<String>) {
        match tree {
            UseTree::Path(tree) => {
                path.push(tree.ident.to_string());
                self.add_use(visibility, &tree.tree, path);
                path.pop();
            }
            UseTree::Group(tree) => {
                for tree in &tree.items {
                    self.add_use(visibility, tree, path);
                }
            }
            UseTree::Glob(_) => {
                if is_public(visibility) {
                    self.globs.push(path.clone());
                }
            }
            UseTree::Name(tree) if tree.ident == "self" => {
                if let Some(name) = path.last().cloned() {
                    self.add_alias(name, visibility, path.clone());
                }
            }
            UseTree::Name(tree) => {
                let mut target = path.clone();
                target.push(tree.ident.to_string());
                self.add_alias(tree.ident.to_string(), visibility, target);
            }
            UseTree::Rename(tree) => {
                let mut target = path.clone();
                target.push(tree.ident.to_string());
                self.add_alias(tree.rename.to_string(), visibility, target);
            }
        }
    }

    /// Private imports are left out, because they export nothing.
    fn add_alias(&mut self, name: String, visibility: &Visibility, target: Vec<String>) {
        if is_public(visibility) {
            self.add(name, visibility, EntryKind::Alias(target));
        }
    }
}

/// The body of a macro that has one rule without parameters: `() => { body };`.
fn macro_body(rules: &TokenStream) -> Option<TokenStream> {
    let mut rules = rules.clone().into_iter();
    let (Some(TokenTree::Group(parameters)), Some(_), Some(_), Some(TokenTree::Group(body))) =
        (rules.next(), rules.next(), rules.next(), rules.next())
    else {
        return None;
    };
    let is_only_rule = rules.all(|token| matches!(token, TokenTree::Punct(_)));
    (parameters.stream().is_empty() && is_only_rule).then(|| body.stream())
}

fn parse_members(input: syn::parse::ParseStream) -> syn::Result<Vec<ImplItem>> {
    let mut members = Vec::new();
    while !input.is_empty() {
        members.push(input.parse()?);
    }
    Ok(members)
}

const fn is_public(visibility: &Visibility) -> bool {
    matches!(visibility, Visibility::Public(_))
}

fn module_source<'a>(path: &[String], files: &'a BTreeMap<String, String>) -> Result<&'a str> {
    let base = path.join("/");
    for candidate in [format!("{base}.rs"), format!("{base}/mod.rs")] {
        if let Some(source) = files.get(&candidate) {
            return Ok(source);
        }
    }
    bail!("module {} has no file", path.join("::"))
}

fn rust_files(directory: &Path) -> Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    for entry in WalkDir::new(directory).sort_by_file_name() {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|extension| extension == "rs") {
            let name = path
                .strip_prefix(directory)?
                .to_string_lossy()
                .replace('\\', "/");
            files.insert(name, fs::read_to_string(path)?);
        }
    }
    Ok(files)
}

/// Last name of an attribute's path, such as `test` for `#[tokio::test]`.
fn attribute_name(tokens: TokenStream) -> Option<String> {
    let mut name = None;
    for token in tokens {
        match token {
            TokenTree::Ident(ident) => name = Some(ident.to_string()),
            TokenTree::Punct(punct) if punct.as_char() == ':' => {}
            _ => break,
        }
    }
    name
}

fn collect_names(tokens: TokenStream, names: &mut BTreeSet<String>) {
    for token in tokens {
        match token {
            TokenTree::Ident(ident) => {
                names.insert(ident.to_string());
            }
            TokenTree::Group(group) => collect_names(group.stream(), names),
            _ => {}
        }
    }
}
