use std::sync::LazyLock;

use crate::everything::Everything;
use crate::helpers::TigerHashMap;
use crate::item::Item;
use crate::lowercase::Lowercase;
use crate::report::{ErrorKey, err};
use crate::scopes::Scopes;
use crate::token::Token;

const GEOGRAPHIC_REGION_ITERATORS: &[(Scopes, &str, Scopes)] = &[
    (Scopes::None, "country_in_", Scopes::Country),
    (Scopes::None, "province_in_", Scopes::Province),
    (Scopes::None, "state_in_", Scopes::State),
    (Scopes::None, "state_region_in_", Scopes::StateRegion),
    (Scopes::None, "strategic_region_in_", Scopes::StrategicRegion),
];

#[inline]
pub fn iterator(name_lc: &Lowercase, name: &Token, data: &Everything) -> Option<(Scopes, Scopes)> {
    for (inscope, pfx, outscope) in GEOGRAPHIC_REGION_ITERATORS.iter().copied() {
        if let Some(part) = name_lc.strip_prefix_unchecked(pfx) {
            if !data.item_exists(Item::GeographicRegionShortKey, part.as_str()) {
                let msg = format!("could not find geographic region short key {part}");
                let info = format!("so the iterator {name} does not exist");
                err(ErrorKey::MissingItem).strong().msg(msg).info(info).loc(name).push();
            }
            return Some((inscope, outscope));
        }
    }

    ITERATOR_MAP.get(name_lc.as_str()).copied()
}

static ITERATOR_MAP: LazyLock<TigerHashMap<&'static str, (Scopes, Scopes)>> = LazyLock::new(|| {
    let mut hash = TigerHashMap::default();
    for (from, s, to) in ITERATOR.iter().copied() {
        hash.insert(s, (from, to));
    }
    hash
});

