use crate::block::{BV, Block};
use crate::context::{ScopeContext, Temporary};
use crate::desc::validate_desc;
use crate::effect::{validate_effect, validate_effect_internal};
use crate::everything::Everything;
use crate::helpers::TigerHashSet;
use crate::item::Item;
use crate::lowercase::Lowercase;
use crate::report::{ErrorKey, ErrorLoc, err, warn};
use crate::scopes::Scopes;
use crate::script_value::validate_script_value;
use crate::special_tokens::SpecialTokens;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::trigger::validate_target;
use crate::validate::{
    ListType, validate_color, validate_optional_duration, validate_possibly_named_color,
};
use crate::validator::{Validator, ValueValidator};
use crate::vic3::data::buildings::BuildingType;
use crate::vic3::tables::misc::{LOBBY_FORMATION_REASON, STATE_TYPES, STRATA, TARIFF_LEVELS};
use crate::vic3::validate::validate_treaty_article;

pub fn validate_activate_production_method(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("building_type");
    vd.req_field("production_method");
    vd.field_item("building_type", Item::BuildingType);
    // TODO: check that the production method belongs to the building type
    vd.field_item("production_method", Item::ProductionMethod);
}

pub fn validate_add_culture_modifier(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("culture");
    vd.field_target("culture", sc, Scopes::Culture);
    validate_optional_duration(&mut vd, sc);
    vd.field_script_value("multiplier", sc); // seems to be actually an adder
}

pub fn validate_add_religion_sol_modifier(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("religion");
    vd.field_target("religion", sc, Scopes::Religion);
    validate_optional_duration(&mut vd, sc);
    vd.field_script_value("multiplier", sc); // seems to be actually an adder
}

pub fn validate_add_enactment_modifier(
    _key: &Token,
    _block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("name");
    vd.field_validated_value("name", |_key, mut vd| {
        vd.item(Item::Modifier);
        let value = vd.value();
        data.validate_call(Item::Modifier, value, &Block::new(value.loc), sc);
    });
    // multiplier executes in root scope. This is probably a bug
    vd.field_script_value_builder("multiplier", |key| sc.get_multiplier_context(key));
}

pub fn validate_add_modifier(
    _key: &Token,
    bv: &BV,
    data: &Everything,
    sc: &mut ScopeContext,
    _tooltipped: Tooltipped,
) {
    match bv {
        BV::Value(value) => {
            data.verify_exists(Item::Modifier, value);
            data.validate_call(Item::Modifier, value, &Block::new(value.loc), sc);
        }
        BV::Block(block) => {
            let mut vd = Validator::new(block, data);
            vd.set_case_sensitive(false);
            vd.req_field("name");
            vd.field_validated_value("name", |_key, mut vd| {
                vd.item(Item::Modifier);
                let value = vd.value();
                data.validate_call(Item::Modifier, value, &Block::new(value.loc), sc);
            });
            // multiplier executes in root scope. This is probably a bug
            vd.field_script_value_builder("multiplier", |key| sc.get_multiplier_context(key));
            validate_optional_duration(&mut vd, sc);
            vd.field_bool("is_decaying");
        }
    }
}

pub fn validate_add_journalentry(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("type");
    vd.field_item("type", Item::JournalEntry);
    vd.field_item("objective_subgoal", Item::ObjectiveSubgoal); // undocumented
    vd.field_target("target", sc, Scopes::all());
}

pub fn validate_add_loyalists(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("value");
    vd.field_script_value("value", sc);
    vd.field_item_or_target("interest_group", sc, Item::InterestGroup, Scopes::InterestGroup);
    vd.field_item_or_target("pop_type", sc, Item::PopType, Scopes::PopType);
    vd.field_choice("strata", STRATA);
    vd.field_item_or_target("culture", sc, Item::Culture, Scopes::Culture);
    vd.field_item_or_target("religion", sc, Item::Religion, Scopes::Religion);
}

pub fn validate_add_technology_progress(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("progress");
    vd.field_numeric("progress");
    vd.req_field("technology");
    vd.field_item("technology", Item::Technology);
}

pub fn validate_add_war_goal(
    _key: &Token,
    block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("holder");
    vd.field_item_or_target("holder", sc, Item::Country, Scopes::Country);
    vd.req_field("type");
    vd.field_item("type", Item::WarGoalType);
    vd.field_target("state", sc, Scopes::State);
    // TODO: verify this; there's only one example in vanilla
    vd.advice_field("country", "docs say `country` but it's `target_country`");
    vd.field_target("target_country", sc, Scopes::Country);
    vd.field_target("target_state", sc, Scopes::State);
    vd.field_target("region", sc, Scopes::StateRegion);
    vd.field_bool("primary_demand");
    if let Some(goal_type) = block.get_field_value("type")
        && goal_type.is("enforce_treaty_article")
    {
        vd.multi_field_validated_block_sc("article", sc, validate_treaty_article);
    }
}

