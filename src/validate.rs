//! Validation functions that are useful for more than one data module.

use std::fmt::{Display, Formatter};

use crate::block::{BV, Block};
#[cfg(feature = "ck3")]
use crate::ck3::tables::misc::OUTBREAK_INTENSITIES;
#[cfg(feature = "ck3")]
use crate::ck3::validate::{
    validate_activity_modifier, validate_ai_value_modifier, validate_compare_modifier,
    validate_compatibility_modifier, validate_opinion_modifier, validate_scheme_modifier,
};
use crate::context::ScopeContext;
#[cfg(feature = "jomini")]
use crate::data::scripted_modifiers::ScriptedModifier;
use crate::everything::Everything;
use crate::game::Game;
use crate::helpers::is_country_tag;
use crate::item::Item;
use crate::lowercase::Lowercase;
#[cfg(feature = "jomini")]
use crate::report::fatal;
use crate::report::{Confidence, ErrorKey, Severity, err, report, warn};
#[cfg(any(feature = "ck3", feature = "hoi4"))]
use crate::scopes::Scopes;
use crate::scopes::{scope_prefix, scope_to_scope};
#[cfg(feature = "jomini")]
use crate::script_value::{validate_non_dynamic_script_value, validate_script_value};
use crate::token::Token;
use crate::tooltipped::Tooltipped;
#[cfg(any(feature = "ck3", feature = "hoi4"))]
use crate::trigger::validate_target_ok_this;
#[cfg(feature = "jomini")]
use crate::trigger::validate_trigger;
use crate::trigger::{
    Part, PartFlags, is_character_token, partition, validate_argument, validate_argument_scope,
    validate_inscopes, validate_trigger_internal, warn_not_first,
};
use crate::validator::Validator;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ListType {
    None,
    Any,
    #[cfg(feature = "hoi4")]
    All,
    Every,
    #[cfg(feature = "jomini")]
    Ordered,
    Random,
}

impl ListType {
    pub fn is_for_triggers(self) -> bool {
        match self {
            ListType::None => false,
            ListType::Any => true,
            #[cfg(feature = "hoi4")]
            ListType::All => true,
            ListType::Every => false,
            #[cfg(feature = "jomini")]
            ListType::Ordered => false,
            ListType::Random => false,
        }
    }
}

impl Display for ListType {
    fn fmt(&self, f: &mut Formatter) -> Result<(), std::fmt::Error> {
        match self {
            ListType::None => write!(f, ""),
            ListType::Any => write!(f, "any"),
            #[cfg(feature = "hoi4")]
            ListType::All => write!(f, "all"),
            ListType::Every => write!(f, "every"),
            #[cfg(feature = "jomini")]
            ListType::Ordered => write!(f, "ordered"),
            ListType::Random => write!(f, "random"),
        }
    }
}

impl TryFrom<&str> for ListType {
    type Error = std::fmt::Error;

    fn try_from(from: &str) -> Result<Self, Self::Error> {
        match from {
            "" => Ok(ListType::None),
            "any" => Ok(ListType::Any),
            #[cfg(feature = "hoi4")]
            "all" => Ok(ListType::All),
            "every" => Ok(ListType::Every),
            #[cfg(feature = "jomini")]
            "ordered" => Ok(ListType::Ordered),
            "random" => Ok(ListType::Random),
            _ => Err(std::fmt::Error),
        }
    }
}

#[cfg(any(feature = "ck3", feature = "vic3"))]
pub fn validate_compare_duration(block: &Block, data: &Everything, sc: &mut ScopeContext) {
    let mut vd = Validator::new(block, data);
    let mut count = 0;

    for field in &["days", "weeks", "months", "years"] {
        if let Some(bv) = vd.field_any_cmp(field) {
            if Game::is_jomini() {
                #[cfg(feature = "jomini")]
                validate_script_value(bv, data, sc);
            } else {
                // TODO HOI4
            }
            count += 1;
        }
    }

    if count != 1 {
        let msg = "must have 1 of days, weeks, months, or years";
        let key = if count == 0 { ErrorKey::FieldMissing } else { ErrorKey::Validation };
        err(key).msg(msg).loc(block).push();
    }
}

// Very similar to validate_days_weeks_months_years, but requires = instead of allowing comparators
// "weeks" is not documented but is used all over vanilla TODO: verify
#[cfg(feature = "jomini")]
pub fn validate_mandatory_duration(block: &Block, vd: &mut Validator, sc: &mut ScopeContext) {
    let mut count = 0;

    for field in &["days", "weeks", "months", "years"] {
        if vd.field_script_value(field, sc) {
            count += 1;
        }
    }

    if count != 1 {
        let msg = "must have 1 of days, weeks, months, or years";
        let key = if count == 0 { ErrorKey::FieldMissing } else { ErrorKey::Validation };
        err(key).msg(msg).loc(block).push();
    }
}

#[cfg(feature = "jomini")]
pub fn validate_duration(block: &Block, data: &Everything, sc: &mut ScopeContext) {
    let mut vd = Validator::new(block, data);
    validate_mandatory_duration(block, &mut vd, sc);
}

// Very similar to validate_duration, but validates part of a block that may contain a duration
// Also does not accept script values (per the documentation)
#[cfg(feature = "jomini")]
pub fn validate_optional_duration_int(vd: &mut Validator) {
    let mut count = 0;

    for field in &["days", "weeks", "months", "years"] {
        vd.field_validated_value(field, |key, mut vd| {
            vd.integer();
            count += 1;
            if count > 1 {
                let msg = "must have at most 1 of days, weeks, months, or years";
                err(ErrorKey::Validation).msg(msg).loc(key).push();
            }
        });
    }
}

