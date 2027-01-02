//! Validate triggers, which are parts of the script that specify yes or no conditions.

use bitflags::bitflags;

use std::str::FromStr;

use crate::block::{BV, Block, Comparator, Eq::*, Field};
use crate::context::{Reason, ScopeContext, Temporary};
#[cfg(feature = "jomini")]
use crate::data::genes::Gene;
#[cfg(feature = "jomini")]
use crate::data::trigger_localization::validate_trigger_localization;
use crate::date::Date;
use crate::desc::validate_desc;
use crate::effect::scope_effect;
use crate::everything::Everything;
use crate::game::Game;
use crate::helpers::is_country_tag;
use crate::helpers::stringify_choices;
#[cfg(feature = "hoi4")]
use crate::hoi4::effect_validation::validate_flag_name;
#[cfg(feature = "hoi4")]
use crate::hoi4::variables::validate_variable;
use crate::item::Item;
use crate::lowercase::Lowercase;
#[cfg(any(feature = "ck3", feature = "vic3", feature = "imperator"))]
use crate::modif::verify_modif_exists;
use crate::report::{ErrorKey, Severity, err, fatal, tips, warn};
use crate::scopes::{
    ArgumentValue, Scopes, needs_prefix, scope_iterator, scope_prefix, scope_to_scope,
    scope_to_scope_removed,
};
#[cfg(feature = "jomini")]
use crate::script_value::validate_script_value;
use crate::token::{Loc, Token};
use crate::tooltipped::Tooltipped;
use crate::validate::{
    ListType, precheck_iterator_fields, validate_identifier, validate_ifelse_sequence,
    validate_inside_iterator, validate_iterator_fields,
};
use crate::validator::Validator;

/// Look up a trigger token that evaluates to a trigger value.
///
/// `name` is the token. `data` is used in special cases to verify the name dynamically,
/// for example, `<lifestyle>_xp` is only a valid trigger if `<lifestyle>` is present in
/// the database.
///
/// Returns the inscopes valid for the trigger and the output trigger value type.
pub fn scope_trigger(name: &Token, data: &Everything) -> Option<(Scopes, Trigger)> {
    let scope_trigger = match Game::game() {
        #[cfg(feature = "ck3")]
        Game::Ck3 => crate::ck3::tables::triggers::scope_trigger,
        #[cfg(feature = "vic3")]
        Game::Vic3 => crate::vic3::tables::triggers::scope_trigger,
        #[cfg(feature = "imperator")]
        Game::Imperator => crate::imperator::tables::triggers::scope_trigger,
        #[cfg(feature = "eu5")]
        Game::Eu5 => crate::eu5::tables::triggers::scope_trigger,
        #[cfg(feature = "hoi4")]
        Game::Hoi4 => crate::hoi4::tables::triggers::scope_trigger,
    };
    scope_trigger(name, data)
}

/// The standard interface to trigger validation. Validates a trigger in the given [`ScopeContext`].
///
/// `tooltipped` determines what warnings are emitted related to tooltippability of the triggers
/// inside the block.
///
/// Returns true iff the trigger had side effects (such as saving scopes).
pub fn validate_trigger(
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    tooltipped: Tooltipped,
) -> bool {
    let vd = Validator::new(block, data);
    validate_trigger_internal(
        Lowercase::empty(),
        ListType::None,
        block,
        data,
        sc,
        vd,
        tooltipped,
        false,
    )
}

/// Like [`validate_trigger`] but specifies a maximum [`Severity`] for the reports emitted by this
/// validation. Used to validate triggers in item definitions that don't warrant the `Error` level.
///
/// Returns true iff the trigger had side effects (such as saving scopes).
#[allow(dead_code)]
pub fn validate_trigger_max_sev(
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    tooltipped: Tooltipped,
    max_sev: Severity,
) -> bool {
    let mut vd = Validator::new(block, data);
    vd.set_max_severity(max_sev);
    validate_trigger_internal(
        Lowercase::empty(),
        ListType::None,
        block,
        data,
        sc,
        vd,
        tooltipped,
        false,
    )
}

/// The interface to trigger validation when [`validate_trigger`] is too limited.
///
/// `caller` is the key that opened this trigger. It is used to determine which special cases apply.
/// For example, if `caller` is `trigger_if` then a `limit` block is expected.
///
/// `in_list` specifies whether this trigger is directly in an `any_` iterator. It is also used to
/// determine which special cases apply.
///
/// `negated` is true iff this trigger is tested in a negative sense, for example if it is
/// somewhere inside a `NOT = { ... }` block. `negated` is propagated to all sub-blocks and is
/// flipped when another `NOT` or similar is encountered inside this one.
///
/// Returns true iff the trigger had side effects (such as saving scopes).
// TODO: `in_list` could be removed if the code checks directly for the `any_` prefix instead.
#[allow(clippy::too_many_arguments)]
pub fn validate_trigger_internal(
    caller: &Lowercase,
    ltype: ListType,
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    mut vd: Validator,
    mut tooltipped: Tooltipped,
    negated: bool,
) -> bool {
    let mut side_effects = false;
    let max_sev = vd.max_severity();
    vd.set_case_sensitive(false);

    #[cfg(feature = "hoi4")]
    let caller = if Game::is_hoi4() && tooltipped == Tooltipped::Inner {
        &Lowercase::new_unchecked("custom_override_tooltip")
    } else {
        caller
    };

    // If this condition looks weird, it's because the negation from for example NOR has already
    // been applied to the `negated` value.
    if tooltipped == Tooltipped::FailuresOnly
        && ((negated && (caller == "and" || caller == "nand"))
            || (!negated && (caller == "or" || caller == "nor" || caller == "all_false")))
    {
        let true_negated = if caller == "nor" || caller == "all_false" || caller == "and" {
            "negated "
        } else {
            ""
        };
        let msg = format!(
            "{true_negated}{} is a too complex trigger to be tooltipped in a trigger that shows failures only.",
            caller.to_uppercase()
        );
        let info = "Try adding a custom_description or custom_tooltip, or simplifying the trigger";
        warn(ErrorKey::Tooltip).msg(msg).info(info).loc(block).push();
    }

    if block.num_items() == 1 {
        if caller == "and" {
            let msg = "AND with only one item inside is useless";
            let info = "you can remove the AND and just have the item there";
            tips(ErrorKey::Performance).msg(msg).info(info).loc(block).push();
        } else if caller == "or" {
            let msg = "OR with only one item inside is probably not what you intended";
            warn(ErrorKey::Logic).weak().msg(msg).loc(block).push();
        }
    }

    if caller == "trigger_if"
        || caller == "trigger_else_if"
        || caller == "trigger_else"
        || (Game::is_hoi4() && (caller == "if" || caller == "else_if" || caller == "else"))
    {
        if caller != "trigger_else" && caller != "else" {
            vd.req_field_warn("limit");
        }
        vd.field_validated_key_block("limit", |key, block, data| {
            if caller == "trigger_else" {
                let msg = "`trigger_else` with a `limit` does work, but may indicate a mistake";
                let info = "normally you would use `trigger_else_if` instead.";
                tips(ErrorKey::IfElse).msg(msg).info(info).loc(key).push();
            }
            side_effects |= validate_trigger(block, data, sc, Tooltipped::No);
        });
    } else {
        vd.ban_field("limit", || "`trigger_if`, `trigger_else_if` or `trigger_else`");
    }

    #[cfg(feature = "jomini")]
    if ltype == ListType::None {
        vd.ban_field("filter", || "lists");
    } else {
        vd.field_validated_block("filter", |block, data| {
            side_effects |= validate_trigger(block, data, sc, Tooltipped::No);
        });
    }

    validate_iterator_fields(caller, ltype, data, sc, &mut vd, &mut tooltipped, false);

    if ltype != ListType::None {
        validate_inside_iterator(caller, ltype, block, data, sc, &mut vd, tooltipped);
    }

    // TODO: the custom_description and custom_tooltip logic is duplicated for effects
    #[cfg(feature = "jomini")]
    if Game::is_jomini() {
        if caller == "custom_description" || caller == "custom_tooltip" {
            vd.req_field("text");
            if caller == "custom_tooltip" {
                vd.field_item("text", Item::Localization);
            } else if let Some(token) = vd.field_value("text") {
                validate_trigger_localization(token, data, tooltipped, negated);
            }
            vd.field_target_ok_this("subject", sc, Scopes::non_primitive());
        } else {
            vd.ban_field("text", || "`custom_description` or `custom_tooltip`");
            vd.ban_field("subject", || "`custom_description` or `custom_tooltip`");
        }
    }

    if caller == "custom_description" {
        // object and value are handled in the loop
    } else {
        vd.ban_field("object", || "`custom_description`");
    }

    if caller == "modifier" {
        // desc is handled in the loop
        // mark add and factor as known
        vd.multi_field("add");
        vd.multi_field("factor");
        vd.field_validated_block("trigger", |block, data| {
            side_effects |= validate_trigger(block, data, sc, Tooltipped::No);
        });
    } else {
        vd.ban_field("add", || "`modifier` or script values");
        vd.ban_field("factor", || "`modifier` blocks");
        vd.ban_field("desc", || "`modifier` or script values");
        vd.ban_field("trigger", || "`modifier` blocks");
    }

    if caller == "calc_true_if" {
        vd.req_field("amount");
        // TODO: verify these are integers
        vd.multi_field_any_cmp("amount");
    } else if ltype == ListType::None {
        vd.ban_field("amount", || "`calc_true_if`");
    }

    validate_ifelse_sequence(block, "trigger_if", "trigger_else_if", "trigger_else");

    vd.unknown_fields_any_cmp(|key, cmp, bv| {
        #[cfg(feature = "jomini")]
        if Game::is_jomini() && key.is("value") {
            validate_script_value(bv, data, sc);
            side_effects = true;
            return;
        }

        if key.is("desc") || key.is("DESC") {
            validate_desc(bv, data, sc);
            return;
        }

        if key.is("object") {
            if let Some(token) = bv.expect_value() {
                validate_target_ok_this(token, data, sc, Scopes::non_primitive());
            }
            return;
        }

        if let Some((it_type, it_name)) = key.split_once('_')
            && let Ok(ltype) = ListType::try_from(it_type.as_str())
            && let Some((inscopes, outscope)) = scope_iterator(&it_name, data, sc)
        {
            if !ltype.is_for_triggers() {
                let msg = format!("cannot use `{it_type}_` list in a trigger");
                err(ErrorKey::Validation).msg(msg).loc(key).push();
                return;
            }
            sc.expect(inscopes, &Reason::Token(key.clone()), data);
            if let Some(block) = bv.expect_block() {
                precheck_iterator_fields(ltype, it_name.as_str(), block, data, sc);
                sc.open_scope(outscope, key.clone());
                let mut vd = Validator::new(block, data);
                vd.set_max_severity(max_sev);
                side_effects |= validate_trigger_internal(
                    &Lowercase::new(it_name.as_str()),
                    ltype,
                    block,
                    data,
                    sc,
                    vd,
                    tooltipped,
                    negated,
                );
                sc.close();
            }
            return;
        }

        if caller == "weighted_calc_true_if" && data.get_trigger(key).is_some() {
            let msg =
                "scripted triggers don't work in `weighted_calc_true_if` (confirmed for 1.16)";
            err(ErrorKey::Bugs).msg(msg).loc(key).push();
        }

        side_effects |=
            validate_trigger_key_bv(key, cmp, bv, data, sc, tooltipped, negated, max_sev);
    });

    if caller == "modifier" {
        // check add and factor at the end, accounting for any temporary scope saved
        // elsewhere in the block.
        vd.multi_field_validated("add", |bv, data| {
            if Game::is_jomini() {
                #[cfg(feature = "jomini")]
                validate_script_value(bv, data, sc);
                side_effects = true;
            } else {
                // TODO HOI4
                let _ = &bv;
                let _ = &data;
            }
        });

        vd.multi_field_validated("factor", |bv, data| {
            if Game::is_jomini() {
                #[cfg(feature = "jomini")]
                validate_script_value(bv, data, sc);
                side_effects = true;
            } else {
                // TODO HOI4
                let _ = &bv;
                let _ = &data;
            }
        });
    }

    side_effects
}

