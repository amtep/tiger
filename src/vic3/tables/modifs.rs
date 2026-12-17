#![allow(non_upper_case_globals)]

use std::borrow::Cow;
use std::sync::LazyLock;

use crate::everything::Everything;
use crate::helpers::{TigerHashMap, TigerHashMapExt};
use crate::item::Item;
use crate::lowercase::Lowercase;
use crate::report::{ErrorKey, Severity, report, untidy};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::vic3::modif::ModifKinds;

pub fn lookup_modif(name: &Token, data: &Everything, warn: Option<Severity>) -> Option<ModifKinds> {
    let name_lc = Lowercase::new(name.as_str());

    // A modifier type marked `script_only` has no associated engine modifier, so its name
    // should not be matched against the patterns for the engine's generated modifiers.
    if let Some((_, block)) = data.get_key_block(Item::ModifierTypeDefinition, name_lc.as_str())
        && block.field_value_is("script_only", "yes")
    {
        return Some(lookup_modif_prefix(name));
    }

    let kind = lookup_engine_modif(name, &name_lc, data, warn);

    // The Item::ModifierType must exist
    if data.item_exists_lc(Item::ModifierTypeDefinition, &name_lc) {
        return kind.or_else(|| Some(lookup_modif_prefix(name)));
    } else if let Some(sev) = warn {
        let info = kind
            .and(Some("You can create it and the game engine will apply the modifier"))
            .unwrap_or("You can create it and the modifier will appear in game, but the engine will not apply any effect");
        report(ErrorKey::MissingItem, sev)
            .msg("modifier type definition does not exist")
            .info(info)
            .wiki("https://vic3.paradoxwikis.com/Modifier_types#Defining_modifier_types")
            .loc(name)
            .push();
    }

    None
}

fn lookup_modif_prefix(name: &Token) -> ModifKinds {
    for (prefix, kind) in MODIF_PREFIX_TABLE {
        if name.as_str().starts_with(prefix) {
            return kind;
        }
    }
    // A modifier that doesn't use one of the prefixes will appear in the scope it was added.
    // The game will log an error for this, but it otherwise works.
    untidy(ErrorKey::Modifiers)
        .msg("script only modifier does not use a valid prefix")
        .info("consider using a prefix to ensure the modifier flows to the intended scope")
        .wiki("https://vic3.paradoxwikis.com/Modifier_types#Modifier_type_flow")
        .loc(name)
        .push();
    ModifKinds::all()
}

