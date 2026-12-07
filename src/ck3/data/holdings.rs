use crate::block::Block;
use crate::ck3::validate::{validate_primary_and_list, validate_unique_primary};
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::token::Token;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct HoldingType {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::HoldingType, HoldingType::add)
}

impl HoldingType {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::HoldingType, key, block, Box::new(Self {}));
    }

    pub fn validate_all(db: &Db, _data: &Everything) {
        // Go in load order, so that reports point at the later holding
        let mut holdings: Vec<_> = db.iter_key_block(Item::HoldingType).collect();
        holdings.sort_by_key(|(key, _)| key.loc);

        // The game binary: "'{}' is a primary district for both '{}' and '{}'"
        validate_unique_primary(&holdings, "primary_district", "district", "holding types");
    }

    fn has_buildings(block: &Block) -> bool {
        if let Some(parameters) = block.get_field_block("parameters") {
            for value in parameters.iter_values() {
                if value.is("no_buildings") {
                    return false;
                }
            }
        }
        true
    }
}

impl DbKind for HoldingType {
    fn add_subitems(&self, _key: &Token, block: &Block, db: &mut Db) {
        if let Some(block) = block.get_field_block("parameters") {
            for token in block.iter_values() {
                db.add_flag(Item::HoldingParameter, token.clone());
            }
        }
    }

    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        if Self::has_buildings(block) {
            let modif = format!("{key}_build_speed");
            data.verify_exists_implied(Item::ModifierFormat, &modif, key);
            let modif = format!("{key}_build_gold_cost");
            data.verify_exists_implied(Item::ModifierFormat, &modif, key);
            let modif = format!("{key}_build_piety_cost");
            data.verify_exists_implied(Item::ModifierFormat, &modif, key);
            let modif = format!("{key}_build_prestige_cost");
            data.verify_exists_implied(Item::ModifierFormat, &modif, key);
            let modif = format!("{key}_holding_build_speed");
            data.verify_exists_implied(Item::ModifierFormat, &modif, key);
            let modif = format!("{key}_holding_build_gold_cost");
            data.verify_exists_implied(Item::ModifierFormat, &modif, key);
            let modif = format!("{key}_holding_build_piety_cost");
            data.verify_exists_implied(Item::ModifierFormat, &modif, key);
            let modif = format!("{key}_holding_build_prestige_cost");
            data.verify_exists_implied(Item::ModifierFormat, &modif, key);
        }

        let mut vd = Validator::new(block, data);
        vd.replaced_field("flag", "`parameters` block");
        vd.replaced_field("primary_building", "primary_district");
        vd.replaced_field("buildings", "districts");
        // The game binary: "Missing primary district for holding {}"
        vd.req_field("primary_district");
        vd.field_item("primary_district", Item::DistrictType);
        vd.field_list_items("districts", Item::DistrictType);
        // The game binary: "Duplicate holding district type {}, for holding {}" and "The district
        // '{}' can't be both a primary district and a regular district for holding {}"
        validate_primary_and_list(block, "primary_district", "districts", "district");
        vd.field_bool("can_be_inherited");
        vd.field_bool("counts_toward_domain_limit_if_disabled");
        vd.field_list_items("required_heir_government_types", Item::GovernmentType);
        vd.field_list("parameters");
    }
}
