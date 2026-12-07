//! A general database of item types. Most game items go here.
//!
//! Items that need special handling are stored separately in the [`Everything`] type.

use std::any::Any;
use std::fmt::Debug;
use std::mem::take;

use as_any::AsAny;
use itertools::Itertools;
use rayon::prelude::*;
use strum::EnumCount;

use crate::block::Block;
use crate::context::ScopeContext;
use crate::everything::Everything;
use crate::game::Game;
use crate::helpers::{TigerHashMap, TigerHashSet, dup_error, exact_dup_advice, exact_dup_error};
use crate::item::Item;
#[cfg(any(feature = "vic3", feature = "eu5"))]
use crate::item::ItemExt;
use crate::lowercase::Lowercase;
#[cfg(any(feature = "vic3", feature = "eu5"))]
use crate::report::{ErrorKey, err};
use crate::token::Token;
use crate::variables::Variables;

pub type FlagValidator = fn(&Token, &Everything);

/// The main database of game items.
#[derive(Debug)]
pub struct Db {
    /// Items with full `DbEntries`, meaning a key and a block for each.
    /// The `Vec` is indexed with an `Item` discriminant.
    database: Vec<TigerHashMap<&'static str, DbEntry>>,
    /// Items generated as side effects of the full items in `database`.
    /// It allows only a limited form of validation.
    /// The `Vec` is indexed with an `Item` discriminant.
    flags: Vec<(TigerHashSet<Token>, Option<FlagValidator>)>,
    /// Items that have object identity but no usable name
    anonymous: Vec<DbEntry>,
    /// Lowercased registry of database items and flags, for case insensitive lookups
    items_lc: Vec<TigerHashMap<Lowercase<'static>, &'static str>>,
    /// Items that were defined with a prefix such as `INJECT:`. They are not applied in file
    /// order, but in a fixed order by prefix after all files have been loaded.
    #[cfg(any(feature = "vic3", feature = "eu5"))]
    prefixed: Vec<PrefixedEntry>,
}

/// The prefixes that can be applied to database items, in the order in which the game processes
/// them. Items without a prefix are processed before all of these.
#[cfg(any(feature = "vic3", feature = "eu5"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Prefix {
    InjectOrCreate,
    ReplaceOrCreate,
    TryInject,
    TryReplace,
    Inject,
    Replace,
}

#[cfg(any(feature = "vic3", feature = "eu5"))]
#[derive(Debug)]
struct PrefixedEntry {
    prefix: Prefix,
    item: Item,
    /// The item key with the prefix removed
    name: Token,
    block: Block,
    kind: Box<dyn DbKind>,
}

impl Default for Db {
    fn default() -> Self {
        Self {
            database: (0..Item::COUNT).map(|_| TigerHashMap::default()).collect(),
            flags: (0..Item::COUNT).map(|_| (TigerHashSet::default(), None)).collect(),
            anonymous: Vec::new(),
            items_lc: (0..Item::COUNT).map(|_| TigerHashMap::default()).collect(),
            #[cfg(any(feature = "vic3", feature = "eu5"))]
            prefixed: Vec::new(),
        }
    }
}

impl Db {
    pub fn add(&mut self, item: Item, key: Token, block: Block, kind: Box<dyn DbKind>) {
        self.add_inner(item, key, block, kind, false);
    }

    #[allow(dead_code)]
    pub fn add_exact_dup_ok(
        &mut self,
        item: Item,
        key: Token,
        block: Block,
        kind: Box<dyn DbKind>,
    ) {
        self.add_inner(item, key, block, kind, true);
    }