/// Validate a trigger given its key and argument. It is like [`validate_trigger_internal`] except
/// that all special cases are assumed to have been handled. This is the interface used for the
/// `switch` effect, where the key and argument are not together in the script.
///
/// Returns true iff the trigger had side effects (such as saving scopes).
#[allow(clippy::too_many_arguments)] // nothing can be cut
pub fn validate_trigger_key_bv(
    key: &Token,
    cmp: Comparator,
    bv: &BV,
    data: &Everything,
    sc: &mut ScopeContext,
    tooltipped: Tooltipped,
    negated: bool,
    max_sev: Severity,
) -> bool {
    let mut side_effects = false;

    // Scripted trigger?
    if let Some(trigger) = data.get_trigger(key) {
        match bv {
            BV::Value(token) => {
                if !(token.is("yes") || token.is("no") || token.is("YES") || token.is("NO")) {
                    warn(ErrorKey::Validation).msg("expected yes or no").loc(token).push();
                }
                if !trigger.macro_parms().is_empty() {
                    fatal(ErrorKey::Macro).msg("expected macro arguments").loc(token).push();
                    return side_effects;
                }
                let negated = if token.is("no") { !negated } else { negated };
                // TODO: check side_effects
                trigger.validate_call(key, data, sc, tooltipped, negated);
            }
            BV::Block(block) => {
                let parms = trigger.macro_parms();
                if parms.is_empty() {
                    let msg = "this scripted trigger does not need macro arguments";
                    fatal(ErrorKey::Macro).msg(msg).loc(block).push();
                } else {
                    let mut vec = Vec::new();
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    for parm in &parms {
                        if let Some(token) = vd.field_value(parm) {
                            vec.push(token.clone());
                        } else {
                            let msg = format!("this scripted trigger needs parameter {parm}");
                            err(ErrorKey::Macro).msg(msg).loc(block).push();
                            return side_effects;
                        }
                    }
                    vd.unknown_value_fields(|key, _value| {
                        let msg = format!("this scripted trigger does not need parameter {key}");
                        let info = "supplying an unneeded parameter often causes a crash";
                        fatal(ErrorKey::Macro).msg(msg).info(info).loc(key).push();
                    });

                    let args: Vec<_> = parms.into_iter().zip(vec).collect();
                    // TODO: check side_effects
                    trigger.validate_macro_expansion(key, &args, data, sc, tooltipped, negated);
                }
            }
        }
        return side_effects;
    }

    // `10 < script value` is a valid trigger
    if key.is_number() {
        if Game::is_jomini() {
            #[cfg(feature = "jomini")]
            validate_script_value(bv, data, sc);
        } else {
            // TODO HOI4
        }
        return side_effects;
    }

    #[cfg(feature = "hoi4")]
    if Game::is_hoi4() && key.starts_with("var:") {
        validate_variable(key, data, sc, Severity::Error);
        sc.open_builder();
        sc.replace(Scopes::all_but_none(), key.clone());
        side_effects |= validate_trigger_rhs(key, cmp, bv, data, sc, tooltipped, negated, max_sev);
        return side_effects;
    }

    let part_vec = partition(key);
    sc.open_builder();
    for i in 0..part_vec.len() {
        let mut part_flags = PartFlags::empty();
        if i == 0 {
            part_flags |= PartFlags::First;
        }
        if i + 1 == part_vec.len() {
            part_flags |= PartFlags::Last;
        }
        if matches!(cmp, Comparator::Equals(Question)) {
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
                if let Some((prefix, mut arg)) = part.split_once(':') {
                    // event_id have multiple parts separated by `.`
                    let is_event_id = prefix.lowercase_is("event_id");
                    if is_event_id {
                        arg = key.split_once(':').unwrap().1;
                    }
                    if !validate_prefix(part_flags, part, &prefix, &arg, data, sc) {
                        sc.close();
                        return side_effects;
                    }
                    if is_event_id {
                        break; // force last part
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
                } else if data.script_value_exists(part.as_str()) {
                    // TODO: check side_effects
                    #[cfg(feature = "jomini")]
                    data.script_values.validate_call(part, data, sc);
                    sc.replace(Scopes::Value, part.clone());
                } else if !(is_removed_link_last(part, part_flags) && is_live_trigger(part, data))
                    && let Some((inscopes, outscope)) = scope_to_scope(part, sc.scopes(data))
                {
                    #[cfg(any(feature = "ck3", feature = "imperator"))]
                    if let Some((inscopes, trigger)) = scope_trigger(part, data) {
                        // If a trigger of the same name exists, and it's compatible with this
                        // location and scope context, then that trigger takes precedence.
                        // In CK3 (only `great_project_type`), that's only the bare name; in a
                        // chain, it's the link.
                        let precedence = if Game::is_ck3() {
                            part_flags.contains(PartFlags::First | PartFlags::Last)
                        } else {
                            part_flags.contains(PartFlags::Last)
                                && (inscopes.contains(Scopes::None)
                                    || sc.scopes(data).intersects(inscopes))
                        };
                        if precedence {
                            validate_inscopes(part_flags, part, inscopes, sc, data);
                            sc.close();
                            side_effects |= match_trigger_bv(
                                &trigger,
                                &part.clone(),
                                cmp,
                                bv,
                                data,
                                sc,
                                tooltipped,
                                negated,
                                max_sev,
                            );
                            return side_effects;
                        }
                    }
                    validate_inscopes(part_flags, part, inscopes, sc, data);
                    sc.replace(outscope, part.clone());
                } else if let Some((inscopes, trigger)) = scope_trigger(part, data) {
                    if !part_flags.contains(PartFlags::Last) {
                        let msg = format!("`{part}` should be the last part");
                        warn(ErrorKey::Validation).msg(msg).loc(part).push();
                        sc.close();
                        return side_effects;
                    }
                    if !part_flags.contains(PartFlags::First)
                        && trigger_comparevalue(part, data).is_none()
                    {
                        let msg = format!("`{part}` should be the only part");
                        warn(ErrorKey::Validation).msg(msg).loc(part).push();
                        sc.close();
                        return side_effects;
                    }
                    validate_inscopes(part_flags, part, inscopes, sc, data);
                    sc.close();
                    side_effects |= match_trigger_bv(
                        &trigger,
                        &part.clone(),
                        cmp,
                        bv,
                        data,
                        sc,
                        tooltipped,
                        negated,
                        max_sev,
                    );
                    return side_effects;
                } else if Game::is_hoi4() && is_country_tag(part.as_str()) {
                    if !part_flags.contains(PartFlags::First) {
                        warn_not_first(part);
                    }
                    #[cfg(feature = "hoi4")]
                    data.verify_exists(Item::CountryTag, part);
                    #[cfg(feature = "hoi4")]
                    sc.replace(Scopes::Country, part.clone());
                } else if Game::is_hoi4() && is_character_token(part.as_str(), data) {
                    #[cfg(feature = "hoi4")]
                    sc.replace(Scopes::Character, part.clone());
                } else if scope_effect(part, data).is_some() {
                    let msg = format!("`{part}` is an effect, and can't be used in a trigger");
                    err(ErrorKey::WrongUse).msg(msg).loc(part).push();
                    sc.close();
                    return side_effects;
                } else {
                    // TODO: warn if trying to use iterator here
                    let msg = format!("unknown token `{part}`");
                    err(ErrorKey::UnknownField).msg(msg).loc(part).push();
                    sc.close();
                    return side_effects;
                }
            }
        }
    }

    side_effects |= validate_trigger_rhs(key, cmp, bv, data, sc, tooltipped, negated, max_sev);
    side_effects
}

