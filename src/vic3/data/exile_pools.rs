use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct RegionalExilePool {}

inventory::submit! {
    ItemLoader::Normal(GameFlags::Vic3, Item::RegionalExilePool, RegionalExilePool::add)
}

impl RegionalExilePool {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::RegionalExilePool, key, block, Box::new(Self {}));
    }
}

impl DbKind for RegionalExilePool {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);

        // The tab name in the Invite Exile UI
        data.verify_exists(Item::Localization, key);

        vd.req_field("has_access");
        vd.field_trigger_rooted("has_access", Tooltipped::No, Scopes::Country);
    }
}
