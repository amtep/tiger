use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::helpers::{TigerHashMap, TigerHashSet};
use crate::item::{Item, ItemLoader};
use crate::report::{ErrorKey, err, untidy};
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
        let mut primary: TigerHashMap<&str, &Token> = TigerHashMap::default();
        for (_, block) in &holdings {
            if let Some(district) = block.get_field_value("primary_district") {
                if let Some(&other) = primary.get(district.as_str()) {
                    let msg = format!("{district} is the primary district of two holding types");
                    err(ErrorKey::Conflict)
                        .msg(msg)
                        .loc(district)
                        .loc_msg(other, "other one")
                        .push();
                } else {
                    primary.insert(district.as_str(), district);
                }
            }
        }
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
        if let Some(districts) = block.get_field_block("districts") {
            let primary = block.get_field_value("primary_district");
            let mut seen: TigerHashSet<&Token> = TigerHashSet::default();
            for token in districts.iter_values() {
                // The game binary: "Duplicate holding district type {}, for holding {}"
                if let Some(&other) = seen.get(token) {
                    let msg = format!("district {token} is listed twice");
                    untidy(ErrorKey::DuplicateItem)
                        .msg(msg)
                        .loc(token)
                        .loc_msg(other, "first one")
                        .push();
                } else {
                    seen.insert(token);
                }
                // The game binary: "The district '{}' can't be both a primary district and a
                // regular district for holding {}"
                if let Some(primary) = primary
                    && primary == token
                {
                    let msg = format!("{token} is the primary district and in `districts`");
                    err(ErrorKey::Validation)
                        .msg(msg)
                        .loc(token)
                        .loc_msg(primary, "primary")
                        .push();
                }
            }
        }
        vd.field_bool("can_be_inherited");
        vd.field_bool("counts_toward_domain_limit_if_disabled");
        vd.field_list_items("required_heir_government_types", Item::GovernmentType);
        vd.field_list("parameters");
    }
}