#[allow(clippy::too_many_arguments)] // nothing can be cut
pub fn validate_trigger_rhs(
    key: &Token,
    cmp: Comparator,
    bv: &BV,
    data: &Everything,
    sc: &mut ScopeContext,
    tooltipped: Tooltipped,
    negated: bool,
    max_sev: Severity,
) -> bool {
    let mut side_effects = false;

    if !matches!(cmp, Comparator::Equals(Single | Question)) {
        // At this point we don't know whether to expect a script value or a target at the
        // right-hand side. Check for target first; a target can be a script value so that
        // encompasses both if the `bv` is not a block.
        if matches!(cmp, Comparator::NotEquals | Comparator::Equals(Double))
            && bv.get_value().is_some()
        {
            let scopes = sc.scopes(data);
            sc.close();
            if let Some(token) = bv.expect_value() {
                validate_target_ok_this(token, data, sc, scopes);
            }
        } else if sc.can_be(Scopes::Value, data) {
            sc.close();
            // TODO: check side_effects
            #[cfg(feature = "jomini")]
            validate_script_value(bv, data, sc);
        } else {
            let msg = format!("unexpected comparator {cmp}");
            warn(ErrorKey::Validation).msg(msg).loc(key).push();
            sc.close();
        }
        return side_effects;
    }

    match bv {
        BV::Value(t) => {
            let scopes = sc.scopes(data);
            sc.close();
            validate_target_ok_this(t, data, sc, scopes);
        }
        BV::Block(b) => {
            sc.finalize_builder();
            let mut vd = Validator::new(b, data);
            vd.set_max_severity(max_sev);
            side_effects |= validate_trigger_internal(
                Lowercase::empty(),
                ListType::None,
                b,
                data,
                sc,
                vd,
                tooltipped,
                negated,
            );
            sc.close();
        }
    }

    side_effects
}

/// Implementation of the [`Trigger::Block`] variant and its friends. It takes a list of known
/// fields and their own `Trigger` validators, and checks that the given `block` contains only
/// fields from that list and validates them.
///
/// The field names may have a prefix to indicate how they are to be used.
/// * `?` means the field is optional
/// * `*` means the field is optional and may occur multiple times
/// * `+` means the field is required and may occur multiple times
///
/// The default is that the field is required and may occur only once.
///
/// Returns true iff the trigger had side effects (such as saving scopes).
fn match_trigger_fields(
    fields: &[(&str, Trigger)],
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    tooltipped: Tooltipped,
    negated: bool,
    max_sev: Severity,
) -> bool {
    let mut side_effects = false;
    let mut vd = Validator::new(block, data);
    vd.set_max_severity(max_sev);
    for (field, _) in fields {
        if let Some(opt) = field.strip_prefix('?') {
            vd.field_any_cmp(opt);
        } else if let Some(mlt) = field.strip_prefix('*') {
            vd.multi_field_any_cmp(mlt);
        } else if let Some(mlt) = field.strip_prefix('+') {
            vd.req_field(mlt);
            vd.multi_field_any_cmp(mlt);
        } else {
            vd.req_field(field);
            vd.field_any_cmp(field);
        }
    }

    for Field(key, cmp, bv) in block.iter_fields() {
        for (field, trigger) in fields {
            let fieldname = if let Some(opt) = field.strip_prefix('?') {
                opt
            } else if let Some(mlt) = field.strip_prefix('*') {
                mlt
            } else if let Some(mlt) = field.strip_prefix('+') {
                mlt
            } else {
                field
            };
            if key.is(fieldname) {
                side_effects |= match_trigger_bv(
                    trigger, key, *cmp, bv, data, sc, tooltipped, negated, max_sev,
                );
            }
        }
    }
    side_effects
}