    fn add_inner(
        &mut self,
        item: Item,
        key: Token,
        block: Block,
        kind: Box<dyn DbKind>,
        exact_dup_ok: bool,
    ) {
        if Game::is_vic3() || Game::is_eu5() {
            #[cfg(any(feature = "vic3", feature = "eu5"))]
            if let Some((prefix, name)) = key.split_once(':') {
                if !item.injectable() {
                    let msg = format!("cannot use prefixes with {item}");
                    err(ErrorKey::Prefixes).msg(msg).loc(key).push();
                    return;
                }
                // The prefixes are not applied in file order. They are queued here and applied
                // in `resolve_prefixes` once all the files have been loaded.
                let prefix = match prefix.as_str() {
                    "INJECT_OR_CREATE" => Prefix::InjectOrCreate,
                    "REPLACE_OR_CREATE" => Prefix::ReplaceOrCreate,
                    "TRY_INJECT" => Prefix::TryInject,
                    "TRY_REPLACE" => Prefix::TryReplace,
                    "INJECT" => Prefix::Inject,
                    "REPLACE" => Prefix::Replace,
                    _ => {
                        let msg = format!("unknown prefix `{prefix}`");
                        err(ErrorKey::Prefixes).msg(msg).loc(prefix).push();
                        return;
                    }
                };
                self.prefixed.push(PrefixedEntry { prefix, item, name, block, kind });
            } else {
                #[allow(clippy::collapsible_else_if)]
                if item.injectable() {
                    if let Some(other) = self.database[item as usize].get(key.as_str()) {
                        let msg =
                            format!("must have a prefix such as `REPLACE:` to replace {item}");
                        err(ErrorKey::Prefixes)
                            .msg(msg)
                            .loc(key)
                            .loc_msg(&other.key, "original here")
                            .push();
                    } else {
                        self.add_inner2(item, key, block, kind);
                    }
                } else {
                    self.add_inner2(item, key, block, kind);
                }
            }
        } else {
            if let Some(other) = self.database[item as usize].get(key.as_str())
                && other.key.loc.kind >= key.loc.kind
            {
                if other.block.equivalent(&block) {
                    if exact_dup_ok {
                        exact_dup_advice(&key, &other.key, &item.to_string());
                    } else {
                        exact_dup_error(&key, &other.key, &item.to_string());
                    }
                } else {
                    dup_error(&key, &other.key, &item.to_string());
                }
            }
            self.add_inner2(item, key, block, kind);
        }
    }

    /// Actually add the item to the database, replacing any of the same name that were there before.
    fn add_inner2(&mut self, item: Item, key: Token, block: Block, kind: Box<dyn DbKind>) {
        self.items_lc[item as usize].insert(Lowercase::new(key.as_str()), key.as_str());
        self.database[item as usize].insert(key.as_str(), DbEntry { key, block, kind });
    }

    #[cfg(feature = "hoi4")]
    pub fn set_flag_validator(&mut self, item: Item, f: FlagValidator) {
        self.flags[item as usize].1 = Some(f);
    }

    pub fn add_flag(&mut self, item: Item, key: Token) {
        self.items_lc[item as usize].insert(Lowercase::new(key.as_str()), key.as_str());
        self.flags[item as usize].0.insert(key);
    }

    #[cfg(feature = "hoi4")]
    pub fn add_anonymous(&mut self, ident: Token, block: Block, kind: Box<dyn DbKind>) {
        self.anonymous.push(DbEntry { key: ident, block, kind });
    }

