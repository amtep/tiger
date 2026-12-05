use crate::block::Block;
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct Inspiration {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Ck3, Item::Inspiration, Inspiration::add)
}

impl Inspiration {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::Inspiration, key, block, Box::new(Self {}));
    }
}

impl DbKind for Inspiration {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);
        let mut sc = sc_inspiration(key);

        data.verify_exists(Item::Localization, key);
        let loca = format!("{key}_desc");
        data.verify_exists_implied(Item::Localization, &loca, key);

        vd.field_script_value("gold", &mut sc);
        vd.field_script_value("progress_chance", &mut sc);

        for field in &[
            "on_creation",
            "on_complete",
            "on_monthly",
            "on_sponsor",
            "on_owner_death",
            "on_invalidated",
            "on_sponsor_invalidated",
            "on_progress_increased",
        ] {
            vd.field_effect(field, Tooltipped::No, &mut sc);
        }

        for field in &["is_valid", "is_sponsor_valid"] {
            vd.field_trigger_builder(field, Tooltipped::No, sc_inspiration);
        }
        // The docs: "Would scope:character be a valid sponsor for this inspiration"
        vd.field_trigger_builder("can_sponsor", Tooltipped::No, |key| {
            let mut sc = sc_inspiration(key);
            sc.define_name("character", Scopes::Character, key);
            sc
        });
    }
}

fn sc_inspiration(key: &Token) -> ScopeContext {
    let mut sc = ScopeContext::new(Scopes::Inspiration, key);
    sc.define_name("inspiration", Scopes::Inspiration, key);
    sc.define_name("inspiration_owner", Scopes::Character, key);
    sc.define_name("inspiration_sponsor", Scopes::Character, key);
    sc
}
