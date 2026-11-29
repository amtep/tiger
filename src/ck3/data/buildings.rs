use std::ops::Bound;

use crate::block::{BV, Block};
use crate::ck3::data::districts::DistrictType;
use crate::ck3::modif::ModifKinds;
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::desc::validate_desc;
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::helpers::TigerHashSet;
use crate::item::{Item, ItemLoader};
use crate::modif::validate_modifs;
use crate::report::{ErrorKey, err};
use crate::scopes::Scopes;
use crate::script_value::validate_non_dynamic_script_value;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validate::validate_modifiers_with_base;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct Building {
    is_upgrade: bool,
    in_duchy_capital_district: bool,
    in_great_district: bool,
}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::Building, Building::add)
}

impl Building {
    pub fn new() -> Self {
        Self { is_upgrade: false, in_duchy_capital_district: false, in_great_district: false }
    }

    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::Building, key, block, Box::new(Self::new()));
    }

    pub fn finalize(db: &mut Db) {
        let mut upgrades = Vec::new();
        for (_, block) in db.iter_key_block(Item::Building) {
            if let Some(token) = block.get_field_value("next_building") {
                upgrades.push(token.to_string());
            }
        }
        for upgrade in upgrades {
            db.set_property(Item::Building, &upgrade, "is_upgrade");
        }

        // A building is a duchy capital or great building if its line is in such a district
        let mut kinds = Vec::new();
        for (_, block) in db.iter_key_block(Item::DistrictType) {
            if let Some(kind) = block.get_field_value("type")
                && (kind.is("duchy_capital") || kind.is("great_district"))
            {
                for start in DistrictType::buildings(block) {
                    for building in building_line(db, start) {
                        kinds.push((building.to_string(), kind.to_string()));
                    }
                }
            }
        }
        for (building, kind) in kinds {
            db.set_property(Item::Building, &building, &kind);
        }
    }
}

/// The building `start` and its upgrades, in order
pub fn building_line<'a>(db: &'a Db, start: &'a Token) -> Vec<&'a Token> {
    let mut line = vec![start];
    let mut seen = TigerHashSet::default();
    seen.insert(start.as_str());
    let mut building = start;
    while let Some((_, block)) = db.get_key_block(Item::Building, building.as_str())
        && let Some(next) = block.get_field_value("next_building")
        && seen.insert(next.as_str())
    {
        line.push(next);
        building = next;
    }
    line
}

/// The scopes of most building and district fields
pub fn building_sc(key: &Token) -> ScopeContext {
    let mut sc = ScopeContext::new(Scopes::Province, key);
    sc.define_name("holder", Scopes::Character, key);
    sc.define_name("county", Scopes::LandedTitle, key);
    sc
}

pub fn validate_triggered_name(block: &Block, data: &Everything) {
    let mut vd = Validator::new(block, data);
    vd.field_trigger_rooted("trigger", Tooltipped::No, Scopes::Province);
    vd.req_field("reference");
    vd.field_item("reference", Item::Localization);
}

impl DbKind for Building {
    fn add_subitems(&self, _key: &Token, block: &Block, db: &mut Db) {
        for token in block.get_field_values("flag") {
            db.add_flag(Item::BuildingFlag, token.clone());
        }
    }

    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        let graphical_only = block.get_field_bool("is_graphical_background").unwrap_or(false);
        if !graphical_only {
            data.verify_exists(Item::Localization, key);
            // The docs: the description is `<key>_desc`, or else
            // `building_type_<first level>_desc`, or else blank
            let loca = format!("{key}_desc");
            data.mark_used(Item::Localization, &loca);
            if !self.is_upgrade {
                let loca = format!("building_type_{key}");
                data.verify_exists_implied(Item::Localization, &loca, key);
                let loca = format!("building_type_{key}_desc");
                data.mark_used(Item::Localization, &loca);
            }
        }

        vd.field_icon("type_icon", "NGameIcons|BUILDING_TYPE_ICON_PATH", "");
        vd.multi_field_validated_block("triggered_name", validate_triggered_name);

        // TODO: int
        vd.field_validated("levy", validate_non_dynamic_script_value);
        // TODO: int
        vd.field_validated("max_garrison", validate_non_dynamic_script_value);
        // TODO: 0..1
        vd.field_validated("garrison_reinforcement_factor", validate_non_dynamic_script_value);
        // TODO: int
        vd.field_validated("construction_time", validate_non_dynamic_script_value);
        vd.replaced_field("type", "`type` in districts");
        vd.field_script_value_builder("district_level_requirement", building_sc);

