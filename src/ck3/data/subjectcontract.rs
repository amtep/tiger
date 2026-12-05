use crate::block::Block;
use crate::ck3::modif::ModifKinds;
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::desc::validate_desc;
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::modif::validate_modifs;
use crate::report::{ErrorKey, err};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validate::validate_possibly_named_color;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct SubjectContract {}
#[derive(Clone, Debug)]
pub struct SubjectContractGroup {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::SubjectContract, SubjectContract::add)
}
inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::SubjectContractGroup, SubjectContractGroup::add)
}

impl SubjectContract {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::SubjectContract, key, block, Box::new(Self {}));
    }
}

impl SubjectContractGroup {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::SubjectContractGroup, key, block, Box::new(Self {}));
    }
}

impl DbKind for SubjectContract {
    fn add_subitems(&self, _key: &Token, block: &Block, db: &mut Db) {
        if let Some(block) = block.get_field_block("obligation_levels") {
            for (key, block) in block.iter_definitions() {
                for token in block.get_field_values("flag") {
                    db.add_flag(Item::SubjectContractFlag, token.clone());
                }
                if !key.is("default") {
                    db.add_flag(Item::SubjectContractObligationLevel, key.clone());
                }
            }
        }
    }

    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        data.verify_exists(Item::Localization, key);

        let mut vd = Validator::new(block, data);
        let mut sc = ScopeContext::new(Scopes::None, key);
        sc.define_name("liege", Scopes::Character, key);
        sc.define_name("subject", Scopes::Character, key);
        sc.define_name("vassal", Scopes::Character, key);
        sc.define_name("tax_slot", Scopes::TaxSlot, key);
        sc.define_name("tax_collector", Scopes::Character, key);

        vd.field_bool("uses_opinion_of_liege");
        if let Some(token) = block.get_field_value("uses_opinion_of_liege")
            && token.is("yes")
        {
            sc.define_name("opinion_of_liege", Scopes::Value, token);
        }

        vd.field_trigger("is_shown", Tooltipped::No, &mut sc);
        vd.field_choice("display_mode", &["tree", "radiobutton", "checkbox", "hidden"]);
        // The docs say the game logs an error otherwise
        if let Some(token) = block.get_field_value("display_mode")
            && token.is("checkbox")
            && let Some(levels) = block.get_field_block("obligation_levels")
            && levels.iter_definitions().count() > 2
        {
            let msg = "`display_mode = checkbox` allows at most two obligation levels";
            err(ErrorKey::Validation).msg(msg).loc(token).push();
        }
        vd.field_bool("defaults_to_highest_valid_level");
        vd.field_item("level_increased_message", Item::Message);
        vd.field_item("level_decreased_message", Item::Message);
        vd.field_trigger("can_be_changed", Tooltipped::Yes, &mut sc);
        vd.field_item("icon", Item::TextIcon);

