use crate::block::{BV, Block};
use crate::context::ScopeContext;
use crate::data::on_actions::validate_on_action;
use crate::db::{Db, DbKind};
use crate::desc::validate_desc;
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::report::{ErrorKey, err};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validator::Validator;
use crate::vic3::validate::validate_script_color;

#[derive(Clone, Debug)]
pub struct JournalEntry {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Vic3, Item::JournalEntry, JournalEntry::add)
}

impl JournalEntry {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::JournalEntry, key, block, Box::new(Self {}));
    }
}

impl DbKind for JournalEntry {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        data.verify_exists(Item::Localization, key);
        let loca = format!("{key}_reason");
        data.verify_exists_implied(Item::Localization, &loca, key);
        // TODO: make this depend on whether the journalentry uses the "goal" mechanic
        let loca = format!("{key}_goal");
        data.mark_used(Item::Localization, &loca);

        let sc_context = if let Some(context) = block.get_field_value("context") {
            if context.is("none") { Scopes::None } else { Scopes::Country }
        } else if let Some(group) = block.get_field_value("group") {
            if data.item_has_property(Item::JournalEntryGroup, group.as_str(), "none_context") {
                Scopes::None
            } else {
                Scopes::Country
            }
        } else {
            Scopes::Country
        };
        let mut sc = ScopeContext::new(sc_context, key);
        sc.define_name("journal_entry", Scopes::JournalEntry, key);
        sc.define_name("target", Scopes::all(), key);

        let mut country_sc = ScopeContext::new(Scopes::Country, key);
        country_sc.define_name("journal_entry", Scopes::JournalEntry, key);
        country_sc.define_name("target", Scopes::all(), key);

        vd.field_item("group", Item::JournalEntryGroup);
        vd.field_choice("context", &["none", "country"]);
        vd.field_validated("dlc", |bv, data| match bv {
            BV::Value(token) => data.verify_exists(Item::Dlc, token),
            BV::Block(block) => {
                let mut vd = Validator::new(block, data);
                for token in vd.values() {
                    data.verify_exists(Item::Dlc, token);
                }
            }
        });

        vd.field_item("icon", Item::File);

        vd.field_trigger("is_shown_when_inactive", Tooltipped::No, &mut sc);
        vd.field_trigger("should_be_involved", Tooltipped::No, &mut country_sc);
        vd.field_trigger("should_show_when_not_involved", Tooltipped::No, &mut country_sc);

        vd.multi_field_item("scripted_button", Item::ScriptedButton);

        vd.field_trigger("possible", Tooltipped::Yes, &mut sc);
        vd.field_trigger("disable_evaluation", Tooltipped::No, &mut country_sc);
        vd.field_effect("immediate", Tooltipped::No, &mut sc);
        vd.field_effect("immediate_all_involved", Tooltipped::No, &mut country_sc);

        // The separate outcome fields were condensed into `outcome` blocks in 1.15
        for field in &[
            "complete",
            "on_complete",
            "on_complete_all_involved",
            "fail",
            "on_fail",
            "on_fail_all_involved",
            "invalid",
            "on_invalid",
            "on_invalid_all_involved",
            "on_timeout",
            "on_timeout_all_involved",
            "event_outcome_invalidated_desc",
            "event_outcome_invalidated_effect_desc",
            "event_outcome_completed_desc",
            "event_outcome_completed_effect_desc",
            "event_outcome_failed_desc",
            "event_outcome_failed_effect_desc",
            "event_outcome_timeout_desc",
            "event_outcome_timeout_effect_desc",
            "custom_completion_header",
            "custom_failure_header",
            "custom_on_completion_header",
            "custom_on_failure_header",
        ] {
            vd.replaced_field(field, "an `outcome` block (as of 1.15)");
        }

        let is_contextless = sc_context == Scopes::None;
        let mut timeout_outcomes = 0;
        let mut invalid_outcomes = 0;
        vd.multi_field_validated_block("outcome", |block, data| {
            let mut vd = Validator::new(block, data);

            let flags: Vec<Token> = block.get_field_list("flags").unwrap_or_default();
            let has_flag = |name: &str| flags.iter().any(|t| t.is(name));
            let hidden = has_flag("hidden");
            let timeout = has_flag("timeout");
            let invalid_outcome = has_flag("invalid_outcome");
            vd.field_list_choice(
                "flags",
                &["hidden", "timeout", "invalid_outcome", "fails_subgoal", "historical"],
            );
            if timeout {
                timeout_outcomes += 1;
                if timeout_outcomes == 2 {
                    let msg = "at most one timeout outcome is allowed";
                    err(ErrorKey::Validation).msg(msg).loc(block).push();
                }
            }
            if invalid_outcome {
                invalid_outcomes += 1;
                if invalid_outcomes == 2 {
                    let msg = "at most one invalid outcome is allowed";
                    err(ErrorKey::Validation).msg(msg).loc(block).push();
                }
                if !hidden {
                    let msg = "an `invalid_outcome` outcome must also be `hidden`";
                    err(ErrorKey::Validation).msg(msg).loc(block).push();
                }
            }

            if !hidden {
                vd.req_field("header");
                vd.req_field("effect_header");
            }
            vd.field_item("header", Item::Localization);
            vd.field_item("effect_header", Item::Localization);
            vd.req_field("conclusion_desc");
            vd.field_item("conclusion_desc", Item::Localization);
            vd.field_item("color", Item::NamedColor);

            if timeout {
                vd.ban_field("trigger", || "non-timeout outcomes");
            } else {
                vd.req_field("trigger");
                let tooltipped = if hidden { Tooltipped::No } else { Tooltipped::Yes };
                vd.field_trigger("trigger", tooltipped, &mut sc);
            }
            let tooltipped = if hidden { Tooltipped::No } else { Tooltipped::Yes };
            vd.field_effect("effect", tooltipped, &mut sc);
            if is_contextless {
                vd.field_effect("effect_all_involved", Tooltipped::No, &mut country_sc);
            } else {
                vd.ban_field("effect_all_involved", || "contextless journal entries");
            }

            vd.multi_field_validated_sc("event_outcome_desc", &mut sc, validate_desc);
            vd.multi_field_validated_block_sc(
                "event_outcome_effect_desc",
                &mut sc,
                validate_effect_desc,
            );
        });