/// Takes a [`Trigger`] and a trigger field, and validates that the constraints
/// specified by the `Trigger` hold.
///
/// Returns true iff the trigger had side effects (such as saving scopes).
#[allow(clippy::too_many_arguments)]
fn match_trigger_bv(
    trigger: &Trigger,
    name: &Token,
    cmp: Comparator,
    bv: &BV,
    data: &Everything,
    sc: &mut ScopeContext,
    tooltipped: Tooltipped,
    negated: bool,
    max_sev: Severity,
) -> bool {
    let mut side_effects = false;
    // True iff the comparator must be Comparator::Equals
    let mut must_be_eq = true;
    // True iff it's probably a mistake if the comparator is Comparator::Equals
    #[cfg(any(feature = "ck3", feature = "vic3", feature = "hoi4", feature = "eu5"))]
    let mut warn_if_eq = false;
    #[cfg(not(any(feature = "ck3", feature = "vic3", feature = "hoi4", feature = "eu5")))]
    let warn_if_eq = false;

    match trigger {
        Trigger::Boolean => {
            if let Some(token) = bv.expect_value() {
                validate_target(token, data, sc, Scopes::Bool);
            }
        }
        Trigger::CompareValue => {
            must_be_eq = false;
            // TODO: check side_effects
            if Game::is_jomini() {
                #[cfg(feature = "jomini")]
                validate_script_value(bv, data, sc);
            } else {
                #[cfg(feature = "hoi4")]
                if let Some(token) = bv.expect_value() {
                    validate_target(token, data, sc, Scopes::Value);
                }
            }
        }
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "hoi4", feature = "eu5"))]
        Trigger::CompareValueWarnEq => {
            must_be_eq = false;
            warn_if_eq = true;
            // TODO: check side_effects
            #[cfg(feature = "jomini")]
            validate_script_value(bv, data, sc);
            // TODO HOI4
        }
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
        Trigger::SetValue => {
            // TODO: check side_effects
            validate_script_value(bv, data, sc);
        }
        Trigger::CompareDate => {
            must_be_eq = false;
            if let Some(token) = bv.expect_value()
                && Date::from_str(token.as_str()).is_err()
            {
                let msg = format!("{name} expects a date value");
                warn(ErrorKey::Validation).msg(msg).loc(token).push();
            }
        }
        #[cfg(any(feature = "vic3", feature = "eu5"))]
        Trigger::ItemOrCompareValue(i) => {
            if let Some(token) = bv.expect_value()
                && !data.item_exists(*i, token.as_str())
            {
                must_be_eq = false;
                validate_target(token, data, sc, Scopes::Value);
            }
        }
        Trigger::Scope(s) => {
            if let Some(token) = bv.get_value() {
                validate_target(token, data, sc, *s);
            } else if s.contains(Scopes::Value) {
                // TODO: check side_effects
                #[cfg(feature = "jomini")]
                validate_script_value(bv, data, sc);
                // TODO HOI4
            } else {
                bv.expect_value();
            }
        }
        Trigger::ScopeOkThis(s) => {
            if let Some(token) = bv.get_value() {
                validate_target_ok_this(token, data, sc, *s);
            } else if s.contains(Scopes::Value) {
                // TODO: check side_effects
                #[cfg(feature = "jomini")]
                validate_script_value(bv, data, sc);
                // TODO HOI4
            } else {
                bv.expect_value();
            }
        }
        Trigger::Item(i) => {
            if let Some(token) = bv.expect_value() {
                data.verify_exists_max_sev(*i, token, max_sev);
            }
        }
        Trigger::ScopeOrItem(s, i) => {
            if let Some(token) = bv.expect_value()
                && !data.item_exists(*i, token.as_str())
            {
                validate_target(token, data, sc, *s);
            }
        }
        Trigger::Choice(choices) => {
            if let Some(token) = bv.expect_value()
                && !choices.iter().any(|c| token.is(c))
            {
                let msg = format!("unknown value {token} for {name}");
                let info = format!("valid values are: {}", stringify_choices(choices));
                warn(ErrorKey::Validation).msg(msg).info(info).loc(token).push();
            }
        }
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
        Trigger::CompareChoice(choices) => {
            must_be_eq = false;
            if let Some(token) = bv.expect_value()
                && !choices.contains(&token.as_str())
            {
                let msg = format!("{name} expects one of {}", stringify_choices(choices));
                warn(ErrorKey::Validation).msg(msg).loc(token).push();
            }
        }
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
        Trigger::CompareChoiceOrNumber(choices) => {
            must_be_eq = false;
            if let Some(token) = bv.expect_value()
                && !token.is_number()
                && !choices.contains(&token.as_str())
            {
                validate_target(token, data, sc, Scopes::Value);
            }
        }
        Trigger::Block(fields) => {
            if let Some(block) = bv.expect_block() {
                side_effects |=
                    match_trigger_fields(fields, block, data, sc, tooltipped, negated, max_sev);
            }
        }
        #[cfg(feature = "ck3")]
        Trigger::ScopeOrBlock(s, fields) => match bv {
            BV::Value(token) => {
                validate_target(token, data, sc, *s);
            }
            BV::Block(block) => {
                side_effects |=
                    match_trigger_fields(fields, block, data, sc, tooltipped, negated, max_sev);
            }
        },
        #[cfg(feature = "ck3")]
        Trigger::ItemOrBlock(i, fields) => match bv {
            BV::Value(token) => data.verify_exists_max_sev(*i, token, max_sev),
            BV::Block(block) => {
                side_effects |=
                    match_trigger_fields(fields, block, data, sc, tooltipped, negated, max_sev);
            }
        },
        #[cfg(feature = "ck3")]
        Trigger::IdentifierOrBlock(kind, fields) => match bv {
            BV::Value(token) => validate_identifier(token, kind, Severity::Error),
            BV::Block(block) => {
                side_effects |=
                    match_trigger_fields(fields, block, data, sc, tooltipped, negated, max_sev);
            }
        },
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
        Trigger::BlockOrCompareValue(fields) => match bv {
            BV::Value(t) => {
                validate_target(t, data, sc, Scopes::Value);
                must_be_eq = false;
            }
            BV::Block(b) => {
                side_effects |=
                    match_trigger_fields(fields, b, data, sc, tooltipped, negated, max_sev);
            }
        },
        #[cfg(feature = "ck3")]
        Trigger::ScopeList(s) => {
            if let Some(block) = bv.expect_block() {
                let mut vd = Validator::new(block, data);
                vd.set_max_severity(max_sev);
                for token in vd.values() {
                    validate_target(token, data, sc, *s);
                }
            }
        }
        #[cfg(feature = "ck3")]
        Trigger::ScopeCompare(s) => {
            if let Some(block) = bv.expect_block() {
                if block.iter_items().count() != 1 {
                    let msg = "unexpected number of items in block";
                    warn(ErrorKey::Validation).msg(msg).loc(block).push();
                }
                for Field(key, _, bv) in block.iter_fields_warn() {
                    validate_target(key, data, sc, *s);
                    if let Some(token) = bv.expect_value() {
                        validate_target(token, data, sc, *s);
                    }
                }
            }
        }
        #[cfg(feature = "ck3")]
        Trigger::CompareToScope(s) => {
            must_be_eq = false;
            if let Some(token) = bv.expect_value() {
                validate_target(token, data, sc, *s);
            }
        }
        Trigger::Control => {
            if let Some(block) = bv.expect_block() {
                let mut negated = negated;
                let name_lc = name.as_str().to_ascii_lowercase();
                if name_lc == "all_false"
                    || name_lc == "not"
                    || name_lc == "nand"
                    || name_lc == "nor"
                {
                    negated = !negated;
                }
                let mut tooltipped = tooltipped;
                if name_lc == "custom_description" {
                    tooltipped = Tooltipped::No;
                }
                let mut vd = Validator::new(block, data);
                vd.set_max_severity(max_sev);
                side_effects |= validate_trigger_internal(
                    &Lowercase::from_string_unchecked(name_lc),
                    ListType::None,
                    block,
                    data,
                    sc,
                    vd,
                    tooltipped,
                    negated,
                );
            }
        }
        Trigger::Special => {
            if name.is("exists") {
                if let Some(token) = bv.expect_value() {
                    let multipart = token.as_str().contains('.');
                    if token.is("yes") || token.is("no") {
                        let msg = "`exists = yes/no` does not work";
                        let info = if token.is("yes") {
                            "try `exists = this`"
                        } else {
                            "try `NOT = { exists = this }`"
                        };
                        warn(ErrorKey::Scopes).msg(msg).info(info).loc(token).push();
                    } else if token.starts_with("scope:") && !multipart {
                        // exists = scope:name is used to check if that scope name was set
                        if !negated {
                            sc.exists_scope(token.as_str().strip_prefix("scope:").unwrap(), token);
                        }
                    } else if token.starts_with("local_var:") && !multipart {
                        // exists = local_var:name is used to check if that local variable was set
                        if !negated {
                            sc.exists_local(
                                token.as_str().strip_prefix("local_var:").unwrap(),
                                token,
                            );
                        }
                    } else if (token.starts_with("global_var:") || token.starts_with("var:"))
                        && !multipart
                    {
                        // nothing
                    } else if token.starts_with("flag:") {
                        // exists = flag:$REASON$ is used in vanilla just to shut up their error.log,
                        // so accept it silently even though it's a no-op.
                    } else {
                        validate_target_ok_this(token, data, sc, Scopes::all_but_none());

                        if tooltipped.is_tooltipped()
                            && let Some(firstpart) = token.as_str().strip_suffix(".holder")
                        {
                            let msg = format!(
                                "could rewrite this as `{firstpart} = {{ is_title_created = yes }}`"
                            );
                            let info = "it gives a nicer tooltip";
                            tips(ErrorKey::Tooltip).msg(msg).info(info).loc(name).push();
                        }
                    }
                }
            } else if name.is("has_local_variable") {
                if let Some(token) = bv.expect_value() {
                    sc.exists_local(token.as_str(), token);
                }
            } else if name.is("has_local_variable_list") {
                if let Some(token) = bv.expect_value() {
                    sc.exists_local_list(token.as_str(), token);
                }
            } else if name.is("is_target_in_local_variable_list") {
                if let Some(block) = bv.expect_block() {
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    vd.req_field("name");
                    vd.req_field("target");
                    let name = vd.field_value("name").cloned();
                    for value in vd.multi_field_value("target") {
                        let target_scopes = name.as_ref().map_or(Scopes::all_but_none(), |name| {
                            sc.local_list_scopes(name.as_str(), data)
                        });
                        let outscopes = validate_target_ok_this(value, data, sc, target_scopes);
                        if let Some(ref name) = name {
                            sc.define_or_expect_local_list(name, outscopes, data);
                        }
                    }
                }
            } else if name.is("is_target_in_global_variable_list") {
                #[cfg(feature = "jomini")]
                if let Some(block) = bv.expect_block() {
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    vd.req_field("name");
                    vd.req_field("target");
                    let name = vd.field_value("name").cloned();
                    for value in vd.multi_field_value("target") {
                        let target_scopes = name.as_ref().map_or(Scopes::all_but_none(), |name| {
                            data.global_list_scopes.scopes(name.as_str())
                        });
                        let outscopes = validate_target_ok_this(value, data, sc, target_scopes);
                        if let Some(ref name) = name {
                            data.global_list_scopes.expect(name.as_str(), name, outscopes);
                        }
                    }
                }
            } else if name.is("is_target_in_variable_list") {
                #[cfg(feature = "jomini")]
                if let Some(block) = bv.expect_block() {
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    vd.req_field("name");
                    vd.req_field("target");
                    let name = vd.field_value("name").cloned();
                    for value in vd.multi_field_value("target") {
                        let target_scopes = name.as_ref().map_or(Scopes::all_but_none(), |name| {
                            data.variable_list_scopes.scopes(name.as_str())
                        });
                        let outscopes = validate_target_ok_this(value, data, sc, target_scopes);
                        if let Some(ref name) = name {
                            data.variable_list_scopes.expect(name.as_str(), name, outscopes);
                        }
                    }
                }
            } else if name.is("local_variable_list_size") {
                #[cfg(feature = "jomini")]
                if let Some(block) = bv.expect_block() {
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    vd.req_field("name");
                    vd.req_field("value");
                    if let Some(name) = vd.field_value("name") {
                        sc.define_or_expect_local_list(name, Scopes::all_but_none(), data);
                    }
                    vd.multi_field_validated_any_cmp("value", |bv, data| {
                        validate_script_value(bv, data, sc);
                    });
                }
            } else if name.is("custom_tooltip") {
                match bv {
                    BV::Value(t) => data.verify_exists_max_sev(Item::Localization, t, max_sev),
                    BV::Block(b) => {
                        let mut vd = Validator::new(b, data);
                        vd.set_max_severity(max_sev);
                        side_effects |= validate_trigger_internal(
                            &Lowercase::new(name.as_str()),
                            ListType::None,
                            b,
                            data,
                            sc,
                            vd,
                            Tooltipped::No,
                            negated,
                        );
                    }
                }
            } else if name.is("has_gene") {
                #[cfg(feature = "jomini")]
                if let Some(block) = bv.expect_block() {
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    vd.field_item("category", Item::GeneCategory);
                    if let Some(category) = block.get_field_value("category")
                        && let Some(template) = vd.field_value("template")
                    {
                        Gene::verify_has_template(category.as_str(), template, data);
                    }
                }
            } else if name.is("has_situation_top_phase_parameter")
                || name.is("has_sub_region_phase_parameter")
            {
                // Vanilla checks both the phase's own parameters and those of its modifier sets
                #[cfg(feature = "ck3")]
                if let Some(token) = bv.expect_value()
                    && !data.item_exists(Item::SituationPhaseParameter, token.as_str())
                {
                    let itype = Item::SituationParticipantGroupParameter;
                    data.verify_exists_max_sev(itype, token, max_sev);
                }
            } else if name.is("is_puppet_action_valid") {
                #[cfg(feature = "ck3")]
                if let Some(token) = bv.expect_value() {
                    data.verify_exists_max_sev(Item::PuppetAction, token, max_sev);
                    // The docs say the game errors if the action is not `type = trigger`
                    if let Some((_, block)) =
                        data.database.get_key_block(Item::PuppetAction, token.as_str())
                        && !block.field_value_is("type", "trigger")
                    {
                        let msg = "puppet action needs `type = trigger`";
                        let sev = Severity::Error.at_most(max_sev);
                        crate::report::report(ErrorKey::Validation, sev).msg(msg).loc(token).push();
                    }
                }
            } else if name.is("modifier_value") {
                // The docs: "Checks the current value of the given modifier type on the scoped
                // character."
                #[cfg(feature = "ck3")]
                if let Some(block) = bv.expect_block() {
                    let fields =
                        &[("type", Trigger::UncheckedValue), ("+value", Trigger::CompareValue)];
                    side_effects |=
                        match_trigger_fields(fields, block, data, sc, tooltipped, negated, max_sev);
                    if let Some(token) = block.get_field_value("type") {
                        let kinds = crate::ck3::modif::ModifKinds::Character;
                        verify_modif_exists(token, data, kinds, Severity::Warning.at_most(max_sev));
                    }
                }
            } else if name.is("save_temporary_opinion_value_as") {
                if let Some(block) = bv.expect_block() {
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    vd.req_field("name");
                    vd.req_field("target");
                    vd.field_target("target", sc, Scopes::Character);
                    if let Some(name) = vd.field_value("name") {
                        sc.define_name_token(name.as_str(), Scopes::Value, name, Temporary::Yes);
                        side_effects = true;
                    }
                }
            } else if name.is("save_temporary_scope_value_as") {
                #[cfg(feature = "jomini")]
                if let Some(block) = bv.expect_block() {
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    vd.req_field("name");
                    vd.req_field("value");
                    vd.field_validated("value", |bv, data| match bv {
                        BV::Value(token) => {
                            validate_target(token, data, sc, Scopes::primitive());
                        }
                        BV::Block(_) => validate_script_value(bv, data, sc),
                    });
                    // TODO: figure out the scope type of `value` and use that
                    if let Some(name) = vd.field_value("name") {
                        sc.define_name_token(
                            name.as_str(),
                            Scopes::primitive(),
                            name,
                            Temporary::Yes,
                        );
                        side_effects = true;
                    }
                }
            } else if name.is("save_temporary_scope_as") {
                if let Some(name) = bv.expect_value() {
                    sc.save_current_scope(name.as_str(), Temporary::Yes);
                    side_effects = true;
                }
            } else if name.is("weighted_calc_true_if") {
                if let Some(block) = bv.expect_block() {
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    if let Some(bv) = vd.field_any_cmp("amount")
                        && let Some(token) = bv.expect_value()
                    {
                        token.expect_number();
                    }
                    for (_, block) in vd.integer_blocks() {
                        let vd = Validator::new(block, data);
                        side_effects |= validate_trigger_internal(
                            &Lowercase::new_unchecked("weighted_calc_true_if"),
                            ListType::None,
                            block,
                            data,
                            sc,
                            vd,
                            tooltipped,
                            false,
                        );
                        if block.num_items() > 1 {
                            let msg = "`weighted_calc_true_if` accepts only one trigger per weight (confirmed for 1.16)";
                            let info = "and no scripted triggers";
                            err(ErrorKey::Bugs).msg(msg).info(info).loc(block).push();
                        }
                    }
                }
            } else if name.is("switch") {
                if let Some(block) = bv.expect_block() {
                    let mut vd = Validator::new(block, data);
                    vd.set_max_severity(max_sev);
                    vd.req_field("trigger");
                    if let Some(target) = vd.field_value("trigger") {
                        let target = target.clone();
                        let mut count = 0;
                        vd.set_allow_questionmark_equals(true);
                        vd.unknown_block_fields(|key, block| {
                            count += 1;
                            if !key.is("fallback") {
                                let synthetic_bv = BV::Value(key.clone());
                                validate_trigger_key_bv(
                                    &target,
                                    Comparator::Equals(Single),
                                    &synthetic_bv,
                                    data,
                                    sc,
                                    tooltipped,
                                    negated,
                                    max_sev,
                                );
                            }
                            side_effects |= validate_trigger(block, data, sc, tooltipped);
                        });
                        if count == 0 {
                            let msg = "switch with no branches";
                            err(ErrorKey::Logic).msg(msg).loc(name).push();
                        }
                    }
                }
            } else if name.is("add_to_temporary_list") {
                if let Some(value) = bv.expect_value() {
                    sc.define_or_expect_list_this(value, data, Temporary::Yes);
                    side_effects = true;
                }
            } else if name.is("is_in_list") {
                if let Some(value) = bv.expect_value() {
                    sc.expect_list(value, data);
                }
            } else if name.is("is_researching_technology") {
                #[cfg(feature = "vic3")]
                if let Some(value) = bv.expect_value()
                    && !value.is("any")
                {
                    data.verify_exists(Item::Technology, value);
                }
            } else if name.is("has_trait_xp") {
                #[cfg(feature = "ck3")]
                if let Some(block) = bv.expect_block() {
                    validate_has_trait_xp(block, data, sc, max_sev);
                }
            }
            // TODO: time_of_year
        }
        #[cfg(feature = "hoi4")]
        Trigger::Iterator(ltype, outscope) => {
            let it_name = name.split_once('_').unwrap().1;
            if let Some(block) = bv.expect_block() {
                precheck_iterator_fields(*ltype, it_name.as_str(), block, data, sc);
                sc.open_scope(*outscope, name.clone());
                let mut vd = Validator::new(block, data);
                vd.set_max_severity(max_sev);
                side_effects |= validate_trigger_internal(
                    &Lowercase::new(it_name.as_str()),
                    *ltype,
                    block,
                    data,
                    sc,
                    vd,
                    tooltipped,
                    negated,
                );
                sc.close();
            }
        }
        Trigger::Identifier(kind) => {
            if let Some(token) = bv.expect_value() {
                validate_identifier(token, kind, Severity::Error);
            }
        }
        #[cfg(feature = "hoi4")]
        Trigger::Flag => {
            if let Some(token) = bv.expect_value() {
                if tooltipped.is_tooltipped() && !token.as_str().contains('@') {
                    data.verify_exists(Item::Localization, token);
                }
                validate_flag_name(token);
            }
        }
        #[cfg(feature = "hoi4")]
        Trigger::FlagOrBlock(fields) => {
            if name.is("has_unit_leader_flag") {
                let msg = "deprecated in favor of has_character_flag";
                warn(ErrorKey::Deprecated).msg(msg).loc(name).push();
            }

            match bv {
                BV::Value(token) => {
                    if tooltipped.is_tooltipped() && !token.as_str().contains('@') {
                        data.verify_exists(Item::Localization, token);
                    }
                    validate_flag_name(token);
                }
                BV::Block(block) => {
                    side_effects |=
                        match_trigger_fields(fields, block, data, sc, tooltipped, negated, max_sev);
                }
            }
        }
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
        Trigger::Removed(msg, info) => {
            err(ErrorKey::Removed).msg(*msg).info(*info).loc(name).push();
        }
        Trigger::UncheckedValue => {
            bv.expect_value();
            side_effects = true; // have to assume it's possible
        }
        Trigger::UncheckedTodo => {
            side_effects = true; // have to assume it's possible
        }
    }

    if matches!(cmp, Comparator::Equals(_)) {
        if warn_if_eq {
            let msg = format!(
                "`{name} {cmp}` means exactly equal to that amount, which is usually not what you want"
            );
            warn(ErrorKey::Logic).msg(msg).loc(name).push();
        }
    } else if must_be_eq {
        let msg = format!("unexpected comparator {cmp}");
        warn(ErrorKey::Validation).msg(msg).loc(name).push();
    }
    side_effects
}

