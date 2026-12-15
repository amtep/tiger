use crate::block::{BV, Block};
use crate::ck3::data::buildings::{
    building_line, building_sc, validate_asset, validate_triggered_name,
};
use crate::ck3::validate::validate_cost;
use crate::ck3::validate::{validate_primary_and_list, validate_unique_primary};
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::helpers::{TigerHashMap, TigerHashSet};
use crate::item::{Item, ItemLoader};
use crate::report::{ErrorKey, err};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validate::validate_possibly_named_color;
use crate::validator::Validator;

#[derive(Clone, Debug, Default)]
pub struct DistrictType {
    /// The buildings of the district's building lines, filled in by `finalize`
    buildings: TigerHashSet<String>,
}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::DistrictType, DistrictType::add)
}

impl DistrictType {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::DistrictType, key, block, Box::new(Self::default()));
    }

    /// Store the buildings of each district's lines as its properties, so that checks needn't
    /// follow the building lines
    pub fn finalize(db: &mut Db) {
        let mut buildings = Vec::new();
        for (key, block) in db.iter_key_block(Item::DistrictType) {
            for start in Self::buildings(block) {
                for building in building_line(db, start) {
                    buildings.push((key.to_string(), building.to_string()));
                }
            }
        }
        for (district, building) in buildings {
            db.set_property(Item::DistrictType, &district, &building);
        }
    }

    /// The primary building and the first levels of the other buildings of a district
    pub fn buildings(block: &Block) -> impl Iterator<Item = &Token> {
        block
            .get_field_value("primary_building")
            .into_iter()
            .chain(block.get_field_block("buildings").into_iter().flat_map(Block::iter_values))
    }

    /// The `type` of a district, with the docs' default
    pub fn kind(block: &Block) -> &str {
        block.get_field_value("type").map_or("regular", Token::as_str)
    }

    pub fn validate_all(db: &Db, _data: &Everything) {
        // Go in load order, so that reports point at the later district
        let mut districts: Vec<_> = db.iter_key_block(Item::DistrictType).collect();
        districts.sort_by_key(|(key, _)| key.loc);

        // The game binary: "The building '{}' is a primary building for both district {} and
        // district {}"
        validate_unique_primary(&districts, "primary_building", "building", "districts");

        // The game binary: "Building '%s' tried to set a new district slot type '%s' despite
        // already having valid slot type '%s'. This is likely caused by the same building line
        // being defined as valid for districts in different slots."
        let mut slots: TigerHashMap<&str, (&str, &Token)> = TigerHashMap::default();
        for (_, block) in &districts {
            let slot = Self::kind(block);
            for start in Self::buildings(block) {
                for building in building_line(db, start) {
                    match slots.get(building.as_str()) {
                        Some(&(other_slot, other)) if other_slot != slot => {
                            let msg = format!(
                                "building {building} is in a {slot} district and a {other_slot} district"
                            );
                            let info = "a building line can only be in districts of one type";
                            err(ErrorKey::Conflict)
                                .msg(msg)
                                .info(info)
                                .loc(start)
                                .loc_msg(other, "other one")
                                .push();
                            break;
                        }
                        Some(_) => (),
                        None => {
                            slots.insert(building.as_str(), (slot, start));
                        }
                    }
                }
            }
        }
    }
}

impl DbKind for DistrictType {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // The docs name no loca, but the GUI shows `[DistrictType.GetNameNoTooltip]`, which is this
        // key (tested in 1.21), and vanilla has it for every district
        data.verify_exists(Item::Localization, key);
        // The game binary has HasGameplayDescription and HasFlavorDescription, and the suffix
        // `_desc_flavor`
        let loca = format!("{key}_desc");
        data.mark_used(Item::Localization, &loca);
        let loca = format!("{key}_desc_flavor");
        data.mark_used(Item::Localization, &loca);