pub fn validate_remove_war_goal(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("who");
    vd.field_item_or_target("who", sc, Item::Country, Scopes::Country);
    vd.req_field("type");
    vd.field_item("type", Item::WarGoalType);
}

pub fn validate_addremove_backers(
    _key: &Token,
    _block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    for value in vd.values() {
        if !data.item_exists(Item::Country, value.as_str()) {
            validate_target(value, data, sc, Scopes::Country);
        }
    }
}

pub fn validate_call_election(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("months");
    vd.field_script_value("months", sc);
}

pub fn validate_change_institution_investment_level(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("institution");
    vd.field_item("institution", Item::Institution);
    vd.req_field("investment");
    vd.field_integer("investment");
}

pub fn validate_set_institution_investment_level(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("institution");
    vd.field_item("institution", Item::Institution);
    vd.req_field("level");
    vd.field_integer("level");
}

pub fn validate_diplomatic_pact(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("country");
    vd.req_field("type");
    vd.advice_field("tcountry", "documentation says tcountry but it's just country");
    vd.field_item_or_target("country", sc, Item::Country, Scopes::Country);
    vd.field_item_or_target("first_state", sc, Item::StateRegion, Scopes::State);
    vd.field_item_or_target("second_state", sc, Item::StateRegion, Scopes::State);
    vd.field_item("type", Item::DiplomaticAction);
}

pub fn validate_country_value(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("country");
    vd.advice_field("tcountry", "documentation says tcountry but it's just country");
    vd.req_field("value");
    vd.field_item_or_target("country", sc, Item::Country, Scopes::Country);
    vd.field_script_value("value", sc);
}

pub fn validate_create_building(
    _key: &Token,
    block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("building");
    vd.field_item("building", Item::BuildingType);
    let building = block.get_field_value("building");
    vd.field_validated_list("activate_production_methods", |token, data| {
        data.verify_exists(Item::ProductionMethod, token);
        if let Some(building) = building
            && let Some((_, block, building_item)) =
                data.get_item::<BuildingType>(Item::BuildingType, building.as_str())
        {
            building_item.validate_production_method(token, building, block, data);
        }
    });
    vd.field_bool("subsidized");
    vd.field_numeric_range("reserves", 0.0..=1.0);
    vd.field_validated_sc("level", sc, |bv, data, sc| {
        if let Some(token) = bv.get_value()
            && token.is("arable_land")
        {
            return;
        }
        validate_script_value(bv, data, sc);
    });
    vd.field_validated_block("add_ownership", |block, data| {
        let mut vd = Validator::new(block, data);
        vd.multi_field_validated_block("country", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.req_field("country");
            vd.field_target("country", sc, Scopes::Country);
            vd.req_field("levels");
            vd.field_integer("levels");
        });
        // Docs say "country" for both, but vanilla uses "building".
        vd.multi_field_validated_block("building", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.req_field("country");
            vd.field_target("country", sc, Scopes::Country);
            vd.req_field("levels");
            vd.field_integer("levels");
            vd.req_field("type");
            vd.field_item("type", Item::BuildingType);
            vd.req_field("region");
            vd.field_item("region", Item::StateRegion);
        });
        // undocumented
        vd.multi_field_validated_block("company", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.req_field("country");
            vd.field_target("country", sc, Scopes::Country);
            vd.req_field("type");
            vd.field_item("type", Item::CompanyType);
            vd.req_field("levels");
            vd.field_integer("levels");
        });
    });
}

pub fn validate_create_ship(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("type");
    vd.field_target("type", sc, Scopes::ShipType);
    vd.field_target("fleet", sc, Scopes::MilitaryFormation);
    vd.field_item("name", Item::Localization);
    vd.field_item("graphics", Item::FleetEntity);
    if let Some(name) = vd.field_identifier("save_scope_as", "scope name") {
        sc.define_name_token(name.as_str(), Scopes::Ship, name, Temporary::No);
    }
}

