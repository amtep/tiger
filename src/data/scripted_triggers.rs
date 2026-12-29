use std::path::PathBuf;

use crate::block::Block;
use crate::context::ScopeContext;
use crate::everything::Everything;
use crate::fileset::{FileEntry, FileHandler};
#[cfg(any(feature = "ck3", feature = "hoi4"))]
use crate::game::Game;
use crate::helpers::{BANNED_NAMES, TigerHashMap, TigerHashSet, limited_item_prefix_should_insert};
use crate::item::Item;
use crate::lowercase::Lowercase;
use crate::macros::{MACRO_MAP, MacroCache};
use crate::parse::ParserMemory;
use crate::pdxfile::PdxFile;
use crate::report::{ErrorKey, err, warn};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::trigger::validate_trigger_internal;
use crate::validate::ListType;
use crate::validator::Validator;
use crate::variables::Variables;

#[allow(clippy::struct_field_names)]
#[derive(Debug, Default)]
pub struct Triggers {
    scope_overrides: TigerHashMap<&'static str, Scopes>,
    /// Names listed in the `no_scope_inference` config block. Calls to these are not validated.
    no_inference: TigerHashSet<&'static str>,
    triggers: TigerHashMap<&'static str, Trigger>,
}

impl Triggers {
    fn load_item(&mut self, key: Token, block: Block) {
        if BANNED_NAMES.contains(&key.as_str()) {
            let msg = "scripted trigger has the same name as an important builtin";
            err(ErrorKey::NameConflict).strong().msg(msg).loc(key).push();
        } else if let Some(name) =
            limited_item_prefix_should_insert(Item::ScriptedTrigger, key, |key| {
                self.triggers.get(key).map(|entry| &entry.key)
            })
        {
            let scope_override = self
                .scope_overrides
                .get(name.as_str())
                .copied()
                .or_else(|| builtin_scope_overrides(&name));
            if block.source.is_some() {
                MACRO_MAP.insert_or_get_loc(name.loc);
            }
            let no_inference = self.no_inference.contains(name.as_str());
            let name_str = name.as_str();
            let mut item = Trigger::new(name, block, scope_override);
            item.no_inference = no_inference;
            self.triggers.insert(name_str, item);
        }
    }

    pub fn scan_variables(&self, registry: &mut Variables) {
        for item in self.triggers.values() {
            registry.scan(&item.block);
        }
    }

    pub fn exists(&self, key: &str) -> bool {
        self.triggers.contains_key(key)
    }

    pub fn iter_keys(&self) -> impl Iterator<Item = &Token> {
        self.triggers.values().map(|item| &item.key)
    }

    pub fn get(&self, key: &str) -> Option<&Trigger> {
        self.triggers.get(key)
    }

    pub fn validate(&self, data: &Everything) {
        for item in self.triggers.values() {
            item.validate(data);
            #[cfg(feature = "ck3")]
            if Game::is_ck3()
                && !item.no_inference
                && item.block.source.is_none()
                && let Some(key) = self.unguarded_activity_state(&item.block)
            {
                let msg = "Even inside `NOT`, `has_activity_state` logs a script error for characters outside an activity";
                let info = "Unless the caller guarantees participation, put `exists = involved_activity` \
                            before the state check in a separate scripted trigger and call it with `= no`.";
                warn(ErrorKey::Logic).weak().msg(msg).info(info).loc(key).push();
            }
        }
    }

    // Activity events and iterators can guarantee participation implicitly. Only check
    // simple negations in global scripted triggers, stopping at possible earlier guards.
    #[cfg(feature = "ck3")]
    fn unguarded_activity_state<'a>(&self, block: &'a Block) -> Option<&'a Token> {
        fn possible_guard(field: &crate::block::Field) -> bool {
            field.bv().get_block().is_some()
                || field.key().is("is_participant_in_activity")
                || (field.key().is("exists")
                    && field.bv().get_value().is_some_and(|v| {
                        v.is("involved_activity") || v.as_str().ends_with(".involved_activity")
                    }))
        }

        for field in block.iter_fields() {
            let field = if field.key().as_str().eq_ignore_ascii_case("not") {
                let inner = field.bv().get_block()?;
                let [item] = inner.iter_items().as_slice() else { return None };
                let (key, _) = item.get_assignment()?;
                if key.is("has_activity_state") {
                    return Some(key);
                }
                item.get_field()?
            } else {
                field
            };
            if possible_guard(field)
                || self
                    .get(field.key().as_str())
                    .is_some_and(|t| t.block.iter_fields().any(possible_guard))
            {
                return None;
            }
        }
        None
    }
}