/// Returns Some(kinds) if the token is a valid modif or *could* be a valid modif if the appropriate item existed.
/// Returns None otherwise.
pub fn lookup_engine_modif(
    name: &Token,
    name_lc: &Lowercase,
    data: &Everything,
    warn: Option<Severity>,
) -> Option<ModifKinds> {
    if let result @ Some(_) = MODIF_MAP.get(name_lc).copied() {
        return result;
    }

    if let Some(info) = MODIF_REMOVED_MAP.get(name_lc).copied() {
        if let Some(sev) = warn {
            let msg = format!("{name} has been removed");
            report(ErrorKey::Removed, sev).msg(msg).info(info).loc(name).push();
        }
        return None;
    }

    // Look up generated modifs, in a careful order because of possibly overlapping suffixes.

    // battle_$NavalBattleCondition$_chance_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("battle_")
        && let Some(part) = part.strip_suffix_unchecked("_chance_mult")
    {
        maybe_warn(Item::NavalBattleCondition, &part, name, data, warn);
        return Some(ModifKinds::Battle);
    }

    // building_employment_$PopType$_add
    // building_employment_$PopType$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("building_employment_") {
        for &sfx in &["_add", "_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::PopType, &part, name, data, warn);
                return Some(ModifKinds::Building);
            }
        }
    }
    // building_group_$BuildingGroup$_$PopType$_fertility_mult
    // building_group_$BuildingGroup$_$PopType$_mortality_mult
    // building_group_$BuildingGroup$_$PopType$_standard_of_living_add
    // building_group_$BuildingGroup$_allowed_collectivization_add
    // building_group_$BuildingGroup$_employee_mult
    // building_group_$BuildingGroup$_fertility_mult
    // building_group_$BuildingGroup$_infrastructure_usage_mult
    // building_group_$BuildingGroup$_mortality_mult
    // building_group_$BuildingGroup$_self_investment_chance_add
    // building_group_$BuildingGroup$_standard_of_living_add
    // building_group_$BuildingGroup$_throughput_mult (obsolete)
    // building_group_$BuildingGroup$_unincorporated_throughput_add
    // building_group_$BuildingGroup$_throughput_add
    // building_group_$BuildingGroup$_tax_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("building_group_") {
        for &sfx in &["_fertility_mult", "_mortality_mult", "_standard_of_living_add"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                // This is tricky because both BuildingGroup and PopType can have `_` in them.
                for (i, _) in part.rmatch_indices_unchecked('_') {
                    if data.item_exists_lc(Item::PopType, &part.slice(i + 1..)) {
                        maybe_warn(Item::BuildingGroup, &part.slice(..i), name, data, warn);
                        return Some(ModifKinds::Building);
                    }
                }
                // Check if it's the kind without $PopType$
                maybe_warn(Item::BuildingGroup, &part, name, data, warn);
                return Some(ModifKinds::Building);
            }
        }
        for &sfx in &[
            "_allowed_collectivization_add",
            "_infrastructure_usage_mult",
            "_employee_mult",
            "_tax_mult",
            "_unincorporated_throughput_add",
            "_throughput_add",
            "_self_investment_chance_add",
            "_construction_efficiency_add",
        ] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::BuildingGroup, &part, name, data, warn);
                return Some(ModifKinds::Building);
            }
        }
        if let Some(part) = part.strip_suffix_unchecked("_throughput_mult") {
            maybe_warn(Item::BuildingGroup, &part, name, data, warn);
            if let Some(sev) = warn {
                let msg = format!("`{name}` was removed in 1.5");
                let info = "it was replaced with `_add`";
                report(ErrorKey::Removed, sev).msg(msg).info(info).loc(name).push();
            }
            return Some(ModifKinds::Building);
        }
    }

    // $BuildingType$_throughput_mult (obsolete)
    if let Some(part) = name_lc.strip_suffix_unchecked("_throughput_mult") {
        maybe_warn(Item::BuildingType, &part, name, data, warn);
        if let Some(sev) = warn {
            let msg = format!("`{name}` was removed in 1.5");
            let info = "it was replaced with `_add`";
            report(ErrorKey::Removed, sev).msg(msg).info(info).loc(name).push();
        }
        return Some(ModifKinds::Building);
    }
    // $BuildingType$_throughput_add
    if let Some(part) = name_lc.strip_suffix_unchecked("_throughput_add") {
        maybe_warn(Item::BuildingType, &part, name, data, warn);
        return Some(ModifKinds::Building);
    }

    // building_$PopType$_fertility_mult
    // building_$PopType$_job_attractiveness_mult
    // building_$PopType$_mortality_mult
    // building_$PopType$_shares_add
    // building_$PopType$_shares_mult
    // building_$PopType$_standard_of_living_add
    if let Some(part) = name_lc.strip_prefix_unchecked("building_") {
        for &sfx in &[
            "_fertility_mult",
            "_job_attractiveness_mult",
            "_mortality_mult",
            "_shares_add",
            "_shares_mult",
            "_standard_of_living_add",
        ] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::PopType, &part, name, data, warn);
                return Some(ModifKinds::Building);
            }
        }
    }

    // building_input_$Goods$_add (obsolete)
    if let Some(part) = name_lc.strip_prefix_unchecked("building_input_")
        && let Some(part) = part.strip_suffix_unchecked("_add")
    {
        maybe_warn(Item::Goods, &part, name, data, warn);
        if let Some(sev) = warn {
            let msg = format!("`{name}` was removed in 1.5");
            let info = format!("replaced with `goods_input_{part}_add`");
            report(ErrorKey::Removed, sev).msg(msg).info(info).loc(name).push();
        }
        return Some(ModifKinds::Building);
    }

    // goods_input_$Goods$_add
    // goods_input_$Goods$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("goods_input_") {
        for &sfx in &["_add", "_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::Goods, &part, name, data, warn);
                return Some(ModifKinds::Goods);
            }
        }
    }

    // goods_trade_advantage_$Goods$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("goods_trade_advantage_")
        && let Some(part) = part.strip_suffix_unchecked("_mult")
    {
        maybe_warn(Item::Goods, &part, name, data, warn);
        return Some(ModifKinds::Goods);
    }

    // building_output_$Goods$_add (obsolete)
    // building_output_$Goods$_mult (obsolete)
    if let Some(part) = name_lc.strip_prefix_unchecked("building_output_") {
        for &sfx in &["_add", "_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::Goods, &part, name, data, warn);
                if let Some(sev) = warn {
                    let msg = format!("`{name}` was removed in 1.5");
                    let info = format!("it was replaced with `goods_output_{part}{sfx}`");
                    report(ErrorKey::Removed, sev).msg(msg).info(info).loc(name).push();
                }
                return Some(ModifKinds::Building);
            }
        }
    }
    // goods_output_$Goods$_add
    // goods_output_$Goods$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("goods_output_") {
        for &sfx in &["_add", "_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::Goods, &part, name, data, warn);
                return Some(ModifKinds::Goods);
            }
        }
    }

    // character_$BattleCondition$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("character_")
        && let Some(part) = part.strip_suffix_unchecked("_mult")
    {
        maybe_warn(Item::BattleCondition, &part, name, data, warn);
        return Some(ModifKinds::Character);
    }

    // country_institution_cost_$Institution$_add
    // country_institution_cost_$Institution$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("country_institution_cost_") {
        for &sfx in &["_add", "_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::Institution, &part, name, data, warn);
                return Some(ModifKinds::Country);
            }
        }
    }

    // country_institution_impact_$Institution$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("country_institution_impact_")
        && let Some(part) = part.strip_suffix_unchecked("_mult")
    {
        maybe_warn(Item::Institution, &part, name, data, warn);
        return Some(ModifKinds::Country);
    }

    // country_institution_size_change_speed_$Institution$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("country_institution_size_change_speed_")
        && let Some(part) = part.strip_suffix_unchecked("_mult")
    {
        maybe_warn(Item::Institution, &part, name, data, warn);
        return Some(ModifKinds::Country);
    }

    // country_can_impose_same_$LawGroup$_in_power_bloc_bool
    if let Some(part) = name_lc.strip_prefix_unchecked("country_can_impose_same_")
        && let Some(part) = part.strip_suffix_unchecked("_in_power_bloc_bool")
    {
        maybe_warn(Item::LawGroup, &part, name, data, warn);
        return Some(ModifKinds::Country);
    }

    // country_$PopType$_pol_str_add
    // country_$PopType$_pol_str_mult
    // country_$PopType$_voting_power_add
    if let Some(part) = name_lc.strip_prefix_unchecked("country_") {
        for &sfx in &["_pol_str_add", "_pol_str_mult", "_voting_power_add"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::PopType, &part, name, data, warn);
                return Some(ModifKinds::Country);
            }
        }
    }

    // country_$Institution$_max_investment_add
    if let Some(part) = name_lc.strip_prefix_unchecked("country_")
        && let Some(part) = part.strip_suffix_unchecked("_max_investment_add")
    {
        maybe_warn(Item::Institution, &part, name, data, warn);
        return Some(ModifKinds::Country);
    }

    // country_subsidies_$BuildingGroup$
    if let Some(part) = name_lc.strip_prefix_unchecked("country_subsidies_") {
        maybe_warn(Item::BuildingGroup, &part, name, data, warn);
        if let Some(sev) = warn {
            let msg = format!("`{name}` was removed in 1.7");
            report(ErrorKey::Removed, sev).msg(msg).loc(name).push();
        }
        return Some(ModifKinds::Country);
    }

    // country_enactment_success_chance_$Law$_add
    if let Some(part) = name_lc.strip_prefix_unchecked("country_enactment_success_chance_")
        && let Some(part) = part.strip_suffix_unchecked("_add")
    {
        maybe_warn(Item::LawType, &part, name, data, warn);
        return Some(ModifKinds::Country);
    }

    // country_allow_assimilation_$AcceptanceStatus$_bool
    // country_allow_conversion_$AcceptanceStatus$_bool
    // country_allow_voting_$AcceptanceStatus$_bool
    // country_disallow_government_work_$AcceptanceStatus$_bool
    // country_disallow_military_work_$AcceptanceStatus$_bool
    for &pfx in &[
        "country_allow_assimilation_",
        "country_allow_conversion_",
        "country_allow_voting_",
        "country_disallow_government_work_",
        "country_disallow_military_work_",
    ] {
        if let Some(part) = name_lc.strip_prefix_unchecked(pfx)
            && let Some(part) = part.strip_suffix_unchecked("_bool")
        {
            maybe_warn(Item::AcceptanceStatus, &part, name, data, warn);
            return Some(ModifKinds::Country);
        }
    }

    // country_disallow_$Law$_bool
    if let Some(part) = name_lc.strip_prefix_unchecked("country_disallow_")
        && let Some(part) = part.strip_suffix_unchecked("_bool")
    {
        maybe_warn(Item::LawType, &part, name, data, warn);
        return Some(ModifKinds::Country);
    }

    // country_assimilation_$AcceptanceStatus$_mult
    // country_birth_rate_$AcceptanceStatus$_mult
    // country_loyalism_increases_$AcceptanceStatus$_mult
    // country_political_strength_$AcceptanceStatus$_mult
    // country_qualification_growth_$AcceptanceStatus$_mult
    // country_radicalism_increases_$AcceptanceStatus$_mult
    // country_voting_power_$AcceptanceStatus$_mult
    // country_wage_$AcceptanceStatus$_mult
    for &pfx in &[
        "country_assimilation_",
        "country_birth_rate_",
        "country_loyalism_increases_",
        "country_political_strength_",
        "country_qualification_growth_",
        "country_radicalism_increases_",
        "country_voting_power_",
        "country_wage_",
    ] {
        if let Some(part) = name_lc.strip_prefix_unchecked(pfx)
            && let Some(part) = part.strip_suffix_unchecked("_mult")
        {
            maybe_warn(Item::AcceptanceStatus, &part, name, data, warn);
            return Some(ModifKinds::Country);
        }
    }

    // country_standard_of_living_$AcceptanceStatus$_add
    if let Some(part) = name_lc.strip_prefix_unchecked("country_standard_of_living_")
        && let Some(part) = part.strip_suffix_unchecked("_add")
    {
        maybe_warn(Item::AcceptanceStatus, &part, name, data, warn);
        return Some(ModifKinds::Country);
    }

    // country_fervor_target_$Culture$_add
    if let Some(part) = name_lc.strip_prefix_unchecked("country_fervor_target_")
        && let Some(part) = part.strip_suffix_unchecked("_add")
    {
        maybe_warn(Item::Culture, &part, name, data, warn);
        return Some(ModifKinds::Country);
    }

    // country_$SocialClass$_cultural_acceptance_add
    // country_$Culture$_cultural_acceptance_add
    if let Some(part) = name_lc.strip_prefix_unchecked("country_")
        && let Some(part) = part.strip_suffix_unchecked("_cultural_acceptance_add")
    {
        if let Some(sev) = warn
            && !data.item_exists_lc(Item::SocialClass, &part)
            && !data.item_exists_lc(Item::Culture, &part)
        {
            let msg = format!("{part} not found as culture or social class");
            let info = format!("so the modifier {name} will have no effect");
            report(ErrorKey::MissingItem, sev).msg(msg).info(info).loc(name).push();
        }
        return Some(ModifKinds::Country);
    }

    // country_$SocialClass$_acceptance_max_add
    // country_$SocialClass$_acceptance_min_add
    // country_$SocialClass$_cultural_acceptance_mult
    // country_$SocialClass$_education_access_add
    // country_$SocialClass$_education_access_mult
    // country_$SocialClass$_qualification_growth_add
    // country_$SocialClass$_qualification_growth_mult
    // country_$SocialClass$_qualification_growth_other_class_mult
    // country_$SocialClass$_qualification_growth_same_class_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("country_") {
        for &sfx in &[
            "_acceptance_max_add",
            "_acceptance_min_add",
            "_cultural_acceptance_add",
            "_cultural_acceptance_mult",
            "_education_access_add",
            "_education_access_mult",
            "_qualification_growth_add",
            "_qualification_growth_mult",
            "_qualification_growth_other_class_mult",
            "_qualification_growth_same_class_mult",
        ] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::SocialClass, &part, name, data, warn);
                return Some(ModifKinds::Country);
            }
        }
    }

    // country_enactment_time_$Law$_mult (obsolete)
    if let Some(part) = name_lc.strip_prefix_unchecked("country_enactment_time_")
        && let Some(part) = part.strip_suffix_unchecked("_mult")
    {
        maybe_warn(Item::LawType, &part, name, data, warn);
        if let Some(sev) = warn {
            let msg = format!("`{name}` was removed in 1.13.9");
            let info = format!("replaced with `country_enactment_speed_{part}_mult`");
            report(ErrorKey::Removed, sev).msg(msg).info(info).loc(name).push();
        }
        return Some(ModifKinds::Country);
    }
    // country_enactment_speed_$Law$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("country_enactment_speed_")
        && let Some(part) = part.strip_suffix_unchecked("_mult")
    {
        maybe_warn(Item::LawType, &part, name, data, warn);
        return Some(ModifKinds::Country);
    }

    // country_$InterestTierType$_trade_advantage_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("country_")
        && let Some(part) = part.strip_suffix_unchecked("_trade_advantage_mult")
    {
        // `interest_tier_none` is supplied by the engine
        if part.as_str() != "interest_tier_none" {
            maybe_warn(Item::InterestTierType, &part, name, data, warn);
        }
        return Some(ModifKinds::Country);
    }

    // country_$BuildingGroup$_require_subsidies_bool
    // country_$Building$_require_subsidies_bool
    if let Some(part) = name_lc.strip_prefix_unchecked("country_")
        && let Some(part) = part.strip_suffix_unchecked("_require_subsidies_bool")
    {
        if let Some(sev) = warn
            && !data.item_exists_lc(Item::BuildingGroup, &part)
            && !data.item_exists_lc(Item::BuildingType, &part)
        {
            let msg = format!("{part} not found as building type or building group");
            let info = format!("so the modifier {name} will have no effect");
            report(ErrorKey::MissingItem, sev).msg(msg).info(info).loc(name).push();
        }
        return Some(ModifKinds::Country);
    }

    // country_$Goods$_export_tariffs_rate_add
    // country_$Goods$_import_tariffs_rate_add
    // country_$Goods$_max_export_tariffs_level_add
    // country_$Goods$_max_import_tariffs_level_add
    // country_$Goods$_min_export_tariffs_level_add
    // country_$Goods$_min_import_tariffs_level_add
    if let Some(part) = name_lc.strip_prefix_unchecked("country_") {
        for &sfx in &[
            "_export_tariffs_rate_add",
            "_import_tariffs_rate_add",
            "_max_export_tariffs_level_add",
            "_max_import_tariffs_level_add",
            "_min_export_tariffs_level_add",
            "_min_import_tariffs_level_add",
        ] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::Goods, &part, name, data, warn);
                return Some(ModifKinds::Country);
            }
        }
    }

    // interest_group_$InterestGroup$_approval_add
    // interest_group_$InterestGroup$_pol_str_mult
    // interest_group_$InterestGroup$_pop_attraction_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("interest_group_") {
        for &sfx in &["_approval_add", "_pol_str_mult", "_pop_attraction_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::InterestGroup, &part, name, data, warn);
                return Some(ModifKinds::InterestGroup);
            }
        }
    }

    // interest_group_$Ideology$_leader_chance_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("interest_group_")
        && let Some(part) = part.strip_suffix_unchecked("_leader_chance_mult")
    {
        maybe_warn(Item::Ideology, &part, name, data, warn);
        return Some(ModifKinds::InterestGroup);
    }

    // state_$Culture$_standard_of_living_add
    // state_$Religion$_standard_of_living_add
    if let Some(part) = name_lc.strip_prefix_unchecked("state_")
        && let Some(part) = part.strip_suffix_unchecked("_standard_of_living_add")
    {
        if let Some(sev) = warn
            && !data.item_exists_lc(Item::Religion, &part)
            && !data.item_exists_lc(Item::Culture, &part)
        {
            let msg = format!("{part} not found as culture or religion");
            let info = format!("so the modifier {name} will have no effect");
            report(ErrorKey::MissingItem, sev).msg(msg).info(info).loc(name).push();
        }
        return Some(ModifKinds::State);
    }

    // state_$PopType$_consumption_multiplier_add
    // state_$PopType$_dependent_wage_mult
    // state_$PopType$_internal_migration_disallowed_bool
    // state_$PopType$_investment_pool_contribution_add
    // state_$PopType$_investment_pool_efficiency_mult
    // state_$PopType$_mass_migration_disallowed_bool
    // state_$PopType$_mortality_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("state_") {
        for &sfx in &[
            "_consumption_multiplier_add",
            "_dependent_wage_mult",
            "_internal_migration_disallowed_bool",
            "_investment_pool_contribution_add",
            "_investment_pool_efficiency_mult",
            "_mass_migration_disallowed_bool",
            "_mortality_mult",
        ] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::PopType, &part, name, data, warn);
                return Some(ModifKinds::State);
            }
        }
    }

    // state_pop_support_$PoliticalMovement$_add
    // state_pop_support_$PoliticalMovement$_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("state_pop_support_") {
        for &sfx in &["_add", "_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                if data.item_exists_lc(Item::LawType, &part) {
                    if let Some(sev) = warn {
                        let msg = "support for law types has been replaced by support for political movements";
                        report(ErrorKey::Removed, sev).msg(msg).loc(name).push();
                    }
                } else {
                    maybe_warn(Item::PoliticalMovement, &part, name, data, warn);
                }
                return Some(ModifKinds::State);
            }
        }
    }

    // state_sell_orders_$Goods$_add
    if let Some(part) = name_lc.strip_prefix_unchecked("state_sell_orders_")
        && let Some(part) = part.strip_suffix_unchecked("_add")
    {
        maybe_warn(Item::Goods, &part, name, data, warn);
        return Some(ModifKinds::State);
    }
    // state_buy_orders_$Goods$_add
    if let Some(part) = name_lc.strip_prefix_unchecked("state_buy_orders_")
        && let Some(part) = part.strip_suffix_unchecked("_add")
    {
        maybe_warn(Item::Goods, &part, name, data, warn);
        return Some(ModifKinds::State);
    }

    // state_infrastructure_from_$Goods$_consumption_add
    if let Some(part) = name_lc.strip_prefix_unchecked("state_infrastructure_from_")
        && let Some(part) = part.strip_suffix_unchecked("_consumption_add")
    {
        maybe_warn(Item::Goods, &part, name, data, warn);
        return Some(ModifKinds::State);
    }

    // state_$Building$_max_level_add
    if let Some(part) = name_lc.strip_prefix_unchecked("state_")
        && let Some(part) = part.strip_suffix_unchecked("_max_level_add")
    {
        maybe_warn(Item::BuildingType, &part, name, data, warn);

        if let Some(sev) = warn
            && data.item_exists(Item::BuildingType, part.as_str())
            && !data.item_has_property(Item::BuildingType, part.as_str(), "max_level")
        {
            let msg = format!("building {part} does not have `has_max_level = yes`");
            let info = format!("so the modifier {name} will have no effect");
            report(ErrorKey::MissingItem, sev).strong().msg(msg).info(info).loc(name).push();
        }
        return Some(ModifKinds::State);
    }

    // state_harvest_condition_$HarvestConditionType$_duration_mult
    // state_harvest_condition_$HarvestConditionType$_impact_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("state_harvest_condition_") {
        for &sfx in &["_duration_mult", "_impact_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::HarvestConditionType, &part, name, data, warn);
                return Some(ModifKinds::State);
            }
        }
    }

    // state_loyalism_increases_$AcceptanceStatus$_mult
    // state_radicalism_increases_$AcceptanceStatus$_mult
    for &pfx in &["state_loyalism_increases_", "state_radicalism_increases_"] {
        if let Some(part) = name_lc.strip_prefix_unchecked(pfx)
            && let Some(part) = part.strip_suffix_unchecked("_mult")
        {
            maybe_warn(Item::AcceptanceStatus, &part, name, data, warn);
            return Some(ModifKinds::State);
        }
    }

    // unit_defense_$TerrainKey$_add
    // unit_defense_$TerrainKey$_mult
    // unit_offense_$TerrainKey$_mult
    // unit_offense_$TerrainKey$_mult
    for &pfx in &["unit_defense_", "unit_offense_"] {
        if let Some(part) = name_lc.strip_prefix_unchecked(pfx) {
            for &sfx in &["_add", "_mult"] {
                if let Some(part) = part.strip_suffix_unchecked(sfx) {
                    maybe_warn(Item::TerrainKey, &part, name, data, warn);
                    return Some(ModifKinds::UnitCombat);
                }
            }
        }
    }

    // unit_$CombatUnit$_offense_mult
    // unit_$CombatUnit$_offense_add
    if let Some(part) = name_lc.strip_prefix_unchecked("unit_") {
        for &sfx in &["_offense_add", "_offense_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::CombatUnit, &part, name, data, warn);
                return Some(ModifKinds::UnitCombat);
            }
        }
    }

    // power_bloc_invite_acceptance_$CountryRank$_add
    if let Some(part) = name_lc.strip_prefix_unchecked("power_bloc_invite_acceptance_")
        && let Some(part) = part.strip_suffix_unchecked("_add")
    {
        maybe_warn(Item::CountryRank, &part, name, data, warn);
        return Some(ModifKinds::PowerBloc);
    }

    // power_bloc_mandate_progress_per_$CountryRank$_member_add
    // power_bloc_mandate_progress_per_$CountryRank$_member_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("power_bloc_mandate_progress_per_") {
        for &sfx in &["_member_add", "_member_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::CountryRank, &part, name, data, warn);
                return Some(ModifKinds::PowerBloc);
            }
        }
    }

    // country_$ShipGroup$_construction_efficiency_add
    // country_$ShipType$_construction_efficiency_add
    if let Some(part) = name_lc.strip_prefix_unchecked("country_")
        && let Some(part) = part.strip_suffix_unchecked("_construction_efficiency_add")
    {
        if let Some(sev) = warn
            && !data.item_exists_lc(Item::ShipGroup, &part)
            && !data.item_exists_lc(Item::ShipType, &part)
        {
            let msg = format!("{part} not found as ship type or ship group");
            let info = format!("so the modifier {name} will have no effect");
            report(ErrorKey::MissingItem, sev).msg(msg).info(info).loc(name).push();
        }
        return Some(ModifKinds::Country);
    }

    // country_$ShipGroup$_construction_progress_max_add
    // country_$ShipGroup$_construction_progress_max_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("country_") {
        for &sfx in &["_construction_progress_max_add", "_construction_progress_max_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::ShipGroup, &part, name, data, warn);
                return Some(ModifKinds::Country);
            }
        }
    }

    // ship_battle_against_$ShipType$_accuracy_add
    // ship_battle_against_$ShipType$_accuracy_mult
    // ship_battle_against_$ShipType$_hull_damage_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("ship_battle_against_") {
        for &sfx in
            &["_accuracy_add", "_accuracy_mult", "_hull_damage_mult", "_supply_capacity_mult"]
        {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::ShipType, &part, name, data, warn);
                return Some(ModifKinds::Ship);
            }
        }
    }

    // ship_$ShipType$_hull_damage_mult
    // ship_$ShipType$_supply_capacity_mult
    if let Some(part) = name_lc.strip_prefix_unchecked("ship_") {
        for &sfx in &["_hull_damage_mult", "_supply_capacity_mult"] {
            if let Some(part) = part.strip_suffix_unchecked(sfx) {
                maybe_warn(Item::ShipType, &part, name, data, warn);
                return Some(ModifKinds::Ship);
            }
        }
    }

    // TODO: modifiers from terrain labels

    None
}

