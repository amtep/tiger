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

/// A kind of game object that a scripted test can point at.
#[derive(Clone, Copy, Debug)]
pub struct ScriptedTestTarget {
    /// The field that selects the object. Its value is the key of an `item`.
    pub field: &'static str,
    /// The scope type of the selected object.
    pub scope: Scopes,
    /// The item type that the field's value is looked up in.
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

        // The root of the test is its own target. A test without one has no root.
        let root = validate_target_fields(&mut vd, targets).unwrap_or(Scopes::None);
        let mut sc = ScopeContext::new(root, key);

        // All the `target` blocks are saved before any part of the test runs.
        vd.multi_field_validated_block("target", |block, data| {
            validate_target(block, data, &mut sc, targets);
        });

        // The parts run in the order they are written, in one shared scope context, so that a
        // scope saved by an effect is available to the parts after it. Temporary scopes only last
        // for the part that saved them.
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

/// Validate the fields in `vd`'s block that select a game object.
/// Returns the scope type of the selected object, or `None` if the block selects nothing.
/// If the block selects more than one, the first of `targets` takes precedence.
fn validate_target_fields(vd: &mut Validator, targets: &[ScriptedTestTarget]) -> Option<Scopes> {
    let mut selected = None;
    for target in targets {
        if vd.field_item(target.field, target.item) {
            selected = selected.or(Some(target.scope));
        }
    }
    selected
}

/// Validate one `target` block and add the scope it saves to `sc`.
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

/// The game-specific list of objects that a scripted test can point at.
fn scripted_test_targets() -> &'static [ScriptedTestTarget] {
    match Game::game() {
        #[cfg(feature = "ck3")]
        Game::Ck3 => crate::ck3::tables::misc::SCRIPTED_TEST_TARGETS,
        #[allow(unreachable_patterns)]
        _ => unreachable!(),
    }
}