        vd.multi_field_validated_block("assets", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.multi_field_validated_block("asset", |block, data| {
                validate_asset(block, data, true);
            });
        });
        vd.multi_field_validated_block("asset", |block, data| {
            validate_asset(block, data, true);
        });

        vd.field_trigger_builder(
            "is_enabled",
            if graphical_only { Tooltipped::No } else { Tooltipped::FailuresOnly },
            building_sc,
        );

        vd.replaced_field("can_rebuild", "`can_rebuild` in districts");

        // For buildings that are upgrades, can_construct_potential is added to can_construct_showing_failures_only so it will be tooltipped
        vd.field_trigger_builder(
            "can_construct_potential",
            if block.get_field_bool("show_disabled").unwrap_or(false) || self.is_upgrade {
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

        // undocumented
        vd.field_script_value_rooted("cost_gold", Scopes::Character);
        vd.field_script_value_rooted("cost_piety", Scopes::Character);
        vd.field_script_value_rooted("cost_prestige", Scopes::Character);
        // The docs say this is a fixed cost, which great buildings don't support
        if self.in_great_district {
            vd.ban_field("cost", || "buildings other than great buildings");
        } else {
            vd.field_validated_block("cost", validate_fixed_cost);
        }

        vd.field_item("next_building", Item::Building);
        vd.field_validated_build_sc("effect_desc", building_sc, validate_desc);

        let is_duchy_capital = self.in_duchy_capital_district;
        validate_modifiers(&mut vd, is_duchy_capital);
        // TODO: fallback requires an `is_enabled` trigger to be configured as well
        vd.field_validated_block("fallback", |block, data| {
            let mut vd = Validator::new(block, data);
            validate_modifiers(&mut vd, is_duchy_capital);
        });

        vd.multi_field_value("flag");

        vd.field_validated_key("ai_value", |key, bv, data| match bv {
            BV::Value(token) => {
                token.expect_integer();
            }
            BV::Block(block) => {
                let mut sc = building_sc(key);
                validate_modifiers_with_base(block, data, &mut sc);
            }
        });

        vd.field_bool("is_graphical_background");

        for field in ["on_start", "on_cancelled", "on_complete"] {
            vd.field_effect_builder(field, Tooltipped::No, |key| {
                let mut sc = ScopeContext::new(Scopes::Province, key);
                sc.define_name("character", Scopes::Character, key);
                sc.define_name("holding", Scopes::HoldingType, key);
                sc
            });
        }

        if self.in_great_district {
            vd.field_item("great_project_type", Item::GreatProjectType);
            vd.field_bool("is_mandala_capital");
        } else {
            vd.ban_field("great_project_type", || "great buildings");
            vd.ban_field("is_mandala_capital", || "great buildings");
        }
        vd.replaced_field("rebuild_cost", "`rebuild_cost` in districts");

        // The docs: "Multiple 'override_modifiers' collections can be defined"
        vd.multi_field_validated_block("override_modifiers", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.field_item("requires_dlc_flag", Item::DlcFeature);
            validate_modifiers(&mut vd, is_duchy_capital);
        });

        vd.multi_field_validated_block("trade_good_need", |block, data| {
            let mut vd = Validator::new(block, data);
            // The game binary: "Building has no trade good or category specified: {}" and "Building
            // has both trade_good and trade_good_category specified, but can only have one: {}"
            vd.req_field_one_of(&["trade_good", "trade_good_category"]);
            vd.field_item("trade_good", Item::TradeGoodType);
            vd.field_validated_value("trade_good_category", |_, mut vd| {
                vd.item(Item::TradeGoodCategory);
                // The game binary: "Only need-type categories can be used in building needs"
                if let Some((_, block)) =
                    data.database.get_key_block(Item::TradeGoodCategory, vd.value().as_str())
                    && !block.get_field_bool("need").unwrap_or(false)
                {
                    let msg = "only need-type trade good categories can be building needs";
                    err(ErrorKey::Validation).msg(msg).loc(vd.value()).push();
                }
            });
            // The game binary: "Building needs 0 or less of a trade good for one of its needs: {}"
            if block.get_field_value("amount").is_some_and(Token::is_number) {
                vd.field_numeric_range("amount", (Bound::Excluded(0.0), Bound::Unbounded));
            } else {
                vd.field_validated("amount", validate_non_dynamic_script_value);
            }
            vd.field_validated_block("modifiers", |block, data| {
                let mut vd = Validator::new(block, data);
                validate_modifiers(&mut vd, is_duchy_capital);
            });
            vd.field_bool("skip_internal_fulfillment");
            // The trade good type docs and the game binary have `skip_internal_fulfillment`, and the
            // binary doesn't have the spelling of the building docs
            vd.advice_field(
                "skip_internal_fullfilment",
                "docs say `skip_internal_fullfilment` but it's `skip_internal_fulfillment`",
            );
            // undocumented; vanilla gives a count
            vd.field_integer("can_be_filled_multiple_times");

            vd.field_item("culture_parameter", Item::CultureParameter);
            vd.field_item("not_culture_parameter", Item::CultureParameter);
            vd.field_item("rite_parameter", Item::DoctrineParameter);
            vd.field_item("not_rite_parameter", Item::DoctrineParameter);
            vd.field_item("government_flag", Item::GovernmentFlag);
            vd.field_item("situation_parameter", Item::SituationPhaseParameter);
            vd.field_item("dynasty_perk", Item::DynastyPerk);
            vd.field_integer("province_size");
            vd.field_item("terrain", Item::Terrain);
            vd.field_bool("is_coastal");
            vd.field_bool("is_riverside");
            vd.field_item("potential_trade_good", Item::TradeGoodType);
        });
    }

    fn set_property(&mut self, _key: &Token, _block: &Block, property: &str) {
        match property {
            "is_upgrade" => self.is_upgrade = true,
            "duchy_capital" => self.in_duchy_capital_district = true,
            "great_district" => self.in_great_district = true,
            _ => (),
        }
    }

    fn has_property(
        &self,
        _key: &Token,
        _block: &Block,
        property: &str,
        _data: &Everything,
    ) -> bool {
        property == "is_upgrade" && self.is_upgrade
    }
}