fn maybe_warn(itype: Item, s: &Lowercase, name: &Token, data: &Everything, warn: Option<Severity>) {
    if let Some(sev) = warn
        && !data.item_exists_lc(itype, s)
    {
        let msg = format!("could not find {itype} {s}");
        let info = format!("so the modifier {name} will have no effect");
        report(ErrorKey::MissingItem, sev).strong().msg(msg).info(info).loc(name).push();
    }
}

pub fn maybe_warn_modifiable_capitalization(name: &Token) {
    if !name.is_lowercase() {
        untidy(ErrorKey::DefinitionName)
            .msg("item name contains capital letters, but modifier type definition names must be lowercase")
            .info("so dynamic modifiers for this item will not be available")
            .loc(name)
            .push();
    }
}

/// Return the modifier localization keys.
/// It's usually just the name, but there are known exceptions.
pub fn modif_loc_vic3(name: &Token, data: &Everything) -> (Cow<'static, str>, Cow<'static, str>) {
    let name_lc = Lowercase::new(name.as_str());

    if MODIF_MAP.contains_key(&name_lc) {
        let desc_loc = format!("{name_lc}_desc");
        return (name_lc.into_cow(), Cow::Owned(desc_loc));
    }

    if let Some(part) = name_lc.strip_prefix_unchecked("state_")
        && let Some(part) = part.strip_suffix_unchecked("_standard_of_living_add")
    {
        if data.item_exists_lc(Item::Religion, &part) {
            return (
                Cow::Borrowed("STATE_RELIGION_SOL_MODIFIER"),
                Cow::Borrowed("STATE_RELIGION_SOL_MODIFIER_DESC"),
            );
        } else if data.item_exists_lc(Item::Culture, &part) {
            return (
                Cow::Borrowed("STATE_CULTURE_SOL_MODIFIER"),
                Cow::Borrowed("STATE_CULTURE_SOL_MODIFIER_DESC"),
            );
        }
        // We need some kind of default for missing items, and cultures are more common.
        return (
            Cow::Borrowed("STATE_RELIGION_SOL_MODIFIER"),
            Cow::Borrowed("STATE_RELIGION_SOL_MODIFIER_DESC"),
        );
    }

    if let Some(part) = name_lc.strip_prefix_unchecked("country_fervor_target_")
        && part.strip_suffix_unchecked("_add").is_some()
    {
        return (
            Cow::Borrowed("COUNTRY_FERVOR_TARGET_CULTURE_MODIFIER"),
            Cow::Borrowed("COUNTRY_FERVOR_TARGET_CULTURE_MODIFIER_DESC"),
        );
    }

    if let Some(part) = name_lc.strip_prefix_unchecked("country_")
        && part.strip_suffix_unchecked("_cultural_acceptance_add").is_some()
    {
        return (
            Cow::Borrowed("COUNTRY_CULTURE_CULTURAL_ACCEPTANCE_MODIFIER"),
            Cow::Borrowed("COUNTRY_CULTURE_CULTURAL_ACCEPTANCE_MODIFIER_DESC"),
        );
    }

    // TODO: should the loca key be lowercased?
    let desc_loc = format!("{name}_desc");
    (Cow::Borrowed(name.as_str()), Cow::Owned(desc_loc))
}

const MODIF_PREFIX_TABLE: [(&str, ModifKinds); 13] = [
    ("character_", ModifKinds::Character),
    ("country_", ModifKinds::Country),
    ("state_", ModifKinds::State),
    ("unit_", ModifKinds::Unit),
    ("battle_", ModifKinds::Battle),
    ("building_", ModifKinds::Building),
    ("interest_group_", ModifKinds::InterestGroup),
    ("market_", ModifKinds::Market),
    ("political_movement_", ModifKinds::PoliticalMovement),
    ("tax_", ModifKinds::Tax),
    ("goods_", ModifKinds::Goods),
    ("military_formation_", ModifKinds::MilitaryFormation),
    ("power_bloc_", ModifKinds::PowerBloc),
];

static MODIF_MAP: LazyLock<TigerHashMap<Lowercase<'static>, ModifKinds>> = LazyLock::new(|| {
    let mut hash = TigerHashMap::default();
    for (s, kind) in MODIF_TABLE.iter().copied() {
        hash.insert(Lowercase::new_unchecked(s), kind);
    }
    hash
});

