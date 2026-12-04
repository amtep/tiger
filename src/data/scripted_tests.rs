use crate::block::{Block, Field};
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::effect::validate_effect;
use crate::everything::Everything;
use crate::game::{Game, GameFlags};
use crate::item::{Item, ItemLoader, LoadAsFile, Recursive};
use crate::pdxfile::PdxEncoding;
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::trigger::validate_trigger;
use crate::validator::Validator;

#[derive(Clone, Copy, Debug)]
pub struct ScriptedTestTarget {
    pub field: &'static str,
    pub scope: Scopes,
    pub item: Item,
}

#[derive(Clone, Debug)]
pub struct ScriptedTest {}

inventory::submit! {
    ItemLoader::Full(GameFlags::Ck3, Item::ScriptedTest, PdxEncoding::Utf8OptionalBom, ".txt", LoadAsFile::No, Recursive::Yes, ScriptedTest::add)
}

impl ScriptedTest {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::ScriptedTest, key, block, Box::new(Self {}));
    }
}

impl DbKind for ScriptedTest {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let targets = scripted_test_targets();
        let mut vd = Validator::new(block, data);
        vd.field_value("name");

        let root = validate_target_fields(&mut vd, targets).unwrap_or(Scopes::None);
        let mut sc = ScopeContext::new(root, key);

        vd.multi_field_validated_block("target", |block, data| {
            validate_target(block, data, &mut sc, targets);
        });

        for part in ["assert", "effect", "expect"] {
            vd.multi_field(part);
        }
        for Field(part, _, bv) in block.iter_fields() {
            match part.as_str() {
                "assert" | "expect" => {
                    if let Some(block) = bv.expect_block() {
                        sc.wipe_temporaries();
                        validate_trigger(block, data, &mut sc, Tooltipped::No);
                    }
                }
                "effect" => {
                    if let Some(block) = bv.expect_block() {
                        sc.wipe_temporaries();
                        validate_effect(block, data, &mut sc, Tooltipped::No);
                    }
                }
                _ => (),
            }
        }
    }
}

fn validate_target_fields(vd: &mut Validator, targets: &[ScriptedTestTarget]) -> Option<Scopes> {
    let mut selected = None;
    for target in targets {
        if vd.field_item(target.field, target.item) {
            selected = selected.or(Some(target.scope));
        }
    }
    selected
}

fn validate_target(
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    targets: &[ScriptedTestTarget],
) {
    let mut vd = Validator::new(block, data);
    vd.req_field("flag");
    let scope = validate_target_fields(&mut vd, targets).unwrap_or_else(Scopes::non_primitive);
    if let Some(flag) = vd.field_value("flag") {
        sc.define_name(flag.as_str(), scope, flag);
    }
}

fn scripted_test_targets() -> &'static [ScriptedTestTarget] {
    match Game::game() {
        #[cfg(feature = "ck3")]
        Game::Ck3 => crate::ck3::tables::misc::SCRIPTED_TEST_TARGETS,
        #[allow(unreachable_patterns)]
        _ => unreachable!(),
    }
}
