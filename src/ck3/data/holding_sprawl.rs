use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::report::{ErrorKey, err};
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
        // Vanilla's comment on `default`: "referenced in code, do not remove"
        if !db.exists(Item::HoldingSprawlGraphics, "default")
            && let Some((key, _)) =
                db.iter_key_block(Item::HoldingSprawlGraphics).min_by_key(|(key, _)| key.loc)
        {
            let msg = "holding sprawl graphics `default` is missing";
            let info = "vanilla says the game refers to it";
            err(ErrorKey::MissingItem).msg(msg).info(info).loc(key).push();
        }
    }
}

// undocumented: common/holding_sprawl_graphics has no .info file; this follows vanilla.
impl DbKind for HoldingSprawlGraphics {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        vd.field_integer("tiers_to_randomize");
        vd.field_integer("minimum_population");
        vd.field_list_items("graphical_culture", Item::BuildingGfx);
        vd.field_list_items("specific_provinces", Item::Province);
        vd.multi_field_validated_block("tier", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.field_integer("priority");
            vd.field_numeric("population_ratio");
            vd.field_numeric("population_per_building");
            vd.field_list_items("meshes", Item::Pdxmesh);
        });
        vd.field_list_items("sprawl_patterns", Item::HoldingSprawlPattern);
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

// undocumented: common/holding_sprawl_patterns has no .info file; this follows vanilla.
impl DbKind for HoldingSprawlPattern {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // Vanilla gives two coordinates and an angle in degrees.
        vd.multi_field_validated_block("node", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.req_tokens_precise_numbers_exactly(3);
        });
    }
}