/// LAST UPDATED VIC3 VERSION 1.15.3
/// See `modifiers.log` from the game data dumps.
/// A `modif` is my name for the things that modifiers modify.
const MODIF_TABLE: &[(&str, ModifKinds)] = &[
    ("battle_casualties_mult", ModifKinds::Battle),
    ("battle_combat_width_mult", ModifKinds::Battle),
    ("battle_defense_owned_province_mult", ModifKinds::Battle),
    ("battle_offense_owned_province_mult", ModifKinds::Battle),
    ("battle_total_combat_width_mult", ModifKinds::Battle),
    ("building_cash_reserves_mult", ModifKinds::Building),
    ("building_company_government_dividends_add", ModifKinds::Building),
    ("building_company_worker_dividends_add", ModifKinds::Building),
    ("building_economy_of_scale_level_cap_add", ModifKinds::Building),
    ("building_goods_input_mult", ModifKinds::Building),
    ("building_job_attractiveness_mult", ModifKinds::Building),
    ("building_level_bureaucracy_cost_add", ModifKinds::Building),
    ("building_minimum_incorporated_subsistence_employment_add", ModifKinds::Building),
    ("building_minimum_wage_mult", ModifKinds::Building),
    ("building_mobilization_cost_mult", ModifKinds::Building),
    ("building_nationalization_cost_mult", ModifKinds::Building),
    ("building_nationalization_investment_return_add", ModifKinds::Building),
    ("building_nationalization_radicals_mult", ModifKinds::Building),
    ("building_naval_administration_hiring_rate_mult", ModifKinds::Building),
    ("building_naval_administration_training_rate_add", ModifKinds::Building),
    ("building_naval_administration_training_rate_mult", ModifKinds::Building),
    ("building_self_investment_chance_add", ModifKinds::Building),
    ("building_subsistence_output_add", ModifKinds::Building),
    ("building_subsistence_output_mult", ModifKinds::Building),
    ("building_throughput_add", ModifKinds::Building),
    ("building_training_rate_add", ModifKinds::Building),
    ("building_training_rate_mult", ModifKinds::Building),
    ("building_unincorporated_subsistence_output_mult", ModifKinds::Building),
    ("building_unincorporated_throughput_add", ModifKinds::Building),
    ("building_working_conditions_mult", ModifKinds::Building),
    // Character modifiers flow to military formation and character from other scopes
    // They do *not* flow between characters and military formations
    // The kind is set based on which scope actually applies an effect
    ("character_advancement_speed_add", ModifKinds::Character),
    ("character_advancement_speed_mult", ModifKinds::Character),
    ("character_blockade_mult", ModifKinds::Character),
    ("character_command_limit_add", ModifKinds::Character),
    ("character_command_limit_mult", ModifKinds::Character),
    ("character_commander_loyalty_add", ModifKinds::Character),
    ("character_convoy_protection_mult", ModifKinds::Character),
    ("character_convoy_raiding_mult", ModifKinds::Character),
    ("character_coup_strength_add", ModifKinds::Character),
    ("character_coup_strength_mult", ModifKinds::Character),
    ("character_expedition_events_explorer_mult", ModifKinds::Character),
    ("character_health_add", ModifKinds::Character),
    ("character_interception_add", ModifKinds::Character),
    ("character_loyalty_add", ModifKinds::Character),
    ("character_loyalty_mult", ModifKinds::Character),
    ("character_max_offensive_battles_add", ModifKinds::Character),
    ("character_naval_mission_area_add", ModifKinds::Character),
    ("character_piracy_goods_capacity_mult", ModifKinds::Character),
    ("character_popularity_add", ModifKinds::Character),
    ("character_prominence_add", ModifKinds::Character),
    ("character_raid_supply_add", ModifKinds::Character),
    ("country_acceptance_homeland_add", ModifKinds::Country),
    ("country_acceptance_no_shared_heritage_trait_add", ModifKinds::Country),
    ("country_acceptance_no_shared_language_trait_add", ModifKinds::Country),
    ("country_acceptance_no_shared_religious_trait_add", ModifKinds::Country),
    ("country_acceptance_no_shared_tradition_trait_add", ModifKinds::Country),
    ("country_acceptance_not_homeland_add", ModifKinds::Country),
    ("country_acceptance_primary_culture_add", ModifKinds::Country),
    ("country_acceptance_shared_heritage_trait_add", ModifKinds::Country),
    ("country_acceptance_shared_heritage_trait_group_add", ModifKinds::Country),
    ("country_acceptance_shared_language_trait_add", ModifKinds::Country),
    ("country_acceptance_shared_language_trait_group_add", ModifKinds::Country),
    ("country_acceptance_shared_religious_trait_add", ModifKinds::Country),
    ("country_acceptance_shared_religious_trait_group_add", ModifKinds::Country),
    ("country_acceptance_shared_tradition_trait_add", ModifKinds::Country),
    ("country_acceptance_state_religion_add", ModifKinds::Country),
    ("country_admiral_rank_impact_mult", ModifKinds::Country),
    ("country_agitator_slots_add", ModifKinds::Country),
    ("country_ahead_of_time_research_penalty_mult", ModifKinds::Country),
    ("country_all_buildings_protected_bool", ModifKinds::Country),
    ("country_allow_enacting_decrees_in_subject_bool", ModifKinds::Country),
    ("country_allow_multiple_alliances_bool", ModifKinds::Country),
    ("country_amenability_add", ModifKinds::Country),
    ("country_assimilation_delta_threshold_add", ModifKinds::Country),
    ("country_authority_add", ModifKinds::Country),
    ("country_authority_cost_add", ModifKinds::Country),
    ("country_authority_mult", ModifKinds::Country),
    ("country_authority_per_subject_add", ModifKinds::Country),
    ("country_ban_slavery_no_infamy_bool", ModifKinds::Country),
    ("country_block_government_reform_bool", ModifKinds::Country),
    ("country_bolster_attraction_factor", ModifKinds::Country),
    ("country_bolster_cost_mult", ModifKinds::Country),
    ("country_bureaucracy_add", ModifKinds::Country),
    ("country_bureaucracy_cost_add", ModifKinds::Country),
    ("country_bureaucracy_investment_cost_factor_mult", ModifKinds::Country),
    ("country_bureaucracy_mult", ModifKinds::Country),
    ("country_can_conscript_protected_subsistence_employment_bool", ModifKinds::Country),
    ("country_can_form_construction_company_bool", ModifKinds::Country),
    ("country_can_found_cossack_host_bool", ModifKinds::Country),
    ("country_can_only_conscript_peasants_bool", ModifKinds::Country),
    ("country_cannot_be_subjugated_bool", ModifKinds::Country),
    ("country_cannot_be_target_for_law_imposition_bool", ModifKinds::Country),
    ("country_cannot_cancel_law_enactment_bool", ModifKinds::Country),
    ("country_cannot_decrease_autonomy_bool", ModifKinds::Country),
    ("country_cannot_enact_laws_bool", ModifKinds::Country),
    ("country_cannot_join_power_bloc_bool", ModifKinds::Country),
    ("country_cannot_start_law_enactment_bool", ModifKinds::Country),
    ("country_company_construction_efficiency_bonus_add", ModifKinds::Country),
    ("country_company_throughput_bonus_add", ModifKinds::Country),
    ("country_construction_add", ModifKinds::Country),
    ("country_construction_goods_cost_mult", ModifKinds::Country),
    ("country_consumption_tax_cost_mult", ModifKinds::Country),
    ("country_conversion_delta_threshold_add", ModifKinds::Country),
    ("country_coup_resistance_add", ModifKinds::Country),
    ("country_coup_resistance_mult", ModifKinds::Country),
    ("country_damage_relations_speed_mult", ModifKinds::Country),
    ("country_diplomatic_play_maneuvers_add", ModifKinds::Country),
    ("country_diplomatic_play_maneuvers_mult", ModifKinds::Country),
    ("country_diplomatic_reputation_add", ModifKinds::Country),
    ("country_disable_investment_pool_bool", ModifKinds::Country),
    ("country_disable_nationalization_bool", ModifKinds::Country),
    ("country_disable_nationalization_without_compensation_bool", ModifKinds::Country),
    ("country_disable_non_company_privatization_bool", ModifKinds::Country),
    ("country_disallow_aggressive_plays_bool", ModifKinds::Country),
    ("country_disallow_agitator_invites_bool", ModifKinds::Country),
    ("country_disallow_army_creation_bool", ModifKinds::Country),
    ("country_disallow_military_ship_construction_bool", ModifKinds::Country),
    ("country_disallow_trade_bool", ModifKinds::Country),
    ("country_disallow_trade_outside_canton_bool", ModifKinds::Country),
    ("country_disallow_trade_outside_kyushu_bool", ModifKinds::Country),
    ("country_economic_dependence_on_overlord_add", ModifKinds::Country),
    ("country_education_fervor_add", ModifKinds::Country),
    ("country_electoral_confidence_impact_mult", ModifKinds::Country),
    ("country_electoral_confidence_over_time", ModifKinds::Country),
    ("country_expedition_events_explorer_mult", ModifKinds::Country),
    ("country_expenses_add", ModifKinds::Country),
    ("country_financial_districts_buy_farms_likelihood", ModifKinds::Country),
    ("country_flagship_interest_gain_mult", ModifKinds::Country),
    ("country_frankenstein_company_bool", ModifKinds::Country),
    ("country_free_charters_add", ModifKinds::Country),
    ("country_forbid_electoral_fraud_bool", ModifKinds::Country),
    ("country_forbid_monopoly_bool", ModifKinds::Country),
    ("country_force_privatization_bool", ModifKinds::Country),
    ("country_foreign_collectivization_bool", ModifKinds::Country),
    ("country_general_rank_impact_mult", ModifKinds::Country),
    ("country_gold_reserve_limit_mult", ModifKinds::Country),
    ("country_government_buildings_protected_bool", ModifKinds::Country),
    ("country_government_dividends_efficiency_add", ModifKinds::Country),
    ("country_government_dividends_reinvestment_add", ModifKinds::Country),
    ("country_government_dividends_waste_add", ModifKinds::Country),
    ("country_government_wages_mult", ModifKinds::Country),
    ("country_higher_diplomatic_acceptance_same_religion_bool", ModifKinds::Country),
    ("country_higher_leverage_from_economic_dependence_bool", ModifKinds::Country),
    ("country_homeland_infamy_reduction_bool", ModifKinds::Country),
    ("country_improve_relations_speed_mult", ModifKinds::Country),
    ("country_infamy_decay_mult", ModifKinds::Country),
    ("country_infamy_generation_mult", ModifKinds::Country),
    ("country_infamy_generation_against_unrecognized_mult", ModifKinds::Country),
    ("country_influence_add", ModifKinds::Country),
    ("country_influence_cost_add", ModifKinds::Country),
    ("country_influence_mult", ModifKinds::Country),
    ("country_initiator_war_goal_maneuver_cost_mult", ModifKinds::Country),
    ("country_institution_size_change_speed_mult", ModifKinds::Country),
    ("country_je_korea_action_cost", ModifKinds::Country),
    ("country_join_power_bloc_member_in_defensive_plays_bool", ModifKinds::Country),
    ("country_join_power_bloc_member_in_plays_bool", ModifKinds::Country),
    ("country_law_enactment_imposition_success_add", ModifKinds::Country),
    ("country_law_enactment_max_setbacks_add", ModifKinds::Country),
    ("country_law_enactment_speed_mult", ModifKinds::Country),
    ("country_law_enactment_stall_add", ModifKinds::Country),
    ("country_law_enactment_stall_mult", ModifKinds::Country),
    ("country_law_enactment_success_add", ModifKinds::Country),
    ("country_leader_has_law_enactment_success_mult", ModifKinds::Country),
    ("country_legitimacy_base_add", ModifKinds::Country),
    ("country_legitimacy_govt_leader_clout_add", ModifKinds::Country),
    ("country_legitimacy_govt_size_add", ModifKinds::Country),
    ("country_legitimacy_govt_total_clout_add", ModifKinds::Country),
    ("country_legitimacy_govt_total_votes_add", ModifKinds::Country),
    ("country_legitimacy_headofstate_add", ModifKinds::Country),
    ("country_legitimacy_ideological_incoherence_mult", ModifKinds::Country),
    ("country_legitimacy_min_add", ModifKinds::Country),
    ("country_leverage_generation_add", ModifKinds::Country),
    ("country_leverage_generation_mult", ModifKinds::Country),
    ("country_leverage_resistance_add", ModifKinds::Country),
    ("country_leverage_resistance_mult", ModifKinds::Country),
    ("country_liberate_without_secession_movement_bool", ModifKinds::Country),
    ("country_liberty_desire_add", ModifKinds::Country),
    ("country_liberty_desire_decrease_mult", ModifKinds::Country),
    ("country_liberty_desire_increase_mult", ModifKinds::Country),
    ("country_liberty_desire_of_subjects_add", ModifKinds::Country),
    ("country_limit_officers_qualifications_to_upper_strata", ModifKinds::Country),
    ("country_loan_interest_rate_add", ModifKinds::Country),
    ("country_loan_interest_rate_mult", ModifKinds::Country),
    ("country_lobby_leverage_generation_mult", ModifKinds::Country),
    ("country_lobby_support", ModifKinds::Country),
    ("country_loyalists_from_legitimacy_mult", ModifKinds::Country),
    ("country_mass_migration_attraction_mult", ModifKinds::Country),
    ("country_max_companies_add", ModifKinds::Country),
    ("country_max_unassigned_admirals_add", ModifKinds::Country),
    ("country_max_unassigned_generals_add", ModifKinds::Country),
    ("country_max_weekly_construction_progress_add", ModifKinds::Country),
    ("country_migration_restrictiveness_add", ModifKinds::Country),
    ("country_military_goods_cost_mult", ModifKinds::Country),
    ("country_military_tech_research_speed_mult", ModifKinds::Country),
    ("country_military_tech_spread_mult", ModifKinds::Country),
    ("country_military_wages_mult", ModifKinds::Country),
    ("country_min_cultural_acceptance_add", ModifKinds::Country),
    ("country_minting_add", ModifKinds::Country),
    ("country_minting_mult", ModifKinds::Country),
    ("country_must_have_movement_to_enact_laws_bool", ModifKinds::Country),
    ("country_nationalization_cost_non_members_mult", ModifKinds::Country),
    ("country_navy_goods_cost_mult", ModifKinds::Country),
    ("country_no_advantage_loss_from_lack_of_interest_bool", ModifKinds::Country),
    ("country_non_state_religion_wages_mult", ModifKinds::Country),
    ("country_opposition_ig_approval_add", ModifKinds::Country),
    ("country_other_country_socialist_economy_hostility_impact_add", ModifKinds::Country),
    ("country_other_country_socialist_economy_hostility_impact_mult", ModifKinds::Country),
    ("country_other_country_socialist_government_hostility_impact_add", ModifKinds::Country),
    ("country_other_country_socialist_government_hostility_impact_mult", ModifKinds::Country),
    ("country_overlord_income_transfer_mult", ModifKinds::Country),
    ("country_overlord_law_enactment_success_add", ModifKinds::Country),
    ("country_pact_leverage_generation_add", ModifKinds::Country),
    ("country_pact_leverage_generation_mult", ModifKinds::Country),
    ("country_party_whip_impact_add", ModifKinds::Country),
    ("country_piracy_income_add", ModifKinds::Country),
    ("country_port_connection_cost_mult", ModifKinds::Country),
    ("country_power_bloc_formation_mandates_add", ModifKinds::Country),
    ("country_prestige_add", ModifKinds::Country),
    ("country_prestige_from_army_power_projection_mult", ModifKinds::Country),
    ("country_prestige_from_navy_power_projection_mult", ModifKinds::Country),
    ("country_prestige_mult", ModifKinds::Country),
    ("country_primary_culture_fervor_from_laws_add", ModifKinds::Country),
    ("country_private_construction_allocation_mult", ModifKinds::Country),
    ("country_production_tech_research_speed_mult", ModifKinds::Country),
    ("country_production_tech_spread_mult", ModifKinds::Country),
    ("country_radicals_from_conquest_mult", ModifKinds::Country),
    ("country_radicals_from_legitimacy_mult", ModifKinds::Country),
    ("country_reduced_liberty_desire_same_religion_bool", ModifKinds::Country),
    ("country_reform_or_revolution_reform_bonus_add", ModifKinds::Country),
    ("country_reform_or_revolution_revolution_bonus_add", ModifKinds::Country),
    ("country_resource_depletion_chance_mult", ModifKinds::Country),
    ("country_resource_discovery_chance_mult", ModifKinds::Country),
    ("country_revolution_clock_time_add", ModifKinds::Country),
    ("country_revolution_progress_add", ModifKinds::Country),
    ("country_revolution_progress_mult", ModifKinds::Country),
    ("country_rlit_censorship_severity_add", ModifKinds::Country),
    ("country_rlit_cultural_prestige_add", ModifKinds::Country),
    ("country_rlit_intellectual_freedom_add", ModifKinds::Country),
    ("country_sailors_max_add", ModifKinds::Country),
    ("country_secession_clock_time_add", ModifKinds::Country),
    ("country_secession_progress_add", ModifKinds::Country),
    ("country_secession_progress_mult", ModifKinds::Country),
    ("country_shared_language_infamy_reduction_bool", ModifKinds::Country),
    ("country_ship_construction_add", ModifKinds::Country),
    ("country_ship_construction_efficiency_add", ModifKinds::Country),
    ("country_ship_construction_goods_cost_mult", ModifKinds::Country),
    ("country_ship_construction_progress_max_add", ModifKinds::Country),
    ("country_ship_crew_starting_veterancy_experience_add", ModifKinds::Country),
    ("country_ship_crew_starting_veterancy_experience_mult", ModifKinds::Country),
    ("country_society_tech_research_speed_mult", ModifKinds::Country),
    ("country_society_tech_spread_mult", ModifKinds::Country),
    ("country_state_religion_wages_mult", ModifKinds::Country),
    ("country_subject_income_transfer_heathen_mult", ModifKinds::Country),
    ("country_subject_income_transfer_mult", ModifKinds::Country),
    ("country_supply_ship_construction_progress_max_add", ModifKinds::Country),
    ("country_supply_ship_construction_progress_max_mult", ModifKinds::Country),
    ("country_supply_ship_construction_ratio_add", ModifKinds::Country),
    ("country_support_independence_weekly_liberty_desire_add", ModifKinds::Country),
    ("country_support_separatism_resistance_mult", ModifKinds::Country),
    ("country_support_separatism_strength_mult", ModifKinds::Country),
    ("country_suppression_attraction_factor", ModifKinds::Country),
    ("country_suppression_cost_mult", ModifKinds::Country),
    ("country_tax_income_add", ModifKinds::Country),
    ("country_tech_group_research_speed_mult", ModifKinds::Country),
    ("country_tech_research_speed_mult", ModifKinds::Country),
    ("country_tech_spread_add", ModifKinds::Country),
    ("country_tech_spread_mult", ModifKinds::Country),
    ("country_tension_decay_mult", ModifKinds::Country),
    ("country_treaty_leverage_generation_add", ModifKinds::Country),
    ("country_treaty_leverage_generation_mult", ModifKinds::Country),
    ("country_two_spains_conservative_drift_add", ModifKinds::Country),
    ("country_two_spains_liberal_drift_add", ModifKinds::Country),
    ("country_voting_power_base_add", ModifKinds::Country),
    ("country_voting_power_from_literacy_add", ModifKinds::Country),
    ("country_voting_power_mult", ModifKinds::Country),
    ("country_voting_power_wealth_threshold_add", ModifKinds::Country),
    ("country_war_support_battles_decrease_mult", ModifKinds::Country),
    ("country_war_support_battles_increase_mult", ModifKinds::Country),
    ("country_war_support_casualties_mult", ModifKinds::Country),
    ("country_weekly_innovation_add", ModifKinds::Country),
    ("country_weekly_innovation_max_add", ModifKinds::Country),
    ("country_weekly_innovation_mult", ModifKinds::Country),
    ("country_yankee_and_dixie_cultures_obsessed_with_guns", ModifKinds::Country),
    ("interest_group_amenability_add", ModifKinds::InterestGroup),
    ("interest_group_approval_add", ModifKinds::InterestGroup),
    ("interest_group_in_government_approval_add", ModifKinds::InterestGroup),
    ("interest_group_in_government_attraction_mult", ModifKinds::InterestGroup),
    ("interest_group_in_opposition_agitator_popularity_add", ModifKinds::InterestGroup),
    ("interest_group_in_opposition_approval_add", ModifKinds::InterestGroup),
    ("interest_group_pol_str_factor", ModifKinds::InterestGroup),
    ("interest_group_pol_str_mult", ModifKinds::InterestGroup),
    ("interest_group_pop_attraction_mult", ModifKinds::InterestGroup),
    ("military_formation_army_movement_speed_add", ModifKinds::MilitaryFormation),
    ("military_formation_army_movement_speed_mult", ModifKinds::MilitaryFormation),
    ("military_formation_attrition_risk_add", ModifKinds::MilitaryFormation),
    ("military_formation_attrition_risk_mult", ModifKinds::MilitaryFormation),
    ("military_formation_fleet_movement_speed_add", ModifKinds::MilitaryFormation),
    ("military_formation_fleet_movement_speed_mult", ModifKinds::MilitaryFormation),
    ("military_formation_interest_gain_mult", ModifKinds::MilitaryFormation),
    ("military_formation_mobilization_speed_add", ModifKinds::MilitaryFormation),
    ("military_formation_mobilization_speed_mult", ModifKinds::MilitaryFormation),
    ("military_formation_organization_gain_add", ModifKinds::MilitaryFormation),
    ("military_formation_organization_gain_mult", ModifKinds::MilitaryFormation),
    ("political_movement_activism_growth_mult", ModifKinds::PoliticalMovement),
    ("political_movement_character_attraction_mult", ModifKinds::PoliticalMovement),
    ("political_movement_pop_attraction_mult", ModifKinds::PoliticalMovement),
    ("political_movement_radicalism_add", ModifKinds::PoliticalMovement),
    ("political_movement_radicalism_from_enactment_approval_mult", ModifKinds::PoliticalMovement),
    (
        "political_movement_radicalism_from_enactment_disapproval_mult",
        ModifKinds::PoliticalMovement,
    ),
    ("power_bloc_allow_foreign_investment_lower_rank_bool", ModifKinds::PowerBloc),
    ("power_bloc_allow_port_access_bool", ModifKinds::PowerBloc),
    ("power_bloc_allow_wider_migration_area_bool", ModifKinds::PowerBloc),
    ("power_bloc_cohesion_add", ModifKinds::PowerBloc),
    ("power_bloc_cohesion_mult", ModifKinds::PowerBloc),
    ("power_bloc_cohesion_per_member_add", ModifKinds::PowerBloc),
    ("power_bloc_customs_union_bool", ModifKinds::PowerBloc),
    ("power_bloc_disallow_embargo_bool", ModifKinds::PowerBloc),
    ("power_bloc_disallow_war_bool", ModifKinds::PowerBloc),
    ("power_bloc_income_transfer_to_leader_factor", ModifKinds::PowerBloc),
    ("power_bloc_invite_acceptance_add", ModifKinds::PowerBloc),
    ("power_bloc_leader_can_add_wargoal_bool", ModifKinds::PowerBloc),
    ("power_bloc_leader_can_force_state_religion_bool", ModifKinds::PowerBloc),
    ("power_bloc_leader_can_make_subjects_bool", ModifKinds::PowerBloc),
    ("power_bloc_leader_can_regime_change_bool", ModifKinds::PowerBloc),
    ("power_bloc_leader_can_spread_culture_to_pb_bool", ModifKinds::PowerBloc),
    ("power_bloc_leverage_generation_mult", ModifKinds::PowerBloc),
    ("power_bloc_mandate_progress_mult", ModifKinds::PowerBloc),
    ("power_bloc_target_sway_cost_mult", ModifKinds::PowerBloc),
    ("power_bloc_trade_advantage_add", ModifKinds::PowerBloc),
    ("ship_accuracy_add", ModifKinds::Ship),
    ("ship_accuracy_mult", ModifKinds::Ship),
    ("ship_armor_add", ModifKinds::Ship),
    ("ship_armor_mult", ModifKinds::Ship),
    ("ship_battle_condition_accuracy_penalty_mult", ModifKinds::Ship),
    ("ship_blockade_strength_add", ModifKinds::Ship),
    ("ship_blockade_strength_mult", ModifKinds::Ship),
    ("ship_carrying_capacity_add", ModifKinds::Ship),
    ("ship_carrying_capacity_mult", ModifKinds::Ship),
    ("ship_construction_progress_max_add", ModifKinds::Ship),
    ("ship_construction_progress_max_mult", ModifKinds::Ship),
    ("ship_crew_damage_add", ModifKinds::Ship),
    ("ship_crew_damage_mult", ModifKinds::Ship),
    ("ship_crew_experience_gain_add", ModifKinds::Ship),
    ("ship_crew_experience_gain_mult", ModifKinds::Ship),
    ("ship_crew_max_add", ModifKinds::Ship),
    ("ship_crew_max_mult", ModifKinds::Ship),
    ("ship_critical_hit_chance_add", ModifKinds::Ship),
    ("ship_critical_hit_chance_mult", ModifKinds::Ship),
    ("ship_critical_hit_multiplier_add", ModifKinds::Ship),
    ("ship_critical_hit_multiplier_mult", ModifKinds::Ship),
    ("ship_detection_add", ModifKinds::Ship),
    ("ship_detection_mult", ModifKinds::Ship),
    ("ship_hit_points_max_add", ModifKinds::Ship),
    ("ship_hit_points_max_mult", ModifKinds::Ship),
    ("ship_hull_damage_add", ModifKinds::Ship),
    ("ship_hull_damage_mult", ModifKinds::Ship),
    ("ship_marine_capacity_add", ModifKinds::Ship),
    ("ship_marine_capacity_mult", ModifKinds::Ship),
    ("ship_max_distance_to_port_add", ModifKinds::Ship),
    ("ship_max_distance_to_port_mult", ModifKinds::Ship),
    ("ship_movement_speed_add", ModifKinds::Ship),
    ("ship_movement_speed_mult", ModifKinds::Ship),
    ("ship_naval_invasion_efficiency_mult", ModifKinds::Ship),
    ("ship_power_projection_add", ModifKinds::Ship),
    ("ship_power_projection_mult", ModifKinds::Ship),
    ("ship_readiness_gain_add", ModifKinds::Ship),
    ("ship_readiness_gain_mult", ModifKinds::Ship),
    ("ship_screening_add", ModifKinds::Ship),
    ("ship_screening_mult", ModifKinds::Ship),
    ("ship_suffered_accuracy_mult", ModifKinds::Ship),
    ("ship_suffered_crew_damage_mult", ModifKinds::Ship),
    ("ship_suffered_crit_chance_mult", ModifKinds::Ship),
    ("ship_suffered_crit_damage_mult", ModifKinds::Ship),
    ("ship_suffered_hull_damage_mult", ModifKinds::Ship),
    ("ship_supply_capacity_add", ModifKinds::Ship),
    ("ship_supply_capacity_mult", ModifKinds::Ship),
    ("ship_supply_efficiency_add", ModifKinds::Ship),
    ("ship_supply_efficiency_mult", ModifKinds::Ship),
    ("ship_visibility_add", ModifKinds::Ship),
    ("ship_visibility_mult", ModifKinds::Ship),
    ("ship_vulnerability_add", ModifKinds::Ship),
    ("ship_vulnerability_mult", ModifKinds::Ship),
    ("state_allow_assimilation_in_homeland_bool", ModifKinds::State),
    ("state_allow_assimilation_without_presence_bool", ModifKinds::State),
    ("state_allow_conversion_without_presence_bool", ModifKinds::State),
    ("state_assimilation_mult", ModifKinds::State),
    ("state_birth_rate_mult", ModifKinds::State),
    ("state_blockade_resistance_add", ModifKinds::State),
    ("state_bureaucracy_population_base_cost_factor_mult", ModifKinds::State),
    ("state_colony_growth_creation_factor", ModifKinds::State),
    ("state_colony_growth_speed_mult", ModifKinds::State),
    ("state_conscription_rate_add", ModifKinds::State),
    ("state_conscription_rate_mult", ModifKinds::State),
    ("state_construction_mult", ModifKinds::State),
    ("state_contiguous_incorporation_speed_mult", ModifKinds::State),
    ("state_control_strait_bool", ModifKinds::State),
    ("state_conversion_mult", ModifKinds::State),
    ("state_decree_cost_mult", ModifKinds::State),
    ("state_dependent_political_participation_add", ModifKinds::State),
    ("state_dependent_wage_add", ModifKinds::State),
    ("state_dependent_wage_mult", ModifKinds::State),
    ("state_devastation_decay_mult", ModifKinds::State),
    ("state_disable_disband_prestige_penalty_bool", ModifKinds::State),
    ("state_disallow_barracks_construction_bool", ModifKinds::State),
    ("state_disallow_incorporation_bool", ModifKinds::State),
    ("state_education_access_add", ModifKinds::State),
    ("state_education_access_wealth_add", ModifKinds::State),
    ("state_expected_sol_from_literacy", ModifKinds::State),
    ("state_expected_sol_mult", ModifKinds::State),
    ("state_export_advantage_mult", ModifKinds::State),
    ("state_free_state_pop_support_movement_anti_slavery_mult", ModifKinds::State),
    ("state_food_security_add", ModifKinds::State),
    ("state_fortification_bombardment_resistance_add", ModifKinds::State),
    ("state_fortification_naval_battle_mult", ModifKinds::State),
    ("state_fortification_naval_invasion_add", ModifKinds::State),
    ("state_import_advantage_mult", ModifKinds::State),
    ("state_incorporation_speed_mult", ModifKinds::State),
    ("state_infrastructure_add", ModifKinds::State),
    ("state_infrastructure_from_automobiles_consumption_add", ModifKinds::State),
    ("state_infrastructure_from_population_add", ModifKinds::State),
    ("state_infrastructure_from_population_max_add", ModifKinds::State),
    ("state_infrastructure_from_population_max_mult", ModifKinds::State),
    ("state_infrastructure_from_population_mult", ModifKinds::State),
    ("state_infrastructure_mult", ModifKinds::State),
    ("state_institution_impact_add", ModifKinds::State),
    ("state_literacy_growth_add", ModifKinds::State),
    ("state_lower_strata_birth_rate_mult", ModifKinds::State),
    ("state_lower_strata_expected_sol_add", ModifKinds::State),
    ("state_lower_strata_standard_of_living_add", ModifKinds::State),
    ("state_loyalists_from_political_movements_mult", ModifKinds::State),
    ("state_max_trade_advantage_from_capacity_add", ModifKinds::State),
    ("state_middle_strata_birth_rate_mult", ModifKinds::State),
    ("state_middle_strata_expected_sol_add", ModifKinds::State),
    ("state_middle_strata_standard_of_living_add", ModifKinds::State),
    ("state_migration_pull_add", ModifKinds::State),
    ("state_migration_pull_mult", ModifKinds::State),
    ("state_migration_pull_unincorporated_mult", ModifKinds::State),
    ("state_migration_quota_mult", ModifKinds::State),
    ("state_market_access_price_impact", ModifKinds::State),
    ("state_minimum_incorporated_subsistence_arable_land_add", ModifKinds::State),
    ("state_mortality_mult", ModifKinds::State),
    ("state_mortality_turmoil_mult", ModifKinds::State),
    ("state_mortality_wealth_mult", ModifKinds::State),
    ("state_non_contiguous_incorporation_speed_mult", ModifKinds::State),
    ("state_non_homeland_colony_growth_speed_mult", ModifKinds::State),
    ("state_non_homeland_mortality_mult", ModifKinds::State),
    ("state_orthodox_lower_strata_conversion_rate_add", ModifKinds::State),
    ("state_peasants_education_access_add", ModifKinds::State),
    ("state_political_strength_from_wealth_mult", ModifKinds::State),
    ("state_political_strength_from_welfare_mult", ModifKinds::State),
    ("state_pollution_generation_add", ModifKinds::State),
    ("state_pollution_reduction_health_mult", ModifKinds::State),
    ("state_pop_pol_str_add", ModifKinds::State),
    ("state_pop_pol_str_mult", ModifKinds::State),
    ("state_pop_qualifications_mult", ModifKinds::State),
    ("state_radicals_and_loyalists_from_sol_change_mult", ModifKinds::State),
    ("state_radicals_from_political_movements_mult", ModifKinds::State),
    ("state_slave_import_mult", ModifKinds::State),
    ("state_standard_of_living_add", ModifKinds::State),
    ("state_subvention_export_add", ModifKinds::State),
    ("state_subvention_import_add", ModifKinds::State),
    ("state_tariff_export_add", ModifKinds::State),
    ("state_tariff_import_add", ModifKinds::State),
    ("state_tax_capacity_add", ModifKinds::State),
    ("state_tax_capacity_mult", ModifKinds::State),
    ("state_tax_collection_mult", ModifKinds::State),
    ("state_tax_waste_add", ModifKinds::State),
    ("state_trade_advantage_from_capacity_add", ModifKinds::State),
    ("state_trade_advantage_mult", ModifKinds::State),
    ("state_trade_advantage_same_religion_add", ModifKinds::State),
    ("state_trade_capacity_add", ModifKinds::State),
    ("state_trade_capacity_mult", ModifKinds::State),
    ("state_trade_center_max_limit_add", ModifKinds::State),
    ("state_trade_quantity_mult", ModifKinds::State),
    ("state_turmoil_effects_mult", ModifKinds::State),
    ("state_unincorporated_starting_wages_mult", ModifKinds::State),
    ("state_upper_strata_birth_rate_mult", ModifKinds::State),
    ("state_upper_strata_expected_sol_add", ModifKinds::State),
    ("state_upper_strata_standard_of_living_add", ModifKinds::State),
    ("state_urbanization_per_level_add", ModifKinds::State),
    ("state_urbanization_per_level_mult", ModifKinds::State),
    ("state_weekly_trades_add", ModifKinds::State),
    ("state_welfare_payments_add", ModifKinds::State),
    ("state_welfare_payments_mult", ModifKinds::State),
    ("state_working_adult_ratio_add", ModifKinds::State),
    ("tax_consumption_add", ModifKinds::Tax),
    ("tax_dividends_add", ModifKinds::Tax),
    ("tax_heathen_add", ModifKinds::Tax),
    ("tax_income_add", ModifKinds::Tax),
    ("tax_land_add", ModifKinds::Tax),
    ("tax_per_capita_add", ModifKinds::Tax),
    // Unit modifiers flow through either Military Formation or Battle.
    // They get to units from either scope, but not all work when applied from Battle.
    // This appears to be based on whether the modifier applies affects to combat
    // (eg. offense, kill rate) or out of combat (eg. advancement speed, convoy raiding).
    //
    // Note that experience gain modifiers work while in combat, but experience is only
    // added on the weekly tick. If the battle starts and ends without crossing into a
    // new week, they won't do anything. This may not match the expected behaviour
    ("unit_army_defense_add", ModifKinds::UnitCombat),
    ("unit_army_defense_mult", ModifKinds::UnitCombat),
    ("unit_army_experience_gain_add", ModifKinds::Unit),
    ("unit_army_experience_gain_mult", ModifKinds::Unit),
    ("unit_army_offense_add", ModifKinds::UnitCombat),
    ("unit_army_offense_mult", ModifKinds::UnitCombat),
    ("unit_defense_add", ModifKinds::UnitCombat),
    ("unit_defense_mult", ModifKinds::UnitCombat),
    ("unit_devastation_mult", ModifKinds::UnitCombat),
    ("unit_experience_gain_add", ModifKinds::Unit),
    ("unit_experience_gain_mult", ModifKinds::Unit),
    ("unit_kill_rate_add", ModifKinds::UnitCombat),
    ("unit_morale_damage_mult", ModifKinds::UnitCombat),
    ("unit_morale_loss_add", ModifKinds::UnitCombat),
    ("unit_morale_loss_mult", ModifKinds::UnitCombat),
    ("unit_morale_recovery_mult", ModifKinds::UnitNonCombat),
    ("unit_naval_invasion_efficiency_mult", ModifKinds::UnitCombat),
    ("unit_occupation_mult", ModifKinds::UnitCombat),
    ("unit_offense_add", ModifKinds::UnitCombat),
    ("unit_offense_mult", ModifKinds::UnitCombat),
    ("unit_provinces_captured_mult", ModifKinds::UnitCombat),
    ("unit_provinces_lost_mult", ModifKinds::UnitCombat),
    ("unit_recovery_rate_add", ModifKinds::UnitCombat),
    ("unit_supply_consumption_mult", ModifKinds::UnitNonCombat), // This one doesn't seem to work in any context
];