/// LAST UPDATED VIC3 VERSION 1.15.3
/// See `effects.log` from the game data dumps
/// These are the list iterators. Every entry represents
/// a every_, ordered_, random_, and any_ version.
const ITERATOR: &[(Scopes, &str, Scopes)] = &[
    (Scopes::Country, "active_law", Scopes::Law),
    (Scopes::Country, "active_party", Scopes::Party),
    (Scopes::None, "character", Scopes::Character),
    (Scopes::None, "character_in_exile_pool", Scopes::Character),
    (Scopes::None, "character_in_void", Scopes::Character),
    (Scopes::Character, "character_role", Scopes::CharacterRole),
    (Scopes::Country, "civil_war", Scopes::CivilWar),
    (Scopes::Country, "cobelligerent_in_diplo_play", Scopes::Country),
    (Scopes::Country, "cobelligerent_in_war", Scopes::Country),
    (
        Scopes::Battle
            .union(Scopes::Building)
            .union(Scopes::Front)
            .union(Scopes::Hq)
            .union(Scopes::MilitaryFormation),
        "combat_unit",
        Scopes::NewCombatUnit,
    ),
    (Scopes::Country, "company", Scopes::Company),
    (Scopes::None, "container", Scopes::Container),
    (Scopes::None, "country", Scopes::Country),
    (Scopes::Country, "country_strategic_region", Scopes::StrategicRegion),
    (Scopes::None, "decentralized_country", Scopes::Country),
    (Scopes::Country, "diplomatic_catalyst", Scopes::DiplomaticCatalyst),
    (Scopes::None, "diplomatic_play", Scopes::DiplomaticPlay),
    (Scopes::Country, "diplomatically_relevant_country", Scopes::Country),
    (Scopes::Country, "direct_subject", Scopes::Country),
    (Scopes::Country, "enemy_in_diplo_play", Scopes::Country),
    (Scopes::Country, "enemy_in_war", Scopes::Country),
    (
        Scopes::Country
            .union(Scopes::State)
            .union(Scopes::StateRegion)
            .union(Scopes::StrategicRegion),
        "harvest_condition",
        Scopes::HarvestConditionType,
    ),
    (Scopes::None, "in_global_list", Scopes::all_but_none()),
    (Scopes::Country, "in_hierarchy", Scopes::Country),
    (Scopes::None, "in_list", Scopes::all_but_none()),
    (Scopes::None, "in_local_list", Scopes::all_but_none()),
    (Scopes::PoliticalMovement, "influenced_interest_group", Scopes::InterestGroup),
    (Scopes::Country, "interest_group", Scopes::InterestGroup),
    (Scopes::None, "key_in_global_variable_map", Scopes::all_but_none()),
    (Scopes::None, "key_in_local_variable_map", Scopes::all_but_none()),
    (Scopes::None, "key_in_variable_map", Scopes::all_but_none()),
    (Scopes::Country, "law", Scopes::Law),
    (Scopes::PoliticalLobby, "lobby_member", Scopes::InterestGroup),
    (Scopes::None, "market", Scopes::Market),
    (Scopes::Market, "market_goods", Scopes::MarketGoods),
    (Scopes::Party, "member", Scopes::InterestGroup),
    (
        Scopes::Country.union(Scopes::Front).union(Scopes::Hq),
        "military_formation",
        Scopes::MilitaryFormation,
    ),
    (
        Scopes::Country
            .union(Scopes::State)
            .union(Scopes::StateRegion)
            .union(Scopes::StrategicRegion),
        "neighbouring_state",
        Scopes::State,
    ),
    (Scopes::Country, "overlord_or_above", Scopes::Country),
    (Scopes::Company, "owned_country", Scopes::Country),
    (Scopes::DiplomaticPact, "participant", Scopes::Country),
    (Scopes::Country.union(Scopes::InterestGroup), "political_lobby", Scopes::PoliticalLobby),
    (Scopes::Country, "political_movement", Scopes::PoliticalMovement),
    (Scopes::Law, "possible_amendment_type", Scopes::AmendmentType),
    (Scopes::Country, "potential_party", Scopes::Party),
    (Scopes::None, "power_bloc", Scopes::PowerBloc),
    (Scopes::PowerBloc, "power_bloc_member", Scopes::Country),
    (
        Scopes::Character.union(Scopes::InterestGroup).union(Scopes::PoliticalMovement),
        "preferred_law",
        Scopes::Law,
    ),
    (Scopes::Country.union(Scopes::CountryDefinition), "primary_culture", Scopes::Culture),
    // TODO: verify. The docs have State and Province reversed.
    (Scopes::State, "province", Scopes::Province),
    (Scopes::Country, "releasable_state", Scopes::State),
    (Scopes::Country, "rival_country", Scopes::Country),
    (Scopes::Country, "rivaling_country", Scopes::Country),
    // TODO: Scopes::Front is in the docs but doesn't make sense for admirals
    (
        Scopes::Country
            .union(Scopes::Front)
            .union(Scopes::InterestGroup)
            .union(Scopes::MilitaryFormation),
        "scope_admiral",
        Scopes::Character,
    ),
    (Scopes::Country, "scope_ally", Scopes::Country),
    (Scopes::Law, "scope_amendment", Scopes::Amendment),
    (
        Scopes::Country.union(Scopes::Front).union(Scopes::Hq),
        "scope_army",
        Scopes::MilitaryFormation,
    ),
    (Scopes::Treaty, "scope_article", Scopes::TreatyArticle),
    (
        Scopes::TreatyOptions.union(Scopes::Treaty),
        "scope_article_option",
        Scopes::TreatyArticleOptions,
    ),
    (Scopes::Country.union(Scopes::State), "scope_building", Scopes::Building),
    (
        Scopes::Country
            .union(Scopes::Front)
            .union(Scopes::InterestGroup)
            .union(Scopes::MilitaryFormation),
        "scope_character",
        Scopes::Character,
    ),
    (
        Scopes::Market.union(Scopes::StateRegion).union(Scopes::StrategicRegion),
        "scope_country",
        Scopes::Country,
    ),
    (Scopes::Country.union(Scopes::State), "scope_culture", Scopes::Culture),
    (Scopes::Country, "scope_diplomatic_pact", Scopes::DiplomaticPact),
    (Scopes::Country.union(Scopes::Hq), "scope_fleet", Scopes::MilitaryFormation),
    (Scopes::War, "scope_front", Scopes::Front),
    (
        Scopes::Country
            .union(Scopes::Front)
            .union(Scopes::InterestGroup)
            .union(Scopes::MilitaryFormation),
        "scope_general",
        Scopes::Character,
    ),
    (Scopes::Country, "scope_held_interest_marker", Scopes::InterestMarker),
    (Scopes::Country.union(Scopes::Culture), "scope_homeland_state", Scopes::State),
    (Scopes::DiplomaticPlay, "scope_initiator_ally", Scopes::Country),
    (
        Scopes::Country.union(Scopes::StateRegion).union(Scopes::StrategicRegion),
        "scope_interest_marker",
        Scopes::InterestMarker,
    ),
    (Scopes::JournalEntry, "scope_je_involved", Scopes::Country),
    (Scopes::DiplomaticPlay, "scope_play_involved", Scopes::Country),
    (
        Scopes::Country
            .union(Scopes::Front)
            .union(Scopes::InterestGroup)
            .union(Scopes::MilitaryFormation),
        "scope_politician",
        Scopes::Character,
    ),
    (
        Scopes::Country.union(Scopes::Culture).union(Scopes::InterestGroup).union(Scopes::State),
        "scope_pop",
        Scopes::Pop,
    ),
    (Scopes::Company, "scope_regional_hqs", Scopes::Building),
    (
        Scopes::Country.union(Scopes::StrategicRegion),
        "scope_regional_objective",
        Scopes::AiRegionalObjective,
    ),
    (Scopes::Country.union(Scopes::MilitaryFormation), "scope_ship", Scopes::Ship),
    (
        Scopes::Country
            .union(Scopes::Front)
            .union(Scopes::StateRegion)
            .union(Scopes::Strait)
            .union(Scopes::StrategicRegion)
            .union(Scopes::Theater),
        "scope_state",
        Scopes::State,
    ),
    (Scopes::Country.union(Scopes::State), "scope_strait", Scopes::Strait),
    (Scopes::DiplomaticPlay, "scope_target_ally", Scopes::Country),
    (Scopes::Country, "scope_theater", Scopes::Theater),
    (Scopes::Country, "scope_treaty", Scopes::Treaty),
    (Scopes::Country, "scope_violate_sovereignty_interested_parties", Scopes::Country),
    (Scopes::Country, "scope_violate_sovereignty_wars", Scopes::War),
    (Scopes::Country, "scope_war", Scopes::War),
    // TODO: check if the scoped state is a sea node
    (Scopes::State, "sea_node_adjacent_state", Scopes::State),
    (Scopes::None, "state", Scopes::State),
    (Scopes::None, "state_region", Scopes::StateRegion),
    (Scopes::Country, "strategic_objective", Scopes::State),
    (Scopes::None, "strategic_region", Scopes::StrategicRegion),
    (Scopes::Country, "subject_of_subject", Scopes::Country),
    (Scopes::Country, "subject_or_below", Scopes::Country),
    (Scopes::PoliticalMovement, "supporting_character", Scopes::Character),
    (Scopes::None, "treaty", Scopes::Treaty),
    (Scopes::Country, "valid_mass_migration_culture", Scopes::Culture),
    (Scopes::War, "war_participant", Scopes::Country),
];

pub fn iterator_removed(name: &str) -> Option<(&'static str, &'static str)> {
    for (removed_name, version, explanation) in ITERATOR_REMOVED.iter().copied() {
        if name == removed_name {
            return Some((version, explanation));
        }
    }
    None
}

const ITERATOR_REMOVED: &[(&str, &str, &str)] = &[
    (
        "scope_cobelligerent",
        "1.4.0",
        "replaced with _cobelligerent_in_diplo_play, _cobelligerent_in_war",
    ),
    ("supporting_interest_group", "1.8", "replaced with `_influenced_interest_group`"),
    ("trade_route", "1.9", "replaced by world market system"),
];