/// Return true if `part` is the last part of a chain and names a link that was removed.
/// A trigger of the same name then takes its place.
fn is_removed_link_last(part: &Token, part_flags: PartFlags) -> bool {
    part_flags.contains(PartFlags::Last)
        && scope_to_scope_removed(&part.as_str().to_ascii_lowercase()).is_some()
}

/// Return true if `part` names a trigger that is not marked as removed.
fn is_live_trigger(part: &Token, data: &Everything) -> bool {
    match scope_trigger(part, data) {
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
        Some((_, Trigger::Removed(..))) => false,
        Some(_) => true,
        None => false,
    }
}

/// Validate that `token` is valid as the right-hand side of a field.
///
/// `outscopes` is the set of scope types that this target is allowed to produce.
/// * Example: in `has_claim_on = title:e_byzantium`, the target is `title:e_byzantium` and it
///   should produce a [`Scopes::LandedTitle`] scope in order to be valid for `has_claim_on`.
///
/// Returns the best guess about the scope type that this target resolves to.
pub fn validate_target_ok_this(
    token: &Token,
    data: &Everything,
    sc: &mut ScopeContext,
    outscopes: Scopes,
) -> Scopes {
    if token.is_number() {
        #[allow(unused_mut)] // only needs mut for hoi4
        let mut number_scope = Scopes::Value;
        #[cfg(feature = "hoi4")]
        if Game::is_hoi4() && data.item_exists(Item::State, token.as_str()) {
            number_scope |= Scopes::State;
        }
        if !outscopes.intersects(number_scope | Scopes::None) {
            let msg = format!("expected {outscopes}");
            warn(ErrorKey::Scopes).msg(msg).loc(token).push();
        }
        return number_scope;
    }
    #[cfg(feature = "hoi4")]
    if Game::is_hoi4() {
        if token.starts_with("var:")
            || token.starts_with("global.")
            || token.as_str().contains('^')
            || token.as_str().contains('@')
            || token.as_str().contains('?')
        {
            validate_variable(token, data, sc, Severity::Error);
            return Scopes::all_but_none();
        }
        if data.variables.variable_exists(token.as_str()) {
            return Scopes::all_but_none();
        }
    }
    let part_vec = partition(token);
    sc.open_builder();
    for i in 0..part_vec.len() {
        let mut part_flags = PartFlags::empty();
        if i == 0 {
            part_flags |= PartFlags::First;
        }
        if i + 1 == part_vec.len() {
            part_flags |= PartFlags::Last;
        }
        let part = &part_vec[i];

        match part {
            Part::TokenArgument(part, func, arg) => {
                validate_argument(part_flags, part, func, arg, data, sc);
            }
            Part::Token(part) => {
                let part_lc = Lowercase::new(part.as_str());
                // prefixed scope transition, e.g. cp:councillor_steward
                if let Some((prefix, mut arg)) = part.split_once(':') {
                    // event_id have multiple parts separated by `.`
                    let is_event_id = prefix.lowercase_is("event_id");
                    if is_event_id {
                        arg = token.split_once(':').unwrap().1;
                    }
                    if !validate_prefix(part_flags, part, &prefix, &arg, data, sc) {
                        sc.close();
                        return Scopes::all();
                    }
                    if is_event_id {
                        break; // force last part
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
                } else if data.script_value_exists(part.as_str()) {
                    // TODO: check side_effects
                    #[cfg(feature = "jomini")]
                    data.script_values.validate_call(part, data, sc);
                    // A `yes` or `no` script value is a boolean here, but not on the
                    // left-hand side (verified in CK3 1.21.2).
                    let scopes = if data.script_value_is_bool(part.as_str()) {
                        Scopes::Bool
                    } else {
                        Scopes::Value
                    };
                    sc.replace(scopes, part.clone());
                } else if !(is_removed_link_last(part, part_flags)
                    && trigger_comparevalue(part, data).is_some())
                    && let Some((inscopes, outscope)) = scope_to_scope(part, sc.scopes(data))
                {
                    #[cfg(feature = "imperator")]
                    if let Some(inscopes) = trigger_comparevalue(part, data) {
                        // If a trigger of the same name exists, and it's compatible with this
                        // location and scope context, then that trigger takes precedence.
                        if part_flags.contains(PartFlags::Last)
                            && (inscopes.contains(Scopes::None)
                                || sc.scopes(data).intersects(inscopes))
                        {
                            validate_inscopes(part_flags, part, inscopes, sc, data);
                            sc.replace(Scopes::Value, part.clone());
                            continue;
                        }
                    }
                    validate_inscopes(part_flags, part, inscopes, sc, data);
                    sc.replace(outscope, part.clone());
                } else if let Some(inscopes) = trigger_comparevalue(part, data) {
                    if !part_flags.contains(PartFlags::Last) {
                        let msg = format!("`{part}` should be the last part");
                        warn(ErrorKey::Validation).msg(msg).loc(part).push();
                        sc.close();
                        return Scopes::all();
                    }
                    validate_inscopes(part_flags, part, inscopes, sc, data);
                    sc.replace(Scopes::Value, part.clone());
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
                    #[cfg(feature = "hoi4")]
                    data.verify_exists(Item::State, part);
                    #[cfg(feature = "hoi4")]
                    sc.replace(Scopes::State, part.clone());
                } else {
                    // See if the user forgot a prefix like `faith:` or `culture:`
                    let mut opt_info = None;
                    if part_flags.contains(PartFlags::First | PartFlags::Last)
                        && let Some(prefix) = needs_prefix(part.as_str(), data, outscopes)
                    {
                        opt_info = Some(format!("did you mean `{prefix}:{part}` ?"));
                    }

                    // TODO: warn if trying to use iterator here
                    let msg = format!("unknown token `{part}`");
                    err(ErrorKey::UnknownField).msg(msg).opt_info(opt_info).loc(part).push();
                    sc.close();
                    return Scopes::all();
                }
            }
        }
    }
    let (final_scopes, because) = sc.scopes_reason(data);
    if !outscopes.intersects(final_scopes | Scopes::None) {
        let part = &part_vec[part_vec.len() - 1];
        let msg = format!("`{part}` produces {final_scopes} but expected {outscopes}");
        // Must not be at the same location to avoid spurious error messages
        let opt_loc = (part.loc() != because.token().loc).then(|| because.token());
        let msg2 = format!("scope was {}", because.msg());
        warn(ErrorKey::Scopes).msg(msg).loc(part).opt_loc_msg(opt_loc, msg2).push();
    }
    sc.close();
    final_scopes
}

/// Just like [`validate_target_ok_this`], but warns if the target is a literal `this` because that
/// is usually a mistake.
pub fn validate_target(
    token: &Token,
    data: &Everything,
    sc: &mut ScopeContext,
    outscopes: Scopes,
) -> Scopes {
    if token.is("this") {
        let msg = "target `this` makes no sense here";
        warn(ErrorKey::UseOfThis).msg(msg).loc(token).push();
    }
    validate_target_ok_this(token, data, sc, outscopes)
}

/// A part in a token chain
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// A simple token
    Token(Token),
    /// Whole part, function and argument tokens
    TokenArgument(Token, Token, Token),
}