pub fn modif_scope_kind(scopes: Scopes) -> ModifKinds {
    let mut kinds = ModifKinds::empty();

    for s in scopes {
        kinds.set(
            // List of scopes from add_modifier supported scopes in script docs
            #[allow(clippy::match_same_arms)]
            match s {
                Scopes::Country => ModifKinds::Country,
                Scopes::Character => ModifKinds::Character,
                Scopes::State => ModifKinds::State,
                Scopes::Building => ModifKinds::Building,
                Scopes::Institution => ModifKinds::Country,
                Scopes::InterestGroup => ModifKinds::InterestGroup,
                Scopes::JournalEntry => ModifKinds::Country,
                Scopes::PoliticalMovement => ModifKinds::PoliticalMovement,
                Scopes::PowerBloc => ModifKinds::PowerBloc,
                _ => ModifKinds::empty(),
            },
            true,
        );
    }
    kinds
}

/// Game internally has a modifier graph which controls how modifiers flow
/// This is a representation of reachability on that graph
pub static MODIF_FLOW_MAP: LazyLock<TigerHashMap<ModifKinds, ModifKinds>> = LazyLock::new(|| {
    let mut map = TigerHashMap::with_capacity(MODIF_FLOW_TABLE.len());
    for (a, b) in MODIF_FLOW_TABLE.iter().copied() {
        map.insert(a, b);
    }
    map
});

