use crate::block::Block;
use crate::ck3::data::titles::Tier;
use crate::ck3::modif::ModifKinds;
use crate::ck3::validate::validate_aptitude_breakpoints;
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::helpers::{TigerHashMap, TigerHashSet};
use crate::item::{Item, ItemLoader};
use crate::modif::validate_modifs;
use crate::report::{ErrorKey, Severity, err, fatal, untidy, warn};
use crate::scopes::Scopes;
use crate::script_value::validate_non_dynamic_script_value;
use crate::token::Token;
use crate::validate::validate_color;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct TradeGoodType {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::TradeGoodType, TradeGoodType::add)
}

impl TradeGoodType {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::TradeGoodType, key, block, Box::new(Self {}));
    }
}

impl DbKind for TradeGoodType {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        data.verify_exists(Item::Localization, key);
        let loca = format!("{key}_desc");
        data.verify_exists_implied(Item::Localization, &loca, key);
        data.verify_icon("NGameIcons|TRADE_GOOD_TYPE_ICON_PATH", key, ".dds");
        // The GUI also uses `TradeGoodType.GetSmallIcon`, and unlike categories, goods have no
        // `_default_small.dds` to fall back on
        data.verify_icon("NGameIcons|TRADE_GOOD_TYPE_ICON_PATH", key, "_small.dds");

        // The docs say it's an integer, but vanilla uses fractions.
        // TODO: verify that it's required; the docs don't say so, but every vanilla good has it
        vd.req_field("base_price");
        vd.field_numeric("base_price");
        vd.field_validated_block("origin", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.req_tokens_integers_exactly(2);
        });
        // The docs say it's a flag key; vanilla doesn't use it
        vd.field_value("category");
        vd.field_bool("is_basic");
    }
}

/// The suffixes of the modifiers generated for each trade good category.
const CATEGORY_MODIF_SUFFIXES: &[&str] = &[
    "_buy_price_add",
    "_buy_price_mult",
    "_sell_price_add",
    "_sell_price_mult",
    "_production_mult",
    "_xp_gain_add",
    "_xp_gain_mult",
    "_xp_decline_add",
    "_xp_decline_mult",
];

#[derive(Clone, Debug)]
pub struct TradeGoodCategory {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::TradeGoodCategory, TradeGoodCategory::add)
}

impl TradeGoodCategory {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::TradeGoodCategory, key, block, Box::new(Self {}));
    }

    /// The trade good types of a category, in the documented and the vanilla form.
    fn trade_goods(block: &Block) -> impl Iterator<Item = &Token> {
        block
            .iter_values()
            .chain(block.get_field_blocks("trade_goods").into_iter().flat_map(Block::iter_values))
    }

    /// The modifier blocks of a category.
    fn modif_blocks(block: &Block) -> Vec<&Block> {
        let mut blocks = block.get_field_blocks("per_level_interval");
        blocks.extend(block.get_field_blocks("milestone_interval"));
        if let Some(levels) = block.get_field_block("levels") {
            for (_, level) in levels.iter_definitions() {
                blocks.extend(level.get_field_blocks("character_modifier"));
            }
        }
        blocks
    }

    pub fn validate_all(db: &Db, _data: &Everything) {
        // Go in load order, so that reports point at the later category
        let mut categories: Vec<_> = db.iter_key_block(Item::TradeGoodCategory).collect();
        categories.sort_by_key(|(key, _)| key.loc);

        // A trade good type can be in only one need-type category. A repeat within one category is
        // reported by `validate`.
        let mut need_goods: TigerHashMap<&str, (&Token, &Token)> = TigerHashMap::default();
        for (key, block) in &categories {
            if block.get_field_bool("need").unwrap_or(false) {
                for good in Self::trade_goods(block) {
                    if let Some(&(other, other_key)) = need_goods.get(good.as_str()) {
                        if other_key.loc != key.loc {
                            let msg =
                                format!("trade good type {good} is in two need-type categories");
                            err(ErrorKey::Conflict)
                                .msg(msg)
                                .loc(good)
                                .loc_msg(other, "other one")
                                .push();
                        }
                    } else {
                        need_goods.insert(good.as_str(), (good, key));
                    }
                }
            }
        }

        // From a vanilla comment: "a category that names another in its modifiers must come after
        // it, or the game may crash"
        let order: TigerHashMap<&str, (usize, &Token)> =
            categories.iter().enumerate().map(|(i, (key, _))| (key.as_str(), (i, *key))).collect();
        for (i, (key, block)) in categories.iter().enumerate() {
            for modifs in Self::modif_blocks(block) {
                for (modif, _) in modifs.iter_assignments() {
                    let Some(name) = CATEGORY_MODIF_SUFFIXES
                        .iter()
                        .find_map(|sfx| modif.as_str().strip_suffix(sfx))
                    else {
                        continue;
                    };
                    if let Some(&(j, other)) = order.get(name)
                        && j > i
                    {
                        let msg = format!(
                            "{modif} names trade good category {other}, which comes after {key}"
                        );
                        let info = "the game may crash; a category must come after the categories its modifiers name";
                        fatal(ErrorKey::Crash)
                            .msg(msg)
                            .info(info)
                            .loc(modif)
                            .loc_msg(other, "defined here")
                            .push();
                    }
                }
            }
        }
    }
}