    /// Apply the items that were defined with a prefix such as `INJECT:` or `REPLACE:`.
    ///
    /// The game processes these by prefix, in the order `INJECT_OR_CREATE`, `REPLACE_OR_CREATE`,
    /// `TRY_INJECT`, `TRY_REPLACE`, `INJECT`, `REPLACE`, after all the items without a prefix.
    /// The file order only matters between items that use the same prefix.
    #[cfg(any(feature = "vic3", feature = "eu5"))]
    fn resolve_prefixes(&mut self) {
        let mut queue = take(&mut self.prefixed);
        // This sort is stable, so the file order is kept for items with the same prefix.
        queue.sort_by_key(|entry| entry.prefix);
        for PrefixedEntry { prefix, item, name, block, kind } in queue {
            let inject =
                matches!(prefix, Prefix::InjectOrCreate | Prefix::TryInject | Prefix::Inject);
            let exists = self.database[item as usize].contains_key(name.as_str());
            if exists {
                if inject {
                    if let Some(other) = self.database[item as usize].get_mut(name.as_str()) {
                        other.inject(block, kind);
                    }
                } else {
                    self.add_inner2(item, name, block, kind);
                }
            } else {
                match prefix {
                    Prefix::InjectOrCreate | Prefix::ReplaceOrCreate => {
                        self.add_inner2(item, name, block, kind);
                    }
                    Prefix::TryInject | Prefix::TryReplace => (),
                    Prefix::Inject => {
                        let msg = "injecting into a non-existing item";
                        err(ErrorKey::Prefixes).msg(msg).loc(name).push();
                    }
                    Prefix::Replace => {
                        let msg = "replacing a non-existing item";
                        err(ErrorKey::Prefixes).msg(msg).loc(name).push();
                    }
                }
            }
        }
    }

    pub fn add_subitems(&mut self) {
        #[cfg(any(feature = "vic3", feature = "eu5"))]
        self.resolve_prefixes();
        for itype in 0..Item::COUNT {
            let queue = take(&mut self.database[itype]);
            for entry in queue.values().sorted_by_key(|e| e.key.loc) {
                entry.kind.add_subitems(&entry.key, &entry.block, self);
            }
            if self.database[itype].is_empty() {
                // The usual case. It should be extremely rare for `add_subitems` to add items of
                // the same item type as its parent.
                self.database[itype] = queue;
            } else {
                self.database[itype].extend(queue);
            }
        }
    }

    pub fn scan_variables(&self, registry: &mut Variables) {
        for map in &self.database {
            for entry in map.values() {
                registry.scan(&entry.block);
            }
        }
    }

    pub fn validate(&self, data: &Everything) {
        self.database.par_iter().for_each(|map| {
            map.par_iter().for_each(|(_, entry)| {
                entry.kind.validate(&entry.key, &entry.block, data);
            });
        });
        self.flags.par_iter().for_each(|(map, fv)| {
            if let Some(fv) = fv {
                map.par_iter().for_each(|flag| {
                    fv(flag, data);
                });
            }
        });
        self.anonymous.par_iter().for_each(|entry| {
            entry.kind.validate(&entry.key, &entry.block, data);
        });
    }

    pub fn exists(&self, item: Item, key: &str) -> bool {
        self.database[item as usize].contains_key(key) || self.flags[item as usize].0.contains(key)
    }

    pub fn exists_lc(&self, item: Item, key: &Lowercase) -> bool {
        self.items_lc[item as usize].contains_key(key)
    }

    #[allow(dead_code)]
    pub fn get_item<T: DbKind + Any>(&self, item: Item, key: &str) -> Option<(&Token, &Block, &T)> {
        if let Some(entry) = self.database[item as usize].get(key)
            && let Some(kind) = (*entry.kind).as_any().downcast_ref::<T>()
        {
            return Some((&entry.key, &entry.block, kind));
        }
        None
    }

    pub fn get_key_block(&self, item: Item, key: &str) -> Option<(&Token, &Block)> {
        self.database[item as usize].get(key).map(|entry| (&entry.key, &entry.block))
    }

    #[allow(dead_code)]
    pub fn has_property(&self, item: Item, key: &str, property: &str, data: &Everything) -> bool {
        if let Some(entry) = self.database[item as usize].get(key) {
            entry.kind.has_property(&entry.key, &entry.block, property, data)
        } else {
            false
        }
    }