pub fn validate_create_character(
    key: &Token,
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_localization("name", sc);
    vd.field_localization("first_name", sc);
    vd.field_localization("last_name", sc);
    if block.has_key("name") {
        vd.ban_field("first_name", || "characters without `name`");
        vd.ban_field("last_name", || "characters without `name`");
    } else if block.has_key("first_name") {
        if !block.has_key("last_name") {
            let msg = "character has `first_name` but no `last_name`";
            warn(ErrorKey::Validation).msg(msg).loc(key).push();
        }
    } else if block.has_key("last_name") {
        let msg = "character has `last_name` but no `first_name`";
        warn(ErrorKey::Validation).msg(msg).loc(key).push();
    }
    vd.field_validated_value("culture", |_, mut vd| {
        vd.maybe_is("primary_culture");
        vd.maybe_is("ig_before_random_accepted");
        vd.item_or_target(sc, Item::Culture, Scopes::Culture);
    });
    vd.field_item_or_target("religion", sc, Item::Religion, Scopes::Religion);
    if let Some(role) = vd.field_value("role")
        && !data.item_exists(Item::CharacterRole, role.as_str())
        && !data.item_exists(Item::CharacterArchetype, role.as_str())
    {
        let msg = format!("`{role}` not found as character role or character archetype");
        err(ErrorKey::MissingItem).msg(msg).loc(role).push();
    }
    vd.field_validated_value("female", |_, mut vd| {
        vd.maybe_bool();
        vd.target(sc, Scopes::Character);
    });
    vd.field_validated_value("noble", |_, mut vd| {
        vd.maybe_bool();
        vd.target(sc, Scopes::Character);
    });
    vd.field_bool("ruler");
    vd.field_bool("heir");
    vd.field_bool("historical");
    vd.field_validated("age", |bv, data| {
        match bv {
            BV::Value(value) => {
                // age = integer or character scope or default
                let mut vd = ValueValidator::new(value, data);
                vd.maybe_is("default");
                vd.maybe_integer();
                vd.target(sc, Scopes::Character);
            }
            BV::Block(block) => {
                // age = { min max }
                let mut vd = Validator::new(block, data);
                vd.req_tokens_integers_exactly(2);
            }
        }
    });
    vd.field_item_or_target("ideology", sc, Item::Ideology, Scopes::Ideology);
    vd.field_item_or_target("holding_type", sc, Item::BuildingType, Scopes::BuildingType);
    vd.field_item_or_target("interest_group", sc, Item::InterestGroup, Scopes::InterestGroup);
    vd.field_item("home_region", Item::StateRegion);
    vd.field_item("template", Item::CharacterTemplate);
    vd.field_effect_rooted("on_created", Tooltipped::No, Scopes::Character);
    if let Some(name) = vd.field_identifier("save_scope_as", "scope name") {
        sc.define_name_token(name.as_str(), Scopes::Character, name, Temporary::No);
    }
    if let Some(name) = vd.field_identifier("save_temporary_scope_as", "scope name") {
        sc.define_name_token(name.as_str(), Scopes::Character, name, Temporary::Yes);
    }
    vd.field_effect_rooted("trait_generation", Tooltipped::No, Scopes::Character);
    // The item option is undocumented
    vd.field_item_or_target("hq", sc, Item::StrategicRegion, Scopes::Hq | Scopes::StrategicRegion);

    // undocumented fields

    // TODO: not known how age and birth_date interact
    vd.field_date("birth_date");
    vd.field_list_items("traits", Item::CharacterTrait);
    vd.field_item("dna", Item::Dna);
    vd.field_bool("is_general");
    vd.field_bool("is_admiral");
    vd.field_bool("is_agitator");
    vd.field_bool("ig_leader");
    vd.field_item("commander_rank", Item::CommanderRank);
}

pub fn validate_create_country(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_item("tag", Item::Country);
    vd.field_target_ok_this("origin", sc, Scopes::Country);
    vd.multi_field_target("state", sc, Scopes::State);
    vd.multi_field_target("province", sc, Scopes::Province);
    vd.field_effect_rooted("on_created", Tooltipped::No, Scopes::Country);
}

pub fn validate_create_dynamic_country(
    _key: &Token,
    block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_target_ok_this("origin", sc, Scopes::Country);
    if !block.has_key("origin") {
        vd.req_field("country_type");
        vd.req_field("tier");
        vd.req_field("culture");
        vd.req_field("religion");
        vd.req_field("capital");
        vd.req_field("color");
        vd.req_field("primary_unit_color");
        vd.req_field("secondary_unit_color");
        vd.req_field("tertiary_unit_color");
    }
    vd.field_item("country_type", Item::CountryType);
    vd.field_item("tier", Item::CountryTier);
    vd.multi_field_target("culture", sc, Scopes::Culture);
    vd.field_target("religion", sc, Scopes::Religion);
    vd.field_target("capital", sc, Scopes::State);
    vd.field_item("social_hierarchy", Item::SocialHierarchy);
    vd.field_trigger_rooted("cede_state_trigger", Tooltipped::No, Scopes::State);
    vd.field_validated("color", validate_possibly_named_color);
    vd.field_validated("primary_unit_color", validate_possibly_named_color);
    vd.field_validated("secondary_unit_color", validate_possibly_named_color);
    vd.field_validated("tertiary_unit_color", validate_possibly_named_color);
    vd.field_effect_rooted("on_created", Tooltipped::No, Scopes::Country);
}