/// A cost made of numbers or named script values, not of dynamic script values
fn validate_fixed_cost(block: &Block, data: &Everything) {
    let mut vd = Validator::new(block, data);
    for field in [
        "gold",
        "prestige",
        "piety",
        "renown",
        "influence",
        "herd",
        "treasury",
        "treasury_or_gold",
        "merit",
        "barter_goods",
    ] {
        vd.field_validated_value(field, |_, mut vd| {
            if vd.value().get_number().is_some() {
                vd.numeric();
            } else {
                vd.item(Item::ScriptValue);
            }
        });
    }
}

/// `domicile_building` is only for the assets of buildings
pub fn validate_asset(block: &Block, data: &Everything, building: bool) {
    let mut vd = Validator::new(block, data);
    vd.req_field("type");
    vd.field_choice("type", &["pdxmesh", "entity"]);

    let meshes = block.field_value_is("type", "pdxmesh");
    let itype = if meshes { Item::Pdxmesh } else { Item::Entity };

    vd.multi_field_item("name", itype);
    vd.field_list_items("names", itype);

    if building {
        vd.field_item("domicile_building", Item::DomicileBuilding);
    }

    vd.field_item("illustration", Item::File);

    vd.multi_field_validated("soundeffect", |bv, data| {
        match bv {
            BV::Value(token) => data.verify_exists(Item::Sound, token),
            BV::Block(block) => {
                let mut vd = Validator::new(block, data);
                vd.req_field("soundeffect");
                vd.field_item("soundeffect", Item::Sound);
                vd.field_block("soundparameter"); // TODO
            }
        }
    });

    vd.field_list_items("graphical_cultures", Item::BuildingGfx);
    vd.field_list_items("graphical_faiths", Item::GraphicalFaith);
    vd.field_list_items("graphical_regions", Item::Region); // TODO check that it's a graphical region
    vd.field_list_items("provinces", Item::Province);
    vd.field_list_items("governments", Item::GovernmentType);

    vd.field_item("requires_dlc_flag", Item::DlcFeature);
}

/// A modifier block that applies when a parameter is present, or absent with `not_parameter`.
pub fn validate_param_modifier(block: &Block, data: &Everything, itype: Item, kinds: ModifKinds) {
    let mut vd = Validator::new(block, data);
    vd.req_field_one_of(&["parameter", "not_parameter"]);
    vd.field_item("parameter", itype);
    vd.field_item("not_parameter", itype);
    validate_modifs(block, data, kinds, vd);
}

