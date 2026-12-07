use crate::block::Block;
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::desc::validate_desc;
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::validate::validate_possibly_named_color;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct ScriptedProgressBar {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Vic3, Item::ScriptedProgressBar, ScriptedProgressBar::add)
}

impl ScriptedProgressBar {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::ScriptedProgressBar, key, block, Box::new(Self {}));
    }
}

const BAR_TYPES: &[&str] = &["default", "default_green", "default_bad"];

impl DbKind for ScriptedProgressBar {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);
        let mut sc = ScopeContext::new(Scopes::JournalEntry, key);

        vd.req_field("name");
        vd.field_validated_sc("name", &mut sc, validate_desc);
        vd.req_field("desc");
        vd.field_validated_sc("desc", &mut sc, validate_desc);
        vd.field_validated_sc("second_desc", &mut sc, validate_desc);

        vd.field_bool("is_inverted");

        vd.field_numeric("start_value");
        // These can be script values, evaluated in the journal entry's scope
        vd.field_script_value_no_breakdown_rooted("min_value", Scopes::JournalEntry);
        vd.field_script_value_no_breakdown_rooted("max_value", Scopes::JournalEntry);

        vd.replaced_field(
            "double_sided_gold",
            "double sided bars are now defined via custom looks",
        );
        vd.replaced_field("double_sided_bad", "double sided bars are now defined via custom looks");
        vd.replaced_field(
            "double_sided_two_spains",
            "double sided bars are now defined via custom looks",
        );

        // The ready-made looks. These are optional since 1.15; a custom look can be defined instead.
        for field in BAR_TYPES {
            vd.field_bool(field);
        }
        for field in
            &["progress_texture", "background_texture", "glow_texture", "glow_line_texture"]
        {
            vd.field_item(field, Item::File);
        }
        vd.field_validated("color", validate_possibly_named_color);
        vd.field_bool("marker");
        vd.field_item("left_icon", Item::File);
        vd.field_item("right_icon", Item::File);

        for field in &["weekly_progress", "monthly_progress", "yearly_progress"] {
            vd.field_script_value_builder(field, |key| {
                // The root is the journal entry's country, or nothing if the journal entry
                // is contextless.
                let mut sc = ScopeContext::new(Scopes::Country | Scopes::None, key);
                sc.define_name("journal_entry", Scopes::JournalEntry, key);
                sc.define_name("target", Scopes::all(), key);
                sc
            });
        }
    }
}