/// Oddities:
///  - Charater modifiers placed on countries flow to military formations and do nothing
///  - Interest group strength modifiers flow to all characters. I don't know what the path for that is
const MODIF_FLOW_TABLE: &[(ModifKinds, ModifKinds)] = &[
    (
        // Things don't seem to flow from characters directly
        // rather it's conditional based on where the modifier is being applied
        // with the exception of combat modifiers
        ModifKinds::Character,
        ModifKinds::Character
            .union(ModifKinds::Battle)
            .union(ModifKinds::UnitCombat)
            // Admirals pass ship modifiers on to their ships
            .union(ModifKinds::Ship)
            // Commanders pass military formation modifiers on to their formation
            .union(ModifKinds::MilitaryFormation),
    ),
    (
        ModifKinds::Country,
        ModifKinds::Country
            // Direct nodes
            .union(ModifKinds::State)
            .union(ModifKinds::InterestGroup)
            .union(ModifKinds::MilitaryFormation)
            .union(ModifKinds::PoliticalMovement)
            // From State
            .union(ModifKinds::Building)
            .union(ModifKinds::Battle)
            .union(ModifKinds::Tax)
            // From Building
            .union(ModifKinds::Goods)
            // From MilitaryFormation
            .union(ModifKinds::Unit)
            .union(ModifKinds::Ship),
        // Confirmed, not Characters
    ),
    (
        ModifKinds::State,
        ModifKinds::State
            // Direct nodes
            .union(ModifKinds::Building)
            .union(ModifKinds::Battle)
            .union(ModifKinds::Tax)
            // From Building
            .union(ModifKinds::Goods)
            // From Battle
            .union(ModifKinds::UnitCombat),
        // Confirmed, not interest group
    ),
    (
        ModifKinds::Unit,
        ModifKinds::Unit, // Confirmed, not Goods
    ),
    (
        ModifKinds::Battle,
        ModifKinds::Battle
            // Direct nodes
            .union(ModifKinds::UnitCombat),
    ),
    (
        ModifKinds::Building,
        ModifKinds::Building
            // Direct nodes
            .union(ModifKinds::Goods),
        // Does not flow to Unit, despite usage in vanilla.
    ),
    (ModifKinds::InterestGroup, ModifKinds::InterestGroup),
    (ModifKinds::Market, ModifKinds::Market),
    (ModifKinds::PoliticalMovement, ModifKinds::PoliticalMovement),
    (ModifKinds::Tariff, ModifKinds::Tariff),
    (ModifKinds::Tax, ModifKinds::Tax),
    (ModifKinds::Goods, ModifKinds::Goods),
    (
        ModifKinds::MilitaryFormation,
        ModifKinds::MilitaryFormation
            // Direct nodes
            .union(ModifKinds::Unit)
            .union(ModifKinds::Ship)
            .union(ModifKinds::Character),
        // Confirmed, not Battle
    ),
    (ModifKinds::PowerBloc, ModifKinds::PowerBloc),
];