// Very similar to validate_days_weeks_months_years, but requires = instead of allowing comparators
#[allow(dead_code)]
pub fn validate_optional_duration(vd: &mut Validator, sc: &mut ScopeContext) {
    let mut count = 0;

    #[cfg(not(feature = "imperator"))]
    let options = &["days", "weeks", "months", "years"];

    // Imperator does not allow a "weeks" field and does allow a "duration" field for modifiers.
    #[cfg(feature = "imperator")]
    let options = &["days", "months", "years", "duration"];

    for field in options {
        vd.field_validated_key(field, |key, bv, data| {
            if Game::is_jomini() {
                #[cfg(feature = "jomini")]
                validate_script_value(bv, data, sc);
            } else {
                // TODO HOI4
                let _ = &bv;
                let _ = &data;
                let _ = &sc;
            }
            count += 1;
            if count > 1 {
                let msg = "must have at most 1 of days, weeks, months, or years";
                err(ErrorKey::Validation).msg(msg).loc(key).push();
            }
        });
    }
}

// Does not accept script values (per the documentation)
pub fn validate_color(block: &Block, _data: &Everything) {
    // Reports in this function are `warn` level because a bad color is just an UI issue,
    // and normal confidence level because I'm not 100% sure of the color formats.
    let mut count = 0;
    // Get the color tag, as in color = hsv { 0.5 1.0 1.0 }
    let tag = block.tag.as_deref().map_or("rgb", Token::as_str);
    if tag == "hex" {
        validate_hex_color(block);
        return;
    }
    for item in block.iter_items() {
        if let Some(t) = item.get_value() {
            if tag == "hsv" {
                t.check_number();
                if let Some(f) = t.get_number() {
                    if !(0.0..=1.0).contains(&f) {
                        // TODO: check if integer color values actually work in hsv,
                        // then adjust the report.
                        let msg = "hsv values should be between 0.0 and 1.0";
                        let mut info = "";
                        if t.is_integer() {
                            info = "did you mean `hsv360`?";
                        }
                        warn(ErrorKey::Colors).weak().msg(msg).info(info).loc(t).push();
                    }
                } else {
                    warn(ErrorKey::Colors).msg("expected hsv value").loc(t).push();
                }
            } else if tag == "hsv360" {
                if let Some(i) = t.get_integer() {
                    if count == 0 && !(0..=360).contains(&i) {
                        let msg = "hsv360 h values should be between 0 and 360";
                        warn(ErrorKey::Colors).msg(msg).loc(t).push();
                    } else if count > 0 && !(0..=100).contains(&i) {
                        let msg = "hsv360 s and v values should be between 0 and 100";
                        warn(ErrorKey::Colors).msg(msg).loc(t).push();
                    }
                } else {
                    warn(ErrorKey::Colors).msg("expected hsv360 value").loc(t).push();
                }
            } else if let Some(i) = t.get_integer() {
                if !(0..=255).contains(&i) {
                    let msg = "color values should be between 0 and 255";
                    warn(ErrorKey::Colors).msg(msg).loc(t).push();
                }
            } else if let Some(f) = t.get_number() {
                t.check_number();
                if !(0.0..=1.0).contains(&f) {
                    let msg = "color values should be between 0.0 and 1.0";
                    warn(ErrorKey::Colors).msg(msg).loc(t).push();
                }
            } else {
                warn(ErrorKey::Colors).msg("expected color value").loc(t).push();
            }
            count += 1;
        }
    }
    if count != 3 && count != 4 {
        warn(ErrorKey::Colors).msg("expected 3 or 4 color values").loc(block).push();
    }
}

/// A `hex { rrggbb }` color
fn validate_hex_color(block: &Block) {
    let mut values = block.iter_items().filter_map(|item| item.get_value());
    if let Some(t) = values.next()
        && values.next().is_none()
    {
        let s = t.as_str();
        if s.len() != 6 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
            warn(ErrorKey::Colors).msg("expected 6 hex digits").loc(t).push();
        }
    } else {
        warn(ErrorKey::Colors).msg("expected one hex value").loc(block).push();
    }
}

#[cfg(feature = "jomini")]
pub fn validate_possibly_named_color(bv: &BV, data: &Everything) {
    if Game::is_hoi4() {
        // no named colors
        if let Some(block) = bv.expect_block() {
            validate_color(block, data);
        }
    }
    #[cfg(feature = "jomini")]
    match bv {
        BV::Value(token) => data.verify_exists(Item::NamedColor, token),
        BV::Block(block) => validate_color(block, data),
    }
}

