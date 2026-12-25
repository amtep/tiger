use crate::block::Block;
use crate::db::{Db, DbKind};
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::item::{Item, ItemLoader, LoadAsFile, Recursive};
use crate::pdxfile::PdxEncoding;
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct ScriptedTestSuite {}

inventory::submit! {
    ItemLoader::Full(GameFlags::Vic3, Item::ScriptedTest, PdxEncoding::Utf8Bom, ".txt", LoadAsFile::Yes, Recursive::No, ScriptedTestSuite::add)
}

impl ScriptedTestSuite {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::ScriptedTest, key, block, Box::new(Self {}));
    }
}

impl DbKind for ScriptedTestSuite {
    fn validate(&self, _key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);
        vd.field_date("last_date");
        vd.field_validated_block("tests", |block, data| {
            let mut vd = Validator::new(block, data);
            vd.unknown_block_fields(|_, block| {
                let mut vd = Validator::new(block, data);
                vd.field_numeric("acceptable_fail_rate");
                vd.field_integer("run_count");
                vd.field_trigger_rooted("success", Tooltipped::No, Scopes::None);
                vd.field_trigger_rooted("fail", Tooltipped::No, Scopes::None);
            });
        });
    }
}