        vd.multi_field_validated_block("triggered_name", validate_triggered_name);
        vd.multi_field_validated_block("background", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.field_trigger_rooted("trigger", Tooltipped::No, Scopes::Province);
            vd.req_field("reference");
            vd.field_item("reference", Item::File);
        });

        // `resource` is documented in history/_provinces.info
        vd.field_choice(
            "type",
            &[
                "regular",
                "special",
                "duchy_capital",
                "holding",
                "great_district",
                "trade_post",
                "entrepot",
                "resource",
            ],
        );
        let is_great = block.field_value_is("type", "great_district");
        vd.field_validated("color", validate_possibly_named_color);

        // The game binary: "Missing primary building for district {}"
        vd.req_field("primary_building");
        vd.field_item("primary_building", Item::Building);
        // The docs don't say it's optional, but vanilla leaves it out of most districts
        vd.field_bool("can_be_replaced");
        vd.field_list_items("buildings", Item::Building);
        // The game binary: "Duplicate district building type {}, for district {}" and "The
        // building '{}' can't be both a primary building and a regular building for district {}"
        validate_primary_and_list(block, "primary_building", "buildings", "building");
        // The game binary: "'{}' is a primary building for district {}, but is marked as next
        // building for '{}'" and "District {}: building {} is not a base level building
        // (building {} has it as next)"
        for building in Self::buildings(block) {
            if data.database.has_property(Item::Building, building.as_str(), "is_upgrade", data) {
                let msg = format!("{building} is not a first level building");
                let info = "another building has it as `next_building`";
                err(ErrorKey::Validation).msg(msg).info(info).loc(building).push();
            }
        }

        vd.multi_field_validated_block("assets", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.multi_field_validated_block("asset", |block, data| {
                validate_asset(block, data, false);
            });
        });
        vd.multi_field_validated_block("asset", |block, data| {
            validate_asset(block, data, false);
        });

        vd.field_trigger_builder("is_enabled", Tooltipped::FailuresOnly, building_sc);
        // The docs: "Only Great Districts can be ruined and repaired". The game binary:
        // "Unsupported rebuild cost field for district '{}' which is not a great district: erasing
        // the rebuild cost field"
        if is_great {
            vd.field_trigger_builder("can_rebuild", Tooltipped::Yes, building_sc);
            // The root is from the 1.20 docs of buildings, which had this field
            vd.field_validated_block_rooted("rebuild_cost", Scopes::Character, validate_cost);
        } else {
            vd.ban_field("can_rebuild", || "great districts");
            vd.ban_field("rebuild_cost", || "great districts");
        }

        vd.field_trigger_builder(
            "can_construct_potential",
            if block.get_field_bool("show_disabled").unwrap_or(false) {
                Tooltipped::FailuresOnly
            } else {
                Tooltipped::No
            },
            building_sc,
        );
        vd.field_trigger_builder(
            "can_construct_showing_failures_only",
            Tooltipped::FailuresOnly,
            building_sc,
        );
        vd.field_trigger_builder("can_construct", Tooltipped::Yes, building_sc);
        vd.field_bool("show_disabled");
        // The docs: "Can take a single entry or a list of districts"
        vd.field_validated("unlocked_by", |bv, data| match bv {
            BV::Value(value) => data.verify_exists(Item::DistrictType, value),
            BV::Block(block) => {
                let mut vd = Validator::new(block, data);
                for value in vd.values() {
                    data.verify_exists(Item::DistrictType, value);
                }
            }
        });
        vd.field_choice("district_track", &["urban", "rural", "standard"]);
    }

    /// The district's buildings are its properties
    fn set_property(&mut self, _key: &Token, _block: &Block, property: &str) {
        self.buildings.insert(property.to_string());
    }

    fn has_property(
        &self,
        _key: &Token,
        _block: &Block,
        property: &str,
        _data: &Everything,
    ) -> bool {
        self.buildings.contains(property)
    }
}