pub fn validate_create_diplomatic_play(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_localization("name", sc);
    vd.field_integer_range("escalation", 0..=100);
    vd.field_bool("war");
    vd.field_item_or_target_ok_this("initiator", sc, Item::Country, Scopes::Country);
    vd.field_item("type", Item::DiplomaticPlay);
    vd.advice_field(
        "handle_annexation_as_civil_war",
        "docs say `handle_annexation_as_civil_war` but it's `annex_as_civil_war`",
    );
    vd.field_bool("annex_as_civil_war");
    for field in &["add_initiator_backers", "add_target_backers"] {
        vd.field_validated_list(field, |token, data| {
            let mut vd = ValueValidator::new(token, data);
            vd.maybe_item(Item::Country);
            vd.target(sc, Scopes::Country);
        });
    }
    vd.multi_field_validated_block_sc("add_war_goal", sc, validate_war_goal);

    // undocumented

    vd.field_target("target_state", sc, Scopes::State);
    vd.field_target("target_country", sc, Scopes::Country);
    vd.field_target("target_region", sc, Scopes::StrategicRegion);
}

fn validate_war_goal(block: &Block, data: &Everything, sc: &mut ScopeContext) {
    let mut vd = Validator::new(block, data);
    vd.set_case_sensitive(false);
    vd.field_item_or_target_ok_this("holder", sc, Item::Country, Scopes::Country);
    vd.field_item("type", Item::WarGoalType);
    vd.advice_field("state", "docs say `state` but it's `target_state`");
    vd.field_target("target_state", sc, Scopes::State);
    vd.advice_field("country", "docs say `country` but it's `target_country`");
    vd.field_target("target_country", sc, Scopes::Country);
    vd.advice_field("region", "docs say `region` but it's `target_region`");
    vd.field_target("target_region", sc, Scopes::StrategicRegion);
    vd.field_bool("primary_demand");
    if let Some(goal_type) = block.get_field_value("type")
        && goal_type.is("enforce_treaty_article")
    {
        vd.multi_field_validated_block_sc("article", sc, validate_treaty_article);
    }
}

pub fn validate_create_mass_migration(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("origin");
    vd.field_target("origin", sc, Scopes::Country);
    vd.req_field("culture");
    vd.field_target("culture", sc, Scopes::Culture);
}

pub fn validate_create_military_formation(
    _key: &Token,
    block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_localization("name", sc);
    vd.field_choice("type", &["army", "fleet"]);
    let is_fleet = block.field_value_is("type", "fleet");
    vd.field_target("hq_region", sc, Scopes::StrategicRegion);
    vd.field_target("supply_hub", sc, Scopes::State);
    vd.multi_field_validated_block("combat_unit", |block, data| {
        let mut vd = Validator::new(block, data);
        vd.field_target("type", sc, Scopes::CombatUnitType);
        vd.field_choice("service_type", &["regular", "conscript"]);
        if let Some(token) = vd.field_value("service_type")
            && is_fleet
            && token.is("conscript")
        {
            let msg = "conscript is not applicable to fleets";
            err(ErrorKey::Choice).msg(msg).loc(token).push();
        }
        vd.field_target("state_region", sc, Scopes::StateRegion);
        vd.field_integer("count");
    });
    if is_fleet {
        vd.ban_field("mobilization_options", || "armies");
    }
    vd.field_validated_list("mobilization_options", |token, data| {
        let mut vd = ValueValidator::new(token, data);
        vd.target(sc, Scopes::MobilizationOption);
    });

    // undocumented

    if let Some(name) = vd.field_identifier("save_scope_as", "scope name") {
        sc.define_name_token(name.as_str(), Scopes::MilitaryFormation, name, Temporary::No);
    }
    if let Some(name) = vd.field_identifier("save_temporary_scope_as", "scope name") {
        sc.define_name_token(name.as_str(), Scopes::MilitaryFormation, name, Temporary::Yes);
    }
    vd.multi_field_validated_block("ship", |block, data| {
        let mut vd = Validator::new(block, data);
        vd.field_target("type", sc, Scopes::ShipType);
        vd.field_integer("count");
        vd.field_target("state_region", sc, Scopes::StateRegion);
        vd.field_bool("flagship");
    });
}