/// A modifier block that applies to provinces that match all of its criteria.
fn validate_terrain_modifier(block: &Block, data: &Everything, kinds: ModifKinds) {
    let mut vd = Validator::new(block, data);
    vd.exclusive_fields(&["parameter", "not_parameter"]);
    vd.field_item("parameter", Item::CultureParameter);
    vd.field_item("not_parameter", Item::CultureParameter);
    vd.field_item("terrain", Item::Terrain);
    vd.field_bool("is_coastal");
    vd.field_bool("is_riverside");
    validate_modifs(block, data, kinds, vd);
}

fn validate_dynasty_modifier(block: &Block, data: &Everything, kinds: ModifKinds) {
    let mut vd = Validator::new(block, data);
    vd.req_field("county_holder_dynasty_perk");
    vd.field_item("county_holder_dynasty_perk", Item::DynastyPerk);
    validate_modifs(block, data, kinds, vd);
}

fn validate_potential_trade_good_modifier(block: &Block, data: &Everything, kinds: ModifKinds) {
    let mut vd = Validator::new(block, data);
    vd.req_field("trade_good");
    vd.field_item("trade_good", Item::TradeGoodType);
    validate_modifs(block, data, kinds, vd);
}

fn validate_plain_modifier(block: &Block, data: &Everything, kinds: ModifKinds) {
    let vd = Validator::new(block, data);
    validate_modifs(block, data, kinds, vd);
}

