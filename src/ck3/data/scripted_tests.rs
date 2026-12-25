use crate::block::{Block, Field};
use crate::context::ScopeContext;
use crate::db::{Db, DbKind};
use crate::effect::validate_effect;
use crate::everything::Everything;
use crate::game::GameFlags;
use crate::helpers::TigerHashMap;
use crate::item::{Item, ItemLoader, LoadAsFile, Recursive};
use crate::pdxfile::PdxEncoding;
use crate::report::{ErrorKey, err, warn};
use crate::scopes::Scopes;
use crate::token::Token;
use crate::tooltipped::Tooltipped;
use crate::trigger::validate_trigger;
use crate::validator::Validator;

#[derive(Clone, Debug)]
pub struct ScriptedTest {}

inventory::submit! {
    ItemLoader::Full(GameFlags::Ck3, Item::ScriptedTest, PdxEncoding::Utf8Bom, ".txt", LoadAsFile::No, Recursive::Yes, ScriptedTest::add)
}

impl ScriptedTest {
    pub fn add(db: &mut Db, key: Token, block: Block) {
        db.add(Item::ScriptedTest, key, block, Box::new(Self {}));
    }
}

impl DbKind for ScriptedTest {
    fn validate(&self, key: &Token, block: &Block, data: &Everything) {
        let mut vd = Validator::new(block, data);
        // The docs say that `name` is ignored.
        vd.field_value("name");

        let root = validate_target_fields(&mut vd).unwrap_or(Scopes::None);
        let mut sc = ScopeContext::new(root, key);

        let mut flags: TigerHashMap<&'static str, Token> = TigerHashMap::default();
        vd.multi_field_validated_block("target", |block, data| {
            validate_target(block, data, &mut sc, &mut flags);
        });

        for part in ["assert", "effect", "expect"] {
            vd.multi_field(part);
        }
        // Parts run in written order; a later part can use a scope an earlier `effect` saved.
        // Temporary scopes end with their part (verified in 1.21.2).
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

/// Validate `character_target` and `title_target`.
/// Returns the scope the game uses: the character if both are set.
fn validate_target_fields(vd: &mut Validator) -> Option<Scopes> {
    let character = vd.field_item("character_target", Item::Character);
    let title = vd.field_item("title_target", Item::Title);
    if character {
        return Some(Scopes::Character);
    }
    title.then_some(Scopes::LandedTitle)
}

fn validate_target(
    block: &Block,
    data: &Everything,
    sc: &mut ScopeContext,
    flags: &mut TigerHashMap<&'static str, Token>,
) {
    let mut vd = Validator::new(block, data);
    vd.req_field("flag");
    let scope = validate_target_fields(&mut vd);
    if scope.is_none() {
        let msg = "target needs a `character_target` or a `title_target`";
        let info = "without one, the game saves no scope for its flag";
        err(ErrorKey::FieldMissing).msg(msg).info(info).loc(block).push();
    }
    if let Some(flag) = vd.field_value("flag") {
        if let Some(other) = flags.get(flag.as_str()) {
            let msg = format!("target flag `{flag}` is used by an earlier target");
            let info = "the game uses the later target for this flag";
            warn(ErrorKey::DuplicateField)
                .msg(msg)
                .info(info)
                .loc(flag)
                .loc_msg(other, "earlier target")
                .push();
        } else {
            flags.insert(flag.as_str(), flag.clone());
        }
        if let Some(scope) = scope {
            sc.define_name(flag.as_str(), scope, flag);
        }
    }
}