pub fn validate_create_pop(
    _key: &Token,
    block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    // This effect is undocumented

    #[allow(clippy::integer_division)]
    fn sum_fractions_warner<E: ErrorLoc>(sum_fractions: i64, loc: E) {
        if sum_fractions != 100_000 {
            let msg = format!(
                "fractions should add to exactly 1, currently {}.{:05}",
                sum_fractions / 100_000,
                sum_fractions % 100_000,
            );
            warn(ErrorKey::Validation).msg(msg.trim_end_matches('0')).loc(loc).push();
        }
    }

    vd.field_item("pop_type", Item::PopType);
    vd.field_script_value("size", sc);

    let mut available_cultures = TigerHashSet::default();

    if let Some(token) = vd.field_value("culture") {
        available_cultures.insert(token.clone());

        vd.ban_field("cultures", || "pops with several cultures");
        vd.field_item("culture", Item::Culture);
    } else {
        vd.field_validated_block("cultures", |block, data| {
            let mut vd = Validator::new(block, data);
            let mut sum_fractions = 0_i64;

            vd.validate_item_key_values(Item::Culture, |key, mut vd| {
                available_cultures.insert(key.clone());
                vd.numeric_range(0.0..=1.0);

                sum_fractions += vd.value().get_fixed_number().unwrap_or(0);
            });

            sum_fractions_warner(sum_fractions, block);
        });
    }

    if block.has_key("religion") {
        vd.ban_field("split_religion", || "pops without a `religion` field");
        vd.field_item("religion", Item::Religion);
    } else if block.has_key("split_religion") {
        let mut used_cultures = TigerHashSet::default();

        vd.multi_field_validated_block("split_religion", |block, data| {
            let mut vd = Validator::new(block, data);
            let mut only_one_culture = false;

            vd.validate_item_key_blocks(Item::Culture, |key, block, data| {
                if only_one_culture {
                    let msg = "split_religion should contain only one culture block";
                    err(ErrorKey::DuplicateItem).msg(msg).loc(key).push();
                }
                only_one_culture = true;

                if !available_cultures.contains(key.as_str()) {
                    let msg = "culture being split does not appear in pop";
                    err(ErrorKey::FieldMissing).msg(msg).loc(key).push();
                }

                match used_cultures.get(key) {
                    Some(duplicate) => {
                        let msg =
                            format!("trying to split religion of culture {key} multiple times");
                        let msg_other = "first split here";
                        err(ErrorKey::DuplicateField)
                            .msg(msg)
                            .loc(key)
                            .loc_msg(duplicate, msg_other)
                            .push();
                    }
                    None => {
                        used_cultures.insert(key.clone());
                    }
                }

                let mut vd = Validator::new(block, data);
                let mut sum_fractions = 0_i64;

                vd.validate_item_key_values(Item::Religion, |_, mut vd| {
                    vd.numeric_range(0.0..=1.0);

                    sum_fractions += vd.value().get_fixed_number().unwrap_or(0);
                });

                sum_fractions_warner(sum_fractions, block);
            });

            if !only_one_culture {
                let msg = "split_religion must contain one culture block";
                err(ErrorKey::DuplicateItem).msg(msg).loc(block).push();
            }
        });
    }
}

pub fn validate_create_state(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    // This effect is undocumented

    vd.field_target("country", sc, Scopes::Country);
    vd.field_list_items("owned_provinces", Item::Province);
    vd.field_choice("state_type", STATE_TYPES);
}

pub fn validate_form_government(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_script_value("value", sc);
    vd.multi_field_item("interest_group_type", Item::InterestGroup);
}

pub fn validate_set_secret_goal(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("country");
    vd.advice_field("tcountry", "documentation says tcountry but it's just country");
    vd.req_field("secret_goal");
    vd.field_item_or_target("country", sc, Item::Country, Scopes::Country);
    vd.field_item("secret_goal", Item::SecretGoal);
}

pub fn validate_post_notification(
    _key: &Token,
    mut vd: ValueValidator,
    sc: &mut ScopeContext,
    _tooltipped: Tooltipped,
) {
    vd.item(Item::Message);
    vd.implied_localization_sc("notification_", "_name", sc);
    vd.implied_localization_sc("notification_", "_desc", sc);
    vd.implied_localization_sc("notification_", "_tooltip", sc);
}

pub fn validate_progress(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("value");
    vd.req_field("name");
    vd.field_script_value("value", sc);
    vd.field_item("name", Item::ScriptedProgressBar);
}