impl std::fmt::Display for Part {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Part::Token(token) => token.fmt(f),
            Part::TokenArgument(part, _, _) => part.fmt(f),
        }
    }
}

impl Part {
    fn loc(&self) -> Loc {
        match self {
            Part::Token(t) | Part::TokenArgument(t, _, _) => t.loc,
        }
    }
}

/// This function partitions the input token into parts separated by `.`. Each part may contain either a token
/// or a token-argument pair when using the `()`-syntax, e.g. `"prowess_diff(liege)"`. It does not validate the tokens
/// or arguments, but simply parses and detects any syntactical errors.
pub fn partition(token: &Token) -> Vec<Part> {
    let mut parts = Vec::new();

    let mut has_part_argument = false;
    let mut has_part_argument_erred = false;
    let mut paren_depth = 0;
    let (mut part_idx, mut part_col) = (0, 0);
    let (mut first_paren_idx, mut first_paren_col) = (0, 0);
    let (mut second_paren_idx, mut second_paren_col) = (0, 0);

    for (col, (idx, ch)) in token.as_str().char_indices().enumerate() {
        let col = u32::try_from(col).expect("internal error: 2^32 columns");
        match ch {
            '.' => {
                if paren_depth == 0 {
                    if part_idx == idx {
                        // Empty part; err but skip it since it's likely a typo
                        let mut loc = token.loc;
                        loc.column += col;
                        err(ErrorKey::Validation).msg("empty part").loc(loc).push();
                    } else if !has_part_argument {
                        // The just completed part has no argument
                        let mut part_loc = token.loc;
                        part_loc.column += part_col;
                        #[allow(unused_mut)]
                        let mut part_token = token.subtoken(part_idx..idx, part_loc);
                        #[cfg(feature = "imperator")]
                        // Imperator has a `hidden:` prefix that can go before other prefixes so it
                        // has to be handled specially.
                        if let Some(hidden_arg) = part_token.strip_prefix("hidden:") {
                            part_token = hidden_arg;
                        }
                        parts.push(Part::Token(part_token));
                    }
                    has_part_argument = false;
                    has_part_argument_erred = false;
                    part_col = col + 1;
                    part_idx = idx + 1;
                }
            }
            '(' => {
                if paren_depth == 0 {
                    first_paren_col = col;
                    first_paren_idx = idx;
                } else if paren_depth == 1 {
                    second_paren_col = col;
                    second_paren_idx = idx;
                }

                paren_depth += 1;
            }
            ')' => {
                if paren_depth == 0 {
                    // Missing opening parenthesis `(`
                    let mut loc = token.loc;
                    loc.column += col;
                    err(ErrorKey::Validation)
                        .msg("closing without opening parenthesis `(`")
                        .loc(loc)
                        .push();
                } else if paren_depth == 1 {
                    // Argument between parentheses
                    let mut func_loc = token.loc;
                    func_loc.column += part_col;
                    let func_token = token.subtoken(part_idx..first_paren_idx, func_loc);

                    let mut arg_loc = token.loc;
                    arg_loc.column += first_paren_col + 1;
                    let arg_token = token.subtoken_stripped(first_paren_idx + 1..idx, arg_loc);

                    parts.push(Part::TokenArgument(token.clone(), func_token, arg_token));
                    has_part_argument = true;
                    paren_depth -= 1;
                } else if paren_depth == 2 {
                    // Cannot have nested parentheses
                    let mut loc = token.loc;
                    loc.column += second_paren_col;
                    let nested_paren_token = token.subtoken(second_paren_idx..=idx, loc);
                    err(ErrorKey::Validation)
                        .msg("cannot have nested parentheses")
                        .loc(nested_paren_token)
                        .push();
                    paren_depth -= 1;
                }
            }
            _ => {
                // an argument can only be the last part or followed by dot `.` AND hasn't erred from it yet
                if has_part_argument && !has_part_argument_erred {
                    let mut loc = token.loc;
                    loc.column += col;
                    err(ErrorKey::Validation)
                        .msg("argument can only be the last part or followed by dot `.`")
                        .loc(loc)
                        .push();
                    has_part_argument_erred = true;
                }
            }
        }
    }

    if paren_depth > 0 {
        // Missing closing parenthesis `)`
        let mut loc = token.loc;
        loc.column += first_paren_col;
        let broken_token = token.subtoken(first_paren_idx.., loc);
        err(ErrorKey::Validation)
            .msg("opening without closing parenthesis `)`")
            .loc(broken_token)
            .push();
    }

    if part_idx == token.as_str().len() {
        // Trailing `.`
        let mut loc = token.loc;
        loc.column += part_col;
        err(ErrorKey::Validation).msg("trailing dot `.`").loc(loc).push();
    } else if !has_part_argument {
        // final part (without argument)
        let mut part_loc = token.loc;
        part_loc.column += part_col;
        // SAFETY: part_idx < token.as_str.len()
        #[allow(unused_mut)]
        let mut part_token = token.subtoken(part_idx.., part_loc);
        #[cfg(feature = "imperator")]
        // see above
        if let Some(hidden_arg) = part_token.strip_prefix("hidden:") {
            part_token = hidden_arg;
        }
        parts.push(Part::Token(part_token));
    }
    parts
}