impl DbKind for TradeGoodCategory {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        data.verify_exists(Item::Localization, key);
        let loca = format!("{key}_desc");
        data.verify_exists_implied(Item::Localization, &loca, key);
        // Category icons are optional: the folder has `_default.dds` and `_default_small.dds`, and
        // 8 vanilla categories have no icon
        data.verify_icon_severity(
            "NGameIcons|TRADE_GOOD_CATEGORY_TYPE_ICON_PATH",
            key,
            ".dds",
            Severity::Tips,
        );
        data.verify_icon_severity(
            "NGameIcons|TRADE_GOOD_CATEGORY_TYPE_ICON_PATH",
            key,
            "_small.dds",
            Severity::Tips,
        );

        vd.field_bool("need");
        vd.field_validated_block("color", validate_color);

        // The docs list the trade good types directly in the category, but vanilla puts them in
        // a `trade_goods` block.
        let mut seen: TigerHashSet<&Token> = TigerHashSet::default();
        for good in Self::trade_goods(block) {
            data.verify_exists(Item::TradeGoodType, good);
            if let Some(&other) = seen.get(good) {
                let msg = format!("trade good type {good} is listed twice");
                untidy(ErrorKey::DuplicateItem)
                    .msg(msg)
                    .loc(good)
                    .loc_msg(other, "first one")
                    .push();
            } else {
                seen.insert(good);
            }
        }
        vd.values();
        // undocumented
        vd.field_validated_block("trade_goods", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.values();
        });

        let has_levels = block.has_key("levels");
        for name in &["per_level_interval", "milestone_interval"] {
            if !has_levels && let Some(key) = block.get_key(name) {
                let msg = format!("`{name}` needs the category to have `levels`");
                warn(ErrorKey::FieldMissing).msg(msg).loc(key).push();
            }
        }
        vd.field_validated_block("per_level_interval", |block, data| {
            let vd = Validator::new(block, data);
            validate_modifs(block, data, ModifKinds::Character, vd);
        });
        vd.multi_field_validated_block("milestone_interval", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.field_integer_range("every_level", 1..);
            validate_modifs(block, data, ModifKinds::Character, vd);
        });
        vd.field_validated_block("levels", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.unknown_block_fields(|_, block| {
                let mut vd = Validator::new(block, data);
                vd.field_validated_block("character_modifier", |block, data| {
                    let vd = Validator::new(block, data);
                    validate_modifs(block, data, ModifKinds::Character, vd);
                });
            });
        });
    }
}

#[derive(Clone, Debug)]
pub struct TollLevel {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::TollLevel, TollLevel::add)
}

impl TollLevel {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::TollLevel, key, block, Box::new(Self {}));
    }
}

impl DbKind for TollLevel {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // The docs name no loca, but `TollLevel.GetName` shows this key (tested in 1.21)
        data.verify_exists(Item::Localization, key);

        vd.field_numeric_range("route_owner_toll_rate", 0.0..=1.0);
        vd.field_numeric_range("market_owner_toll_rate", 0.0..=1.0);
        vd.field_script_value_builder("ai_market_owner_desire", |key| {
            let mut sc = ScopeContext::new(Scopes::Character, key);
            sc.define_name("trade_market", Scopes::TradeMarket, key);
            sc
        });
    }
}

#[derive(Clone, Debug)]
pub struct CountyPotentialTradeGoods {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::CountyPotentialTradeGoods, CountyPotentialTradeGoods::add)
}

impl CountyPotentialTradeGoods {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::CountyPotentialTradeGoods, key, block, Box::new(Self {}));
    }
}

impl DbKind for CountyPotentialTradeGoods {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // The docs say "All trade good types in the game should be assigned potential counties
        // here", but vanilla leaves out the goods that only buildings produce. So this means the
        // goods that counties can have, and a good without an entry is no mistake.
        data.verify_exists(Item::TradeGoodType, key);