pub fn modif_flow_suggest(name: &str, kind: ModifKinds) -> Option<&'static str> {
    MODIF_FLOW_SUGGEST
        .get(name)
        .and_then(|&(other, other_kind)| other_kind.intersects(kind).then_some(other))
}

static MODIF_FLOW_SUGGEST: LazyLock<TigerHashMap<&str, (&str, ModifKinds)>> = LazyLock::new(|| {
    let mut map = TigerHashMap::with_capacity(MODIF_FLOW_SUGGEST_TABLE.len() * 2);
    for &(a, b) in MODIF_FLOW_SUGGEST_TABLE {
        map.insert(a, (b, *MODIF_MAP.get(b).unwrap()));
        map.insert(b, (a, *MODIF_MAP.get(a).unwrap()));
    }
    map
});

const MODIF_FLOW_SUGGEST_TABLE: &[(&str, &str)] =
    &[("unit_supply_consumption_mult", "building_mobilization_cost_mult")];

static MODIF_REMOVED_MAP: LazyLock<TigerHashMap<Lowercase<'static>, &'static str>> =
    LazyLock::new(|| {
        let mut hash = TigerHashMap::default();
        for (s, info) in MODIF_REMOVED_TABLE.iter().copied() {
            hash.insert(Lowercase::new_unchecked(s), info);
        }
        hash
    });