fn validate_modifiers(vd: &mut Validator, is_duchy_capital: bool) {
    let character = ModifKinds::Character;
    let province = ModifKinds::Province;
    let county = ModifKinds::County;
    let market = ModifKinds::TradeMarket;

    vd.multi_field_validated_block("character_modifier", |block, data| {
        validate_plain_modifier(block, data, character);
    });
    vd.multi_field_validated_block("character_culture_modifier", |block, data| {
        validate_param_modifier(block, data, Item::CultureParameter, character);
    });
    vd.multi_field_validated_block("character_rite_modifier", |block, data| {
        validate_param_modifier(block, data, Item::DoctrineParameter, character);
    });
    vd.multi_field_validated_block("character_dynasty_modifier", |block, data| {
        validate_dynasty_modifier(block, data, character);
    });
    vd.multi_field_validated_block("character_situation_modifier", |block, data| {
        validate_param_modifier(block, data, Item::SituationPhaseParameter, character);
    });
    vd.multi_field_validated_block("character_government_modifier", |block, data| {
        validate_param_modifier(block, data, Item::GovernmentFlag, character);
    });
    vd.multi_field_validated_block("character_potential_trade_good_modifier", |block, data| {
        validate_potential_trade_good_modifier(block, data, character);
    });
    // 1.20 removed it, and the game binary has `character_rite_modifier` and not
    // `character_faith_modifier`
    vd.advice_field(
        "character_faith_modifier",
        "docs say `character_faith_modifier` but it's `character_rite_modifier`",
    );

    vd.multi_field_validated_block("province_modifier", |block, data| {
        validate_plain_modifier(block, data, province);
    });
    vd.multi_field_validated_block("province_culture_modifier", |block, data| {
        validate_param_modifier(block, data, Item::CultureParameter, province);
    });
    vd.replaced_field("province_faith_modifier", "province_rite_modifier");
    vd.multi_field_validated_block("province_rite_modifier", |block, data| {
        validate_param_modifier(block, data, Item::DoctrineParameter, province);
    });
    vd.multi_field_validated_block("province_terrain_modifier", |block, data| {
        validate_terrain_modifier(block, data, province);
    });
    vd.multi_field_validated_block("province_dynasty_modifier", |block, data| {
        validate_dynasty_modifier(block, data, province);
    });
    vd.multi_field_validated_block("province_situation_modifier", |block, data| {
        validate_param_modifier(block, data, Item::SituationPhaseParameter, province);
    });
    vd.multi_field_validated_block("province_government_modifier", |block, data| {
        validate_param_modifier(block, data, Item::GovernmentFlag, province);
    });
    vd.multi_field_validated_block("province_potential_trade_good_modifier", |block, data| {
        validate_potential_trade_good_modifier(block, data, province);
    });

    vd.multi_field_validated_block("county_modifier", |block, data| {
        validate_plain_modifier(block, data, county);
    });
    vd.multi_field_validated_block("county_culture_modifier", |block, data| {
        validate_param_modifier(block, data, Item::CultureParameter, county);
    });
    vd.replaced_field("county_faith_modifier", "county_rite_modifier");
    vd.multi_field_validated_block("county_rite_modifier", |block, data| {
        validate_param_modifier(block, data, Item::DoctrineParameter, county);
    });
    vd.multi_field_validated_block("county_dynasty_modifier", |block, data| {
        validate_dynasty_modifier(block, data, county);
    });
    vd.multi_field_validated_block("county_situation_modifier", |block, data| {
        validate_param_modifier(block, data, Item::SituationPhaseParameter, county);
    });
    // A province-only `trade_good_<good>_production_add` here shows in the county's production
    // (tested in 1.21)
    vd.multi_field_validated_block("county_potential_trade_good_modifier", |block, data| {
        validate_potential_trade_good_modifier(block, data, county | province);
    });

    if is_duchy_capital {
        vd.multi_field_validated_block("duchy_capital_county_modifier", |block, data| {
            validate_plain_modifier(block, data, county);
        });
        vd.multi_field_validated_block("duchy_capital_county_culture_modifier", |block, data| {
            validate_param_modifier(block, data, Item::CultureParameter, county);
        });
        vd.replaced_field(
            "duchy_capital_county_faith_modifier",
            "duchy_capital_county_rite_modifier",
        );
        vd.multi_field_validated_block("duchy_capital_county_rite_modifier", |block, data| {
            validate_param_modifier(block, data, Item::DoctrineParameter, county);
        });
        vd.multi_field_validated_block("duchy_capital_county_dynasty_modifier", |block, data| {
            validate_dynasty_modifier(block, data, county);
        });
        vd.multi_field_validated_block("duchy_capital_county_situation_modifier", |block, data| {
            validate_param_modifier(block, data, Item::SituationPhaseParameter, county);
        });
    } else {
        vd.ban_field("duchy_capital_county_modifier", || "duchy_capital buildings");
        vd.ban_field("duchy_capital_county_culture_modifier", || "duchy_capital buildings");
        vd.ban_field("duchy_capital_county_situation_modifier", || "duchy_capital buildings");
        vd.ban_field("duchy_capital_county_rite_modifier", || "duchy_capital buildings");
        vd.ban_field("duchy_capital_county_dynasty_modifier", || "duchy_capital buildings");
    }

    vd.multi_field_validated_block("market_modifier", |block, data| {
        validate_plain_modifier(block, data, market);
    });
    vd.multi_field_validated_block("market_culture_modifier", |block, data| {
        validate_param_modifier(block, data, Item::CultureParameter, market);
    });
    // The game binary has `market_rite_modifier` and not `market_faith_modifier`
    vd.advice_field(
        "market_faith_modifier",
        "docs say `market_faith_modifier` but it's `market_rite_modifier`",
    );
    vd.multi_field_validated_block("market_rite_modifier", |block, data| {
        validate_param_modifier(block, data, Item::DoctrineParameter, market);
    });
    vd.multi_field_validated_block("market_terrain_modifier", |block, data| {
        validate_terrain_modifier(block, data, market);
    });
    vd.multi_field_validated_block("market_size_modifier", |block, data| {
        let mut vd = Validator::new(block, data);
        vd.req_field("province_size");
        vd.field_integer("province_size");
        validate_modifs(block, data, market, vd);
    });
    vd.multi_field_validated_block("market_dynasty_modifier", |block, data| {
        validate_dynasty_modifier(block, data, market);
    });
    vd.multi_field_validated_block("market_situation_modifier", |block, data| {
        validate_param_modifier(block, data, Item::SituationPhaseParameter, market);
    });
    vd.multi_field_validated_block("market_government_modifier", |block, data| {
        validate_param_modifier(block, data, Item::GovernmentFlag, market);
    });

    vd.multi_field_validated_block("county_holding_modifier", |block, data| {
        let mut vd = Validator::new(block, data);
        vd.req_field("holding");
        vd.field_item("holding", Item::HoldingType);
        validate_modifs(block, data, county, vd);
    });
    vd.multi_field_validated_block("county_holder_character_modifier", |block, data| {
        validate_plain_modifier(block, data, character);
    });
}
