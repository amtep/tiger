use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::report::{ErrorKey, err, untidy};
use crate::token::Token;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct HoldingSprawlGraphics {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::HoldingSprawlGraphics, HoldingSprawlGraphics::add)
}

impl HoldingSprawlGraphics {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::HoldingSprawlGraphics, key, block, Box::new(Self {}));
    }

    pub fn validate_all(db: &Db, _data: &Everything) {
        // The docs say `default` is required, as the type of provinces that no other type matches
        if !db.exists(Item::HoldingSprawlGraphics, "default")
            && let Some((key, _)) =
                db.iter_key_block(Item::HoldingSprawlGraphics).min_by_key(|(key, _)| key.loc)
        {
            let msg = "holding sprawl graphics `default` is missing";
            let info = "the docs say it is required";
            err(ErrorKey::MissingItem).msg(msg).info(info).loc(key).push();
        }
    }
}

impl DbKind for HoldingSprawlGraphics {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        vd.field_list_items("graphical_culture", Item::BuildingGfx);
        vd.field_numeric("minimum_population");
        vd.field_list_items("specific_provinces", Item::Province);
        vd.field_bool("follow_holding_model");
        // The docs say the game falls back to this type when the holding model has no owner, "so
        // give it sprawl_patterns and no tiers"
        if block.get_field_bool("follow_holding_model").unwrap_or(false)
            && let Some(tier) = block.get_key("tier")
        {
            let msg = "the docs say to give a `follow_holding_model` type no tiers";
            untidy(ErrorKey::Unneeded).msg(msg).loc(tier).push();
        }
        // The docs don't mark it optional; without a pattern, there are no cells for sprawl
        vd.req_field_warn("sprawl_patterns");
        vd.field_list_items("sprawl_patterns", Item::HoldingSprawlPattern);
        vd.field_integer("tiers_to_randomize");
        vd.multi_field_validated_block("tier", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.field_integer("priority");
            vd.field_numeric_range("population_ratio", 0.0..=1.0);
            vd.field_numeric("population_per_building");
            vd.req_field_warn("meshes");
            vd.field_list_items("meshes", Item::Pdxmesh);
        });
    }
}

#[derive(Clone, Debug)]
pub struct HoldingSprawlPattern {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::HoldingSprawlPattern, HoldingSprawlPattern::add)
}

impl HoldingSprawlPattern {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::HoldingSprawlPattern, key, block, Box::new(Self {}));
    }
}

impl DbKind for HoldingSprawlPattern {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // An offset from the holding in map units, and a rotation in degrees
        vd.multi_field_validated_block("node", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.req_tokens_precise_numbers_exactly(3);
        });
    }
}