        let by_score = block.get_field_bool("defaults_to_highest_valid_level").unwrap_or(false);
        vd.field_validated_block("obligation_levels", |block, data| {
            let mut vd = Validator::new(block, data);
            // The docs say the first level is the default if none is marked
            let marked =
                block.iter_definitions().any(|(_, b)| b.get_field_bool("default").unwrap_or(false));
            let first_default = if marked || by_score {
                None
            } else {
                block.iter_definitions().next().map(|(k, _)| k)
            };
            vd.unknown_block_fields(|key, block| {
                if !key.is("default") {
                    data.verify_exists(Item::Localization, key);
                    let loca = format!("{key}_short");
                    data.verify_exists_implied(Item::Localization, &loca, key);
                    data.localization.suggest(&format!("{key}_desc"), key);
                }

                let mut vd = Validator::new(block, data);
                vd.field_bool("default");
                vd.field_item("parent", Item::SubjectContractObligationLevel);
                vd.field_list_numeric_exactly("position", 2);
                vd.field_item("icon", Item::File);
                vd.field_script_value("levies", &mut sc);
                vd.field_script_value("tax", &mut sc);
                vd.field_script_value("herd", &mut sc);
                vd.field_script_value("barter_goods", &mut sc);
                vd.field_script_value("piety", &mut sc);
                vd.field_script_value("prestige", &mut sc);
                vd.field_script_value("min_levies", &mut sc);
                vd.field_script_value("min_tax", &mut sc);
                vd.field_script_value("min_herd", &mut sc);
                vd.field_script_value("min_barter_goods", &mut sc);
                vd.field_script_value("min_prestige", &mut sc);
                vd.field_script_value("min_piety", &mut sc);
                vd.field_validated_sc("contribution_desc", &mut sc, validate_desc);
                vd.field_item("tax_contribution_postfix", Item::Localization);
                vd.field_item("levies_contribution_postfix", Item::Localization);
                vd.field_item("herd_contribution_postfix", Item::Localization);
                vd.field_item("prestige_contribution_postfix", Item::Localization);
                vd.field_item("piety_contribution_postfix", Item::Localization);
                vd.field_item("barter_goods_contribution_postfix", Item::Localization);
                vd.field_item("unclamped_contribution_label", Item::Localization);
                vd.field_item("min_contribution_label", Item::Localization);
                vd.advice_field("vassal_opinion", "replaced with `subject_opinion` in 1.16");
                vd.field_integer("subject_opinion");
                vd.multi_field_value("flag");
                vd.field_list("gui_tags");
                vd.field_integer("score");
                vd.field_validated("color", validate_possibly_named_color);
                vd.field_script_value("ai_liege_desire", &mut sc);
                vd.advice_field("ai_vassal_desire", "replaced with `ai_subject_desire` in 1.16");
                vd.field_script_value("ai_subject_desire", &mut sc);
                vd.field_validated_block("liege_modifier", |block, data| {
                    let vd = Validator::new(block, data);
                    validate_modifs(block, data, ModifKinds::Character, vd);
                });
                vd.advice_field("vassal_modifier", "replaced with `subject_modifier` in 1.16");
                vd.field_validated_block("subject_modifier", |block, data| {
                    let vd = Validator::new(block, data);
                    validate_modifs(block, data, ModifKinds::Character, vd);
                });
                // The docs say the default level must not have these
                if block.get_field_bool("default").unwrap_or(false) || first_default == Some(key) {
                    for field in ["is_shown", "is_valid"] {
                        if let Some(key) = block.get_key(field) {
                            let msg =
                                format!("the default obligation level must not have `{field}`");
                            err(ErrorKey::Validation).msg(msg).loc(key).push();
                        }
                    }
                }
                vd.field_trigger("is_shown", Tooltipped::No, &mut sc);
                vd.field_trigger("is_valid", Tooltipped::Yes, &mut sc);
                vd.field_bool("enable_title_maa");
                vd.field_bool("enable_character_maa");
                vd.field_script_value("tax_factor", &mut sc);
                vd.field_script_value("levies_factor", &mut sc);
                vd.field_script_value("herd_factor", &mut sc);
                vd.field_script_value("prestige_factor", &mut sc);
                vd.field_script_value("piety_factor", &mut sc);
                vd.field_script_value("barter_goods_factor", &mut sc);
                vd.field_item("appointment_trait_flag", Item::TraitFlag);
            });
        });
    }
}

impl DbKind for SubjectContractGroup {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        data.verify_exists(Item::Localization, key);
        let loca = format!("{key}_desc");
        data.verify_exists_implied(Item::Localization, &loca, key);

        let mut vd = Validator::new(block, data);

        vd.field_item("admin_province_contract", Item::SubjectContract);
        vd.field_list_items("contracts", Item::SubjectContract);
        vd.field_value("modify_contract_layout");
        vd.field_bool("is_tributary");

        let mut sc = ScopeContext::new(Scopes::Character, key);
        sc.define_name("suzerain", Scopes::Character, key);

        if block.get_field_bool("is_tributary").unwrap_or(false) {
            vd.field_trigger("is_valid_tributary_contract", Tooltipped::Yes, &mut sc);
            vd.field_trigger("tributary_can_break_free", Tooltipped::Yes, &mut sc);
            vd.field_item("suzerain_line_type", Item::LineType);
            vd.field_item("tributary_line_type", Item::LineType);
            vd.field_bool("should_show_as_suzerain_realm_name");
            vd.field_bool("should_show_as_suzerain_realm_color");
            vd.field_bool("tributary_heir_succession");
            vd.field_bool("suzerain_heir_succession");
            vd.field_bool("is_beneficiary_relationship");
        } else {
            vd.ban_field("is_valid_tributary_contract", || "is_tributary = yes");
            vd.ban_field("tributary_can_break_free", || "is_tributary = yes");
            vd.ban_field("suzerain_line_type", || "is_tributary = yes");
            vd.ban_field("tributary_line_type", || "is_tributary = yes");
            vd.ban_field("should_show_as_suzerain_realm_name", || "is_tributary = yes");
            vd.ban_field("should_show_as_suzerain_realm_color", || "is_tributary = yes");
            vd.ban_field("tributary_heir_succession", || "is_tributary = yes");
            vd.ban_field("suzerain_heir_succession", || "is_tributary = yes");
            vd.ban_field("is_beneficiary_relationship", || "is_tributary = yes");
        }
    }
}