const MODIF_REMOVED_TABLE: &[(&str, &str)] = &[
    ("building_input_mult", "replaced in 1.5 with building_goods_input_mult"),
    ("building_throughput_mult", "replaced in 1.5 with building_throughput_add"),
    ("technology_invention_cost_mult", "replaced in 1.4.0 with country_tech_research_speed_mult"),
    (
        "country_production_tech_cost_mult",
        "replaced in 1.4.0 with country_production_tech_research_speed_mult",
    ),
    (
        "country_production_weekly_innovation_mult",
        "replaced in 1.4.0 with country_production_tech_research_speed_mult",
    ),
    (
        "country_military_tech_cost_mult",
        "replaced in 1.4.0 with country_military_tech_research_speed_mult",
    ),
    (
        "country_military_weekly_innovation_mult",
        "replaced in 1.4.0 with country_military_tech_research_speed_mult",
    ),
    (
        "country_society_tech_cost_mult",
        "replaced in 1.4.0 with country_society_tech_research_speed_mult",
    ),
    (
        "country_society_weekly_innovation_mult",
        "replaced in 1.4.0 with country_society_tech_research_speed_mult",
    ),
    ("country_trade_route_exports_add", "removed in 1.5"),
    ("country_trade_route_imports_add", "removed in 1.5"),
    (
        "country_army_power_projection_add",
        "replaced in 1.5 with country_prestige_from_army_power_projection_mult",
    ),
    (
        "country_army_power_projection_mult",
        "replaced in 1.5 with country_prestige_from_army_power_projection_mult",
    ),
    (
        "country_navy_power_projection_add",
        "replaced in 1.5 with country_prestige_from_navy_power_projection_mult",
    ),
    (
        "country_navy_power_projection_mult",
        "replaced in 1.5 with country_prestige_from_navy_power_projection_mult",
    ),
    ("character_attrition_risk_add", "removed in 1.5"),
    ("character_attrition_risk_mult", "removed in 1.5"),
    ("character_convoy_protection_add", "replaced in 1.5 with character_country_protection_mult"),
    ("character_convoy_raiding_add", "replaced in 1.5 with character_country_raiding_mult"),
    ("front_advancement_speed_add", "removed in 1.5"),
    ("front_advancement_speed_mult", "removed in 1.5"),
    ("front_enemy_advancement_speed_add", "removed in 1.5"),
    ("front_enemy_advancement_speed_mult", "removed in 1.5"),
    ("character_command_limit_combat_unit_conscript_add", "removed in 1.6"),
    ("character_command_limit_combat_unit_flotilla_add", "removed in 1.6"),
    ("character_command_limit_combat_unit_regular_add", "removed in 1.6"),
    ("building_government_shares_add", "removed in 1.7"),
    ("building_production_mult", "removed in 1.7"),
    ("building_throughput_oil_mult", "removed in 1.7"),
    ("building_workforce_shares_add", "removed in 1.7"),
    ("country_all_buildings_protected", "renamed to country_all_buildings_protected_bool in 1.7"),
    ("country_allow_multiple_alliances", "renamed to country_allow_multiple_alliances_bool in 1.7"),
    ("country_cannot_enact_laws", "renamed to country_cannot_enact_laws_bool in 1.7"),
    ("country_decree_cost_mult", "removed in 1.7"),
    ("country_disable_investment_pool", "renamed to country_disable_investment_pool_bool in 1.7"),
    (
        "country_disallow_aggressive_plays",
        "renamed to country_disallow_aggressive_plays_bool in 1.7",
    ),
    (
        "country_disallow_agitator_invites",
        "renamed to country_disallow_agitator_invites_bool in 1.7",
    ),
    (
        "country_disallow_discriminated_migration",
        "renamed to country_disallow_discriminated_migration_bool in 1.7",
    ),
    ("country_disallow_migration", "renamed to country_disallow_migration_bool in 1.7"),
    (
        "country_government_buildings_protected",
        "renamed to country_government_buildings_protected_bool in 1.7",
    ),
    (
        "country_ignores_landing_craft_penalty",
        "renamed to country_ignores_landing_craft_penalty_bool in 1.7",
    ),
    ("country_mandate_subsidies", "removed in 1.7"),
    (
        "country_must_have_movement_to_enact_laws",
        "renamed to country_must_have_movement_to_enact_laws_bool in 1.7",
    ),
    ("country_private_buildings_protected", "removed in 1.7"),
    ("country_promotion_ig_attraction_mult", "removed in 1.7"),
    ("country_subsidies_all", "removed in 1.7"),
    ("market_disallow_trade_routes", "renamed to market_disallow_trade_routes_bool in 1.7"),
    ("state_disallow_incorporation", "renamed to state_disallow_incorporation_bool in 1.7"),
    ("state_port_range_add", "removed in 1.7"),
    ("state_unincorporated_standard_of_living_add", "removed in 1.7"),
    ("state_urbanization_add", "removed in 1.7"),
    ("state_urbanization_mult", "removed in 1.7"),
    ("unit_mobilization_speed_mult", "removed in 1.7"),
    ("country_leverage_resistance_per_population_add", "removed in 1.7.1"),
    ("character_morale_cap_add", "removed in 1.8"),
    ("country_bolster_ig_attraction_mult", "removed in 1.8"),
    ("country_disallow_discriminated_migration_bool", "removed in 1.8"),
    ("country_disallow_migration_bool", "removed in 1.8"),
    ("country_force_collectivization_bool", "removed in 1.8"),
    ("country_suppression_ig_attraction_mult", "removed in 1.8"),
    ("political_movement_enact_support_mult", "removed in 1.8"),
    ("political_movement_preserve_support_mult", "removed in 1.8"),
    ("political_movement_radicalism_mult", "removed in 1.8"),
    ("political_movement_restore_support_mult", "removed in 1.8"),
    ("political_movement_support_add", "removed in 1.8"),
    ("political_movement_support_mult", "removed in 1.8"),
    ("state_accepted_birth_rate_mult", "removed in 1.8"),
    (
        "state_colony_growth_creation_mult",
        "replaced with state_colony_growth_creation_factor in 1.8",
    ),
    ("state_loyalists_from_sol_change_accepted_culture_mult", "removed in 1.8"),
    ("state_loyalists_from_sol_change_accepted_religion_mult", "removed in 1.8"),
    ("state_loyalists_from_sol_change_mult", "removed in 1.8"),
    ("state_middle_expected_sol", "removed in 1.8"),
    ("state_middle_standard_of_living_add", "removed in 1.8"),
    ("state_minimum_wealth_add", "removed in 1.8"),
    ("state_political_strength_from_discrimination_mult", "removed in 1.8"),
    ("state_poor_expected_sol", "removed in 1.8"),
    ("state_poor_standard_of_living_add", "removed in 1.8"),
    ("state_radicals_from_discrimination_mult", "removed in 1.8"),
    ("state_radicals_from_sol_change_accepted_culture_mult", "removed in 1.8"),
    ("state_radicals_from_sol_change_accepted_religion_mult", "removed in 1.8"),
    ("state_radicals_from_sol_change_mult", "removed in 1.8"),
    ("state_rich_expected_sol", "removed in 1.8"),
    ("state_rich_standard_of_living_add", "removed in 1.8"),
    ("country_allow_national_collectivization_bool", "removed in 1.8.4"),
    ("country_allow_trade_routes_without_interest_bool", "removed in 1.9"),
    ("country_bolster_attraction_mult", "changed to country_bolster_attraction_factor in 1.9"),
    ("country_company_pay_to_establish_bool", "removed in 1.9"),
    ("country_free_trade_routes_add", "removed in 1.9"),
    (
        "country_suppression_attraction_mult",
        "changed to country_suppression_attraction_factor in 1.9",
    ),
    ("country_trade_route_competitiveness_mult", "removed in 1.9"),
    ("country_trade_route_cost_mult", "removed in 1.9"),
    ("country_trade_route_quantity_mult", "removed in 1.9"),
    ("market_disallow_trade_routes_bool", "removed in 1.9"),
    ("market_land_trade_capacity_add", "removed in 1.9"),
    ("market_max_exports_add", "removed in 1.9"),
    ("market_max_imports_add", "removed in 1.9"),
    ("power_bloc_religion_trade_route_competitiveness_mult", "removed in 1.9"),
    ("power_bloc_trade_route_cost_mult", "removed in 1.9"),
    ("tariff_export_add", "removed in 1.9"),
    ("tariff_export_outside_power_bloc_mult", "removed in 1.9"),
    ("tariff_import_add", "removed in 1.9"),
    ("tariff_import_outside_power_bloc_mult", "removed in 1.9"),
    ("country_acceptance_culture_base_add", "replaced with new acceptance system in 1.10"),
    (
        "country_company_government_dividends_add",
        "replaced with `building_company_government_dividends_add` in 1.10.4",
    ),
    (
        "country_company_worker_dividends_add",
        "replaced with `building_company_worker_dividends_add` in 1.10.4",
    ),
    (
        "country_disable_privatization_bool",
        "replaced with `country_disable_non_company_privatization_bool` in 1.10.4",
    ),
    ("country_party_whip_impact_mult", "replaced with `country_party_whip_impact_add` in 1.10.4"),
    ("state_migration_push_mult", "removed in 1.12"),
    ("unit_advancement_speed_mult", "removed in 1.12"),
    ("unit_convoy_requirements_mult", "removed in 1.12"),
    ("country_convoy_contribution_to_market_owner_add", "removed in 1.13"),
    ("country_convoy_damage_taken_mult", "removed in 1.13"),
    ("country_convoys_capacity_add", "removed in 1.13"),
    ("country_convoys_capacity_mult", "removed in 1.13"),
    ("country_ignores_landing_craft_penalty_bool", "removed in 1.13"),
    ("country_max_declared_interests_add", "removed in 1.13"),
    ("country_max_declared_interests_mult", "removed in 1.13"),
    ("military_formation_movement_speed_add", "replaced with army and fleet modifiers in 1.13"),
    ("military_formation_movement_speed_mult", "replaced with army and fleet modifiers in 1.13"),
    ("unit_blockade_add", "removed in 1.13"),
    ("unit_blockade_mult", "removed in 1.13"),
    ("unit_convoy_defense_mult", "removed in 1.13"),
    ("unit_convoy_raiding_interception_mult", "removed in 1.13"),
    ("unit_convoy_raiding_mult", "removed in 1.13"),
    ("unit_navy_defense_add", "removed in 1.13"),
    ("unit_navy_defense_mult", "removed in 1.13"),
    ("unit_navy_experience_gain_add", "removed in 1.13"),
    ("unit_navy_experience_gain_mult", "removed in 1.13"),
    ("unit_navy_offense_add", "removed in 1.13"),
    ("unit_navy_offense_mult", "removed in 1.13"),
    ("character_supply_route_cost_mult", "removed in 1.13"),
    (
        "country_law_enactment_time_mult",
        "replaced with `country_law_enactment_speed_mult` in 1.13.9",
    ),
    (
        "country_war_exhaustion_casualties_mult",
        "replaced with `country_war_support_casualties_mult` in 1.14",
    ),
    ("ship_interest_gain_add", "removed in 1.14"),
    ("ship_interest_gain_mult", "removed in 1.14"),
];
