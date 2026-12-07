use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::token::Token;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct StateRegion {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Vic3, Item::StateRegion, StateRegion::add)
}

impl StateRegion {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::StateRegion, key, block, Box::new(Self {}));
    }
}

impl DbKind for StateRegion {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        data.verify_exists(Item::Localization, key);

        vd.req_field("id");
        vd.field_integer("id"); // TODO: verify unique?
        vd.req_field("provinces");
        vd.field_list_items("provinces", Item::Province);

        // TODO: check that it's actually a subsistence building
        vd.field_item("subsistence_building", Item::BuildingType);
        vd.field_item("graphical_culture", Item::Culture);

        // TODO: verify that they're all there? except "port" for non-coastal state regions.
        for hub in &["city", "port", "mine", "farm", "wood"] {
            // TODO verify that these provinces are in the state region
            if vd.field_item(hub, Item::Province) {
                let loca = format!("HUB_NAME_{key}_{hub}");
                data.verify_exists_implied(Item::Localization, &loca, key);
            }
        }

        vd.field_integer("arable_land");
        vd.field_numeric_range("min_cold_effect", 0.0..=1.0);
        vd.field_numeric_range("max_cold_effect", 0.0..=1.0);
        vd.field_list_items("arable_resources", Item::BuildingType);
        vd.field_validated_block("capped_resources", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.unknown_value_fields(|key, value| {
                data.verify_exists(Item::BuildingType, key);
                value.expect_integer();
            });
        });
        vd.multi_field_validated_block("resource", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.req_field("type");
            vd.field_item("type", Item::BuildingType);
            vd.field_item("depleted_type", Item::BuildingType);
            vd.field_integer("amount");
            vd.field_integer("undiscovered_amount");
            vd.field_integer("discovered_amount");
            vd.field_integer("depleted_amount");
            vd.field_numeric("discover_chance_mult");
            vd.field_numeric("deplete_chance_mult");
        });

        vd.multi_field_list_items("traits", Item::StateTrait);

        // TODO: required for coastal land
        vd.field_value("naval_exit_id"); // TODO it's an id of the sea provinces

        vd.field_list_items("impassable", Item::Province);
        vd.field_list_items("prime_land", Item::Province);
        vd.field_item("center_province", Item::Province);

        vd.field_validated_block("blockade_locator", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.field_list_numeric_exactly("position", 3);
            vd.field_numeric("yaw");
        });
        vd.field_numeric("diorama_radius_multiplier");
        vd.field_list_numeric_exactly("diorama_center_offset", 2);
    }
}