        vd.field_validated_block("counties", |block, data| {
            let mut vd = Validator::new(block, data);
            let mut seen: TigerHashSet<&Token> = TigerHashSet::default();
            for token in vd.values() {
                data.verify_exists(Item::Title, token);
                if Tier::try_from(token).is_ok_and(|tier| tier != Tier::County) {
                    let msg = "expected a county";
                    err(ErrorKey::TitleTier).msg(msg).loc(token).push();
                }
                if let Some(&other) = seen.get(token) {
                    let msg = format!("county {token} is listed twice");
                    untidy(ErrorKey::DuplicateItem)
                        .msg(msg)
                        .loc(token)
                        .loc_msg(other, "first one")
                        .push();
                } else {
                    seen.insert(token);
                }
            }
        });
    }
}

#[derive(Clone, Debug)]
pub struct TradeTask {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::TradeTask, TradeTask::add)
}

impl TradeTask {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::TradeTask, key, block, Box::new(Self {}));
    }

    pub fn validate_all(db: &Db, _data: &Everything) {
        // The game binary: "common/trade_tasks expects exactly one default entry, found {}"
        let mut tasks: Vec<_> = db.iter_key_block(Item::TradeTask).collect();
        tasks.sort_by_key(|(key, _)| key.loc);
        let mut first: Option<&Token> = None;
        for (_, block) in &tasks {
            if block.get_field_bool("default").unwrap_or(false)
                && let Some(default) = block.get_key("default")
            {
                if let Some(other) = first {
                    let msg = "only one trade task can have `default = yes`";
                    err(ErrorKey::Conflict)
                        .msg(msg)
                        .loc(default)
                        .loc_msg(other, "other one")
                        .push();
                } else {
                    first = Some(default);
                }
            }
        }
        if first.is_none()
            && let Some((key, _)) = tasks.first()
        {
            let msg = "no trade task has `default = yes`";
            let info = "the game expects exactly one";
            err(ErrorKey::FieldMissing).msg(msg).info(info).loc(*key).push();
        }
    }
}

/// The aptitude levels that `scaling_modifiers` is keyed by, from the comment in vanilla's
/// `common/trade_tasks/00_trade_tasks.txt`
const APTITUDE_LEVELS: &[&str] = &["terrible", "poor", "average", "good", "excellent"];

// undocumented: common/trade_tasks has no .info file; this follows vanilla and its comments.
impl DbKind for TradeTask {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // The game reports a missing `_gui_name` (the name) and `_desc`, and the trader's task shows
        // them; nothing reads `<key>` (tested in 1.21)
        for sfx in &["_desc", "_gui_name"] {
            let loca = format!("{key}{sfx}");
            data.verify_exists_implied(Item::Localization, &loca, key);
        }

        vd.field_bool("default");
        // The root is the trader (tested in 1.21)
        vd.field_script_value_rooted("aptitude", Scopes::Character);
        vd.field_validated_block("aptitude_level_breakpoints", validate_aptitude_breakpoints);
        vd.field_item("icon", Item::File);
        vd.field_item("animation", Item::PortraitAnimation);
        vd.field_validated_block("scaling_modifiers", |block, data| {
            let mut vd = Validator::new(block, data);
            for level in APTITUDE_LEVELS {
                vd.field_validated_block(level, |block, data| {
                    let vd = Validator::new(block, data);
                    validate_modifs(block, data, ModifKinds::TradeRoute, vd);
                });
            }
        });
    }
}

#[derive(Clone, Debug)]
pub struct TradeGoodGraphics {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::TradeGoodGraphics, TradeGoodGraphics::add)
}

impl TradeGoodGraphics {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::TradeGoodGraphics, key, block, Box::new(Self {}));
    }

    pub fn validate_all(db: &Db, _data: &Everything) {
        // Vanilla's comment on `default`: "referenced in code, do not remove"
        if !db.exists(Item::TradeGoodGraphics, "default")
            && let Some((key, _)) =
                db.iter_key_block(Item::TradeGoodGraphics).min_by_key(|(key, _)| key.loc)
        {
            let msg = "trade goods graphics `default` is missing";
            let info = "vanilla says the game refers to it";
            err(ErrorKey::MissingItem).msg(msg).info(info).loc(key).push();
        }
    }
}

// undocumented: common/trade_goods_graphics has no .info file; this follows vanilla.
impl DbKind for TradeGoodGraphics {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        vd.req_field("trade_good_type");
        vd.field_item("trade_good_type", Item::TradeGoodType);
        // The game reads a number or a named value, and rejects a script value with logic (tested
        // in 1.21)
        vd.field_validated("minimum_produced", validate_non_dynamic_script_value);
        vd.req_field("asset");
        vd.field_item("asset", Item::Pdxmesh);
        vd.field_list_items("graphical_culture", Item::BuildingGfx);
    }
}