/// Check some iterator fields *before* the list scope has opened.
#[allow(unused_variables)] // `name` is only used for ck3
pub fn precheck_iterator_fields(
    ltype: ListType,
    name: &str,
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
) {
    match ltype {
        ListType::Any => {
            #[cfg(feature = "jomini")]
            if let Some(bv) = block.get_field("percent") {
                if let Some(token) = bv.get_value()
                    && let Some(num) = token.get_number()
                {
                    token.check_number();
                    if num > 1.0 {
                        let msg = "'percent' here needs to be between 0 and 1";
                        warn(ErrorKey::Range).msg(msg).loc(token).push();
                    }
                }
                validate_script_value(bv, data, sc);
            }
            #[cfg(feature = "jomini")]
            if let Some(bv) = block.get_field("count") {
                match bv {
                    BV::Value(token) if token.is("all") => (),
                    bv => validate_script_value(bv, data, sc),
                }
            }
        }
        #[cfg(feature = "hoi4")]
        ListType::All => {}
        #[cfg(feature = "jomini")]
        ListType::Ordered => {
            for field in &["min", "max"] {
                if let Some(bv) = block.get_field(field) {
                    validate_script_value(bv, data, sc);
                }
            }
            if let Some(bv) = block.get_field("position") {
                if let Some(token) = bv.get_value() {
                    if !token.is("end") {
                        validate_script_value(bv, data, sc);
                    }
                } else {
                    validate_script_value(bv, data, sc);
                }
            }
        }
        ListType::Random | ListType::Every | ListType::None => (),
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() && name == "county_in_region" {
        for region in block.get_field_values("region") {
            if !data.item_exists(Item::Region, region.as_str()) {
                validate_target_ok_this(region, data, sc, Scopes::GeographicalRegion);
            }
        }
    }
    #[cfg(feature = "ck3")]
    if Game::is_ck3() && name == "succession_appointment_investors" {
        if let Some(candidate) = block.get_field_value("candidate") {
            validate_target_ok_this(candidate, data, sc, Scopes::Character);
        }
        if let Some(value) = block.get_field("value") {
            validate_script_value(value, data, sc);
        }
    }
    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if matches!(name, "potential_trade_ally_in_market" | "potential_trade_rival_in_market")
            && let Some(target) = block.get_field_value("target")
        {
            validate_target_ok_this(target, data, sc, Scopes::Character);
        } else if matches!(
            name,
            "potential_trade_ally_on_routes" | "potential_trade_rival_on_routes"
        ) && let Some(market) = block.get_field_value("trade_market")
        {
            validate_target_ok_this(market, data, sc, Scopes::TradeMarket);
        }
        if name.starts_with("potential_trade_")
            && let Some(good) = block.get_field_value("trade_good_type")
        {
            validate_target_ok_this(good, data, sc, Scopes::TradeGoodType);
        }
    }

    #[cfg(feature = "hoi4")]
    if Game::is_hoi4()
        && name == "country_with_original_tag"
        && let Some(tag) = block.get_field_value("original_tag_to_check")
    {
        validate_target_ok_this(tag, data, sc, Scopes::Country);
    }
}

/// This checks the fields that are only used in iterators.
/// It does not check "limit" because that is shared with the if/else blocks.
/// Returns true iff the iterator took care of its own tooltips
#[allow(unused_variables)] // hoi4 does not use the parameters
pub fn validate_iterator_fields(
    caller: &Lowercase,
    list_type: ListType,
    data: &Everything,
    sc: &mut ScopeContext,
    vd: &mut Validator,
    tooltipped: &mut Tooltipped,
    is_svalue: bool,
) {
    // undocumented
    #[cfg(feature = "jomini")]
    if list_type == ListType::None {
        vd.ban_field("custom", || "lists");
    } else if vd.field_item("custom", Item::Localization) {
        *tooltipped = Tooltipped::No;
    }

    // undocumented
    #[cfg(feature = "jomini")]
    if list_type != ListType::None && list_type != ListType::Any {
        vd.multi_field_validated_block("alternative_limit", |b, data| {
            validate_trigger(b, data, sc, *tooltipped);
        });
    } else {
        vd.ban_field("alternative_limit", || "`every_`, `ordered_`, and `random_` lists");
    }

    #[cfg(feature = "jomini")]
    if list_type == ListType::Any {
        vd.field_any_cmp("percent"); // prechecked
        vd.field_any_cmp("count"); // prechecked
        #[cfg(feature = "vic3")]
        if Game::is_vic3() {
            // undocumented; these affect how the tooltip lists the scopes iterated over
            vd.field_bool("list_scopes");
            vd.field_bool("show_trigger_per_scope");
        }
    } else {
        vd.ban_field("percent", || "`any_` lists");
        if caller != "while" {
            vd.ban_field("count", || "`while` and `any_` lists");
        }
    }

    #[cfg(feature = "jomini")]
    if list_type == ListType::Ordered {
        #[cfg(feature = "jomini")]
        if Game::is_jomini() {
            vd.field_script_value("order_by", sc);
        }
        vd.field("position"); // prechecked
        vd.field("min"); // prechecked
        vd.field("max"); // prechecked
        vd.field_bool("check_range_bounds");
    } else {
        vd.ban_field("order_by", || "`ordered_` lists");
        vd.ban_field("position", || "`ordered_` lists");
        if caller != "random_list" && caller != "duel" && !is_svalue {
            vd.ban_field("min", || "`ordered_` lists, `random_list`, and `duel`");
            vd.ban_field("max", || "`ordered_` lists, `random_list`, and `duel`");
        }
        vd.ban_field("check_range_bounds", || "`ordered_` lists");
    }

    #[cfg(feature = "jomini")]
    if list_type == ListType::Random {
        vd.field_validated_block_sc("weight", sc, validate_modifiers_with_base);
    } else {
        vd.ban_field("weight", || "`random_` lists");
    }

    #[cfg(feature = "hoi4")]
    if list_type == ListType::Every {
        vd.field_integer("random_select_amount");
    } else {
        vd.ban_field("random_select_amount", || "`every_` lists");
    }

    #[cfg(feature = "hoi4")]
    if list_type != ListType::None {
        vd.field_item("tooltip", Item::Localization);
    }

    #[cfg(feature = "hoi4")]
    if list_type == ListType::Every {
        vd.field_bool("display_individual_scopes");
    } else {
        vd.ban_field("display_individual_scopes", || "`every_` lists");
    }

    #[cfg(feature = "hoi4")]
    if (list_type == ListType::Every || list_type == ListType::Random)
        && sc.scopes(data).contains(Scopes::Character | Scopes::IndustrialOrg)
    {
        vd.field_bool("include_invisible");
    } else {
        vd.ban_field("include_invisible", || "`every_` and `random_` character and mio lists");
    }
}