impl FileHandler<Block> for Triggers {
    fn config(&mut self, config: &Block) {
        if let Some(block) = config.get_field_block("scope_override") {
            for (key, token) in block.iter_assignments() {
                let mut scopes = Scopes::empty();
                if token.lowercase_is("all") {
                    scopes = Scopes::all();
                } else {
                    for part in token.split('|') {
                        if let Some(scope) = Scopes::from_snake_case(part.as_str()) {
                            scopes |= scope;
                        } else {
                            let msg = format!("unknown scope type `{part}`");
                            warn(ErrorKey::Config).msg(msg).loc(part).push();
                        }
                    }
                }
                self.scope_overrides.insert(key.as_str(), scopes);
            }
        }
        if let Some(block) = config.get_field_block("no_scope_inference") {
            for token in block.iter_values() {
                self.no_inference.insert(token.as_str());
            }
        }
    }

    fn subpath(&self) -> PathBuf {
        PathBuf::from("common/scripted_triggers")
    }

    fn load_file(&self, entry: &FileEntry, parser: &ParserMemory) -> Option<Block> {
        if !entry.filename().to_string_lossy().ends_with(".txt") {
            return None;
        }

        #[cfg(feature = "hoi4")]
        if Game::is_hoi4() {
            return PdxFile::read_no_bom(entry, parser);
        }
        PdxFile::read(entry, parser)
    }

    fn handle_file(&mut self, _entry: &FileEntry, mut block: Block) {
        for (key, block) in block.drain_definitions_warn() {
            self.load_item(key, block);
        }
    }
}

#[derive(Debug)]
pub struct Trigger {
    pub key: Token,
    pub block: Block,
    cache: MacroCache<ScopeContext>,
    scope_override: Option<Scopes>,
    /// If set, calls to this trigger are accepted without looking at its contents,
    /// so that nothing is inferred from them about scopes or variable types.
    no_inference: bool,
}

impl Trigger {
    pub fn new(key: Token, block: Block, scope_override: Option<Scopes>) -> Self {
        Self { key, block, cache: MacroCache::default(), scope_override, no_inference: false }
    }

    pub fn validate(&self, data: &Everything) {
        // We could let triggers get "naturally" validated by being called from other places,
        // but we want to also validate triggers that aren't called from anywhere yet.
        if self.block.source.is_none() && !self.no_inference {
            let mut sc = ScopeContext::new_unrooted(Scopes::all(), &self.key);
            sc.set_strict_scopes(false);
            if self.scope_override.is_some() {
                sc.set_no_warn(true);
            }
            self.validate_call(&self.key, data, &mut sc, Tooltipped::No, false);
        }
    }

    pub fn validate_call(
        &self,
        key: &Token,
        data: &Everything,
        sc: &mut ScopeContext,
        tooltipped: Tooltipped,
        negated: bool,
    ) {
        if self.no_inference {
            return;
        }
        if !self.cached_compat(key, &[], tooltipped, negated, sc, data) {
            let mut our_sc = ScopeContext::new_unrooted(Scopes::all(), &self.key);
            our_sc.set_strict_scopes(false);
            if self.scope_override.is_some() {
                our_sc.set_no_warn(true);
            }
            self.cache.insert(key, &[], tooltipped, negated, our_sc.clone());
            let vd = Validator::new(&self.block, data);
            validate_trigger_internal(
                Lowercase::empty(),
                ListType::None,
                &self.block,
                data,
                &mut our_sc,
                vd,
                tooltipped,
                negated,
            );
            if let Some(scopes) = self.scope_override {
                our_sc = ScopeContext::new_unrooted(scopes, key);
                our_sc.set_strict_scopes(false);
            }
            sc.expect_compatibility(&our_sc, key, data);
            self.cache.insert(key, &[], tooltipped, negated, our_sc);
        }
    }