bitflags! {
    // Attributes can be applied to flags types
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PartFlags: u8 {
        const First = 0b_0000_0001;
        const Last = 0b_0000_0010;
        const Question = 0b_0000_0100;
    }
}

#[inline]
pub fn warn_not_first(name: &Token) {
    let msg = format!("`{name}:` makes no sense except as first part");
    warn(ErrorKey::Validation).msg(msg).loc(name).push();
}

pub fn validate_inscopes(
    part_flags: PartFlags,
    name: &Token,
    inscopes: Scopes,
    sc: &mut ScopeContext,
    data: &Everything,
) {
    // If the part does not use its inscope then any parts that come before it are useless
    // and probably indicate a mistake is being made.
    if inscopes == Scopes::None && !part_flags.contains(PartFlags::First) {
        warn_not_first(name);
    }
    sc.expect(inscopes, &Reason::Token(name.clone()), data);
}

#[allow(unused_variables)] // imperator does not use sc
fn validate_argument_internal(
    arg: &Token,
    validation: ArgumentValue,
    data: &Everything,
    sc: &mut ScopeContext,
) {
    match validation {
        ArgumentValue::Item(item) => data.verify_exists(item, arg),
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
        ArgumentValue::Scope(scope) => {
            let stash = sc.stash_builder();
            validate_target_ok_this(arg, data, sc, scope);
            sc.unstash_builder(stash);
        }
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
        ArgumentValue::ScopeOrItem(scope, item) => {
            if !data.item_exists(item, arg.as_str()) {
                let stash = sc.stash_builder();
                validate_target_ok_this(arg, data, sc, scope);
                sc.unstash_builder(stash);
            }
        }
        #[cfg(feature = "ck3")]
        ArgumentValue::TraitTrack => {
            if let Some((traitname, track)) = arg.split_once('|') {
                // TODO: verify that the track belongs to this trait
                data.verify_exists(Item::Trait, &traitname);
                data.verify_exists(Item::TraitTrack, &track);
            } else if !data.item_exists(Item::Trait, arg.as_str()) {
                let stash = sc.stash_builder();
                validate_target(arg, data, sc, Scopes::Trait);
                sc.unstash_builder(stash);
            }
        }
        #[cfg(feature = "eu5")]
        ArgumentValue::Multiple(specs) => {
            let args = arg.split('|');
            // TODO: EU5 if the arguments are all mandatory, also check for not enough arguments
            if args.len() > specs.len() {
                let msg = format!("too many arguments for trigger; expected {}", specs.len());
                warn(ErrorKey::Validation).msg(msg).loc(&args[specs.len()]).push();
            } else if args.len() < specs.len() {
                let msg = format!("too few arguments for trigger; expected {}", specs.len());
                warn(ErrorKey::Validation).msg(msg).loc(arg).push();
            }
            for (arg, spec) in args.into_iter().zip(specs) {
                validate_argument_internal(&arg, *spec, data, sc);
            }
        }
        #[cfg(any(feature = "ck3", feature = "vic3", feature = "imperator", feature = "eu5"))]
        ArgumentValue::Modif => {
            // TODO: deduce the ModifKinds from the `this` scope
            match Game::game() {
                // Its only user, modifier_value, takes a modifier of the scoped character
                #[cfg(feature = "ck3")]
                Game::Ck3 => verify_modif_exists(
                    arg,
                    data,
                    crate::ck3::modif::ModifKinds::Character,
                    Severity::Warning,
                ),
                #[cfg(feature = "vic3")]
                Game::Vic3 => verify_modif_exists(
                    arg,
                    data,
                    crate::vic3::modif::ModifKinds::all(),
                    Severity::Warning,
                ),
                #[cfg(feature = "imperator")]
                Game::Imperator => verify_modif_exists(
                    arg,
                    data,
                    crate::imperator::modif::ModifKinds::all(),
                    Severity::Warning,
                ),
                #[allow(unreachable_patterns)]
                _ => unreachable!(),
            }
        }
        #[cfg(any(feature = "vic3", feature = "ck3", feature = "eu5"))]
        ArgumentValue::Identifier(kind) => {
            validate_identifier(arg, kind, Severity::Error);
        }
        #[cfg(feature = "ck3")]
        ArgumentValue::Index => {
            if arg.expect_integer().is_some_and(|i| i < 1) {
                err(ErrorKey::Range).msg("index starts at 1").loc(arg).push();
            }
        }
        ArgumentValue::UncheckedValue => (),
        #[cfg(feature = "ck3")]
        ArgumentValue::Removed(version, info) => {
            let msg = format!("removed in {version}");
            err(ErrorKey::Removed).msg(msg).info(info).loc(arg).push();
        }
    }
}

/// Validate the `has_trait_xp` trigger block: `trait` and `value` are required, `track` is
/// required iff the trait has a `tracks` block with multiple entries, otherwise should not be
/// provided.
#[cfg(feature = "ck3")]
fn validate_has_trait_xp(block: &Block, data: &Everything, _sc: &mut ScopeContext, max_sev: Severity) {
    let mut vd = Validator::new(block, data);
    vd.set_max_severity(max_sev);
    vd.set_case_sensitive(false);

    vd.req_field("trait");
    vd.req_field("value");

    let trait_token = vd.field_value("trait").cloned();
    let track_bv = vd.field_any_cmp("track");
    let track_token = track_bv.and_then(|bv| bv.expect_value().cloned());

    let tracks_count = trait_token
        .as_ref()
        .filter(|t| data.item_exists(Item::Trait, t.as_str()))
        .map_or(0, |t| data.traits.tracks_block_count_lc(&Lowercase::new(t.as_str())));

    if tracks_count >= 2 {
        if track_token.is_none() {
            let msg = "`track` is required for traits with multiple tracks";
            let info = "Usage: `has_trait_xp = { trait = <trait_key> track = <track_key> value = <script_value> }`";
            err(ErrorKey::FieldMissing).msg(msg).info(info).loc(block).push();
        } else if let Some(track) = track_token {
            let trait_name = trait_token.as_ref().map_or("", Token::as_str);
            if !data.traits.track_exists(track.as_str()) {
                let msg = format!("track `{track}` does not exist for trait `{trait_name}`");
                err(ErrorKey::Validation).msg(msg).loc(&track).push();
            }
        }
    } else if tracks_count == 0 && track_token.is_some() {
        let msg = "`track` should not be provided for traits without a `tracks` block";
        let info = "See `has_trait_xp`: track name is required only if the trait has multiple tracks";
        warn(ErrorKey::Validation).msg(msg).info(info).loc(block).push();
    }

    // Report unknown fields
    for Field(key, _, _) in block.iter_fields() {
        let name = key.as_str();
        if name != "trait" && name != "track" && name != "value" {
            let msg = format!("unknown field `{name}` in `has_trait_xp`");
            warn(ErrorKey::UnknownField).msg(msg).loc(key).push();
        }
    }
}

/// Validate for scope and not trigger arguments
pub fn validate_argument_scope(
    part_flags: PartFlags,
    (inscopes, outscopes, validation): (Scopes, Scopes, ArgumentValue),
    part: &Token,
    func: &Token,
    arg: &Token,
    data: &Everything,
    sc: &mut ScopeContext,
) {
    validate_inscopes(part_flags, func, inscopes, sc, data);
    validate_argument_internal(arg, validation, data, sc);

    if func.lowercase_is("scope") {
        if part_flags.contains(PartFlags::Last | PartFlags::Question) {
            sc.exists_scope(arg.as_str(), part);
        }
        sc.replace_named_scope(arg.as_str(), part);
    } else if func.lowercase_is("local_var") {
        if part_flags.contains(PartFlags::Last | PartFlags::Question) {
            sc.exists_local(arg.as_str(), part);
        }
        sc.replace_local_variable(arg.as_str(), part);
    } else if func.lowercase_is("global_var") {
        #[cfg(feature = "jomini")]
        sc.replace_global_variable(arg.as_str(), part);
    } else if func.lowercase_is("var") {
        #[cfg(feature = "jomini")]
        sc.replace_variable(arg.as_str(), part);
    } else {
        sc.replace(outscopes, part.clone());
    }
}