/// This checks the special fields for certain iterators, like `type =` in `every_relation`.
/// It doesn't check the generic ones like `limit` or the ordering ones for `ordered_*`.
#[allow(unused_variables)] // vic3 does not use `tooltipped`
pub fn validate_inside_iterator(
    name: &Lowercase,
    listtype: ListType,
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    vd: &mut Validator,
    tooltipped: Tooltipped,
) {
    // Docs say that all three can take either list or variable, but global and local lists must be variable lists.
    #[cfg(feature = "jomini")]
    if name == "in_list" {
        vd.req_field_one_of(&["list", "variable"]);
        if let Some(token) = vd.field_value("list") {
            sc.expect_list(token, data);
            sc.replace_list_entry(token);
        }
        if let Some(token) = vd.field_value("variable") {
            sc.replace_variable_list_entry(token);
        }
    } else if name == "in_local_list" {
        vd.req_field("variable");
        vd.ban_field("list", || format!("{listtype}_in_list"));
        if let Some(token) = vd.field_value("variable") {
            sc.expect_local_list(token, data);
            sc.replace_local_list_entry(token);
        }
    } else if name == "in_global_list" {
        vd.req_field("variable");
        vd.ban_field("list", || format!("{listtype}_in_list"));
        if let Some(token) = vd.field_value("variable") {
            sc.replace_global_list_entry(token);
        }
    } else if (Game::is_ck3() || Game::is_vic3() || Game::is_eu5())
        && (name == "key_in_variable_map"
            || name == "key_in_local_variable_map"
            || name == "key_in_global_variable_map")
    {
        vd.req_field("variable");
        vd.ban_field("list", || format!("{listtype}_in_list"));
        // TODO: check that the variable map exists
        vd.field_value("variable");
    } else {
        vd.ban_field("list", || format!("{listtype}_in_list"));
        vd.ban_field("variable", || {
            if Game::is_ck3() {
                format!(
                    "`{listtype}_in_list`, `{listtype}_in_local_list`, `{listtype}_in_global_list`, or the `{listtype}_key_in_*variable_map` iterators"
                )
            } else {
                format!(
                    "`{listtype}_in_list`, `{listtype}_in_local_list`, or `{listtype}_in_global_list`"
                )
            }
        });
    }

    #[cfg(feature = "vic3")]
    if Game::is_vic3() && name == "container" {
        vd.field_value("tag");
        vd.field_list("tags");
        // The parent can be any scope, including `this`
        vd.field_target_ok_this("parent", sc, crate::scopes::Scopes::all_but_none());
    }

    #[cfg(feature = "hoi4")]
    if Game::is_hoi4() {
        if name == "country_with_original_tag" {
            vd.req_field("original_tag_to_check");
            vd.field_value("original_tag_to_check"); // prechecked
        } else if name == "owned_controlled_state" {
            vd.field_list_items("prioritize", Item::State);
        } else if name == "of" {
            vd.field_value("array"); // TODO HOI4: check array reference
            vd.field_value("value"); // name of temp variable
            vd.field_value("index"); // name of temp variable
        } else if name == "of_scopes" {
            vd.field_value("array"); // TODO HOI4: check array reference
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "in_de_facto_hierarchy" || name == "in_de_jure_hierarchy" {
            vd.field_trigger("filter", tooltipped, sc);
            vd.field_trigger("continue", tooltipped, sc);
        } else {
            let only_for = || {
                format!("`{listtype}_in_de_facto_hierarchy` or `{listtype}_in_de_jure_hierarchy`")
            };
            vd.ban_field("filter", only_for);
            vd.ban_field("continue", only_for);
        }

        if name == "active_accolade" {
            vd.field_item("accolade_parameter", Item::AccoladeParameter);
        } else {
            vd.ban_field("accolade_parameter", || format!("`{listtype}_{name}`"));
        }

        if name == "county_province_epidemic" || name == "province_epidemic" {
            vd.multi_field_choice_any_cmp("intensity", OUTBREAK_INTENSITIES);
        } else {
            vd.ban_field("intensity", || {
                format!("`{listtype}_county_province_epidemic` or `{listtype}_province_epidemic`")
            });
        }

        if name == "secret" {
            vd.field_item("type", Item::Secret);
        }

        if name == "scheme" {
            vd.field_item("type", Item::Scheme);
        }

        if name == "task_contract"
            || name == "character_task_contract"
            || name == "character_active_contract"
        {
            vd.field_item("task_contract_type", Item::TaskContractType);
        } else {
            vd.ban_field("task_contract_type", || format!("`{listtype}_task_contract`, `{listtype}_character_task_contract` or `{listtype}_character_active_contract`"));
        }

        if name == "memory" {
            vd.field_item("memory_type", Item::MemoryType);
        } else {
            vd.ban_field("memory_type", || format!("`{listtype}_{name}`"));
        }

        if name == "targeting_faction" {
            vd.field_item("faction_type", Item::Faction);
        } else {
            vd.ban_field("faction_type", || format!("`{listtype}_{name}`"));
        }

        if name == "vassal" || name == "vassal_or_below" {
            vd.field_item("vassal_stance", Item::VassalStance);
        } else {
            vd.ban_field("vassal_stance", || {
                format!("`{listtype}_vassal` or `{listtype}_vassal_or_below`")
            });
        }

        if name == "owned_story" {
            vd.field_item("type", Item::Story);
        }

        if name == "held_title" {
            // TODO: actually check the value
            vd.field_any_cmp("title_tier");
        } else {
            vd.ban_field("title_tier", || format!("`{listtype}_{name}`"));
        }

        if name == "county_in_region" {
            vd.req_field("region");
            vd.multi_field_value("region"); // prechecked
        } else {
            vd.ban_field("region", || format!("`{listtype}_county_in_region`"));
        }

        if name == "court_position_candidate" {
            vd.req_field("court_position_type");
            vd.field_item_or_target(
                "court_position_type",
                sc,
                Item::CourtPosition,
                Scopes::CourtPositionType,
            );
        }

        if name == "court_position_holder" {
            vd.field_item_or_target("type", sc, Item::CourtPosition, Scopes::CourtPositionType);
        }

        if name == "relation" {
            if !block.has_key("type") {
                let msg = "required field `type` missing";
                let info = format!(
                    "Verified for 1.9.2: with no type, {listtype}_relation will do nothing."
                );
                err(ErrorKey::FieldMissing).strong().msg(msg).info(info).loc(block).push();
            }
            vd.multi_field_item("type", Item::Relation);
        }

        if name == "active_dynasty"
            || name == "built_buildings"
            || name == "built_regular_district"
            || name == "district_building"
        {
            vd.field_bool("include_inactive");
        }

        if name == "ruler" {
            // TODO: if an iterator has a limit checking one of these, suggest using the filter.
            vd.field_target("government_type", sc, Scopes::GovernmentType);
            vd.field_bool("only_independent");
            vd.field_choice("tier", &["county", "duchy", "kingdom", "empire", "hegemony"]);
            vd.field_target("faith", sc, Scopes::Faith);
            vd.field_target("culture", sc, Scopes::Culture);
            // The docs list these names in the filter descriptions but the plain ones above in
            // their usage example. Vanilla 1.20 uses `faith_filter`.
            vd.field_target("government_type_filter", sc, Scopes::GovernmentType);
            vd.field_choice("tier_filter", &["county", "duchy", "kingdom", "empire", "hegemony"]);
            vd.field_target("faith_filter", sc, Scopes::Faith);
            vd.field_target("culture_filter", sc, Scopes::Culture);
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "claim" {
            vd.field_choice("explicit", &["yes", "no", "all"]);
            vd.field_choice("pressed", &["yes", "no", "all"]);
        } else {
            vd.ban_field("explicit", || format!("`{listtype}_claim`"));
            vd.ban_field("pressed", || format!("`{listtype}_claim`"));
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "pool_character" {
            vd.req_field("province");
            if let Some(token) = vd.field_value("province") {
                validate_target_ok_this(token, data, sc, Scopes::Province);
            }
        } else {
            vd.ban_field("province", || format!("`{listtype}_pool_character`"));
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if sc.can_be(Scopes::Character, data) {
            vd.field_bool("only_if_dead");
            vd.field_bool("even_if_dead");
        } else {
            vd.ban_field("only_if_dead", || "lists of characters");
            vd.ban_field("even_if_dead", || "lists of characters");
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "character_struggle" {
            vd.field_choice("involvement", &["involved", "interloper"]);
        } else {
            vd.ban_field("involvement", || format!("`{listtype}_character_struggle`"));
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "holy_site" {
            vd.field_bool("is_eminent");
        } else {
            vd.ban_field("is_eminent", || format!("`{listtype}_holy_site`"));
        }

        if name == "available_rite" {
            vd.field_bool("sort_by_spiritual_fulfillment");
            vd.field_bool("only_better");
            vd.field_bool("same_faith");
        } else {
            let only_for = || format!("`{listtype}_available_rite`");
            vd.ban_field("sort_by_spiritual_fulfillment", only_for);
            vd.ban_field("only_better", only_for);
            vd.ban_field("same_faith", only_for);
        }

        if name == "character_doctrine" || name == "character_tenet" {
            vd.field_choice("knowledge_filter", &["known", "unknown", "all"]);
            vd.field_target("rite_filter", sc, Scopes::Rite);
            vd.field_target("faith_filter", sc, Scopes::Faith);
        } else {
            let only_for =
                || format!("`{listtype}_character_doctrine` or `{listtype}_character_tenet`");
            vd.ban_field("knowledge_filter", only_for);
            vd.ban_field("rite_filter", only_for);
            if name != "ruler" {
                vd.ban_field("faith_filter", only_for);
            }
        }

        if name == "character_tenet" {
            vd.field_choice("status", &["core", "permitted", "prohibited", "known", "unknown"]);
        } else if name == "rite_tenet" {
            vd.field_choice("status", &["core", "permitted", "prohibited", "known"]);
        } else {
            vd.ban_field("status", || {
                format!("`{listtype}_character_tenet` or `{listtype}_rite_tenet`")
            });
        }

        if name == "desired_tenet" || name == "undesired_tenet" || name == "top_trade_good_in_range"
        {
            vd.field_integer("selection_count");
        } else {
            vd.ban_field("selection_count", || {
                format!(
                    "`{listtype}_desired_tenet`, `{listtype}_undesired_tenet` or `{listtype}_top_trade_good_in_range`"
                )
            });
        }
        if name == "desired_tenet" || name == "undesired_tenet" {
            vd.field_numeric("threshold");
        } else {
            let only_for = || format!("`{listtype}_desired_tenet` or `{listtype}_undesired_tenet`");
            vd.ban_field("threshold", only_for);
        }

        if name == "potential_trade_ally_in_market" || name == "potential_trade_rival_in_market" {
            vd.req_field("target");
            vd.field_value("target"); // prechecked
        } else {
            vd.ban_field("target", || {
                format!(
                    "`{listtype}_potential_trade_ally_in_market` or `{listtype}_potential_trade_rival_in_market`"
                )
            });
        }
        // Not banned elsewhere: `trade_market` is also a link from landed titles.
        if name == "potential_trade_ally_on_routes" || name == "potential_trade_rival_on_routes" {
            vd.field_value("trade_market"); // prechecked
        }
        if name.as_str().starts_with("potential_trade_") {
            vd.field_value("trade_good_type"); // prechecked
        } else {
            vd.ban_field("trade_good_type", || "the `potential_trade_` iterators");
        }

        if name == "desired_tenet" {
            vd.field_bool("only_positive");
        } else {
            vd.ban_field("only_positive", || format!("`{listtype}_desired_tenet`"));
        }

        if name == "undesired_tenet" {
            vd.field_bool("only_negative");
            vd.field_bool("known_tenets");
        } else {
            let only_for = || format!("`{listtype}_undesired_tenet`");
            vd.ban_field("only_negative", only_for);
            vd.ban_field("known_tenets", only_for);
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "connected_county" {
            // Undocumented
            vd.field_bool("invert");
            vd.field_numeric("max_naval_distance");
            vd.field_bool("allow_one_county_land_gap");
        } else {
            let only_for = || format!("`{listtype}_connected_county`");
            vd.ban_field("invert", only_for);
            vd.ban_field("max_naval_distance", only_for);
            vd.ban_field("allow_one_county_land_gap", only_for);
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "activity_phase_location"
            || name == "activity_phase_location_future"
            || name == "activity_phase_location_past"
        {
            vd.field_bool("unique");
        } else {
            let only_for =
                || format!("the `{listtype}_activity_phase_location` family of iterators");
            vd.ban_field("unique", only_for);
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "guest_subset" || name == "guest_subset_current_phase" {
            vd.field_item("name", Item::GuestSubset);
        } else {
            vd.ban_field("name", || {
                format!("`{listtype}_guest_subset` and `{listtype}_guest_subset_current_phase`")
            });
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "guest_subset" {
            vd.field_value("phase"); // TODO
        } else {
            vd.ban_field("phase", || format!("`{listtype}_guest_subset`"));
        }
    }

    if Game::is_ck3() {
        #[cfg(feature = "ck3")]
        if name == "trait_in_category" {
            vd.field_value("category"); // TODO
        } else {
            // Don't ban, because it's a valid trigger
        }
    }

    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        if name == "succession_appointment_investors" {
            vd.req_field("candidate");
            vd.field_value("candidate"); // prechecked
            vd.field_any_cmp("value"); // prechecked
        } else {
            vd.ban_field("candidate", || format!("`{listtype}_succession_appointment_investors`"));
        }
    }

    #[cfg(feature = "hoi4")]
    if Game::is_hoi4() {
        if listtype == ListType::Random
            && matches!(
                name.as_str(),
                "controlled_state"
                    | "core_state"
                    | "owned_controlled_state"
                    | "owned_state"
                    | "state"
            )
        {
            vd.field_list_items("prioritize", Item::State);
        } else {
            vd.ban_field("prioritize", || "state `random_` iterators");
        }
    }
}

pub fn validate_modifiers_with_base(block: &Block, data: &Everything, sc: &mut ScopeContext) {
    let mut vd = Validator::new(block, data);
    if Game::is_jomini() {
        #[cfg(feature = "jomini")]
        {
            vd.field_validated("base", validate_non_dynamic_script_value);
            vd.multi_field_script_value("add", sc);
            vd.multi_field_script_value("factor", sc);
            vd.multi_field_script_value("min", sc);
            vd.multi_field_script_value("max", sc);
        }
    } else {
        #[cfg(feature = "hoi4")]
        {
            // TODO HOI4
            vd.field_numeric("base");
            vd.multi_field_numeric("add");
            vd.multi_field_numeric("factor");
        }
    }
    validate_modifiers(&mut vd, sc);
    #[cfg(feature = "jomini")]
    if Game::is_jomini() {
        validate_scripted_modifier_calls(vd, data, sc);
    }
}

pub fn validate_modifiers(vd: &mut Validator, sc: &mut ScopeContext) {
    let max_sev = vd.max_severity();
    vd.multi_field_validated_block("first_valid", |b, data| {
        let mut vd = Validator::new(b, data);
        vd.set_max_severity(max_sev);
        validate_modifiers(&mut vd, sc);
    });
    vd.multi_field_validated_block("modifier", |b, data| {
        let mut vd = Validator::new(b, data);
        vd.set_max_severity(max_sev);
        validate_trigger_internal(
            &Lowercase::new_unchecked("modifier"),
            ListType::None,
            b,
            data,
            sc,
            vd,
            Tooltipped::No,
            false,
        );
    });
    #[cfg(feature = "ck3")]
    if Game::is_ck3() {
        vd.multi_field_validated_block_sc("compare_modifier", sc, validate_compare_modifier);
        vd.multi_field_validated_block_sc("opinion_modifier", sc, validate_opinion_modifier);
        vd.multi_field_validated_block_sc("ai_value_modifier", sc, validate_ai_value_modifier);
        vd.multi_field_validated_block_sc(
            "compatibility_modifier",
            sc,
            validate_compatibility_modifier,
        );

        // These are special single-use modifiers
        vd.multi_field_validated_block_sc("scheme_modifier", sc, validate_scheme_modifier);
        vd.multi_field_validated_block_sc("activity_modifier", sc, validate_activity_modifier);
    }

    #[cfg(feature = "jomini")]
    if Game::is_jomini() {
        vd.multi_field_script_value("min", sc);
        vd.multi_field_script_value("max", sc);
    }
    // TODO HOI4
}

#[cfg(feature = "jomini")]
pub fn validate_scripted_modifier_call(
    key: &Token,
    bv: &BV,
    modifier: &ScriptedModifier,
    data: &Everything,
    sc: &mut ScopeContext,
) {
    match bv {
        BV::Value(token) => {
            if !modifier.macro_parms().is_empty() {
                fatal(ErrorKey::Macro).msg("expected macro arguments").loc(token).push();
            } else if !token.is("yes") {
                warn(ErrorKey::Validation).msg("expected just modifier = yes").loc(token).push();
            }
            modifier.validate_call(key, data, sc);
        }
        BV::Block(block) => {
            let parms = modifier.macro_parms();
            if parms.is_empty() {
                fatal(ErrorKey::Macro)
                    .msg("this scripted modifier does not need macro arguments")
                    .info("you can just use it as modifier = yes")
                    .loc(block)
                    .push();
            } else {
                let mut vec = Vec::new();
                let mut vd = Validator::new(block, data);
                for parm in &parms {
                    if let Some(token) = vd.field_value(parm) {
                        vec.push(token.clone());
                    } else {
                        let msg = format!("this scripted modifier needs parameter {parm}");
                        err(ErrorKey::Macro).msg(msg).loc(block).push();
                        return;
                    }
                }
                vd.unknown_value_fields(|key, _value| {
                    let msg = format!("this scripted modifier does not need parameter {key}");
                    let info = "supplying an unneeded parameter often causes a crash";
                    fatal(ErrorKey::Macro).msg(msg).info(info).loc(key).push();
                });
                let args: Vec<_> = parms.into_iter().zip(vec).collect();
                modifier.validate_macro_expansion(key, &args, data, sc);
            }
        }
    }
}

#[cfg(feature = "jomini")]
pub fn validate_scripted_modifier_calls(
    mut vd: Validator,
    data: &Everything,
    sc: &mut ScopeContext,
) {
    vd.unknown_fields(|key, bv| {
        if let Some(modifier) = data.scripted_modifiers.get(key.as_str()) {
            validate_scripted_modifier_call(key, bv, modifier, data, sc);
        } else {
            let msg = format!("unknown field `{key}`");
            warn(ErrorKey::UnknownField).msg(msg).loc(key).push();
        }
    });
}

pub fn validate_ai_chance(bv: &BV, data: &Everything, sc: &mut ScopeContext) {
    match bv {
        BV::Value(t) => _ = t.expect_number(),
        BV::Block(b) => validate_modifiers_with_base(b, data, sc),
    }
}

/// Validate the left-hand part of a `target = { target_scope }` block.
///
/// The caller is expected to have done `sc.open_builder()` before calling and then do `sc.close()` after calling.
/// Returns true iff validation was complete.
/// `qeq` is true if the scope chain is to the left of a ?= operator.
pub fn validate_scope_chain(
    token: &Token,
    data: &Everything,
    sc: &mut ScopeContext,
    qeq: bool,
) -> bool {
    let part_vec = partition(token);
    for i in 0..part_vec.len() {
        let mut part_flags = PartFlags::empty();
        if i == 0 {
            part_flags |= PartFlags::First;
        }
        if i + 1 == part_vec.len() {
            part_flags |= PartFlags::Last;
        }
        if qeq {
            part_flags |= PartFlags::Question;
        }
        let part = &part_vec[i];

        match part {
            Part::TokenArgument(part, func, arg) => {
                validate_argument(part_flags, part, func, arg, data, sc);
            }
            Part::Token(part) => {
                let part_lc = Lowercase::new(part.as_str());
                // prefixed scope transition, e.g. cp:councillor_steward
                if let Some((prefix, arg)) = part.split_once(':') {
                    #[allow(clippy::if_same_then_else)] // cfg attributes give a false positive here
                    // known prefix
                    if let Some(entry) = scope_prefix(&prefix) {
                        validate_argument_scope(part_flags, entry, part, &prefix, &arg, data, sc);
                    } else {
                        let msg = format!("unknown prefix `{prefix}:`");
                        err(ErrorKey::Validation).msg(msg).loc(prefix).push();
                        return false;
                    }
                } else if part_lc == "root" {
                    sc.replace_root();
                } else if part_lc == "prev" {
                    if !part_flags.contains(PartFlags::First) && !Game::is_imperator() {
                        warn_not_first(part);
                    }
                    sc.replace_prev();
                } else if part_lc == "this" {
                    sc.replace_this();
                } else if Game::is_hoi4() && part_lc == "from" {
                    #[cfg(feature = "hoi4")]
                    sc.replace_from();
                } else if Game::is_hoi4() && is_country_tag(part.as_str()) {
                    if !part_flags.contains(PartFlags::First) {
                        warn_not_first(part);
                    }
                    #[cfg(feature = "hoi4")]
                    data.verify_exists(Item::CountryTag, part);
                    #[cfg(feature = "hoi4")]
                    sc.replace(Scopes::Country, part.clone());
                } else if is_character_token(part.as_str(), data) {
                    #[cfg(feature = "hoi4")]
                    sc.replace(Scopes::Character, part.clone());
                } else if Game::is_hoi4() && part.is_integer() {
                    // TODO HOI4: figure out if a state id has to be the whole target
                    if !part_flags.contains(PartFlags::First) {
                        warn_not_first(part);
                    }
                    #[cfg(feature = "hoi4")]
                    data.verify_exists(Item::State, part);
                    #[cfg(feature = "hoi4")]
                    sc.replace(Scopes::State, part.clone());
                } else if let Some((inscopes, outscope)) = scope_to_scope(part, sc.scopes(data)) {
                    validate_inscopes(part_flags, part, inscopes, sc, data);
                    sc.replace(outscope, part.clone());
                } else {
                    let msg = format!("unknown token `{part}`");
                    err(ErrorKey::UnknownField).msg(msg).loc(part).push();
                    return false;
                }
            }
        }
    }
    true
}

pub fn validate_ifelse_sequence(block: &Block, key_if: &str, key_elseif: &str, key_else: &str) {
    let mut seen_if = false;
    for (key, block) in block.iter_definitions() {
        if key.is(key_if) {
            seen_if = true;
            continue;
        } else if key.is(key_elseif) {
            if !seen_if {
                let msg = format!("`{key_elseif} without preceding `{key_if}`");
                warn(ErrorKey::IfElse).msg(msg).loc(key).push();
            }
            seen_if = true;
            continue;
        } else if key.is(key_else) {
            if !seen_if {
                let msg = format!("`{key_else} without preceding `{key_if}`");
                warn(ErrorKey::IfElse).msg(msg).loc(key).push();
            }
            if block.has_key("limit") {
                // `else` with a `limit`, followed by another `else`, does work.
                seen_if = true;
                continue;
            }
        }
        seen_if = false;
    }
}

#[allow(dead_code)]
pub fn validate_numeric_range(
    block: &Block,
    data: &Everything,
    min: f64,
    max: f64,
    sev: Severity,
    conf: Confidence,
) {
    let mut vd = Validator::new(block, data);
    let mut count = 0;
    let mut prev = 0.0;

    for token in vd.values() {
        if let Some(n) = token.expect_number() {
            count += 1;
            if !(min..=max).contains(&n) {
                let msg = format!("expected number between {min} and {max}");
                report(ErrorKey::Range, sev).conf(conf).msg(msg).loc(token).push();
            }
            if count == 1 {
                prev = n;
            } else if count == 2 && n < prev {
                let msg = "expected second number to be bigger than first number";
                report(ErrorKey::Range, sev).conf(conf).msg(msg).loc(token).push();
            } else if count == 3 {
                let msg = "expected exactly 2 numbers";
                report(ErrorKey::Range, sev).strong().msg(msg).loc(block).push();
            }
        }
    }
}

pub fn validate_identifier(token: &Token, kind: &str, sev: Severity) {
    if token.as_str().contains('.') || token.as_str().contains(':') {
        let msg = format!("expected a {kind} here");
        report(ErrorKey::Validation, sev).msg(msg).loc(token).push();
    }
}

/// Camera colors must be hsv, and value can be > 1
#[cfg(feature = "jomini")]
pub fn validate_camera_color(block: &Block, data: &Everything) {
    let mut count = 0;
    // Get the color tag, as in color = hsv { 0.5 1.0 1.0 }
    let tag = block.tag.as_deref().map_or("rgb", Token::as_str);
    if tag == "hex" {
        validate_hex_color(block);
        return;
    }
    if tag != "hsv" {
        let msg = "camera colors should be in hsv";
        warn(ErrorKey::Colors).msg(msg).loc(block).push();
        validate_color(block, data);
        return;
    }

    for item in block.iter_items() {
        if let Some(t) = item.get_value() {
            t.check_number();
            if let Some(f) = t.get_number() {
                if count <= 1 && !(0.0..=1.0).contains(&f) {
                    let msg = "h and s values should be between 0.0 and 1.0";
                    err(ErrorKey::Colors).msg(msg).loc(t).push();
                }
            } else {
                let msg = "expected hsv value";
                err(ErrorKey::Colors).msg(msg).loc(t).push();
            }
            count += 1;
        }
    }
    if count != 3 {
        let msg = "expected 3 color values";
        err(ErrorKey::Colors).msg(msg).loc(block).push();
    }
}