pub fn validate_join_war(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("target");
    vd.req_field("side");
    vd.field_target("target", sc, Scopes::Country);
    vd.field_target("side", sc, Scopes::Country);
}

pub fn validate_create_truce(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("country");
    vd.req_field("months");
    vd.advice_field("tcountry", "documentation says tcountry but it's just country");
    vd.field_target("country", sc, Scopes::Country);
    // TODO: docs say integer, but check if script value is allowed
    vd.field_integer("months");
}

pub fn validate_create_power_bloc(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("name");
    vd.req_field("map_color");
    vd.req_field("identity");
    // TODO: see if a full desc is allowed here. Docs just say loc key.
    vd.field_validated_sc("name", sc, validate_desc);
    // TODO: check if named colors are allowed
    vd.field_validated_block("map_color", validate_color);
    vd.field_item("identity", Item::PowerBlocIdentity);
    vd.multi_field_item("principle", Item::Principle);
    vd.multi_field_target("member", sc, Scopes::Country);

    // undocumented

    vd.field_date("founding_date");
}

pub fn validate_create_lobby(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("type");
    vd.req_field("target");
    vd.field_item("type", Item::PoliticalLobby);
    vd.field_target("target", sc, Scopes::Country);
    vd.multi_field_target("add_interest_group", sc, Scopes::InterestGroup);
    // undocumented
    vd.field_choice("lobby_formation_reason", LOBBY_FORMATION_REASON);
}

pub fn validate_create_movement(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("type");
    vd.field_item("type", Item::PoliticalMovement);
    vd.advice_field("movement_type", "docs say movement_type but it's just type");
    vd.field_target("religion", sc, Scopes::Religion);
    vd.field_target("culture", sc, Scopes::Culture);
}

pub fn validate_create_catalyst(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("type");
    vd.req_field("target");
    vd.field_item("type", Item::DiplomaticCatalyst);
    vd.field_target("target", sc, Scopes::Country);
}

pub fn validate_change_appeasement(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("amount");
    vd.req_field("factor");
    vd.field_item("factor", Item::PoliticalLobbyAppeasement);
    vd.field_script_value("amount", sc);
}

/// Validate `set_pop_wealth` and `add_pop_wealth`
pub fn validate_pop_wealth(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("wealth_distribution");
    vd.field_script_value("wealth_distribution", sc);
    vd.field_bool("update_loyalties");
}

pub fn validate_kill_character(
    _key: &Token,
    bv: &BV,
    data: &Everything,
    _sc: &mut ScopeContext,
    _tooltipped: Tooltipped,
) {
    match bv {
        BV::Value(value) => {
            // kill_character = yes
            let mut vd = ValueValidator::new(value, data);
            vd.bool();
        }
        BV::Block(block) => {
            // kill_character = { hidden = yes value = yes }
            let mut vd = Validator::new(block, data);
            vd.set_case_sensitive(false);
            vd.field_bool("value");
            vd.field_bool("hidden");
        }
    }
}

// Validated `kill_population`, `kill_population_in_state`, `kill_population_percent`, and
// `kill_population_percent_in_state`.
pub fn validate_kill_population(
    key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    let percent = key.is("kill_population_percent") || key.is("kill_population_percent_in_state");
    if percent {
        vd.field_numeric_range("percent", 0.0..=1.0);
    } else {
        vd.field_integer("value");
    }
    vd.field_target("culture", sc, Scopes::Culture);
    vd.field_target("religion", sc, Scopes::Religion);
    vd.field_target("interest_group", sc, Scopes::InterestGroup);
    vd.field_item("pop_type", Item::PopType);
    vd.field_choice("strata", STRATA);
}

pub fn validate_pop_literacy(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_script_value("literacy_rate", sc);
}

pub fn validate_move_partial_pop(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("state");
    vd.field_target("state", sc, Scopes::State);
    // TODO: verify if these can be script values. Doc example just gives numbers.
    vd.field_script_value("population", sc);
    vd.field_script_value("population_ratio", sc);
}

pub fn validate_set_hub_name(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("type");
    vd.req_field("name");
    vd.field_choice("type", &["city", "farm", "mine", "port", "wood"]);
    vd.field_item("name", Item::Localization);
}

pub fn validate_sort(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("name");
    vd.req_field("order");
    if let Some(name) = vd.field_identifier("name", "list name") {
        // The "order" is evaluated in the scope of the variable list item, which is not known.
        sc.open_scope(Scopes::all(), name.clone());
        vd.field_script_value("order", sc);
        sc.close();
    }
}

pub fn validate_owes_obligation(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("country");
    vd.req_field("setting");
    vd.field_target("country", sc, Scopes::Country);
    vd.field_bool("setting");
}