/// Validate that the argument passed through is valid, either being of a complex trigger compare value,
/// or a scope prefix.
#[allow(unreachable_code, unused_variables)]
pub fn validate_argument(
    part_flags: PartFlags,
    part: &Token,
    func: &Token,
    arg: &Token,
    data: &Everything,
    sc: &mut ScopeContext,
) {
    #[cfg(feature = "imperator")]
    if Game::is_imperator() {
        // Imperator does not use `()`
        let msg = "imperator does not support the `()` syntax";
        let mut opening_paren_loc = arg.loc;
        opening_paren_loc.column -= 1;
        err(ErrorKey::WrongGame).msg(msg).loc(opening_paren_loc).push();
        return;
    }

    #[cfg(feature = "hoi4")]
    if Game::is_hoi4() {
        let msg = "hoi4 does not support the `()` syntax";
        let mut opening_paren_loc = arg.loc;
        opening_paren_loc.column -= 1;
        err(ErrorKey::WrongGame).msg(msg).loc(opening_paren_loc).push();
        return;
    }

    let scope_trigger_complex: fn(&str) -> Option<(Scopes, ArgumentValue, Scopes)> =
        match Game::game() {
            #[cfg(feature = "ck3")]
            Game::Ck3 => crate::ck3::tables::triggers::scope_trigger_complex,
            #[cfg(feature = "vic3")]
            Game::Vic3 => crate::vic3::tables::triggers::scope_trigger_complex,
            #[cfg(feature = "imperator")]
            Game::Imperator => unreachable!(),
            #[cfg(feature = "eu5")]
            Game::Eu5 => crate::eu5::tables::triggers::scope_trigger_complex,
            #[cfg(feature = "hoi4")]
            Game::Hoi4 => unreachable!(),
        };

    let func_lc = func.as_str().to_ascii_lowercase();
    if let Some((inscopes, validation, outscopes)) = scope_trigger_complex(&func_lc) {
        sc.expect(inscopes, &Reason::Token(func.clone()), data);
        validate_argument_internal(arg, validation, data, sc);
        sc.replace(outscopes, func.clone());
    } else if let Some(entry) = scope_prefix(func) {
        validate_argument_scope(part_flags, entry, part, func, arg, data, sc);
    } else {
        let msg = format!("unknown token `{func}:`");
        err(ErrorKey::Validation).msg(msg).loc(func).push();
    }
}

/// Validate a `prefix:value` construct in a trigger.
///
/// Very similar to `validate_argument` because the notations are almost interchangeable in script.
#[allow(unreachable_code, unused_variables)]
pub fn validate_prefix(
    part_flags: PartFlags,
    part: &Token,
    prefix: &Token,
    arg: &Token,
    data: &Everything,
    sc: &mut ScopeContext,
) -> bool {
    fn scope_trigger_complex(prefix: &str) -> Option<(Scopes, ArgumentValue, Scopes)> {
        match Game::game() {
            #[cfg(feature = "ck3")]
            Game::Ck3 => crate::ck3::tables::triggers::scope_trigger_complex(prefix),
            #[cfg(feature = "vic3")]
            Game::Vic3 => crate::vic3::tables::triggers::scope_trigger_complex(prefix),
            #[cfg(feature = "imperator")]
            Game::Imperator => None,
            #[cfg(feature = "eu5")]
            Game::Eu5 => crate::eu5::tables::triggers::scope_trigger_complex(prefix),
            #[cfg(feature = "hoi4")]
            Game::Hoi4 => None,
        }
    }

    let prefix_lc = prefix.as_str().to_ascii_lowercase();
    if let Some((inscopes, validation, outscopes)) = scope_trigger_complex(&prefix_lc) {
        sc.expect(inscopes, &Reason::Token(prefix.clone()), data);
        validate_argument_internal(arg, validation, data, sc);
        sc.replace(outscopes, prefix.clone());
        true
    } else if let Some(entry) = scope_prefix(prefix) {
        validate_argument_scope(part_flags, entry, part, prefix, arg, data, sc);
        true
    } else {
        let msg = format!("unknown prefix `{prefix:}`");
        err(ErrorKey::Validation).msg(msg).loc(prefix).push();
        false
    }
}

/// A description of the constraints on the right-hand side of a given trigger.
/// In other words, how it can be used.
///
/// It is used recursively in variants like [`Trigger::Block`], where each of the sub fields have
/// their own `Trigger`.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[allow(dead_code)] // TODO: remove when hoi4 is complete
pub enum Trigger {
    /// trigger = no or trigger = yes
    Boolean,
    /// can be a script value
    CompareValue,
    /// can be a script value; warn if =
    #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5", feature = "hoi4"))]
    CompareValueWarnEq,
    /// can be a script value; no < or >
    #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
    SetValue,
    /// value must be a valid date
    CompareDate,
    /// trigger is either = item or compared to another trigger
    #[cfg(any(feature = "vic3", feature = "eu5"))]
    ItemOrCompareValue(Item),
    /// trigger is compared to a scope object
    Scope(Scopes),
    /// trigger is compared to a scope object which may be `this`
    ScopeOkThis(Scopes),
    /// value is chosen from an item type
    Item(Item),
    ScopeOrItem(Scopes, Item),
    /// value is chosen from a list given here
    Choice(&'static [&'static str]),
    /// value is from a list given here that can be compared
    #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
    CompareChoice(&'static [&'static str]),
    /// like `CompareChoice` but value can also be just a number
    #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
    CompareChoiceOrNumber(&'static [&'static str]),
    /// For Block, if a field name in the array starts with ? it means that field is optional
    /// trigger takes a block with these fields
    Block(&'static [(&'static str, Trigger)]),
    /// trigger takes a block with these fields
    #[cfg(feature = "ck3")]
    ScopeOrBlock(Scopes, &'static [(&'static str, Trigger)]),
    /// trigger takes a block with these fields
    #[cfg(feature = "ck3")]
    ItemOrBlock(Item, &'static [(&'static str, Trigger)]),
    /// trigger takes a single identifier or a block with these fields
    #[cfg(feature = "ck3")]
    IdentifierOrBlock(&'static str, &'static [(&'static str, Trigger)]),
    /// can be part of a scope chain but also a standalone trigger
    #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
    BlockOrCompareValue(&'static [(&'static str, Trigger)]),
    /// trigger takes a block of values of this scope type
    #[cfg(feature = "ck3")]
    ScopeList(Scopes),
    /// trigger takes a block comparing two scope objects
    #[cfg(feature = "ck3")]
    ScopeCompare(Scopes),
    /// this is for inside a Block, where a key is compared to a scope object
    #[cfg(feature = "ck3")]
    CompareToScope(Scopes),
    /// trigger is an iterator that does not follow the regular pattern
    #[cfg(feature = "hoi4")]
    Iterator(ListType, Scopes),
    /// trigger takes a single word
    Identifier(&'static str),
    /// trigger takes a flag name
    #[cfg(feature = "hoi4")]
    Flag,
    /// trigger takes a flag name or a block
    #[cfg(feature = "hoi4")]
    FlagOrBlock(&'static [(&'static str, Trigger)]),

    #[cfg(any(feature = "ck3", feature = "vic3", feature = "eu5"))]
    Removed(&'static str, &'static str),

    /// this key opens another trigger block
    Control,
    /// this has specific code for validation
    Special,

    UncheckedValue,
    #[allow(dead_code)]
    UncheckedTodo,
}

/// This function checks if the trigger is one that can be used at the end of a scope chain on the
/// right-hand side of a comparator.
pub fn trigger_comparevalue(name: &Token, data: &Everything) -> Option<Scopes> {
    match (Game::game(), scope_trigger(name, data)) {
        #[cfg(feature = "ck3")]
        (
            Game::Ck3,
            Some((
                s,
                Trigger::CompareValue
                | Trigger::CompareValueWarnEq
                | Trigger::CompareDate
                | Trigger::SetValue
                | Trigger::BlockOrCompareValue(_)
                | Trigger::CompareChoice(_)
                | Trigger::CompareChoiceOrNumber(_),
            )),
        ) => Some(s),
        #[cfg(feature = "vic3")]
        (
            Game::Vic3,
            Some((
                s,
                Trigger::CompareValue
                | Trigger::CompareValueWarnEq
                | Trigger::CompareDate
                | Trigger::BlockOrCompareValue(_)
                | Trigger::ItemOrCompareValue(_)
                | Trigger::CompareChoice(_)
                | Trigger::CompareChoiceOrNumber(_),
            )),
        ) => Some(s),
        #[cfg(feature = "eu5")]
        (
            Game::Eu5,
            Some((
                s,
                Trigger::CompareValue
                | Trigger::CompareValueWarnEq
                | Trigger::CompareDate
                | Trigger::BlockOrCompareValue(_)
                | Trigger::ItemOrCompareValue(_)
                | Trigger::CompareChoice(_)
                | Trigger::CompareChoiceOrNumber(_),
            )),
        ) => Some(s),
        #[cfg(feature = "imperator")]
        (Game::Imperator, Some((s, Trigger::CompareValue | Trigger::CompareDate))) => Some(s),
        #[cfg(feature = "hoi4")]
        (
            Game::Hoi4,
            Some((s, Trigger::CompareValue | Trigger::CompareValueWarnEq | Trigger::CompareDate)),
        ) => Some(s),
        _ => std::option::Option::None,
    }
}

// This function works around the problem of needing cfg-specific conditions in an else if
#[inline]
#[allow(unused_variables)]
pub fn is_character_token(part: &str, data: &Everything) -> bool {
    #[cfg(feature = "hoi4")]
    if Game::is_hoi4() {
        return data.item_exists(Item::Character, part);
    }
    false
}