    #[cfg(feature = "ck3")] // vic3 happens not to use
    pub fn lc_has_property(
        &self,
        item: Item,
        key: &Lowercase,
        property: &str,
        data: &Everything,
    ) -> bool {
        let real_key = self.items_lc[item as usize].get(key);
        if let Some(entry) = real_key.and_then(|key| self.database[item as usize].get(key)) {
            entry.kind.has_property(&entry.key, &entry.block, property, data)
        } else {
            false
        }
    }

    #[cfg(feature = "ck3")] // vic3 happens not to use
    pub fn set_property(&mut self, item: Item, key: &str, property: &str) {
        if let Some(entry) = self.database[item as usize].get_mut(key) {
            entry.kind.set_property(&entry.key, &entry.block, property);
        }
    }

    #[allow(dead_code)]
    pub fn validate_call(
        &self,
        item: Item,
        key: &Token,
        block: &Block,
        data: &Everything,
        sc: &mut ScopeContext,
    ) {
        if let Some(entry) = self.database[item as usize].get(key.as_str()) {
            entry.kind.validate_call(&entry.key, &entry.block, key, block, data, sc);
        }
    }

    #[allow(dead_code)]
    pub fn validate_use(&self, item: Item, key: &Token, block: &Block, data: &Everything) {
        if let Some(entry) = self.database[item as usize].get(key.as_str()) {
            entry.kind.validate_use(&entry.key, &entry.block, data, key, block);
        }
    }

    #[allow(dead_code)]
    pub fn validate_property_use(
        &self,
        item: Item,
        key: &Token,
        data: &Everything,
        property: &Token,
        caller: &str,
    ) {
        if let Some(entry) = self.database[item as usize].get(key.as_str()) {
            entry.kind.validate_property_use(&entry.key, &entry.block, property, caller, data);
        }
    }

    #[allow(dead_code)]
    pub fn iter_key_block(&self, itype: Item) -> impl Iterator<Item = (&Token, &Block)> {
        self.database[itype as usize].values().map(|entry| (&entry.key, &entry.block))
    }

    pub fn iter_keys(&self, itype: Item) -> impl Iterator<Item = &Token> {
        self.database[itype as usize]
            .values()
            .map(|entry| &entry.key)
            .chain(self.flags[itype as usize].0.iter())
    }
}

#[derive(Debug)]
pub struct DbEntry {
    key: Token,
    block: Block,
    kind: Box<dyn DbKind>,
}

impl DbEntry {
    #[cfg(any(feature = "vic3", feature = "eu5"))]
    fn inject(&mut self, mut block: Block, kind: Box<dyn DbKind>) {
        self.block.append(&mut block);
        self.kind.merge_in(kind);
    }
}

#[allow(dead_code)]
pub trait DbKind: Debug + AsAny + Sync + Send {
    /// Add additional items that are implied by the current item, for example buildings that add
    /// `BuildingFlag` items. It's done in a separate pass so that items that were later overridden
    /// don't add their subitems.
    fn add_subitems(&self, _key: &Token, _block: &Block, _db: &mut Db) {}

    fn validate(&self, key: &Token, block: &Block, data: &Everything);
    fn has_property(
        &self,
        _key: &Token,
        _block: &Block,
        _property: &str,
        _data: &Everything,
    ) -> bool {
        false
    }
    fn validate_call(
        &self,
        _key: &Token,
        _block: &Block,
        _from: &Token,
        _from_block: &Block,
        _data: &Everything,
        _sc: &mut ScopeContext,
    ) {
    }

    fn validate_use(
        &self,
        _key: &Token,
        _block: &Block,
        _data: &Everything,
        _call_key: &Token,
        _call_block: &Block,
    ) {
    }

    fn validate_property_use(
        &self,
        _key: &Token,
        _block: &Block,
        _property: &Token,
        _caller: &str,
        _data: &Everything,
    ) {
    }

    fn set_property(&mut self, _key: &Token, _block: &Block, _property: &str) {}

    fn merge_in(&mut self, _other: Box<dyn DbKind>) {}
}