pub fn validate_owner_of_provinces(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("country");
    vd.req_field("provinces");
    vd.field_target("country", sc, Scopes::Country);
    vd.field_list_items("provinces", Item::Province);
}

pub fn validate_violate_sovereignty_join(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    // undocumented

    vd.req_field("violator");
    vd.req_field("target");
    vd.req_field("join_violator");
    vd.field_target("violator", sc, Scopes::Country);
    vd.field_target("target", sc, Scopes::Country);
    vd.field_bool("join_violator");
}

pub fn validate_ruling_ig(
    _key: &Token,
    _block: &Block,
    data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    for token in vd.values() {
        data.verify_exists(Item::InterestGroup, token);
    }
}

pub fn validate_start_tutorial(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    // undocumented

    vd.req_field("tutorial_lesson");
    vd.field_item("tutorial_lesson", Item::TutorialLesson);
    vd.field_target("journal_entry", sc, Scopes::JournalEntry);
}

pub fn validate_audio_event(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_value("persistent_object"); // TODO
    vd.field_value("event"); // TODO
}

pub fn validate_withdraw(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("country");
    vd.field_target("country", sc, Scopes::Country);
    vd.field_bool("apply_break_penalties");
}

pub fn validate_create_treaty(
    _key: &Token,
    block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_localization("name", sc);
    vd.req_field_one_of(&["first_country", "amends"]);
    vd.req_field_one_of(&["second_country", "amends"]);
    vd.field_target_ok_this("first_country", sc, Scopes::Country);
    vd.field_target_ok_this("second_country", sc, Scopes::Country);
    vd.field_target_ok_this("amends", sc, Scopes::Treaty);

    vd.field_bool("is_draft");
    if block.has_key("amends") && !block.get_field_bool("is_draft").unwrap_or(true) {
        let msg = "treaties that are amendments must be drafts";
        // SAFETY: we can only get here if the block has `is_draft = no`
        let loc = block.get_key("draft").unwrap();
        err(ErrorKey::Validation).msg(msg).loc(loc).push();
    }

    vd.field_date("entered_into_force_on");
    vd.field_validated_block("binding_period", |block, data| {
        let mut vd = Validator::new(block, data);
        validate_optional_duration(&mut vd, sc);
    });

    if !block.has_key("amends") && !block.has_key("articles_to_create") {
        let msg = "treaties that are not amendments must create at least one article";
        err(ErrorKey::Validation).msg(msg).loc(block).push();
    }
    vd.field_validated_block("articles_to_create", |block, data| {
        let mut vd = Validator::new(block, data);
        let mut count = 0;
        for block in vd.blocks() {
            count += 1;
            validate_treaty_article(block, data, sc);
        }
        if count == 0 {
            let msg = "treaties that are not amendments must create at least one article";
            err(ErrorKey::Validation).msg(msg).loc(block).push();
        }
    });
}

pub fn validate_tariff_level(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.field_target("goods", sc, Scopes::Goods);
    vd.field_choice("level", TARIFF_LEVELS);
}

pub fn validate_activate_building(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.multi_field_item("building", Item::BuildingType);
}

pub fn validate_execute_event_option(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("event");
    vd.req_field("option");
    vd.field_item("event", Item::Event);
    // TODO: check that the event has the selected option
    vd.field_integer_range("option", 0..);
}

pub fn validate_national_awakening(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("culture");
    vd.req_field("months");
    vd.field_target("culture", sc, Scopes::Culture);
    vd.field_script_value("months", sc);
    vd.field_target("state_region", sc, Scopes::StateRegion);
}

pub fn validate_add_amendment(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("type");
    vd.req_field("sponsor");
    vd.field_item_or_target("type", sc, Item::Amendment, Scopes::AmendmentType);
    vd.field_target("sponsor", sc, Scopes::InterestGroup);
    vd.field_script_value("cooldown", sc);
    vd.field_script_value("timeout", sc);
}

pub fn validate_spawn_entity_effect(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("name");
    vd.req_field("duration");
    vd.field_item("name", Item::Entity);
    vd.field_script_value("duration", sc);
}

pub fn validate_teleport_to_front(
    _key: &Token,
    bv: &BV,
    data: &Everything,
    sc: &mut ScopeContext,
    _tooltipped: Tooltipped,
) {
    match bv {
        BV::Value(token) => {
            let mut vd = ValueValidator::new(token, data);
            vd.target(sc, Scopes::Front);
        }
        BV::Block(block) => {
            let mut vd = Validator::new(block, data);
            vd.field_target("front", sc, Scopes::Front);
            vd.field_target("base_camp", sc, Scopes::Province);
        }
    }
}

