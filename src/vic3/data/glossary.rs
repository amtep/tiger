use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::report::{ErrorKey, err};
use crate::token::Token;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct Glossary {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Vic3, Item::Glossary, Glossary::add)
}

impl Glossary {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::Glossary, key, block, Box::new(Self {}));
    }
}

impl DbKind for Glossary {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        if !key.as_str().starts_with("glossary_") {
            let msg = "glossary keys must start with `glossary_`";
            err(ErrorKey::Validation).msg(msg).loc(key).push();
        }

        data.verify_exists(Item::Localization, key);
        let loca = format!("{key}_desc");
        data.verify_exists_implied(Item::Localization, &loca, key);

        vd.field_item("icon", Item::File);
        vd.field_bool("shown_in_encyclopedia");
    }
}