        let mut state_sc = ScopeContext::new(Scopes::State, key);
        state_sc.define_name("journal_entry", Scopes::JournalEntry, key);
        state_sc.define_name("target", Scopes::all(), key);
        vd.field_validated_block_sc("map_color", &mut state_sc, validate_script_color);
        vd.field_validated_block_sc("map_color_second", &mut state_sc, validate_script_color);
        vd.field_effect("map_tooltip", Tooltipped::Yes, &mut state_sc);
        vd.field_effect("on_become_involved_after_activation", Tooltipped::No, &mut country_sc);
        vd.field_effect("on_no_longer_involved", Tooltipped::No, &mut country_sc);

        vd.multi_field_validated_block("widget", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.field_item("gui", Item::File);
            vd.field_value("name");
            vd.field_value("container");
        });

        if !vd.field_validated_sc("reason", &mut sc, validate_desc) {
            data.mark_used(Item::Localization, &format!("{key}_reason"));
        }
        if !vd.field_validated_sc("status_desc", &mut sc, validate_desc) {
            data.mark_used(Item::Localization, &format!("{key}_status"));
        }

        vd.multi_field_validated_sc("event_outcome_activated_desc", &mut sc, validate_desc);
        vd.multi_field_validated_block_sc(
            "event_outcome_activated_effect_desc",
            &mut sc,
            validate_effect_desc,
        );
        if let Some(timeout) = block.get_key("timeout")
            && timeout_outcomes == 0
            && !block.field_value_is("timeout", "0")
        {
            let msg = "journal entry with a timeout needs an outcome with `flags = { timeout }`";
            err(ErrorKey::FieldMissing).msg(msg).loc(timeout).push();
        }

        vd.field_script_value("timeout", &mut sc);
        if let Some(token) = block.get_field_value("timeout")
            && token.is("0")
        {
            let msg = "as of 1.9.5, a timeout of 0 will close the journal entry immediately";
            err(ErrorKey::Logic).msg(msg).loc(token).push();
        }

        vd.field_list_items("modifiers_while_active", Item::Modifier);
        vd.multi_field_validated_block("scaling_modifiers_while_active", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.req_field("modifier");
            vd.field_item("modifier", Item::Modifier);
            vd.req_field("value");
            vd.field_script_value("value", &mut sc);
        });

        for field in &["on_weekly_pulse", "on_monthly_pulse", "on_yearly_pulse"] {
            vd.multi_field_validated_block_sc(field, &mut sc, validate_on_action);
        }

        vd.field_script_value("current_value", &mut sc);
        vd.field_script_value("goal_add_value", &mut sc);
        vd.field_script_value("weight", &mut sc);
        vd.field_bool("highlight");

        vd.field_bool("transferable");
        vd.field_bool("can_revolution_inherit");

        vd.field_trigger("is_progressing", Tooltipped::No, &mut sc);
        vd.field_bool("progressbar");
        vd.multi_field_item("scripted_progress_bar", Item::ScriptedProgressBar);

        vd.field_bool("can_deactivate");

        if block.field_value_is("progressbar", "yes") {
            if !vd.field_validated_sc("progress_desc", &mut sc, validate_desc) {
                data.mark_used(Item::Localization, &format!("{key}_progress"));
            }
        } else {
            vd.ban_field("progress_desc", || "progressbar = yes");
        }

        vd.field_item("how_tutorial", Item::TutorialLesson);
        vd.field_item("why_tutorial", Item::TutorialLesson);

        vd.field_bool("should_be_pinned_by_default");
        vd.field_bool("should_be_pinned_by_default_involved");
        vd.field_bool("should_be_pinned_by_default_uninvolved_or_context");

        // undocumented

        vd.field_integer("active_update_frequency");
        vd.field_bool("should_update_on_player_command");
        vd.field_bool("display_progressbar_as_months");
        vd.field_trigger_rooted("is_shown_in_lobby", Tooltipped::No, Scopes::Country);
        vd.field_trigger("activation_description", Tooltipped::Yes, &mut sc);
    }
}

#[derive(Clone, Debug)]
pub struct JournalEntryGroup {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Vic3, Item::JournalEntryGroup, JournalEntryGroup::add)
}

impl JournalEntryGroup {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::JournalEntryGroup, key, block, Box::new(Self {}));
    }
}

impl DbKind for JournalEntryGroup {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        data.verify_exists(Item::Localization, key);

        let mut vd = Validator::new(block, data);
        vd.field_choice("context", &["none", "country"]);
        vd.field_bool("updates_strategic_region_stances");
        vd.req_field("illustration");
        vd.field_item("illustration", Item::File);
        vd.field_bool("themed");
    }

    fn has_property(
        &self,
        _key: &Token,
        block: &Block,
        property: &str,
        _data: &Everything,
    ) -> bool {
        if property == "none_context" {
            return block.get_field_value("context").is_some_and(|v| v.is("none"));
        }
        false
    }
}

fn validate_effect_desc(block: &Block, data: &Everything, sc: &mut ScopeContext) {
    let mut vd = Validator::new(block, data);

    vd.field_localization("header", sc);
    vd.field_effect("effect", Tooltipped::Yes, sc);
}