    pub fn macro_parms(&self) -> Vec<&'static str> {
        self.block.macro_parms()
    }

    pub fn cached_compat(
        &self,
        key: &Token,
        args: &[(&'static str, Token)],
        tooltipped: Tooltipped,
        negated: bool,
        sc: &mut ScopeContext,
        data: &Everything,
    ) -> bool {
        self.cache.perform(key, args, tooltipped, negated, |our_sc| {
            sc.expect_compatibility(our_sc, key, data);
        })
    }

    pub fn validate_macro_expansion(
        &self,
        key: &Token,
        args: &[(&'static str, Token)],
        data: &Everything,
        sc: &mut ScopeContext,
        tooltipped: Tooltipped,
        negated: bool,
    ) {
        if self.no_inference {
            return;
        }
        // Every invocation is treated as different even if the args are the same,
        // because we want to point to the correct one when reporting errors.
        if !self.cached_compat(key, args, tooltipped, negated, sc, data)
            && let Some(block) = self.block.expand_macro(args, key.loc, &data.parser.pdxfile)
        {
            let mut our_sc = ScopeContext::new_unrooted(Scopes::all(), &self.key);
            our_sc.set_strict_scopes(false);
            if self.scope_override.is_some() {
                our_sc.set_no_warn(true);
            }
            // Insert the dummy sc before continuing. That way, if we recurse, we'll hit
            // that dummy context instead of macro-expanding again.
            self.cache.insert(key, args, tooltipped, negated, our_sc.clone());
            let vd = Validator::new(&block, data);
            validate_trigger_internal(
                Lowercase::empty(),
                ListType::None,
                &block,
                data,
                &mut our_sc,
                vd,
                tooltipped,
                negated,
            );
            if let Some(scopes) = self.scope_override {
                our_sc = ScopeContext::new_unrooted(scopes, key);
                our_sc.set_strict_scopes(false);
            }
            sc.expect_compatibility(&our_sc, key, data);
            self.cache.insert(key, args, tooltipped, negated, our_sc);
        }
    }
}

const BUILTIN_OVERRIDE_TRIGGERS: &[&str] = &[
    #[cfg(feature = "ck3")]
    "artifact_low_rarity_trigger",
    #[cfg(feature = "ck3")]
    "artifact_medium_rarity_trigger",
    #[cfg(feature = "ck3")]
    "artifact_high_rarity_trigger",
    #[cfg(feature = "ck3")]
    "artifact_region_trigger",
];

/// There are vanilla triggers that are known to confuse tiger's scope checking.
/// Rather than wait for the user to update their config files, just program them in as defaults,
/// but only if the key is from vanilla. If it's from the mod, they may have implemented the
/// trigger differently.
fn builtin_scope_overrides(key: &Token) -> Option<Scopes> {
    (key.loc.kind.counts_as_vanilla() && BUILTIN_OVERRIDE_TRIGGERS.contains(&key.as_str()))
        .then_some(Scopes::all())
}

#[cfg(all(test, feature = "ck3"))]
#[test]
fn activity_state_negation() {
    use crate::parse::pdxfile::parse_pdx_internal;

    let mut triggers = Triggers::default();
    let mut script = parse_pdx_internal(
        "participating = { exists = involved_activity }
         available = { is_alive = yes NOT = { has_activity_state = active } }
         unrelated = { NOT = { has_variable = foo } NOT = { has_activity_state = active } }
         late = { NOT = { has_activity_state = travel } exists = involved_activity }
         direct = { exists = involved_activity NOT = { has_activity_state = active } }
         helper = { participating = yes NOT = { has_activity_state = active } }
         participant = { is_participant_in_activity = scope:activity NOT = { has_activity_state = travel } }
         nested = { trigger_if = { limit = { exists = involved_activity } NOT = { has_activity_state = travel } } }
         positive = { has_activity_state = passive }
         guarded = { exists = involved_activity has_activity_state = active }",
        "activity state checks",
    );
    for (key, block) in script.drain_definitions_warn() {
        triggers.load_item(key, block);
    }
    let check = |name| triggers.unguarded_activity_state(&triggers.get(name).unwrap().block);
    for name in ["available", "unrelated", "late"] {
        assert_eq!(check(name).map(Token::as_str), Some("has_activity_state"), "{name}");
    }
    for name in ["direct", "helper", "participant", "nested", "positive", "guarded"] {
        assert!(check(name).is_none(), "{name}");
    }
}