pub fn validate_career_length(
    _key: &Token,
    _block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    #[allow(clippy::collapsible_if)]
    if let Some(role) = vd.field_value("role") {
        if !data.item_exists(Item::CharacterRole, role.as_str())
            && !data.item_exists(Item::CharacterArchetype, role.as_str())
        {
            let msg = format!("`{role}` not found as character role or character archetype");
            err(ErrorKey::MissingItem).msg(msg).loc(role).push();
        }
    }
    validate_optional_duration(&mut vd, sc);
    // TODO: this might just be a script value
    vd.field_list_numeric_exactly("random_range", 2);
}

pub fn validate_add_character_role(
    _key: &Token,
    mut vvd: ValueValidator,
    _sc: &mut ScopeContext,
    _tooltipped: Tooltipped,
) {
    let role = vvd.value();
    if !vvd.data().item_exists(Item::CharacterRole, role.as_str())
        && !vvd.data().item_exists(Item::CharacterArchetype, role.as_str())
    {
        let msg = format!("`{role}` not found as character role or character archetype");
        err(ErrorKey::MissingItem).msg(msg).loc(role).push();
    }
    vvd.accept();
}

pub fn validate_temporary_hostilities(
    key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("country");
    vd.field_target("country", sc, Scopes::Country);
    vd.field_choice("type", &["naval", "war", "limited_war"]);
    if key.as_str().starts_with("enable_") {
        validate_optional_duration(&mut vd, sc);
    }
}

pub fn validate_replace_character_roles(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    for field in &["add", "remove"] {
        vd.field_validated_list(field, |role, data| {
            if !data.item_exists(Item::CharacterRole, role.as_str())
                && !data.item_exists(Item::CharacterArchetype, role.as_str())
            {
                let msg = format!("`{role}` not found as character role or character archetype");
                err(ErrorKey::MissingItem).msg(msg).loc(role).push();
            }
        });
    }
    vd.field_bool("remove_all");
}

pub fn validate_start_harvest_condition(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("type");
    vd.field_item("type", Item::HarvestConditionType);
    vd.field_script_value("intensity", sc);
    vd.field_script_value("duration", sc);
}

pub fn validate_conclude_journal_entry(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("type");
    vd.field_item("type", Item::JournalEntry);
    vd.req_field("outcome");
    // The outcome is identified by its `effect_header` loca key
    vd.field_item("outcome", Item::Localization);
    vd.field_bool("hidden");
}

pub fn validate_create_container(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    tooltipped: Tooltipped,
) {
    vd.field_value("name");
    vd.field_list("tags");
    // `parent = this` binds the container to the current scope
    vd.field_target_ok_this("parent", sc, Scopes::all_but_none());
    if let Some(name) = vd.field_identifier("save_scope_as", "scope name") {
        sc.define_name_token(name.as_str(), Scopes::Container, name, Temporary::No);
    }
    vd.field_validated_key_block("on_created", |key, block, data| {
        sc.open_scope(Scopes::Container, key.clone());
        validate_effect(block, data, sc, tooltipped);
        sc.close();
    });
}

pub fn validate_replace_decree(
    _key: &Token,
    _block: &Block,
    _data: &Everything,
    _sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
) {
    vd.req_field("from");
    vd.field_item("from", Item::Decree);
    vd.req_field("to");
    vd.field_item("to", Item::Decree);
}

pub fn validate_exile_character(
    _key: &Token,
    bv: &BV,
    data: &Everything,
    _sc: &mut ScopeContext,
    _tooltipped: Tooltipped,
) {
    match bv {
        BV::Value(token) => {
            ValueValidator::new(token, data).bool();
        }
        BV::Block(block) => {
            let mut vd = Validator::new(block, data);
            vd.set_case_sensitive(false);
            vd.field_item("exile_pool", Item::RegionalExilePool);
            vd.field_integer("months");
            vd.field_integer("years");
            vd.field_bool("value");
        }
    }
}

pub fn validate_send_interface_message(
    key: &Token,
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    _tooltipped: Tooltipped,
    special_tokens: &mut SpecialTokens,
) -> bool {
    vd.req_field("title");
    vd.field_item("title", Item::Localization);
    vd.field_item("desc", Item::Localization);
    vd.field_item("icon", Item::File);

    let caller = Lowercase::new(key.as_str());
    validate_effect_internal(
        &caller,
        ListType::None,
        block,
        data,
        sc,
        &mut vd,
        Tooltipped::Yes,
        special_tokens,
    );
    true
}
